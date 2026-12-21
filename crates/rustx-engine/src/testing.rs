//! Drive a RustX application through its engine without creating a window.

use crate::{layout::BoxNode, Engine, Point, Rect};
use rustx_core::{NodeId, Scope, SemanticNode, Snapshot, View};

/// Modifier keys for a logical key press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

/// A windowless application with a logical viewport. Each input runs one engine
/// frame before returning so tests can inspect its effects immediately.
///
/// ```
/// use rustx_core::{Node, Widget};
/// use rustx_engine::testing::TestApp;
///
/// let mut app = TestApp::new((640., 480.), |_| {
///     Node::widget(Widget::TextInput).id("name").label("Name").into()
/// });
/// assert!(app.focus("name"));
/// assert!(app.type_text("Ada"));
/// let semantics = app.semantics();
/// let name = semantics.find("name").unwrap();
/// assert_eq!((name.role, name.value.as_str()), ("textbox", "Ada"));
/// assert_eq!(app.focused(), Some(name.id));
/// ```
pub struct TestApp {
    engine: Engine,
}

impl TestApp {
    /// Continue a replay with direct access to individual input and frame calls.
    pub fn into_engine(self) -> Engine {
        self.engine
    }

    /// Mount the root once and lay out its first frame at scale 1.
    #[track_caller]
    pub fn new(viewport: (f32, f32), root: impl Fn(Scope) -> View + 'static) -> Self {
        Self::from_engine(viewport, Engine::new(root))
    }

    /// Use an existing engine, including any application-provided service fixtures.
    #[track_caller]
    pub fn from_engine(viewport: (f32, f32), engine: Engine) -> Self {
        let mut app = Self { engine };
        app.resize(viewport, 1.);
        app
    }

    /// Lay out at a new logical size and device scale.
    ///
    /// Panics if the engine rejects the size or scale.
    #[track_caller]
    pub fn resize(&mut self, viewport: (f32, f32), scale: f64) {
        let (width, height) = viewport;
        if !self.engine.frame(width, height, scale) {
            assert!(
                self.engine.boxes.is_some()
                    && self.engine.viewport() == viewport
                    && self.engine.scale == scale,
                "unsupported test viewport {width} × {height} at scale {scale}"
            );
        }
    }

    /// Run one frame after changing a signal or completing a service fixture from the test.
    pub fn update(&mut self) {
        let (width, height) = self.engine.viewport();
        self.engine.frame(width, height, self.engine.scale);
    }

    /// Return whether the named node owns focus after the frame. The engine
    /// applies its focus rules, including disabled controls and modal confinement.
    pub fn focus(&mut self, app_id: &str) -> bool {
        let Some(id) = self.snapshot().find(app_id).map(|node| node.id) else {
            return false;
        };
        self.engine.focus_node(id);
        self.update();
        self.focused() == Some(id)
    }

    /// Send an unmodified logical key to the focused control.
    pub fn press_key(&mut self, key: &str) -> bool {
        self.press_key_with_modifiers(key, Modifiers::default())
    }

    /// Send a logical key through the engine and return whether it was handled.
    pub fn press_key_with_modifiers(&mut self, key: &str, modifiers: Modifiers) -> bool {
        let handled = self.engine.key(
            key,
            modifiers.shift,
            modifiers.ctrl,
            modifiers.alt,
            modifiers.meta,
        );
        self.update();
        handled
    }

    /// Insert committed text into the focused editor and return whether it was accepted.
    pub fn type_text(&mut self, text: &str) -> bool {
        let accepted = self.engine.insert_text(text);
        self.update();
        accepted
    }

    /// Send a primary pointer click at logical viewport coordinates.
    pub fn click_at(&mut self, at: impl Into<Point>) {
        let at = at.into();
        self.engine.pointer_down(at);
        self.engine.pointer_up(at);
        self.update();
    }

