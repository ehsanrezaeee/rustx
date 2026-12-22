//! Platform-shared layout, typography, interaction and GPU scene generation.
#[cfg(not(target_arch = "wasm32"))]
pub mod accessibility;
pub mod assets;
pub mod cache;
pub mod controls;
pub mod cpu;
pub mod diagnostics;
mod drag;
pub mod drawing;
pub mod editing;
pub mod gpu;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
pub mod layout;
pub mod scene;
pub mod testing;
pub mod text;
pub mod world;
use layout::{BoxNode, LayoutEngine};
use rustx_core::{NodeId, Runtime, Snapshot, View};
use scene::SceneEngine;
use text::TextEngine;
pub use vello;
use vello::{
    kurbo::{Affine, Point, Rect, Vec2},
    peniko::Color,
    Scene,
};
use world::World;
pub fn color(rgb: u32) -> Color {
    let (r, g, b, a) = rustx_core::color_parts(rgb);
    Color::from_rgba8(r, g, b, a)
}
fn find_visible(node: &Snapshot, id: NodeId) -> Option<&Snapshot> {
    if node.control.hidden {
        return None;
    }
    if node.id == id {
        Some(node)
    } else {
        node.children
            .iter()
            .find_map(|child| find_visible(child, id))
    }
}
fn tab_stop(node: &Snapshot) -> bool {
    node.focusable() && node.control.tab_index.is_none_or(|index| index >= 0)
}
fn first_tab_stop(node: &Snapshot) -> Option<NodeId> {
    if node.control.hidden {
        return None;
    }
    if tab_stop(node) {
        Some(node.id)
    } else {
        node.children.iter().find_map(first_tab_stop)
    }
}
fn page_focus_rect(node: &BoxNode, id: NodeId) -> Option<Rect> {
    if node.node.control.overlay {
        return None;
    }
    if node.node.id == id {
        return Some(node.rect);
    }
    let rect = node
        .children
        .iter()
        .find_map(|child| page_focus_rect(child, id))?;
    let visible = if node.node.style.clip {
        rect.intersect(node.rect)
    } else {
        rect
    };
    (visible.width() > 0. && visible.height() > 0.).then_some(visible)
}
fn reveal_delta(rect: Rect, viewport: Rect) -> f64 {
    if rect.y0 < viewport.y0 || rect.height() > viewport.height() {
        rect.y0 - viewport.y0
    } else {
        (rect.y1 - viewport.y1).max(0.)
    }
}
fn nested_focus_scroll(
    root: &BoxNode,
    id: NodeId,
    attempted: &std::collections::HashSet<NodeId>,
) -> Option<(NodeId, f64)> {
    fn path<'a>(node: &'a BoxNode, id: NodeId, out: &mut Vec<&'a BoxNode>) -> bool {
        out.push(node);
        if node.node.id == id || node.children.iter().any(|child| path(child, id, out)) {
            return true;
        }
        out.pop();
        false
    }
    let mut ancestors = Vec::new();
    if !path(root, id, &mut ancestors) {
        return None;
    }
    let mut rect = ancestors.pop()?.rect;
    for ancestor in ancestors.into_iter().rev() {
        if !ancestor.node.style.clip {
            continue;
        }
        if let Some(offset) = ancestor.node.control.scroll_offset {
            let delta = reveal_delta(rect, ancestor.rect);
            if offset.is_finite() && delta.abs() > 0.01 && !attempted.contains(&ancestor.node.id) {
                return Some((ancestor.node.id, offset + delta));
            }
        }
        rect = rect.intersect(ancestor.rect);
        if rect.width() <= 0. || rect.height() <= 0. {
            return None;
        }
    }
    None
}
#[derive(Clone, Debug, Default)]
pub struct FrameDelta {
    pub sequence: u64,
    pub full: bool,
    pub changed_nodes: Vec<NodeId>,
    pub changed_rects: Vec<NodeId>,
}

/// Logical client size. Components can subscribe without remounting on resize.
#[derive(Clone)]
pub struct Viewport(pub rustx_core::Signal<(f32, f32)>);

pub struct Engine {
    viewport: Viewport,
    pub diagnostics: diagnostics::Diagnostics,
    pub runtime: Runtime,
    pub layout: LayoutEngine,
    pub text: TextEngine,
    pub painter: SceneEngine,
    pub world: Option<World>,
    pub boxes: Option<BoxNode>,
    pub scene: Scene,
    gpu_scene_ready: bool,
    size: (f32, f32),
    scale: f64,
    dirty: bool,
    focus: Option<NodeId>,
    pointer_focus: bool,
    last_frame_focus: Option<NodeId>,
    focus_changed: bool,
    pressed: Option<NodeId>,
    hovered: Option<NodeId>,
    last_pointer: Option<Point>,
    dragged: bool,
    drag: Option<drag::DragGesture>,
    pointer_default_prevented: bool,
    scroll: f64,
    applied_scroll: f64,
    committed_scroll: f64,
    scroll_positions: std::collections::HashMap<NodeId, f64>,
    font_epoch: u64,
    resource_epoch: u64,
    model_epoch: u64,
    view_epoch: u64,
    modal: Option<NodeId>,
    modal_openers: Vec<(NodeId, Option<NodeId>)>,
    text_drag: Option<(u64, NodeId, usize)>,
    preferred_caret_x: Option<(NodeId, f64, usize)>,
    editor_revision: Option<(NodeId, u64)>,
    theme: rustx_core::Signal<rustx_core::Theme>,
    last_frame: FrameDelta,
}
impl Engine {
    pub fn new(root: impl Fn(rustx_core::Scope) -> View + 'static) -> Self {
        let saved = std::rc::Rc::new(std::cell::RefCell::new(None));
        let out = saved.clone();
        let runtime = Runtime::new(move |cx| {
            let theme = cx.signal(rustx_core::Theme::DARK);
            cx.provide(rustx_core::ThemeContext(theme.clone()));
            let viewport = Viewport(cx.signal((0., 0.)));
            cx.provide(viewport.clone());
            *out.borrow_mut() = Some((theme, viewport));
            root(cx)
        });
        let (theme, viewport) = saved.borrow().clone().unwrap();
        Self {
            diagnostics: diagnostics::Diagnostics::default(),
            runtime,
            viewport,
            theme,
            layout: LayoutEngine::default(),
            text: TextEngine::default(),
            painter: SceneEngine::default(),
            world: None,
            boxes: None,
            scene: Scene::new(),
            gpu_scene_ready: false,
            size: (0., 0.),
            scale: 1.,
            dirty: true,
            focus: None,
            pointer_focus: false,
            last_frame_focus: None,
            focus_changed: false,
            pressed: None,
            hovered: None,
            last_pointer: None,
            dragged: false,
            drag: None,
            pointer_default_prevented: false,
            scroll: 0.,
            applied_scroll: 0.,
            committed_scroll: 0.,
            scroll_positions: Default::default(),
            font_epoch: 0,
            resource_epoch: 0,
            model_epoch: 0,
            view_epoch: 0,
            modal: None,
            modal_openers: Vec::new(),
            text_drag: None,
            preferred_caret_x: None,
            editor_revision: None,
            last_frame: FrameDelta::default(),
        }
    }
    pub fn frame_delta(&self) -> &FrameDelta {
        &self.last_frame
    }
    pub fn canvas_event(&mut self, id: NodeId, event: rustx_core::drawing::CanvasEvent) -> bool {
        self.runtime.canvas(id, event)
    }
    pub fn canvas_at(&self, id: NodeId) -> Option<Rect> {
        fn find(b: &BoxNode, id: NodeId) -> Option<Rect> {
            if b.node.id == id && b.node.kind == rustx_core::Kind::Canvas {
                Some(b.rect)
            } else {
                b.children.iter().find_map(|c| find(c, id))
            }
        }
        self.boxes.as_ref().and_then(|b| find(b, id))
    }
    pub fn viewport(&self) -> (f32, f32) {
        self.size
    }
    pub fn set_theme(&mut self, theme: rustx_core::Theme) {
        let _ = self.theme.set(theme);
        if self.layout.theme != theme {
            self.layout.theme = theme;
            self.boxes = None;
            self.invalidate();
        }
    }
    /// Keep keyboard focus after a click without drawing a ring during drags.
    /// Editors still need caret and selection painting regardless of modality.
    pub fn paint_focus(&self) -> Option<NodeId> {
        self.focus
            .filter(|&id| !self.pointer_focus || self.runtime.editor(id).is_some())
    }
    pub fn focused_node(&self) -> Option<NodeId> {
        self.focus
    }
    pub fn hovered_node(&self) -> Option<NodeId> {
        self.hovered
    }
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    pub fn root_background(&self) -> u32 {
        fn first_bg(b: &BoxNode) -> Option<u32> {
            if let Some(bg) = b.node.style.background {
                if rustx_core::color_parts(bg).3 == 255 {
                    return Some(bg);
                }
            }
            b.children.first().and_then(first_bg)
        }
        self.boxes
            .as_ref()
            .and_then(first_bg)
            .unwrap_or(self.layout.theme.background)
    }
    pub fn current_cursor(&self) -> rustx_core::Cursor {
        fn find_cursor(b: &BoxNode, id: NodeId) -> Option<rustx_core::Cursor> {
            if b.node.id == id {
                let c = b.node.style.cursor;
                if c != rustx_core::Cursor::Default {
                    return Some(c);
                }
                return Some(match b.node.kind {
                    rustx_core::Kind::Button => rustx_core::Cursor::Pointer,
                    rustx_core::Kind::Input => rustx_core::Cursor::Text,
                    _ if b.node.role == Some("button") || b.node.role == Some("link") => {
                        rustx_core::Cursor::Pointer
                    }
                    _ => rustx_core::Cursor::Default,
                });
            }
            b.children.iter().find_map(|child| find_cursor(child, id))
        }
        let Some(id) = self.hovered else {
            return rustx_core::Cursor::Default;
        };
        if self.pressed == Some(id)
            && self.boxes.as_ref().and_then(|b| find_cursor(b, id))
                == Some(rustx_core::Cursor::Grab)
        {
            return rustx_core::Cursor::Grabbing;
        }
        self.boxes
            .as_ref()
            .and_then(|root| find_cursor(root, id))
            .unwrap_or(rustx_core::Cursor::Default)
    }
    fn node_has_hover_style(&self, id: NodeId) -> bool {
        fn check(b: &BoxNode, id: NodeId) -> bool {
            if b.node.id == id {
                return b.node.style.hover.is_some();
            }
            b.children.iter().any(|c| check(c, id))
        }
        self.boxes.as_ref().is_some_and(|root| check(root, id))
    }
    /// Browser blur has already dispatched its typed event; clear focus without
    /// emitting a second Blur event or moving focus back into the application.
    pub fn blur_node(&mut self, id: NodeId) {
        if self.focus == Some(id) {
            self.focus = None;
            self.dirty = true;
        }
    }
    pub fn dispatch(
        &mut self,
        id: NodeId,
        event: rustx_core::EventData,
    ) -> rustx_core::DispatchResult {
        match event.kind {
            rustx_core::EventKind::PointerDown => self.pointer_focus = true,
            rustx_core::EventKind::KeyDown => self.pointer_focus = false,
            _ => {}
        }
        if self.drag.is_some() && event.is_valid() {
            if let Some(result) = self.drag_event(&event) {
                return result;
            }
        }
        fn origin(b: &BoxNode, id: NodeId) -> Option<(f64, f64)> {
            if b.node.id == id {
                return Some((b.rect.x0, b.rect.y0));
            }
            b.children.iter().find_map(|child| origin(child, id))
        }
        let origin_for = |id| origin(self.boxes.as_ref()?, id);
        let captured = self.runtime.captured_pointer(event.pointer_id);
        if matches!(
            event.kind,
            rustx_core::EventKind::Click
                | rustx_core::EventKind::PointerDown
                | rustx_core::EventKind::PointerMove
                | rustx_core::EventKind::PointerUp
                | rustx_core::EventKind::Wheel
                | rustx_core::EventKind::KeyDown
        ) {
            let effective = if matches!(
                event.kind,
                rustx_core::EventKind::PointerMove | rustx_core::EventKind::PointerUp
            ) {
                captured.unwrap_or(id)
            } else {
                id
            };
            if self.runtime.outside_active_modal(effective) {
                let mut result = rustx_core::DispatchResult {
                    default_prevented: true,
                    ..Default::default()
                };
                // A capture acquired before the modal opened must still end.
                if event.kind == rustx_core::EventKind::PointerUp && captured.is_some() {
                    let mut cancel = rustx_core::EventData::pointer(
                        rustx_core::EventKind::PointerCancel,
                        event.pointer_id,
                        event.x,
                        event.y,
                    );
                    cancel.pointer_type = event.pointer_type;
                    let cleanup = self
                        .runtime
                        .dispatch_with_origin(effective, cancel, &origin_for);
                    result.pointer_released = cleanup.pointer_released;
                }
                return result;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let link_default =
            event.kind == rustx_core::EventKind::Click && !event.ctrl && !event.meta && !event.alt;
        let slider_default = matches!(event.kind, rustx_core::EventKind::PointerDown)
            || event.kind == rustx_core::EventKind::PointerMove && captured.is_some();
        let pointer_idle = event.buttons == 0;
        let pointer_down = event.kind == rustx_core::EventKind::PointerDown;
        let pointer_id = event.pointer_id;
        let kind = event.kind;
        let primary = event.button == 0;
        let extend = event.shift;
        let text_pointer = event.pointer_type != rustx_core::PointerType::Touch;
        let point = Point::new(event.x, event.y);
        let drag_press =
            (pointer_down && primary && event.pointer_type == rustx_core::PointerType::Mouse)
                .then_some((pointer_id, point));
        let mut result = self.runtime.dispatch_with_origin(id, event, &origin_for);
        match kind {
            rustx_core::EventKind::PointerEnter => {
                let prev = self.hovered;
                self.hovered = Some(id);
                if prev != Some(id)
                    && (prev.is_some_and(|old| self.node_has_hover_style(old))
                        || self.node_has_hover_style(id))
                {
                    self.dirty = true;
                }
            }
            rustx_core::EventKind::PointerLeave => {
                if self.hovered == Some(id) {
                    self.hovered = None;
                    if self.node_has_hover_style(id) {
                        self.dirty = true;
                    }
                }
                if self.canvas_at(id).is_some() {
                    self.runtime
                        .canvas(id, rustx_core::drawing::CanvasEvent::Leave);
                }
            }
            rustx_core::EventKind::PointerMove => {
                if pointer_idle && captured.is_none() && self.pressed.is_none() {
                    if let Some(rect) = self.canvas_at(id) {
                        self.runtime.canvas(
                            id,
                            rustx_core::drawing::CanvasEvent::Hover {
                                x: point.x - rect.x0,
                                y: point.y - rect.y0,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
        let drag = self
            .text_drag
            .filter(|(pointer, _, _)| *pointer == pointer_id);
        if drag.is_some()
            && matches!(
                kind,
                rustx_core::EventKind::PointerUp | rustx_core::EventKind::PointerCancel
            )
        {
            self.text_drag = None;
        }
        if !result.default_prevented && text_pointer {
            if pointer_down && primary && result.pointer_capture.is_none() {
                if let Some((editor, offset)) = self.text_position_at(id, point) {
                    self.preferred_caret_x = None;
                    self.focus_node(id);
                    let anchor = if extend {
                        editor.selection().anchor
                    } else {
                        offset
                    };
                    let _ = editor.select(anchor, offset);
                    self.runtime.invalidate_model();
                    if self.runtime.capture_pointer(pointer_id, id) {
                        self.text_drag = Some((pointer_id, id, anchor));
                        result.pointer_capture = Some(id);
                    }
                    result.handled = true;
                    result.default_prevented = true;
                }
            } else if matches!(
                kind,
                rustx_core::EventKind::PointerMove | rustx_core::EventKind::PointerUp
            ) {
                if let Some((_, node, anchor)) = drag {
                    if let Some((editor, offset)) = self.text_position_at(node, point) {
                        let _ = editor.select(anchor, offset);
                        self.runtime.invalidate_model();
                        result.handled = true;
                        result.default_prevented = true;
                    }
                }
            }
        }
        if slider_default && !result.default_prevented {
            let slider = captured.unwrap_or(id);
            if self.slider_at(slider, point) {
                result.handled = true;
                if pointer_down && self.runtime.capture_pointer(pointer_id, slider) {
                    result.pointer_capture = Some(slider);
                }
            }
        }
        if let Some((pointer, press)) = drag_press {
            self.prepare_drag(id, pointer, press, &mut result);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if link_default && !result.default_prevented {
            fn find(s: &rustx_core::Snapshot, id: NodeId) -> Option<&rustx_core::Snapshot> {
                if s.id == id {
                    Some(s)
                } else {
                    s.children.iter().find_map(|c| find(c, id))
                }
            }
            if let Some(node) =
                find(&self.runtime.shared_snapshot(), id).filter(|s| s.role == Some("link"))
            {
                if let (Some(url), Some(scope)) =
                    (node.control.href.clone(), self.runtime.scope_for_node(id))
                {
                    if let Some(services) = scope.context::<rustx_core::ServiceClient>() {
                        result.handled |= services
                            .call(
                                &scope,
                                rustx_core::ServiceOperation::Navigate {
                                    url,
                                    replace: false,
                                    hash: false,
                                },
                                |_| {},
                            )
                            .is_ok();
                    }
                }
            }
        }
        if self.diagnostics.enabled {
            fn path(s: &rustx_core::Snapshot, id: NodeId, out: &mut Vec<NodeId>) -> bool {
                let n = out.len();
                out.push(s.id);
                if s.id == id || s.children.iter().any(|c| path(c, id, out)) {
                    true
                } else {
                    out.truncate(n);
                    false
                }
            }
            let target = if matches!(
                kind,
                rustx_core::EventKind::PointerMove
                    | rustx_core::EventKind::PointerUp
                    | rustx_core::EventKind::PointerCancel
            ) {
                captured.unwrap_or(id)
            } else {
                id
            };
            let mut nodes = vec![];
            path(&self.runtime.shared_snapshot(), target, &mut nodes);
            nodes.truncate(128);
            self.diagnostics.event(kind, target, nodes, &result);
        }
        // A passive move can enqueue reactive work, which prepare_frame
        // flushes independently. Hover style changes mark themselves dirty.
        if kind != rustx_core::EventKind::PointerMove
            || self.drag.is_some()
            || self.text_drag.is_some()
        {
            self.dirty = true;
        }
        result
    }
    pub fn focus_node(&mut self, id: NodeId) {
        let snapshot = self.runtime.shared_snapshot();
        if !find_visible(&snapshot, id).is_some_and(Snapshot::focusable) {
            return;
        }
        if let Some(modal) = self.modal {
            if !find_visible(&snapshot, modal).is_some_and(|s| find_visible(s, id).is_some()) {
                return;
            }
        }
        self.focus_changed = true;
        if self.focus != Some(id) {
            self.text_drag = None;
            if let Some(old) = self.focus {
                self.runtime
                    .dispatch(old, rustx_core::EventData::new(rustx_core::EventKind::Blur));
            }
            self.runtime
                .dispatch(id, rustx_core::EventData::new(rustx_core::EventKind::Focus));
        }
        self.runtime.focus(id);
        self.focus = Some(id);
        self.dirty = true;
    }
    /// Hit-test the same shaped clusters used for Rust painting. The native or
    /// browser text control never measures visible geometry for this default.
    fn text_position_at(
        &mut self,
        id: NodeId,
        point: Point,
    ) -> Option<(rustx_core::Editor, usize)> {
        fn find(b: &BoxNode, id: NodeId) -> Option<&BoxNode> {
            if b.node.id == id {
                Some(b)
            } else {
                b.children.iter().find_map(|child| find(child, id))
            }
        }
        let b = self.boxes.as_ref().and_then(|b| find(b, id))?;
        if b.node.control.disabled || b.node.control.hidden || !b.node.control.options.is_empty() {
            return None;
        }
        let editor = self.runtime.editor(id)?;
        // Password offsets have a separate masked-to-source mapping. Keep the
        // existing platform selection path for those fields.
        if editor.is_password() {
            return None;
        }
        let content = &b.node.text;
        let style = &b.node.style;
        let shaped = self.text.shape_editing(
            content,
            (b.rect.width() as f32 - style.padding_horizontal()).max(1.),
            style,
        );
        let x = point.x - b.rect.x0 - f64::from(style.padding_left());
        let y = point.y - b.rect.y0 - f64::from(style.padding_top())
            + f64::from(b.node.editing.as_ref().map_or(0., |e| e.scroll_y));
        Some((editor, crate::editing::hit_offset(&shaped, content, x, y)))
    }
    fn move_vertical(
        &mut self,
        id: NodeId,
        node: &rustx_core::Snapshot,
        editor: &rustx_core::Editor,
        down: bool,
        extend: bool,
    ) {
        fn width(b: &BoxNode, id: NodeId) -> Option<f32> {
            if b.node.id == id {
                Some(b.rect.width() as f32 - b.node.style.padding_horizontal())
            } else {
                b.children.iter().find_map(|child| width(child, id))
            }
        }
        let width = self
            .boxes
            .as_ref()
            .and_then(|b| width(b, id))
            .unwrap_or(400.)
            .max(1.);
        let style = &node.style;
        let shaped = self.text.shape_editing(&node.text, width, style);
        let selection = editor.selection();
        let caret = crate::editing::caret_rect(&shaped, selection.focus, style.font_size);
        let x = self
            .preferred_caret_x
            .filter(|(owner, _, focus)| *owner == id && *focus == selection.focus)
            .map_or(caret.x0, |(_, x, _)| x);
        let mut lines: Vec<_> = shaped.lines.iter().map(|line| f64::from(line.y)).collect();
        lines.sort_by(f64::total_cmp);
        lines.dedup();
        let target = if down {
            lines.iter().copied().find(|y| *y > caret.y0 + 0.01)
        } else {
            lines.iter().copied().rev().find(|y| *y < caret.y0 - 0.01)
        };
        let offset = target.map_or(if down { node.text.len() } else { 0 }, |y| {
            crate::editing::hit_offset(&shaped, &node.text, x, y + f64::from(style.font_size) * 0.7)
        });
        let _ = editor.select(if extend { selection.anchor } else { offset }, offset);
        self.preferred_caret_x = Some((id, x, editor.selection().focus));
    }
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }
    pub fn frame(&mut self, width: f32, height: f32, scale: f64) -> bool {
        self.prepare_frame(width, height, scale, true)
    }

    /// Prepare layout, editing and hit testing for CpuRenderer. The software
    /// renderer reads boxes directly and doesn't consume the Vello scene.
    pub fn cpu_frame(&mut self, width: f32, height: f32, scale: f64) -> bool {
        self.prepare_frame(width, height, scale, false)
    }

    fn validate_interaction(&mut self, snapshot: &Snapshot) {
        let accepts_focus = |id| find_visible(snapshot, id).is_some_and(Snapshot::focusable);
        if self.focus.is_some_and(|id| !accepts_focus(id)) {
            self.focus = None;
        }
        if self
            .text_drag
            .is_some_and(|(_, id, _)| !accepts_focus(id) || self.runtime.editor(id).is_none())
        {
            if let Some((pointer, id, _)) = self.text_drag.take() {
                self.runtime.dispatch(
                    id,
                    rustx_core::EventData::pointer(
                        rustx_core::EventKind::PointerCancel,
                        pointer,
                        0.,
                        0.,
                    ),
                );
            }
        }
        fn visible_modals<'a>(s: &'a Snapshot, out: &mut Vec<&'a Snapshot>) {
            if s.control.hidden {
                return;
            }
            if s.control.modal {
                out.push(s);
            }
            for child in &s.children {
                visible_modals(child, out);
            }
        }
        let mut modals = Vec::new();
        visible_modals(snapshot, &mut modals);
        if let Some(drag) = &self.drag {
            let root = modals.last().copied().unwrap_or(snapshot);
            if !find_visible(root, drag.source)
                .is_some_and(|node| node.draggable && !node.control.disabled)
                || !find_visible(root, drag.receiver).is_some_and(|node| !node.control.disabled)
            {
                self.cancel_drag();
            }
        }
        let retained = self
            .modal_openers
            .iter()
            .zip(&modals)
            .take_while(|((id, _), modal)| *id == modal.id)
            .count();
        if retained != self.modal_openers.len() || retained != modals.len() {
            let mut target = self
                .modal_openers
                .get(retained)
                .map_or(self.focus, |entry| entry.1);
            self.modal_openers.truncate(retained);
            for modal in &modals[retained..] {
                self.modal_openers.push((modal.id, target));
                target = first_tab_stop(modal);
            }

            let old_modal = self.modal;
            let modal = modals.last().copied();
            self.modal = modal.map(|s| s.id);
            if self.modal != old_modal {
                if let Some(modal) = modal {
                    target = target
                        .filter(|&id| find_visible(modal, id).is_some_and(Snapshot::focusable))
                        .or_else(|| first_tab_stop(modal));
                }
                if let Some(id) = target.filter(|&id| accepts_focus(id)) {
                    self.focus_node(id);
                } else if let Some(id) = self.focus.take() {
                    self.runtime
                        .dispatch(id, rustx_core::EventData::new(rustx_core::EventKind::Blur));
                }
            }
            self.dirty = true;
        }
    }

    fn prepare_frame(&mut self, width: f32, height: f32, scale: f64, gpu: bool) -> bool {
        let started = if self.diagnostics.enabled {
            diagnostics::now()
        } else {
            0.
        };
        if !width.is_finite()
            || !height.is_finite()
            || !scale.is_finite()
            || width <= 0.
            || height <= 0.
            || scale <= 0.
            || width as f64 * scale > 8192.
            || height as f64 * scale > 8192.
            || width as f64 * height as f64 * scale * scale > 16_777_216.
        {
            return false;
        }
        if self.size != (width, height) {
            let _ = self.viewport.0.set((width, height));
        }
        if let Ok(theme) = self.theme.peek() {
            if theme != self.layout.theme {
                self.layout.theme = theme;
                self.boxes = None;
            }
        }
        let resources_changed = self.resource_epoch != self.painter.epoch;
        self.resource_epoch = self.painter.epoch;
        let font_changed = self.font_epoch != self.text.epoch;
        self.font_epoch = self.text.epoch;
        self.layout.font_epoch = self.text.epoch;
        let missed_commit = self.view_epoch != self.runtime.view_epoch();
        let (commit, updates) = self.runtime.flush_with_updates();
        self.view_epoch = self.runtime.view_epoch();
        let model_changed = self.model_epoch != self.runtime.model_epoch();
        self.model_epoch = self.runtime.model_epoch();
        let updates = updates.filter(|_| {
            self.size == (width, height)
                && self.boxes.is_some()
                && !model_changed
                && !font_changed
                && !missed_commit
        });
        let mut layout_changed = self.size != (width, height)
            || self.boxes.is_none()
            || missed_commit
            || commit.components_rendered > 0
            || model_changed
            || font_changed;
        let mut snapshot = (layout_changed && updates.is_none()).then(|| self.runtime.snapshot());
        let committed = if self.diagnostics.enabled {
            diagnostics::now()
        } else {
            0.
        };
        let prev_modal = self.modal;
        let prev_scale = self.scale;
        let prev_scroll = self.applied_scroll;
        self.layout.diagnostics = self.diagnostics.enabled;
        let mut changed_nodes = std::mem::take(&mut self.last_frame.changed_nodes);
        let mut changed_rects = std::mem::take(&mut self.last_frame.changed_rects);
        // Content-only commits preserve ancestry, focusability and modal state.
        let incremental = updates.is_some_and(|updates| {
            self.layout.update_content(
                self.boxes.as_mut().unwrap(),
                &updates,
                &self.runtime,
                self.size,
                self.applied_scroll,
                &mut self.text,
                &mut changed_nodes,
                &mut changed_rects,
            )
        });
        if !layout_changed {
            self.validate_interaction(&self.runtime.shared_snapshot());
        } else if !incremental {
            let tree = snapshot.get_or_insert_with(|| self.runtime.snapshot());
            self.validate_interaction(tree);
        }
        let mut reasons = Vec::new();
        if self.diagnostics.enabled {
            if self.size != (width, height) {
                reasons.push("viewport");
            }
            if self.scale != scale {
                reasons.push("scale");
            }
            if model_changed {
                reasons.push("model");
            }
            if font_changed {
                reasons.push("fonts");
            }
            if resources_changed {
                reasons.push("assets");
            }
            if commit.components_rendered > 0 || missed_commit {
                reasons.push(if incremental { "content" } else { "components" });
            }
            if self.dirty {
                reasons.push("paint");
            }
        }
        if layout_changed && !incremental {
            self.boxes =
                Some(
                    self.layout
                        .compute_owned(snapshot.unwrap(), width, height, &mut self.text),
                );
        }
        if layout_changed && !incremental {
            self.applied_scroll = 0.;
        }
        let reveal_focus = std::mem::take(&mut self.focus_changed);
        if reveal_focus {
            // Reveal the deepest region first and remeasure its accepted offset
            // before revealing an ancestor. Each region receives at most one
            // request, including when its declared extent clamps the request.
            let mut attempted = std::collections::HashSet::new();
            while let Some((id, offset)) = self.focus.and_then(|focus| {
                nested_focus_scroll(self.boxes.as_ref().unwrap(), focus, &attempted)
            }) {
                attempted.insert(id);
                if !self.runtime.scroll_to(id, offset) {
                    continue;
                }
                self.runtime.flush();
                self.view_epoch = self.runtime.view_epoch();
                self.model_epoch = self.runtime.model_epoch();
                self.boxes = Some(self.layout.compute_owned(
                    self.runtime.snapshot(),
                    width,
                    height,
                    &mut self.text,
                ));
                self.applied_scroll = 0.;
                layout_changed = true;
            }
        }
        if !self.dirty
            && !layout_changed
            && !resources_changed
            && self.scale == scale
            && (!gpu || self.gpu_scene_ready)
        {
            self.last_frame.changed_nodes = changed_nodes;
            self.last_frame.changed_rects = changed_rects;
            return false;
        }
        // Idle polls must preserve the last committed delta for late readers.
        // update_content resets both buffers when it starts an incremental frame.
        if !incremental {
            changed_nodes.clear();
            changed_rects.clear();
        }
        let laid_out = if self.diagnostics.enabled {
            diagnostics::now()
        } else {
            0.
        };
        self.size = (width, height);
        self.scale = scale;
        self.dirty = false;
        let focus = self.paint_focus();
        let root = self.boxes.as_mut().unwrap();
        let height = f64::from(height);
        let max_scroll = (root.rect.height() - height).max(0.);
        self.scroll = self.scroll.clamp(0., max_scroll);
        if reveal_focus {
            if let Some(rect) = self.focus.and_then(|id| page_focus_rect(root, id)) {
                // Existing boxes already include the previous frame's page translation.
                let offset = self.applied_scroll - self.scroll;
                let delta = reveal_delta(
                    rect + Vec2::new(0., offset),
                    Rect::new(0., 0., f64::from(width), height),
                );
                self.scroll = (self.scroll + delta).clamp(0., max_scroll);
            }
        }
        let scroll_delta = self.applied_scroll - self.scroll;
        if scroll_delta != 0. {
            root.scroll_translate(Vec2::new(0., scroll_delta));
        }
        let has_overlays = root.children.iter().any(|layer| layer.node.control.overlay);
        if has_overlays {
            root.position_overlays(width as f64, height);
        }
        self.applied_scroll = self.scroll;
        let focus_moved = self.last_frame_focus != self.focus;
        self.last_frame_focus = self.focus;
        if !incremental || !changed_rects.is_empty() || reveal_focus || focus_moved {
            for path in self.layout.editor_paths() {
                let mut target = &mut *root;
                let mut valid = true;
                for &slot in path {
                    if let Some(child) = target.children.get_mut(slot) {
                        target = child;
                    } else {
                        valid = false;
                        break;
                    }
                }
                if !valid {
                    continue;
                }
                if let Some(state) = &mut target.node.editing {
                    if let Some(editor) = self.runtime.editor(target.node.id) {
                        let s = &target.node.style;
                        let shaped = self.text.shape_editing(
                            &target.node.text,
                            (target.rect.width() as f32 - s.padding_horizontal()).max(1.),
                            s,
                        );
                        let height = (target.rect.height() as f32 - s.padding_vertical()).max(1.);
                        let changed = self.focus == Some(target.node.id)
                            && self.editor_revision != Some((target.node.id, state.revision));
                        let caret = changed.then(|| {
                            let c = crate::editing::caret_rect(
                                &shaped,
                                state.selection.focus,
                                s.font_size,
                            );
                            (c.y0 as f32, c.y1 as f32)
                        });
                        state.scroll_y =
                            editor.viewport((shaped.height - height).max(0.), caret, height);
                        if self.focus == Some(target.node.id) {
                            self.editor_revision = Some((target.node.id, state.revision));
                        }
                    }
                }
            }
        }
        let viewport = Rect::new(0., 0., f64::from(width), height);
        self.scene.reset();
        self.gpu_scene_ready = gpu;
        if gpu {
            self.painter.build_into_scaled_with_hover(
                &mut self.scene,
                root,
                &mut self.text,
                &mut self.world,
                viewport,
                focus,
                self.hovered,
                scale,
            );
            if let Some((shape, ink)) = self.drag_preview() {
                self.scene.fill(
                    vello::peniko::Fill::NonZero,
                    Affine::scale(scale),
                    color(ink),
                    None,
                    &shape,
                );
            }
        } else {
            self.painter.update_hits(root, viewport);
        }
        // Notify once per actual committed offset change. A cancelled wheel or
        // a scroll request clamped at a boundary produces no Scroll event.
        let mut changes = Vec::new();
        if !incremental {
            fn collect_scroll(b: &BoxNode, offsets: &mut std::collections::HashMap<NodeId, f64>) {
                if let Some(offset) = b
                    .node
                    .control
                    .scroll_offset
                    .filter(|offset| offset.is_finite())
                {
                    offsets.insert(b.node.id, offset);
                }
                for child in &b.children {
                    collect_scroll(child, offsets);
                }
            }
            let mut offsets = std::collections::HashMap::new();
            collect_scroll(self.boxes.as_ref().unwrap(), &mut offsets);
            changes.extend(offsets.iter().filter_map(|(id, offset)| {
                self.scroll_positions
                    .get(id)
                    .filter(|old| **old != *offset)
                    .map(|old| (*id, *offset - *old))
            }));
            self.scroll_positions = offsets;
        }
        if self.scroll != self.committed_scroll {
            changes.push((self.host_root(), self.scroll - self.committed_scroll));
            self.committed_scroll = self.scroll;
        }
        for (id, delta) in changes {
            let mut event = rustx_core::EventData::new(rustx_core::EventKind::Scroll);
            event.delta_y = delta;
            self.runtime.dispatch(id, event);
        }
        self.last_frame.sequence = self.last_frame.sequence.wrapping_add(1);
        self.last_frame.full = (layout_changed && !incremental)
            || prev_modal != self.modal
            || prev_scale != scale
            || prev_scroll != self.scroll
            || has_overlays
            || reveal_focus;
        self.last_frame.changed_nodes = changed_nodes;
        self.last_frame.changed_rects = changed_rects;
        if self.diagnostics.enabled {
            self.diagnostics.frame(
                committed - started,
                laid_out - committed,
                diagnostics::now() - laid_out,
                reasons,
                if layout_changed {
                    self.layout.changed
                } else {
                    0
                },
                if layout_changed {
                    self.layout.measurements.clone()
                } else {
                    vec![]
                },
            );
        }
        true
    }
    pub fn pointer_down(&mut self, p: Point) {
        self.last_pointer = Some(p);
        self.dragged = false;
        self.pointer_default_prevented = false;
        self.pressed = self.painter.hit(p);
        if let Some(id) = self.pressed {
            let result = self.dispatch(
                id,
                rustx_core::EventData::pointer(rustx_core::EventKind::PointerDown, 0, p.x, p.y),
            );
            self.pointer_default_prevented = result.default_prevented;
            if !result.default_prevented {
                self.focus_node(id);
            }
        }
        self.dirty = true;
    }
    pub fn pointer_move(&mut self, p: Point) {
        let hovered = self.painter.hit(p);
        if hovered != self.hovered {
            if let Some(old) = self.hovered {
                self.dispatch(
                    old,
                    rustx_core::EventData::pointer(
                        rustx_core::EventKind::PointerLeave,
                        0,
                        p.x,
                        p.y,
                    ),
                );
            }
            if let Some(new) = hovered {
                self.dispatch(
                    new,
                    rustx_core::EventData::pointer(
                        rustx_core::EventKind::PointerEnter,
                        0,
                        p.x,
                        p.y,
                    ),
                );
            }
            self.hovered = hovered;
        }
        if let Some(id) = self
            .runtime
            .captured_pointer(0)
            .or(self.pressed)
            .or_else(|| self.painter.hit(p))
        {
            if self
                .dispatch(
                    id,
                    rustx_core::EventData::pointer(rustx_core::EventKind::PointerMove, 0, p.x, p.y),
                )
                .default_prevented
            {
                self.last_pointer = Some(p);
                return;
            }
        }
        if let (Some(id), Some(last)) = (self.pressed, self.last_pointer) {
            if self.pointer_default_prevented {
                self.last_pointer = Some(p);
                return;
            }
            if self.canvas_at(id).is_some() {
                let (dx, dy) = (p.x - last.x, p.y - last.y);
                if dx != 0. || dy != 0. {
                    self.runtime
                        .canvas(id, rustx_core::drawing::CanvasEvent::Pan { dx, dy });
                    self.dragged = true;
                }
            }
        }
        self.last_pointer = Some(p);
    }
    pub fn pointer_up(&mut self, p: Point) {
        if let Some(id) = self
            .runtime
            .captured_pointer(0)
            .or(self.pressed)
            .or_else(|| self.painter.hit(p))
        {
            if self
                .dispatch(
                    id,
                    rustx_core::EventData::pointer(rustx_core::EventKind::PointerUp, 0, p.x, p.y),
                )
                .default_prevented
            {
                self.pressed = None;
                return;
            }
        }
        if let Some(id) = self
            .pressed
            .take()
            .filter(|id| Some(*id) == self.painter.hit(p))
        {
            if let Some(rect) = self.canvas_at(id) {
                if !self.dragged {
                    self.runtime.canvas(
                        id,
                        rustx_core::drawing::CanvasEvent::Pick {
                            x: p.x - rect.x0,
                            y: p.y - rect.y0,
                        },
                    );
                }
            } else {
                self.dispatch(
                    id,
                    rustx_core::EventData::pointer(rustx_core::EventKind::Click, 0, p.x, p.y),
                );
            }
        }
        self.dirty = true;
    }
    pub fn cancel(&mut self) {
        self.cancel_drag();
        if let Some(drag) = self.drag.take() {
            self.runtime.release_pointer(drag.pointer);
        }
        if let Some(id) = self.runtime.captured_pointer(0).or(self.pressed) {
            self.runtime.dispatch(
                id,
                rustx_core::EventData::new(rustx_core::EventKind::PointerCancel),
            );
        }
        if let Some(old) = self.hovered.take() {
            if self.node_has_hover_style(old) {
                self.dirty = true;
            }
            if self.canvas_at(old).is_some() {
                self.runtime
                    .canvas(old, rustx_core::drawing::CanvasEvent::Leave);
            }
        }
        self.pressed = None;
        self.last_pointer = None;
        self.dragged = false;
        self.pointer_default_prevented = false;
        self.text_drag = None;
    }
    fn slider_at(&mut self, id: NodeId, p: Point) -> bool {
        fn find(b: &BoxNode, id: NodeId) -> Option<&BoxNode> {
            if b.node.id == id {
                Some(b)
            } else {
                b.children.iter().find_map(|c| find(c, id))
            }
        }
        let Some(b) = self.boxes.as_ref().and_then(|b| find(b, id)) else {
            return false;
        };
        if b.node.role != Some("slider") || b.node.control.disabled || b.node.control.read_only {
            return false;
        }
        let min = b.node.control.min.unwrap_or(0.);
        let max = b.node.control.max.unwrap_or(100.).max(min);
        let step = b.node.control.step.unwrap_or(1.);
        let mut fraction = ((p.x - b.rect.x0 - 12.) / (b.rect.width() - 24.).max(1.)).clamp(0., 1.);
        if b.node.style.text_direction == rustx_core::TextDirection::RightToLeft {
            fraction = 1. - fraction;
        }
        let value = (min + ((max - min) * fraction / step).round() * step).clamp(min, max);
        if b.node.control.value_now != Some(value) {
            self.runtime.input(id, value.to_string(), false);
            self.dirty = true;
        }
        true
    }
    pub fn tab(&mut self, back: bool) {
        self.pointer_focus = false;
        let snapshot = self.runtime.shared_snapshot();
        fn collect(s: &rustx_core::Snapshot, out: &mut Vec<NodeId>) {
            if s.control.hidden {
                return;
            }
            if tab_stop(s) {
                out.push(s.id);
            }
            for c in &s.children {
                collect(c, out);
            }
        }
        let mut ids = vec![];
        let root = self
            .modal
            .and_then(|id| find_visible(&snapshot, id))
            .unwrap_or(&snapshot);
        collect(root, &mut ids);
        if !ids.is_empty() {
            let i = ids.iter().position(|id| Some(*id) == self.focus);
            let next = if back {
                i.map_or(ids.len() - 1, |i| (i + ids.len() - 1) % ids.len())
            } else {
                i.map_or(0, |i| (i + 1) % ids.len())
            };
            self.focus_node(ids[next]);
            self.dirty = true;
        }
    }
    pub fn activate(&mut self) {
        if let Some(id) = self.focus {
            self.dispatch(id, rustx_core::EventData::new(rustx_core::EventKind::Click));
            self.dirty = true;
        }
    }
    /// Native keyboard entry point; browser bridges dispatch first and then call
    /// `key_target` only when the synchronous event did not cancel its default.
    pub fn key(&mut self, key: &str, shift: bool, ctrl: bool, alt: bool, meta: bool) -> bool {
        self.key_action(key, shift, ctrl, alt, meta)
            || !ctrl && !meta && !alt && key.chars().count() == 1 && self.insert_text(key)
    }
    fn key_action(&mut self, key: &str, shift: bool, ctrl: bool, alt: bool, meta: bool) -> bool {
        if key == "Escape"
            && !self
                .focus
                .and_then(|id| self.runtime.editor(id))
                .is_some_and(|editor| editor.is_composing())
            && self.cancel_drag()
        {
            return true;
        }
        if key == "Tab" && self.focus.is_none() {
            self.tab(shift);
            return true;
        }
        let id = self.focus.unwrap_or_else(|| self.host_root());
        let mut event = rustx_core::EventData::key(key);
        event.shift = shift;
        event.ctrl = ctrl;
        event.alt = alt;
        event.meta = meta;
        event.composing = self
            .runtime
            .editor(id)
            .is_some_and(|editor| editor.is_composing());
        let result = self.runtime.dispatch(id, event);
        if result.default_prevented {
            self.dirty = true;
            return true;
        }
        self.focus.is_some() && self.key_target(id, key, shift, ctrl, alt, meta)
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn insert_key_text(&mut self, text: &str) -> bool {
        !text.is_empty()
            && !text.chars().any(char::is_control)
            && self
                .focus
                .and_then(|id| self.runtime.editor(id))
                .is_some_and(|editor| !editor.is_composing())
            && self.insert_text(text)
    }
    pub fn insert_text(&mut self, value: &str) -> bool {
        let Some(id) = self.focus else {
            return false;
        };
        let Some(editor) = self.runtime.editor(id) else {
            return false;
        };
        if editor.insert(value).is_err() {
            return false;
        }
        self.runtime
            .input(id, editor.value(), editor.is_composing());
        self.runtime.invalidate_model();
        self.dirty = true;
        true
    }
    pub fn key_target(
        &mut self,
        id: NodeId,
        key: &str,
        shift: bool,
        ctrl: bool,
        alt: bool,
        meta: bool,
    ) -> bool {
        if alt {
            return false;
        }
        if ctrl || meta || !matches!(key, "ArrowUp" | "ArrowDown") {
            self.preferred_caret_x = None;
        }
        if key == "Tab" && !ctrl && !meta {
            self.tab(shift);
            return true;
        }
        let snapshot = self.runtime.shared_snapshot();
        fn path<'a>(
            s: &'a rustx_core::Snapshot,
            id: NodeId,
            out: &mut Vec<&'a rustx_core::Snapshot>,
        ) -> bool {
            let n = out.len();
            out.push(s);
            if s.id == id || s.children.iter().any(|c| path(c, id, out)) {
                true
            } else {
                out.truncate(n);
                false
            }
        }
        let mut nodes = vec![];
        if !path(&snapshot, id, &mut nodes) {
            return false;
        }
        let node = *nodes.last().unwrap();
        // A queued host key can arrive after an ancestor was hidden or a
        // dialog took focus. Reject it before the default mutates the editor.
        if nodes.iter().any(|n| n.control.disabled || n.control.hidden)
            || self
                .modal
                .is_some_and(|modal| !nodes.iter().any(|n| n.id == modal))
        {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if node.role == Some("link") && key == "Enter" && !ctrl && !meta {
            return self
                .dispatch(id, rustx_core::EventData::new(rustx_core::EventKind::Click))
                .handled;
        }
        if node.kind == rustx_core::Kind::Canvas && !ctrl && !meta {
            let delta = match key {
                "ArrowLeft" => Some((40., 0.)),
                "ArrowRight" => Some((-40., 0.)),
                "ArrowUp" => Some((0., 40.)),
                "ArrowDown" => Some((0., -40.)),
                _ => None,
            };
            if let Some((dx, dy)) = delta {
                self.runtime
                    .canvas(id, rustx_core::drawing::CanvasEvent::Pan { dx, dy });
                self.dirty = true;
                return true;
            }
        }
        if let Some(editor) = self.runtime.editor(id) {
            if editor.is_composing() {
                return false;
            }
            let before = editor.value();
            let handled = if ctrl || meta {
                match key.to_lowercase().as_str() {
                    "a" => {
                        editor.select_all();
                        true
                    }
                    "z" => {
                        if shift {
                            editor.redo();
                        } else {
                            editor.undo();
                        }
                        true
                    }
                    "y" => {
                        editor.redo();
                        true
                    }
                    "arrowleft" | "arrowright" if ctrl && !meta => {
                        editor.move_word(
                            if key == "ArrowLeft" {
                                rustx_core::MoveDirection::Backward
                            } else {
                                rustx_core::MoveDirection::Forward
                            },
                            shift,
                        );
                        true
                    }
                    "home" | "end" if ctrl && !meta => {
                        editor.move_grapheme(
                            if key == "Home" {
                                rustx_core::MoveDirection::Start
                            } else {
                                rustx_core::MoveDirection::End
                            },
                            shift,
                        );
                        true
                    }
                    _ => false,
                }
            } else {
                match key {
                    "Backspace" => {
                        let _ = editor.delete_backward();
                        true
                    }
                    "Delete" => {
                        let _ = editor.delete_forward();
                        true
                    }
                    "ArrowUp" | "ArrowDown" if node.control.multiline && !editor.is_password() => {
                        self.move_vertical(id, node, &editor, key == "ArrowDown", shift);
                        true
                    }
                    "ArrowLeft" | "ArrowRight" => {
                        let direction = if key == "ArrowLeft" {
                            rustx_core::MoveDirection::Backward
                        } else {
                            rustx_core::MoveDirection::Forward
                        };
                        // Visual boundaries come from shared shaped glyph clusters.
                        let width = self
                            .boxes
                            .as_ref()
                            .and_then(|b| {
                                fn find(b: &BoxNode, id: NodeId) -> Option<f32> {
                                    if b.node.id == id {
                                        Some(
                                            b.rect.width() as f32
                                                - b.node.style.padding_horizontal(),
                                        )
                                    } else {
                                        b.children.iter().find_map(|c| find(c, id))
                                    }
                                }
                                find(b, id)
                            })
                            .unwrap_or(400.);
                        let shaped =
                            self.text
                                .shape_editing(&node.text, width.max(1.), &node.style);
                        let mut stops = vec![];
                        for c in &shaped.clusters {
                            stops.push((c.y, c.x, if c.rtl { c.end } else { c.start }));
                            stops.push((c.y, c.x + c.width, if c.rtl { c.start } else { c.end }));
                        }
                        stops.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
                        stops.dedup_by(|a, b| a.2 == b.2 && a.0 == b.0 && a.1 == b.1);
                        let selection = editor.selection();
                        if !node.control.password() {
                            if let Some(at) = stops.iter().position(|s| s.2 == selection.focus) {
                                let next = if key == "ArrowLeft" {
                                    at.saturating_sub(1)
                                } else {
                                    (at + 1).min(stops.len() - 1)
                                };
                                let focus = stops[next].2;
                                let _ = editor
                                    .select(if shift { selection.anchor } else { focus }, focus);
                            } else {
                                editor.move_grapheme(direction, shift);
                            }
                        } else {
                            editor.move_grapheme(direction, shift);
                        }
                        true
                    }
                    "Home" => {
                        editor.move_grapheme(rustx_core::MoveDirection::Start, shift);
                        true
                    }
                    "End" => {
                        editor.move_grapheme(rustx_core::MoveDirection::End, shift);
                        true
                    }
                    "Enter" if node.control.multiline => {
                        let _ = editor.insert("\n");
                        true
                    }
                    "Enter" => {
                        if let Some(form) = nodes.iter().rev().find(|s| s.role == Some("form")) {
                            self.runtime.dispatch(
                                form.id,
                                rustx_core::EventData::new(rustx_core::EventKind::Submit),
                            );
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            };
            if handled {
                if editor.value() != before {
                    self.runtime.input(id, editor.value(), false);
                }
                self.runtime.invalidate_model();
                self.dirty = true;
            }
            return handled;
        }
        if ctrl || meta {
            return false;
        }
        if matches!(
            key,
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
        ) {
            if let Some(group) = nodes
                .iter()
                .rev()
                .find(|s| matches!(s.role, Some("tablist" | "menu" | "radiogroup")))
            {
                let mut items = vec![];
                fn collect(s: &rustx_core::Snapshot, out: &mut Vec<NodeId>) {
                    if s.control.hidden || s.control.disabled {
                        return;
                    }
                    if s.focusable() {
                        out.push(s.id);
                    }
                    for c in &s.children {
                        collect(c, out);
                    }
                }
                for c in &group.children {
                    collect(c, &mut items);
                }
                if !items.is_empty() {
                    let at = items.iter().position(|x| *x == id).unwrap_or(0);
                    let backward = matches!(key, "ArrowLeft" | "ArrowUp")
                        ^ (matches!(key, "ArrowLeft" | "ArrowRight")
                            && group.style.text_direction
                                == rustx_core::TextDirection::RightToLeft);
                    let next = match key {
                        "Home" => 0,
                        "End" => items.len() - 1,
                        _ if backward => (at + items.len() - 1) % items.len(),
                        _ => (at + 1) % items.len(),
                    };
                    self.focus_node(items[next]);
                    if group.role != Some("menu") {
                        self.runtime.click(items[next], 0., 0.);
                    }
                    return true;
                }
            }
        }
        false
    }
    pub fn canvas(&self) -> Option<Rect> {
        fn find(b: &BoxNode) -> Option<Rect> {
            if b.node.kind == rustx_core::Kind::Canvas {
                Some(b.rect)
            } else {
                b.children.iter().find_map(find)
            }
        }
        self.boxes.as_ref().and_then(find)
    }
    pub fn zoom(&mut self, p: Point, factor: f64) {
        if let Some(rect) = self.canvas().filter(|r| r.contains(p)) {
            if let Some(w) = &mut self.world {
                w.camera
                    .zoom_at(Point::new(p.x - rect.x0, p.y - rect.y0), factor);
                self.dirty = true;
            }
        }
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if let Some(w) = &mut self.world {
            w.camera.pan(dx, dy);
            self.dirty = true;
        }
    }
    pub fn scroll_at(&mut self, p: Point, dy: f64) {
        self.wheel_at(p, 0., dy);
    }
    pub fn wheel_at(&mut self, p: Point, dx: f64, dy: f64) {
        if let Some(id) = self.painter.hit(p) {
            let mut event = rustx_core::EventData::new(rustx_core::EventKind::Wheel);
            event.x = p.x;
            event.y = p.y;
            event.delta_x = dx;
            event.delta_y = dy;
            if self.runtime.dispatch(id, event).default_prevented {
                return;
            }
        }
        if dy != 0.
            && !self
                .painter
                .hit(p)
                .is_some_and(|id| self.runtime.scroll(id, dy))
        {
            self.scroll(dy);
        }
    }
    pub fn scroll(&mut self, dy: f64) {
        self.scroll = (self.scroll + dy).max(0.);
        self.dirty = true;
    }
}

impl Engine {
    fn host_root(&self) -> NodeId {
        let snapshot = self.runtime.shared_snapshot();
        let mut root = snapshot.as_ref();
        while root.kind == rustx_core::Kind::Fragment && !root.children.is_empty() {
            root = &root.children[0];
        }
        root.id
    }
    /// Platform notifications share the committed Rust event path. Drops prefer
    /// the hit target, then focus; viewport/resource notifications target root.
    pub fn host_event(&mut self, event: rustx_core::EventData) -> rustx_core::DispatchResult {
        let target = if event.kind == rustx_core::EventKind::FileDrop {
            self.painter
                .hit(Point::new(event.x, event.y))
                .or(self.focus)
        } else {
            None
        }
        .unwrap_or_else(|| self.host_root());
        self.dispatch(target, event)
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;
    use rustx_core::{dialog, scroll_view, Node, OverlayState, ScrollState, Style, Widget};
    use std::{cell::RefCell, rc::Rc};

    fn button(id: &str) -> Node {
        Node::widget(Widget::Button).id(id).value(id)
    }

    #[test]
    fn indexed_updates_follow_fragments_sorted_siblings_and_detached_overlays() {
        let out = Rc::new(RefCell::new(None));
        let saved = out.clone();
        let mut engine = Engine::new(move |cx| {
            let label = cx.signal("start");
            *saved.borrow_mut() = Some(label.clone());
            let inline = label.clone();
            let overlay = label.clone();
            Node::widget(Widget::Column).children(vec![
                Node::fragment(vec![rustx_core::dynamic(move || {
                    Node::text(label.get())
                        .id("sorted")
                        .style(Style::column().z_index(2))
                })]),
                Node::text("prefix ")
                    .id("inline")
                    .children(vec![rustx_core::dynamic(move || inline.get())]),
                Node::widget(Widget::Column)
                    .overlay(true)
                    .children(vec![rustx_core::dynamic(move || {
                        Node::text(overlay.get()).id("overlay")
                    })]),
            ])
        });
        engine.cpu_frame(400., 240., 1.);
        engine.diagnostics.enable(true);
        out.take().unwrap().set("changed").unwrap();
        assert!(engine.cpu_frame(400., 240., 1.));
        assert!(engine.diagnostics.json().contains("\"content\""));
        let boxes = engine.boxes.as_ref().unwrap();
        for (id, value) in [
            ("sorted", "changed"),
            ("inline", "prefix changed"),
            ("overlay", "changed"),
        ] {
            assert_eq!(boxes.find(id).unwrap().node.text_content(), value);
            assert_eq!(boxes.node.find(id).unwrap().text_content(), value);
            assert_eq!(
                engine
                    .runtime
                    .shared_snapshot()
                    .find(id)
                    .unwrap()
                    .text_content(),
                value
            );
        }
    }

    #[test]
    fn camera_updates_preserve_scroll_and_fall_back_for_other_changes() {
        use rustx_core::{drawing::Camera, dynamic, Editor, Kind};
        let saved = Rc::new(RefCell::new(None));
        let out = saved.clone();
        let editor = Editor::new("before");
        let field = editor.clone();
        let mut engine = Engine::new(move |cx| {
            let x = cx.signal(0.);
            let disabled = cx.signal(false);
            *out.borrow_mut() = Some((x.clone(), disabled.clone()));
            Node::widget(Widget::Column).children(vec![
                Node::widget(Widget::Column).children(vec![Node::widget(Widget::TextInput)
                    .id("field")
                    .editing(field.clone())]),
                dynamic(move || {
                    Node::new(Kind::Canvas)
                        .id("board")
                        .style(Style::column().height(480.))
                        .camera(Camera {
                            x: x.get(),
                            ..Camera::default()
                        })
                        .disabled(disabled.get())
                }),
            ])
        });
        let (x, disabled) = saved.take().unwrap();
        engine.cpu_frame(400., 200., 1.);
        engine.scroll(60.);
        engine.cpu_frame(400., 200., 1.);
        let board = |e: &Engine| e.boxes.as_ref().unwrap().find("board").unwrap().rect;
        let before = board(&engine);
        assert!(engine.applied_scroll > 0.);
        x.set(10.).unwrap();
        assert!(engine.cpu_frame(400., 200., 1.));
        assert_eq!(engine.layout.changed, 0);
        assert_eq!(board(&engine), before);
        let boxes = engine.boxes.as_ref().unwrap();
        assert_eq!(boxes.node.find("board").unwrap().camera.x, 10.);
        assert_eq!(boxes.find("board").unwrap().node.camera.x, 10.);

        editor.set_value("after").unwrap();
        x.set(20.).unwrap();
        engine.cpu_frame(400., 200., 1.);
        assert_eq!(
            engine
                .boxes
                .as_ref()
                .unwrap()
                .find("field")
                .unwrap()
                .node
                .text,
            "after"
        );
        x.set(30.).unwrap();
        engine.cpu_frame(500., 200., 1.);
        assert!(board(&engine).width() > before.width());
        let id = engine.runtime.snapshot().find("board").unwrap().id;
        engine.focus_node(id);
        assert_eq!(engine.focused_node(), Some(id));
        disabled.set(true).unwrap();
        engine.cpu_frame(500., 200., 1.);
        assert_eq!(engine.focused_node(), None);
        disabled.set(false).unwrap();
        engine.runtime.flush();
        x.set(40.).unwrap();
        engine.cpu_frame(500., 200., 1.);
        assert!(
            !engine
                .boxes
                .as_ref()
                .unwrap()
                .find("board")
                .unwrap()
                .node
                .control
                .disabled
        );
    }

    #[test]
    fn selectable_text_collapsed_by_snapshot_still_updates() {
        let saved = Rc::new(RefCell::new(None));
        let out = saved.clone();
        let mut engine = Engine::new(move |cx| {
            let label = cx.signal("old");
            *out.borrow_mut() = Some(label.clone());
            Node::text("")
                .id("label")
                .selectable(true)
                .children(vec![rustx_core::dynamic(move || label.get())])
        });
        engine.frame(320., 120., 1.);
        saved.take().unwrap().set("new").unwrap();
        engine.frame(320., 120., 1.);
        let label = &engine.boxes.as_ref().unwrap().find("label").unwrap().node;
        assert_eq!(label.text, "new");
        assert_eq!(label.editing.as_ref().unwrap().text, "new");
    }

    #[test]
    fn captured_moves_keep_listener_coordinates_and_cancel_on_modal_open() {
        use rustx_core::{EventData, EventKind, EventPhase};
        let log = Rc::new(RefCell::new(Vec::new()));
        let record = log.clone();
        let mut engine = Engine::new(move |cx| {
            let modal = OverlayState::new(&cx);
            let show = modal.clone();
            let listener = || {
                let record = record.clone();
                move |e: rustx_core::Event| {
                    record.borrow_mut().push((e.phase, e.local_x, e.local_y));
                }
            };
            Node::widget(Widget::Column).children(vec![
                button("earlier-sibling"),
                Node::widget(Widget::Column)
                    .id("parent")
                    .style(Style::column().padding(12.))
                    .on_event_capture(EventKind::PointerMove, listener())
                    .on_event(EventKind::PointerMove, listener())
                    .children(vec![button("child")
                        .on_event(EventKind::PointerMove, listener())
                        .on_event(EventKind::PointerCancel, listener())]),
                button("open").on_click(move |_| show.show()),
                dialog(modal, "Review", button("inside")),
            ])
        });
        engine.frame(400., 300., 1.);
        let root = engine.boxes.as_ref().unwrap();
        let child = root.find("child").unwrap();
        let other = root.find("earlier-sibling").unwrap().node.id;
        let open = root.find("open").unwrap().node.id;
        let pos = child.rect.origin() + Vec2::new(3., 4.);
        assert!(engine.runtime.capture_pointer(7, child.node.id));
        let pointer = |kind| EventData::pointer(kind, 7, pos.x, pos.y);
        engine.dispatch(other, pointer(EventKind::PointerMove));
        assert_eq!(
            log.take(),
            [
                (EventPhase::Capture, 15., 16.),
                (EventPhase::Target, 3., 4.),
                (EventPhase::Bubble, 15., 16.)
            ]
        );
        engine.runtime.click(open, 0., 0.);
        engine.runtime.flush();
        // A queued release can arrive before layout has seen the dialog.
        let release = engine.dispatch(other, pointer(EventKind::PointerUp));
        assert!(release.default_prevented && release.pointer_released);
        assert_eq!(log.take(), [(EventPhase::Target, 3., 4.)]);
        assert_eq!(engine.runtime.captured_pointer(7), None);
    }

    #[test]
    fn queued_keys_cannot_edit_hidden_fields_or_background_dialog_content() {
        let mut engine = Engine::new(|_| {
            let field = |id: &str| {
                Node::widget(Widget::TextInput)
                    .id(id)
                    .editing(rustx_core::Editor::new("safe"))
            };
            Node::widget(Widget::Column).children(vec![
                field("background"),
                Node::widget(Widget::Column).modal(true).children(vec![
                    Node::widget(Widget::Column)
                        .hidden(true)
                        .children(vec![field("hidden")]),
                    field("visible"),
                ]),
            ])
        });
        engine.frame(600., 500., 1.);
        let tree = engine.runtime.snapshot();
        for name in ["background", "hidden"] {
            let id = tree.find(name).unwrap().id;
            engine.runtime.editor(id).unwrap().select_all();
            assert!(!engine.key_target(id, "Delete", false, false, false, false));
            assert_eq!(engine.runtime.edit_value(id).as_deref(), Some("safe"));
        }
        let id = tree.find("visible").unwrap().id;
        engine.runtime.editor(id).unwrap().select_all();
        assert!(engine.key_target(id, "Delete", false, false, false, false));
        assert_eq!(engine.runtime.edit_value(id).as_deref(), Some(""));
    }

    #[test]
    fn commands_follow_focus_and_stop_at_the_active_modal() {
        use rustx_core::{Command, EventData, Shortcut};
        use std::cell::Cell;

        let hits = Rc::new(Cell::new(0));
        let saved = hits.clone();
        let mut engine = Engine::new(move |cx| {
            let modal = OverlayState::new(&cx);
            let outer = saved.clone();
            let inner = saved.clone();
            Node::widget(Widget::Column).children(vec![
                button("outside"),
                Node::widget(Widget::Column)
                    .commands([Command::new("outer", "Outer", move || {
                        outer.set(outer.get() + 1);
                    })
                    .with_shortcut(Shortcut::new("r"))])
                    .children(vec![
                        button("open").on_click({
                            let modal = modal.clone();
                            move |_| modal.show()
                        }),
                        button("inner").commands([Command::new("inner", "Inner", move || {
                            inner.set(inner.get() + 10);
                        })
                        .with_shortcut(Shortcut::new("r"))]),
                        Node::widget(Widget::TextInput).id("editor"),
                        dialog(modal, "Test dialog", button("modal-child")),
                    ]),
            ])
        });
        engine.frame(500., 360., 1.);
        let tree = engine.runtime.snapshot();
        let id = |name| tree.find(name).unwrap().id;
        let opener = id("open");
        engine.focus_node(opener);
        assert!(engine.key("r", false, false, false, false));
        assert_eq!(hits.get(), 1);
        let mut composing = EventData::key("r");
        composing.composing = true;
        assert!(!engine.dispatch(opener, composing).default_prevented);
        assert!(!engine.key("r", true, false, false, false));
        engine.focus_node(id("inner"));
        assert!(engine.key("r", false, false, false, false));
        assert_eq!(hits.get(), 11);
        engine.focus_node(id("outside"));
        assert!(!engine.key("r", false, false, false, false));
        engine.focus_node(id("editor"));
        assert!(engine.key("r", false, false, false, false));
        assert_eq!(
            engine.runtime.edit_value(id("editor")).as_deref(),
            Some("r")
        );
        engine.focus_node(opener);
        engine.activate();
        engine.frame(500., 360., 1.);
        assert_eq!(
            engine.focused_node(),
            Some(engine.runtime.snapshot().find("modal-child").unwrap().id)
        );
        assert!(!engine.key("r", false, false, false, false));
        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(500., 360., 1.);
        assert_eq!(engine.focused_node(), Some(opener));
        assert_eq!(hits.get(), 11);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_key_text_preserves_graphemes_and_leaves_active_preedit_alone() {
        let mut engine = Engine::new(|_| Node::widget(Widget::TextArea).id("editor"));
        engine.frame(500., 240., 1.);
        let id = engine.runtime.snapshot().find("editor").unwrap().id;
        engine.focus_node(id);
        let editor = engine.runtime.editor(id).unwrap();
        let text = "e\u{301}👩🏽‍💻";
        assert!(engine.insert_key_text(text));
        assert_eq!(editor.value(), text);
        assert!(!engine.insert_key_text("\r"));
        assert_eq!(editor.value(), text);

        editor.composition_update("かな").unwrap();
        assert!(!engine.insert_key_text("a"));
        assert_eq!(editor.value(), format!("{text}かな"));
        editor.composition_cancel();
        assert!(engine.key("Backspace", false, false, false, false));
        assert_eq!(editor.value(), "e\u{301}");
    }

    #[test]
    fn disabled_groups_keep_descendants_out_of_focus_until_enabled() {
        let disabled = Rc::new(RefCell::new(None));
        let saved = disabled.clone();
        let mut engine = Engine::new(move |cx| {
            let disabled = cx.signal(true);
            *saved.borrow_mut() = Some(disabled.clone());
            Node::widget(Widget::Column).children(vec![
                button("before"),
                rustx_core::dynamic(move || {
                    Node::widget(Widget::Column)
                        .disabled(disabled.get())
                        .children(vec![Node::widget(Widget::Column)
                            .children(vec![Node::widget(Widget::TextInput).id("field")])])
                }),
                button("after"),
            ])
        });
        engine.frame(500., 240., 1.);
        let snapshot = engine.runtime.snapshot();
        let before = snapshot.find("before").unwrap().id;
        let field = snapshot.find("field").unwrap().id;
        let after = snapshot.find("after").unwrap().id;

        engine.key("Tab", false, false, false, false);
        assert_eq!(engine.focused_node(), Some(before));
        engine.key("Tab", false, false, false, false);
        assert_eq!(engine.focused_node(), Some(after));
        engine.key("Tab", true, false, false, false);
        assert_eq!(engine.focused_node(), Some(before));
        engine.focus_node(field);
        assert_eq!(engine.focused_node(), Some(before));

        let disabled = disabled.borrow().as_ref().unwrap().clone();
        disabled.set(false).unwrap();
        engine.frame(500., 240., 1.);
        engine.key("Tab", false, false, false, false);
        assert_eq!(engine.focused_node(), Some(field));

        disabled.set(true).unwrap();
        engine.frame(500., 240., 1.);
        assert_eq!(engine.focused_node(), None);
        fn find(node: &rustx_core::SemanticNode, id: NodeId) -> Option<&rustx_core::SemanticNode> {
            if node.id == id {
                Some(node)
            } else {
                node.children.iter().find_map(|child| find(child, id))
            }
        }
        let semantics = engine.runtime.semantics();
        let projected = find(&semantics, field).unwrap();
        assert!(projected.control.disabled);
        assert!(!projected.focusable);

        #[cfg(not(target_arch = "wasm32"))]
        {
            use accesskit::{Action, NodeId};
            let tree = crate::accessibility::project(&engine, 1.);
            let (_, projected) = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(field))
                .unwrap();
            assert_eq!(projected.author_id(), Some("field"));
            assert!(projected.is_disabled());
            assert!(!projected.supports_action(Action::Focus));
            assert!(!projected.supports_action(Action::SetTextSelection));
        }
    }

    #[test]
    fn tab_reveals_offscreen_controls_and_keeps_manual_scrolling() {
        let mut engine = Engine::new(|_| {
            Node::widget(Widget::Column).children(vec![
                button("first"),
                Node::widget(Widget::Column).style(rustx_core::Style::column().min_height(500.)),
                button("last"),
            ])
        });
        engine.frame(500., 240., 1.);
        assert!(engine.boxes.as_ref().unwrap().find("last").unwrap().rect.y0 > 240.);

        assert!(engine.key("Tab", true, false, false, false));
        engine.frame(500., 240., 1.);
        let last = engine.boxes.as_ref().unwrap().find("last").unwrap();
        assert_eq!(engine.focused_node(), Some(last.node.id));
        assert!(last.rect.y0 >= 0. && last.rect.y1 <= 240.);

        engine.scroll(-80.);
        engine.frame(500., 240., 1.);
        assert!(engine.boxes.as_ref().unwrap().find("last").unwrap().rect.y0 > 240.);

        assert!(engine.key("Tab", false, false, false, false));
        engine.frame(500., 240., 1.);
        let first = engine.boxes.as_ref().unwrap().find("first").unwrap();
        assert_eq!(engine.focused_node(), Some(first.node.id));
        assert!(first.rect.y0 >= 0. && first.rect.y1 <= 240.);
    }

    #[test]
    fn nested_focus_reveal_commits_inner_outer_and_page_offsets() {
        let states = Rc::new(RefCell::new(None));
        let saved = states.clone();
        let events = Rc::new(RefCell::new(Vec::new()));
        let recorded = events.clone();
        let mut engine = Engine::new(move |cx| {
            let outer = ScrollState::new(&cx, 180., 480.);
            let inner = ScrollState::new(&cx, 120., 400.);
            *saved.borrow_mut() = Some((outer.clone(), inner.clone()));
            let inner = scroll_view(
                inner,
                Node::widget(Widget::Column)
                    .style(Style::column().gap(0.))
                    .children(vec![
                        button("inner-first").style(Style::column().height(40.)),
                        Node::widget(Widget::Column).style(Style::column().height(320.)),
                        button("inner-last").style(Style::column().height(40.)),
                    ]),
            );
            Node::widget(Widget::Column)
                .style(Style::column().gap(0.))
                .on_event(rustx_core::EventKind::Scroll, {
                    let recorded = recorded.clone();
                    move |event| {
                        recorded
                            .borrow_mut()
                            .push((event.target, event.data.delta_y))
                    }
                })
                .children(vec![
                    Node::widget(Widget::Column).style(Style::column().height(300.)),
                    scroll_view(
                        outer,
                        Node::widget(Widget::Column)
                            .style(Style::column().gap(0.))
                            .children(vec![
                                button("outer-first").style(Style::column().height(40.)),
                                Node::widget(Widget::Column).style(Style::column().height(120.)),
                                inner,
                                Node::widget(Widget::Column).style(Style::column().height(160.)),
                                button("outer-last").style(Style::column().height(40.)),
                            ]),
                    ),
                ])
        });
        engine.frame(500., 240., 1.);
        let last = engine.runtime.snapshot().find("inner-last").unwrap().id;
        engine.focus_node(last);
        assert!(engine.frame(500., 240., 1.));
        let (outer, inner) = states.borrow().as_ref().unwrap().clone();
        assert_eq!(inner.offset.get(), 280.);
        assert_eq!(outer.offset.get(), 100.);
        assert_eq!(engine.scroll, 240.);
        let rect = engine
            .boxes
            .as_ref()
            .unwrap()
            .find("inner-last")
            .unwrap()
            .rect;
        assert!(rect.y0 >= 0. && rect.y1 <= 240.);
        let mut deltas = events
            .borrow()
            .iter()
            .map(|(_, delta)| *delta)
            .collect::<Vec<_>>();
        deltas.sort_by(f64::total_cmp);
        assert_eq!(deltas, vec![100., 240., 280.]);
        assert!(!engine.frame(500., 240., 1.));

        // Reverse Tab reveals the first field without resetting the outer page.
        assert!(engine.key("Tab", true, false, false, false));
        engine.frame(500., 240., 1.);
        let first = engine.boxes.as_ref().unwrap().find("inner-first").unwrap();
        assert_eq!(engine.focused_node(), Some(first.node.id));
        assert_eq!(inner.offset.get(), 0.);
        assert_eq!(outer.offset.get(), 100.);
        assert!(first.rect.y0 >= 0. && first.rect.y1 <= 240.);

        // A subsequent manual scroll is not undone by an ordinary frame.
        inner.scroll_to(100.);
        engine.frame(500., 240., 1.);
        assert_eq!(inner.offset.get(), 100.);
        // An explicit focus request can reveal an already focused control again.
        let first = engine.focused_node().unwrap();
        engine.focus_node(first);
        engine.frame(500., 240., 1.);
        assert_eq!(inner.offset.get(), 0.);
    }

    #[test]
    fn focus_reveal_stops_at_clamped_or_non_scrollable_clips() {
        for scrollable in [true, false] {
            let state = Rc::new(RefCell::new(None));
            let saved = state.clone();
            let mut engine = Engine::new(move |cx| {
                let content = Node::widget(Widget::Column)
                    .style(Style::column().gap(0.))
                    .children(vec![
                        Node::widget(Widget::Column).style(Style::column().height(360.)),
                        button("clipped").style(Style::column().height(40.)),
                    ]);
                let region = if scrollable {
                    // Deliberately shorter than the content: state remains authoritative.
                    let state = ScrollState::new(&cx, 120., 160.);
                    *saved.borrow_mut() = Some(state.clone());
                    scroll_view(state, content)
                } else {
                    Node::widget(Widget::Column)
                        .style(Style::column().height(120.).clip())
                        .children(vec![content])
                };
                Node::widget(Widget::Column).children(vec![
                    Node::widget(Widget::Column).style(Style::column().height(300.)),
                    region,
                ])
            });
            engine.frame(500., 240., 1.);
            engine.focus_node(engine.runtime.snapshot().find("clipped").unwrap().id);
            engine.frame(500., 240., 1.);
            if let Some(state) = state.borrow().as_ref() {
                assert_eq!(state.offset.get(), 40.);
            }
            assert_eq!(engine.scroll, 0.);
            assert!(!engine.frame(500., 240., 1.));
        }
    }

    #[test]
    fn dialog_focus_skips_logical_scroll_ancestors_and_reveals_its_opener_on_close() {
        let states = Rc::new(RefCell::new(None));
        let saved = states.clone();
        let mut engine = Engine::new(move |cx| {
            let scroll = ScrollState::new(&cx, 120., 480.);
            let modal = OverlayState::new(&cx);
            *saved.borrow_mut() = Some((scroll.clone(), modal.clone()));
            Node::widget(Widget::Column)
                .style(Style::column().gap(0.))
                .children(vec![
                    Node::widget(Widget::Column).style(Style::column().height(300.)),
                    scroll_view(
                        scroll,
                        Node::widget(Widget::Column)
                            .style(Style::column().gap(0.))
                            .children(vec![
                                Node::widget(Widget::Column).style(Style::column().height(400.)),
                                button("opener").style(Style::column().height(40.)),
                                Node::widget(Widget::Column).style(Style::column().height(40.)),
                                dialog(modal, "Nested dialog", button("dialog-first")),
                            ]),
                    ),
                ])
        });
        engine.frame(500., 240., 1.);
        let opener = engine.runtime.snapshot().find("opener").unwrap().id;
        engine.focus_node(opener);
        engine.frame(500., 240., 1.);
        let (scroll, modal) = states.borrow().as_ref().unwrap().clone();
        assert_eq!(scroll.offset.get(), 320.);
        modal.show();
        engine.frame(500., 240., 1.);
        let dialog_first = engine.boxes.as_ref().unwrap().find("dialog-first").unwrap();
        assert_eq!(engine.focused_node(), Some(dialog_first.node.id));
        assert!(dialog_first.rect.y0 >= 0. && dialog_first.rect.y1 <= 240.);
        assert_eq!(scroll.offset.get(), 320.);

        scroll.scroll_to(0.);
        engine.frame(500., 240., 1.);
        assert_eq!(scroll.offset.get(), 0.);
        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(500., 240., 1.);
        assert_eq!(engine.focused_node(), Some(opener));
        assert_eq!(scroll.offset.get(), 320.);
        let opener = engine.boxes.as_ref().unwrap().find("opener").unwrap();
        assert!(opener.rect.y0 >= 0. && opener.rect.y1 <= 240.);
    }

    #[test]
    fn stacked_dialogs_restore_their_own_openers() {
        let states = Rc::new(RefCell::new(None));
        let saved = states.clone();
        let mut engine = Engine::new(move |cx| {
            let outer = OverlayState::new(&cx);
            let inner = OverlayState::new(&cx);
            *saved.borrow_mut() = Some((outer.clone(), inner.clone()));
            Node::widget(Widget::Column).children(vec![
                button("page-opener"),
                Node::widget(Widget::Column)
                    .hidden(true)
                    .children(vec![button("hidden")]),
                dialog(
                    outer,
                    "Outer",
                    Node::widget(Widget::Column)
                        .children(vec![button("outer-first"), button("inner-opener")]),
                ),
                dialog(inner, "Inner", button("inner-first")),
            ])
        });
        engine.frame(600., 500., 1.);
        let tree = engine.runtime.snapshot();
        let opener = tree.find("page-opener").unwrap().id;
        engine.focus_node(opener);
        engine.focus_node(tree.find("hidden").unwrap().id);
        assert_eq!(engine.focused_node(), Some(opener));

        let (outer, inner) = states.borrow().as_ref().unwrap().clone();
        outer.show();
        engine.frame(600., 500., 1.);
        let inner_opener = engine.runtime.snapshot().find("inner-opener").unwrap().id;
        engine.focus_node(inner_opener);
        inner.show();
        engine.frame(600., 500., 1.);
        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(600., 500., 1.);
        assert_eq!(engine.focused_node(), Some(inner_opener));
        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(600., 500., 1.);
        assert_eq!(engine.focused_node(), Some(opener));
    }
}