    /// Send a primary pointer drag through logical viewport coordinates.
    /// The path must include a press point and at least one move point.
    #[track_caller]
    pub fn drag_along(&mut self, path: &[Point]) {
        assert!(path.len() >= 2, "a drag needs at least two points");
        self.engine.pointer_down(path[0]);
        self.update();
        for &point in &path[1..] {
            self.engine.pointer_move(point);
            self.update();
        }
        self.engine.pointer_up(path[path.len() - 1]);
        self.update();
    }

    /// Send a wheel event at logical viewport coordinates with pixel deltas.
    pub fn wheel_at(&mut self, at: impl Into<Point>, dx: f64, dy: f64) {
        self.engine.wheel_at(at.into(), dx, dy);
        self.update();
    }

    /// Move the pointer to logical viewport coordinates without pressing, updating hover state.
    pub fn hover_at(&mut self, at: impl Into<Point>) {
        self.engine.pointer_move(at.into());
        self.update();
    }

    /// The stable runtime ID of the currently hovered node, if any.
    pub fn hovered(&self) -> Option<NodeId> {
        self.engine.hovered_node()
    }

    /// The active cursor for the currently hovered node.
    pub fn cursor(&self) -> rustx_core::Cursor {
        self.engine.current_cursor()
    }

    /// The stable runtime ID of the focused node, if any.
    pub fn focused(&self) -> Option<NodeId> {
        self.engine.focused_node()
    }

    /// The Rust application tree, including text, editing state, and canvas state.
    pub fn snapshot(&self) -> Snapshot {
        self.engine.runtime.snapshot()
    }

    /// The shared Rust semantics tree used as input by the platform adapters.
    pub fn semantics(&self) -> SemanticNode {
        self.engine.runtime.semantics()
    }

    /// A laid-out node's bounds in logical viewport coordinates.
    pub fn bounds(&self, app_id: &str) -> Option<Rect> {
        Some(self.engine.boxes.as_ref()?.find(app_id)?.rect)
    }

    /// Bounds intersected with the viewport and rectangular ancestor clips.
    /// A node with no visible area returns `None`.
    pub fn visible_bounds(&self, app_id: &str) -> Option<Rect> {
        fn find(node: &BoxNode, app_id: &str, clip: Rect) -> Option<Rect> {
            let clip = node.clip_bounds(clip);
            if node.node.app_id.as_deref() == Some(app_id) {
                return Some(node.rect.intersect(clip));
            }
            node.children
                .iter()
                .find_map(|child| find(child, app_id, clip))
        }

        let (width, height) = self.engine.viewport();
        let viewport = Rect::new(0., 0., f64::from(width), f64::from(height));
        let rect = find(self.engine.boxes.as_ref()?, app_id, viewport)?;
        (rect.width() > 0. && rect.height() > 0.).then_some(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_core::{Kind, Length, Node, Style, Widget};
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn visible_bounds_follow_clipping_and_wheel_scroll() {
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let mut app = TestApp::new((120., 80.), move |_| {
            let count = count.clone();
            let button = Node::widget(Widget::Button)
                .id("button")
                .style(
                    Style::row()
                        .absolute()
                        .left(Length::Px(40.))
                        .top(Length::Px(10.))
                        .width(40.)
                        .height(20.),
                )
                .on_click(move |_| count.set(count.get() + 1));
            let clip = Node::new(Kind::Div)
                .style(Style::column().width(60.).height(30.).clip())
                .children(vec![button]);
            Node::new(Kind::Div)
                .style(Style::column().height(150.))
                .children(vec![clip])
                .into()
        });

        assert_eq!(app.bounds("button"), Some(Rect::new(40., 10., 80., 30.)));
        assert_eq!(
            app.visible_bounds("button"),
            Some(Rect::new(40., 10., 60., 30.))
        );
        app.click_at((70., 20.));
        assert_eq!(clicks.get(), 0);
        app.click_at(app.visible_bounds("button").unwrap().center());
        assert_eq!(clicks.get(), 1);
        app.wheel_at((70., 20.), 0., 50.);
        assert_eq!(app.bounds("button"), Some(Rect::new(40., -40., 80., -20.)));
        assert_eq!(app.visible_bounds("button"), None);
    }
}
