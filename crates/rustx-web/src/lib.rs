mod export;
pub use rustx_core as core;
pub use rustx_engine as engine;
pub fn host_id(value: f64) -> Option<u64> {
    (value.is_finite()
        && value >= 1.
        && value <= rustx_core::MAX_HOST_ID as f64
        && value.fract() == 0.)
        .then_some(value as u64)
}
#[test]
fn host_ids_are_exact() {
    for bad in [
        f64::NAN,
        f64::INFINITY,
        -1.,
        0.,
        1.5,
        9_007_199_254_740_992.,
    ] {
        assert_eq!(host_id(bad), None);
    }
    assert_eq!(host_id(4_294_967_300.), Some(4_294_967_300));
}

#[test]
fn semantics_sync_matches_full_semantics_and_emits_incremental_patches() {
    use rustx_core::{dialog, dynamic, Node as ViewNode, OverlayState, Widget};
    let engine = Engine::new(|scope| {
        let count = scope.signal(0u32);
        let inc = count.clone();
        let modal = OverlayState::new(&scope);
        let open = modal.clone();
        ViewNode::widget(Widget::Column).children(vec![
            ViewNode::widget(Widget::Label)
                .id("name-label")
                .value("Name"),
            ViewNode::widget(Widget::TextInput)
                .id("name-field")
                .value("Ada")
                .labelled_by("name-label"),
            ViewNode::text("").id("counter").children(vec![dynamic({
                let count = count.clone();
                move || ViewNode::text(format!("Count: {}", count.get()))
            })]),
            ViewNode::widget(Widget::Button)
                .id("inc")
                .on_click(move |_| {
                    let _ = inc.update(|n| *n += 1);
                }),
            ViewNode::widget(Widget::Button)
                .id("open-modal")
                .on_click(move |_| open.show()),
            dialog(
                modal,
                "Confirm",
                ViewNode::widget(Widget::Button).id("modal-ok"),
            ),
        ])
    });
    let mut app = WebApp::new(engine, HttpClient::default());
    assert!(app.frame(640., 480., 1.));
    let full_raw = app.semantics_sync();
    let legacy_len = app.inspect().len()
        + serde_json::to_string(&app.engine.runtime.semantics())
            .unwrap()
            .len();
    assert!(
        full_raw.len() < legacy_len,
        "compact sync should be smaller than inspect+semantics"
    );
    let full: serde_json::Value = serde_json::from_str(&full_raw).unwrap();
    assert!(full.get("incremental").is_none());
    let nodes = full["nodes"].as_array().unwrap();
    let label_id = nodes.iter().find(|n| n["app_id"] == "name-label").unwrap()["id"]
        .as_u64()
        .unwrap();
    let field = nodes.iter().find(|n| n["app_id"] == "name-field").unwrap();
    assert_eq!(field["control"]["labelled_by"], format!("rustx-{label_id}"));
    assert_eq!(
        nodes.iter().find(|n| n["app_id"] == "counter").unwrap()["label"],
        "Count: 0"
    );

    // Content-only update emits a minimal incremental patch.
    let inc_id = app.engine.runtime.shared_snapshot().find("inc").unwrap().id;
    assert!(app.engine.runtime.click(inc_id, 0., 0.));
    assert!(app.frame(640., 480., 1.));
    // A consumer may poll for another frame before reading this commit.
    assert!(!app.frame(640., 480., 1.));
    let patch_raw = app.semantics_sync();
    let patch: serde_json::Value = serde_json::from_str(&patch_raw).unwrap();
    assert_eq!(patch["incremental"], true);
    let patch_nodes = patch["nodes"].as_array().unwrap();
    assert_eq!(patch_nodes.len(), 1);
    assert_eq!(patch_nodes[0]["app_id"], "counter");
    assert_eq!(patch_nodes[0]["label"], "Count: 1");

    // A no-op repaint produces an empty sync string (zero JSON work).
    app.engine.invalidate();
    assert!(app.frame(640., 480., 1.));
    assert!(app.semantics_sync().is_empty());

    // Opening a modal triggers a full sync and marks background controls inert.
    let open_id = app
        .engine
        .runtime
        .shared_snapshot()
        .find("open-modal")
        .unwrap()
        .id;
    assert!(app.engine.runtime.click(open_id, 0., 0.));
    assert!(app.frame(640., 480., 1.));
    let modal_raw = app.semantics_sync();
    let modal_json: serde_json::Value = serde_json::from_str(&modal_raw).unwrap();
    assert!(modal_json.get("incremental").is_none());
    assert!(modal_json["modal"].as_u64().is_some());
    let modal_nodes = modal_json["nodes"].as_array().unwrap();
    assert_eq!(
        modal_nodes.iter().find(|n| n["app_id"] == "inc").unwrap()["inert"],
        true
    );
    assert!(modal_nodes
        .iter()
        .find(|n| n["app_id"] == "modal-ok")
        .unwrap()
        .get("inert")
        .is_none());
}
use rustx_core::{HostError, HttpClient, HttpResponse, Kind, Snapshot};
use rustx_engine::{cpu::CpuRenderer, layout::BoxNode, vello::kurbo::Rect, Engine};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
};

#[derive(Clone, Debug, PartialEq)]
struct ProjectedControl {
    disabled: bool,
    read_only: bool,
    required: bool,
    invalid: bool,
    modal: bool,
    editable: bool,
    multiline: bool,
    checked: Option<bool>,
    selected: Option<bool>,
    expanded: Option<bool>,
    level: Option<u8>,
    min: Option<f64>,
    max: Option<f64>,
    row_count: Option<usize>,
    tab_index: Option<i32>,
    lang: Option<String>,
    direction: Option<String>,
    live: Option<String>,
    href: Option<String>,
    input_type: Option<String>,
    value_text: Option<String>,
    sort: Option<String>,
    labelled_by: Option<String>,
    described_by: Option<String>,
    controls: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct ProjectedEdit {
    scroll_y: f32,
    anchor_utf16: usize,
    focus_utf16: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct ProjectedNode {
    id: u64,
    role: &'static str,
    label: String,
    value: String,
    focusable: bool,
    draggable: bool,
    hoverable: bool,
    cursor: &'static str,
    position: Option<(usize, usize)>,
    app_id: Option<String>,
    control: ProjectedControl,
    owns: Vec<String>,
    inert: bool,
    paint_order: usize,
    rect: [f64; 4],
    visible_rect: [f64; 4],
    scroll_parent: Option<u64>,
    editing: Option<ProjectedEdit>,
}

#[derive(Clone, Debug, PartialEq)]
struct PlaygroundSurface {
    node: u64,
    text: String,
    rect: [f64; 4],
    visible_rect: [f64; 4],
}

struct SyncPayload<'a> {
    incremental: bool,
    focused: Option<u64>,
    modal: Option<u64>,
    nodes: &'a [ProjectedNode],
    playground: Option<&'a PlaygroundSurface>,
    playground_changed: bool,
}

fn push_field(out: &mut Vec<u8>, first: &mut bool, key: &str) {
    if !*first {
        out.push(b',');
    }
    *first = false;
    out.push(b'"');
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(b"\":");
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    let _ = serde_json::to_writer(out, value);
}

fn push_f64(out: &mut Vec<u8>, value: f64) {
    if value.is_finite() {
        let _ = write!(out, "{value}");
    } else {
        out.extend_from_slice(b"0");
    }
}

fn push_rect(out: &mut Vec<u8>, rect: [f64; 4]) {
    out.push(b'[');
    push_f64(out, rect[0]);
    out.push(b',');
    push_f64(out, rect[1]);
    out.push(b',');
    push_f64(out, rect[2]);
    out.push(b',');
    push_f64(out, rect[3]);
    out.push(b']');
}

impl ProjectedControl {
    fn write_json(&self, out: &mut Vec<u8>) {
        out.push(b'{');
        let mut first = true;
        for (key, value) in [
            ("disabled", self.disabled),
            ("read_only", self.read_only),
            ("required", self.required),
            ("invalid", self.invalid),
            ("modal", self.modal),
            ("editable", self.editable),
            ("multiline", self.multiline),
        ] {
            if value {
                push_field(out, &mut first, key);
                out.extend_from_slice(b"true");
            }
        }
        for (key, value) in [
            ("checked", self.checked),
            ("selected", self.selected),
            ("expanded", self.expanded),
        ] {
            if let Some(value) = value {
                push_field(out, &mut first, key);
                out.extend_from_slice(if value { b"true" } else { b"false" });
            }
        }
        if let Some(level) = self.level {
            push_field(out, &mut first, "level");
            let _ = write!(out, "{level}");
        }
        if let Some(min) = self.min {
            push_field(out, &mut first, "min");
            push_f64(out, min);
        }
        if let Some(max) = self.max {
            push_field(out, &mut first, "max");
            push_f64(out, max);
        }
        if let Some(row_count) = self.row_count {
            push_field(out, &mut first, "row_count");
            let _ = write!(out, "{row_count}");
        }
        if let Some(tab_index) = self.tab_index {
            push_field(out, &mut first, "tab_index");
            let _ = write!(out, "{tab_index}");
        }
        for (key, value) in [
            ("lang", &self.lang),
            ("direction", &self.direction),
            ("live", &self.live),
            ("href", &self.href),
            ("input_type", &self.input_type),
            ("value_text", &self.value_text),
            ("sort", &self.sort),
            ("labelled_by", &self.labelled_by),
            ("described_by", &self.described_by),
            ("controls", &self.controls),
        ] {
            if let Some(value) = value {
                push_field(out, &mut first, key);
                push_str(out, value);
            }
        }
        out.push(b'}');
    }
}

impl ProjectedNode {
    fn write_json(&self, out: &mut Vec<u8>) {
        out.push(b'{');
        let mut first = true;
        push_field(out, &mut first, "id");
        let _ = write!(out, "{}", self.id);
        push_field(out, &mut first, "role");
        push_str(out, self.role);
        if !self.label.is_empty() {
            push_field(out, &mut first, "label");
            push_str(out, &self.label);
        }
        if !self.value.is_empty() {
            push_field(out, &mut first, "value");
            push_str(out, &self.value);
        }
        if self.focusable {
            push_field(out, &mut first, "focusable");
            out.extend_from_slice(b"true");
        }
        if self.draggable {
            push_field(out, &mut first, "draggable");
            out.extend_from_slice(b"true");
        }
        if let Some((pos, size)) = self.position {
            push_field(out, &mut first, "position");
            let _ = write!(out, "[{pos},{size}]");
        }
        if let Some(app_id) = &self.app_id {
            push_field(out, &mut first, "app_id");
            push_str(out, app_id);
        }
        push_field(out, &mut first, "control");
        self.control.write_json(out);
        if !self.owns.is_empty() {
            push_field(out, &mut first, "owns");
            out.push(b'[');
            for (i, id) in self.owns.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                push_str(out, id);
            }
            out.push(b']');
        }
        if self.inert {
            push_field(out, &mut first, "inert");
            out.extend_from_slice(b"true");
        }
        if self.hoverable {
            push_field(out, &mut first, "hoverable");
            out.extend_from_slice(b"true");
        }
        if !self.cursor.is_empty() {
            push_field(out, &mut first, "cursor");
            push_str(out, self.cursor);
        }
        push_field(out, &mut first, "paint_order");
        let _ = write!(out, "{}", self.paint_order);
        push_field(out, &mut first, "rect");
        push_rect(out, self.rect);
        push_field(out, &mut first, "visible_rect");
        push_rect(out, self.visible_rect);
        if let Some(scroll_parent) = self.scroll_parent {
            push_field(out, &mut first, "scroll_parent");
            let _ = write!(out, "{scroll_parent}");
        }
        if let Some(editing) = &self.editing {
            push_field(out, &mut first, "editing");
            out.extend_from_slice(b"{\"scroll_y\":");
            push_f64(out, f64::from(editing.scroll_y));
            let _ = write!(
                out,
                ",\"anchor_utf16\":{},\"focus_utf16\":{}}}",
                editing.anchor_utf16, editing.focus_utf16
            );
        }
        out.push(b'}');
    }
}

impl PlaygroundSurface {
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"{\"node\":");
        let _ = write!(out, "{}", self.node);
        out.extend_from_slice(b",\"text\":");
        push_str(out, &self.text);
        out.extend_from_slice(b",\"rect\":");
        push_rect(out, self.rect);
        out.extend_from_slice(b",\"visible_rect\":");
        push_rect(out, self.visible_rect);
        out.push(b'}');
    }
}

impl SyncPayload<'_> {
    fn to_json(&self) -> String {
        let mut out = Vec::with_capacity(self.nodes.len() * 192 + 64);
        out.push(b'{');
        let mut first = true;
        if self.incremental {
            push_field(&mut out, &mut first, "incremental");
            out.extend_from_slice(b"true");
        }
        push_field(&mut out, &mut first, "focused");
        if let Some(focused) = self.focused {
            let _ = write!(out, "{focused}");
        } else {
            out.extend_from_slice(b"null");
        }
        if let Some(modal) = self.modal {
            push_field(&mut out, &mut first, "modal");
            let _ = write!(out, "{modal}");
        }
        push_field(&mut out, &mut first, "nodes");
        out.push(b'[');
        for (i, node) in self.nodes.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            node.write_json(&mut out);
        }
        out.push(b']');
        if let Some(playground) = self.playground {
            push_field(&mut out, &mut first, "playground");
            playground.write_json(&mut out);
        }
        if self.playground_changed {
            push_field(&mut out, &mut first, "playground_changed");
            out.extend_from_slice(b"true");
        }
        out.push(b'}');
        String::from_utf8(out).unwrap()
    }
}

struct BoxGeometry {
    paint_order: usize,
    rect: [f64; 4],
    visible_rect: [f64; 4],
    scroll_parent: Option<u64>,
    editing: Option<ProjectedEdit>,
    path: Vec<usize>,
}

#[derive(Default)]
struct WebSyncState {
    last_sequence: u64,
    ready: bool,
    snapshot_paths: HashMap<u64, Vec<usize>>,
    box_paths: HashMap<u64, Vec<usize>>,
    by_app_id: HashMap<String, u64>,
    projected: HashSet<u64>,
    paint_order: HashMap<u64, usize>,
    scroll_parent: HashMap<u64, Option<u64>>,
    owns: HashMap<u64, Vec<String>>,
    inert: HashSet<u64>,
    last_nodes: HashMap<u64, ProjectedNode>,
    last_focused: Option<u64>,
    last_modal: Option<u64>,
    playground_id: Option<u64>,
    last_playground: Option<PlaygroundSurface>,
}

fn semantic_role(s: &Snapshot) -> &'static str {
    if s.control.selectable {
        "textbox"
    } else {
        s.role.unwrap_or(match s.kind {
            Kind::Button => "button",
            Kind::Input => "textbox",
            Kind::Text => "text",
            Kind::Image | Kind::Canvas => "img",
            _ => "group",
        })
    }
}

fn semantic_label(s: &Snapshot) -> String {
    s.label.clone().unwrap_or_else(|| {
        if matches!(s.kind, Kind::Button | Kind::Text) {
            s.text_content()
        } else {
            s.text.clone()
        }
    })
}

fn semantic_value(s: &Snapshot) -> String {
    if s.control.password() {
        String::new()
    } else if s.kind == Kind::Input || s.control.editable || s.role == Some("slider") {
        s.text.clone()
    } else {
        String::new()
    }
}

fn resolve_relation(value: Option<&str>, by_app_id: &HashMap<String, u64>) -> Option<String> {
    let value = value?;
    let mut resolved = Vec::new();
    for id in value.split_whitespace() {
        if let Some(&target) = by_app_id.get(id) {
            resolved.push(format!("rustx-{target}"));
        } else {
            resolved.push(id.to_owned());
        }
    }
    (!resolved.is_empty()).then(|| resolved.join(" "))
}

fn snapshot_at_path<'a>(mut node: &'a Snapshot, path: &[usize]) -> Option<&'a Snapshot> {
    for &slot in path {
        node = node.children.get(slot)?;
    }
    Some(node)
}

fn box_geometry_at_path<'a>(
    root: &'a BoxNode,
    path: &[usize],
    viewport: Rect,
) -> Option<(&'a BoxNode, [f64; 4], [f64; 4])> {
    let mut current = root;
    let mut clip = current.clip_bounds(viewport);
    for &slot in path {
        current = current.children.get(slot)?;
        clip = current.clip_bounds(clip);
    }
    let visible = current.rect.intersect(clip);
    Some((
        current,
        [
            current.rect.x0,
            current.rect.y0,
            current.rect.width(),
            current.rect.height(),
        ],
        [
            visible.x0,
            visible.y0,
            visible.width().max(0.),
            visible.height().max(0.),
        ],
    ))
}

fn build_projected_node(
    s: &Snapshot,
    by_app_id: &HashMap<String, u64>,
    paint_order: usize,
    rect: [f64; 4],
    visible_rect: [f64; 4],
    scroll_parent: Option<u64>,
    editing: Option<ProjectedEdit>,
    owns: Vec<String>,
    inert: bool,
) -> ProjectedNode {
    let role = semantic_role(s);
    let label = semantic_label(s);
    let value = semantic_value(s);
    let direction = s
        .control
        .direction
        .clone()
        .or_else(|| match s.style.text_direction {
            rustx_core::TextDirection::Auto => None,
            rustx_core::TextDirection::LeftToRight => Some("ltr".into()),
            rustx_core::TextDirection::RightToLeft => Some("rtl".into()),
        });
    let cursor = match s.style.cursor {
        rustx_core::Cursor::Pointer => "pointer",
        rustx_core::Cursor::Text => "text",
        rustx_core::Cursor::Grab => "grab",
        rustx_core::Cursor::Grabbing => "grabbing",
        rustx_core::Cursor::Default => match s.kind {
            Kind::Button => "pointer",
            Kind::Input => "text",
            _ if role == "button" || role == "link" => "pointer",
            _ => "",
        },
    };
    let hoverable = s.style.hover.is_some() || s.style.cursor != rustx_core::Cursor::Default;
    ProjectedNode {
        id: s.id,
        role,
        label,
        value,
        focusable: s.focusable(),
        draggable: s.draggable,
        hoverable,
        cursor,
        position: s.position,
        app_id: s.app_id.clone(),
        control: ProjectedControl {
            disabled: s.control.disabled,
            read_only: s.control.read_only,
            required: s.control.required,
            invalid: s.control.invalid,
            modal: s.control.modal,
            editable: s.control.editable,
            multiline: s.control.multiline,
            checked: s.control.checked,
            selected: s.control.selected,
            expanded: s.control.expanded,
            level: s.control.level,
            min: s.control.min,
            max: s.control.max,
            row_count: s.control.row_count,
            tab_index: s.control.tab_index,
            lang: s.control.lang.clone(),
            direction,
            live: s.control.live.clone(),
            href: s.control.href.clone(),
            input_type: s.control.input_type.clone(),
            value_text: s.control.value_text.clone(),
            sort: s.control.sort.clone(),
            labelled_by: resolve_relation(s.control.labelled_by.as_deref(), by_app_id),
            described_by: resolve_relation(s.control.described_by.as_deref(), by_app_id),
            controls: resolve_relation(s.control.controls.as_deref(), by_app_id),
        },
        owns,
        inert,
        paint_order,
        rect,
        visible_rect,
        scroll_parent,
        editing,
    }
}

pub struct WebApp {
    pub engine: Engine,
    pub cpu: CpuRenderer,
    pub http: HttpClient,
    pub services: rustx_core::ServiceClient,
    pub tasks: rustx_core::TaskQueue,
    sync: WebSyncState,
}
impl WebApp {
    pub fn new(engine: Engine, http: HttpClient) -> Self {
        Self {
            engine,
            cpu: CpuRenderer::new(1, 1),
            http,
            services: rustx_core::ServiceClient::default(),
            tasks: rustx_core::TaskQueue::default(),
            sync: WebSyncState::default(),
        }
    }
    pub fn frame(&mut self, w: f32, h: f32, dpr: f32) -> bool {
        self.tasks.poll();
        let dirty = self.engine.cpu_frame(w, h, dpr as f64);
        if dirty {
            self.cpu.sync_images(&self.engine.painter);
            self.cpu.clear_color = self.engine.root_background();
            let focus = self.engine.focused_node();
            let hovered = self.engine.hovered_node();
            if let Some(b) = &self.engine.boxes {
                self.cpu.draw_with_state(
                    b,
                    &mut self.engine.text,
                    (w * dpr).round().max(1.) as u32,
                    (h * dpr).round().max(1.) as u32,
                    dpr,
                    focus,
                    hovered,
                );
                self.cpu.drag_preview(self.engine.drag_preview(), dpr);
            }
        }
        dirty
    }

    /// Build a compact semantic + geometry sync payload for the browser host,
    /// avoiding full inspection serialization and emitting minimal incremental
    /// patches on content-only frames. Returns an empty string when nothing in
    /// the projected DOM changed.
    pub fn semantics_sync(&mut self) -> String {
        let delta = self.engine.frame_delta();
        if self.sync.ready
            && delta.sequence != 0
            && delta.sequence == self.sync.last_sequence.wrapping_add(1)
            && !delta.full
        {
            if let Some(payload) = self.semantics_sync_incremental() {
                return payload;
            }
        }
        self.semantics_sync_full()
    }

    fn semantics_sync_incremental(&mut self) -> Option<String> {
        let delta = self.engine.frame_delta();
        let boxes = self.engine.boxes.as_ref()?;
        let (w, h) = self.engine.viewport();
        let viewport = Rect::new(0., 0., w as f64, h as f64);
        // If a clipping container resized, descendants' visible rects can change.
        for &id in &delta.changed_rects {
            if let Some(path) = self.sync.box_paths.get(&id) {
                if let Some((b, _, _)) = box_geometry_at_path(boxes, path, viewport) {
                    if b.node.style.clip {
                        return None;
                    }
                }
            }
        }
        let snapshot = self.engine.runtime.shared_snapshot();
        let mut dirty = Vec::with_capacity(delta.changed_nodes.len() + delta.changed_rects.len());
        for &id in delta.changed_nodes.iter().chain(&delta.changed_rects) {
            if !dirty.contains(&id) {
                dirty.push(id);
            }
        }
        let mut changed_nodes = Vec::new();
        let mut playground_changed = false;
        for id in dirty {
            if self.sync.playground_id == Some(id) {
                let path = self.sync.box_paths.get(&id)?;
                let (b, rect, visible_rect) = box_geometry_at_path(boxes, path, viewport)?;
                if b.node.id != id {
                    return None;
                }
                let next = PlaygroundSurface {
                    node: id,
                    text: b.node.text_content(),
                    rect,
                    visible_rect,
                };
                if self.sync.last_playground.as_ref() != Some(&next) {
                    self.sync.last_playground = Some(next);
                    playground_changed = true;
                }
            }
            if !self.sync.projected.contains(&id) {
                continue;
            }
            let snap_path = self.sync.snapshot_paths.get(&id)?;
            let node = snapshot_at_path(&snapshot, snap_path)?;
            if node.id != id || node.control.hidden {
                return None;
            }
            let box_path = self.sync.box_paths.get(&id)?;
            let (b, rect, visible_rect) = box_geometry_at_path(boxes, box_path, viewport)?;
            if b.node.id != id {
                return None;
            }
            let editing = b.node.editing.as_ref().map(|e| ProjectedEdit {
                scroll_y: e.scroll_y,
                anchor_utf16: e.anchor_utf16,
                focus_utf16: e.focus_utf16,
            });
            let projected = build_projected_node(
                node,
                &self.sync.by_app_id,
                self.sync.paint_order[&id],
                rect,
                visible_rect,
                self.sync.scroll_parent.get(&id).copied().flatten(),
                editing,
                self.sync.owns.get(&id).cloned().unwrap_or_default(),
                self.sync.inert.contains(&id),
            );
            if self.sync.last_nodes.get(&id) != Some(&projected) {
                self.sync.last_nodes.insert(id, projected.clone());
                changed_nodes.push(projected);
            }
        }
        let focused = self.engine.focused_node();
        let focus_changed = focused != self.sync.last_focused;
        self.sync.last_focused = focused;
        self.sync.last_sequence = delta.sequence;
        if changed_nodes.is_empty() && !focus_changed && !playground_changed {
            return Some(String::new());
        }
        let payload = SyncPayload {
            incremental: true,
            focused,
            modal: self.sync.last_modal,
            nodes: &changed_nodes,
            playground: playground_changed
                .then(|| self.sync.last_playground.as_ref())
                .flatten(),
            playground_changed,
        };
        Some(payload.to_json())
    }

    fn semantics_sync_full(&mut self) -> String {
        self.sync.snapshot_paths.clear();
        self.sync.box_paths.clear();
        self.sync.by_app_id.clear();
        self.sync.projected.clear();
        self.sync.paint_order.clear();
        self.sync.scroll_parent.clear();
        self.sync.owns.clear();
        self.sync.inert.clear();
        self.sync.last_nodes.clear();
        self.sync.playground_id = None;
        self.sync.last_playground = None;

        let (w, h) = self.engine.viewport();
        let viewport = Rect::new(0., 0., w as f64, h as f64);
        let mut geometries = HashMap::with_capacity(self.engine.layout.node_count());
        let mut paint_order = 0usize;
        let mut playground = None;
        if let Some(boxes) = &self.engine.boxes {
            #[allow(clippy::too_many_arguments)]
            fn walk_boxes(
                b: &BoxNode,
                clip: Rect,
                scroll: Option<u64>,
                path: &mut Vec<usize>,
                paint_order: &mut usize,
                geometries: &mut HashMap<u64, BoxGeometry>,
                playground: &mut Option<PlaygroundSurface>,
            ) {
                let local_clip = b.clip_bounds(clip);
                let scroll = if b.node.control.scroll_offset.is_some() {
                    Some(b.node.id)
                } else {
                    scroll
                };
                let visible = b.rect.intersect(local_clip);
                let rect = [b.rect.x0, b.rect.y0, b.rect.width(), b.rect.height()];
                let visible_rect = [
                    visible.x0,
                    visible.y0,
                    visible.width().max(0.),
                    visible.height().max(0.),
                ];
                if b.node.app_id.as_deref() == Some("playground-surface") && playground.is_none() {
                    *playground = Some(PlaygroundSurface {
                        node: b.node.id,
                        text: b.node.text_content(),
                        rect,
                        visible_rect,
                    });
                }
                let order = *paint_order;
                *paint_order += 1;
                geometries.insert(
                    b.node.id,
                    BoxGeometry {
                        paint_order: order,
                        rect,
                        visible_rect,
                        scroll_parent: scroll,
                        editing: b.node.editing.as_ref().map(|e| ProjectedEdit {
                            scroll_y: e.scroll_y,
                            anchor_utf16: e.anchor_utf16,
                            focus_utf16: e.focus_utf16,
                        }),
                        path: path.clone(),
                    },
                );
                for (slot, child) in b.children.iter().enumerate() {
                    path.push(slot);
                    walk_boxes(
                        child,
                        local_clip,
                        scroll,
                        path,
                        paint_order,
                        geometries,
                        playground,
                    );
                    path.pop();
                }
            }
            walk_boxes(
                boxes,
                viewport,
                None,
                &mut Vec::new(),
                &mut paint_order,
                &mut geometries,
                &mut playground,
            );
        }

        let snapshot = self.engine.runtime.shared_snapshot();
        struct VisibleEntry<'a> {
            node: &'a Snapshot,
            owner: Option<u64>,
            projected: bool,
        }
        let mut flat = Vec::with_capacity(geometries.len());
        fn walk_snapshot<'a>(
            node: &'a Snapshot,
            owner: Option<u64>,
            path: &mut Vec<usize>,
            geometries: &HashMap<u64, BoxGeometry>,
            snapshot_paths: &mut HashMap<u64, Vec<usize>>,
            by_app_id: &mut HashMap<String, u64>,
            flat: &mut Vec<VisibleEntry<'a>>,
        ) {
            if node.control.hidden {
                return;
            }
            snapshot_paths.insert(node.id, path.clone());
            if let Some(app_id) = node.app_id.as_deref() {
                by_app_id.entry(app_id.to_owned()).or_insert(node.id);
            }
            let role = semantic_role(node);
            let skip_group = role == "group"
                && semantic_label(node).is_empty()
                && !node.control.modal
                && !node.draggable
                && node.style.hover.is_none()
                && node.style.cursor == rustx_core::Cursor::Default;
            let projected = !skip_group && geometries.contains_key(&node.id);
            flat.push(VisibleEntry {
                node,
                owner,
                projected,
            });
            let next_owner = if role == "group" {
                owner
            } else {
                Some(node.id)
            };
            for (slot, child) in node.children.iter().enumerate() {
                path.push(slot);
                walk_snapshot(
                    child,
                    next_owner,
                    path,
                    geometries,
                    snapshot_paths,
                    by_app_id,
                    flat,
                );
                path.pop();
            }
        }
        walk_snapshot(
            &snapshot,
            None,
            &mut Vec::new(),
            &geometries,
            &mut self.sync.snapshot_paths,
            &mut self.sync.by_app_id,
            &mut flat,
        );

        let mut modal_node: Option<&Snapshot> = None;
        for entry in &flat {
            if entry.projected {
                self.sync.projected.insert(entry.node.id);
                if let Some(owner) = entry.owner {
                    self.sync
                        .owns
                        .entry(owner)
                        .or_default()
                        .push(format!("rustx-{}", entry.node.id));
                }
                if entry.node.control.modal {
                    modal_node = Some(entry.node);
                }
            }
        }
        let mut allowed = HashSet::new();
        if let Some(modal) = modal_node {
            fn collect_allowed(node: &Snapshot, allowed: &mut HashSet<u64>) {
                if node.control.hidden {
                    return;
                }
                allowed.insert(node.id);
                for child in &node.children {
                    collect_allowed(child, allowed);
                }
            }
            collect_allowed(modal, &mut allowed);
        }

        for (id, geom) in &geometries {
            self.sync.box_paths.insert(*id, geom.path.clone());
            self.sync.paint_order.insert(*id, geom.paint_order);
            self.sync.scroll_parent.insert(*id, geom.scroll_parent);
        }

        let mut nodes = Vec::with_capacity(self.sync.projected.len());
        for entry in flat {
            if !entry.projected {
                continue;
            }
            let id = entry.node.id;
            let geom = &geometries[&id];
            let inert = modal_node.is_some() && !allowed.contains(&id);
            if inert {
                self.sync.inert.insert(id);
            }
            let projected = build_projected_node(
                entry.node,
                &self.sync.by_app_id,
                geom.paint_order,
                geom.rect,
                geom.visible_rect,
                geom.scroll_parent,
                geom.editing.clone(),
                self.sync.owns.get(&id).cloned().unwrap_or_default(),
                inert,
            );
            self.sync.last_nodes.insert(id, projected.clone());
            nodes.push(projected);
        }
        let focused = self.engine.focused_node();
        let modal = modal_node.map(|n| n.id);
        self.sync.playground_id = playground.as_ref().map(|p| p.node);
        self.sync.last_playground = playground;
        self.sync.last_focused = focused;
        self.sync.last_modal = modal;
        self.sync.last_sequence = self.engine.frame_delta().sequence;
        self.sync.ready = true;
        let payload = SyncPayload {
            incremental: false,
            focused,
            modal,
            nodes: &nodes,
            playground: self.sync.last_playground.as_ref(),
            playground_changed: false,
        };
        payload.to_json()
    }
    pub fn inspect(&self) -> String {
        let mut nodes = vec![];
        fn walk(
            b: &rustx_engine::layout::BoxNode,
            nodes: &mut Vec<serde_json::Value>,
            clip: rustx_engine::vello::kurbo::Rect,
            scroll: Option<u64>,
        ) {
            let local_clip = b.clip_bounds(clip);
            let scroll = if b.node.control.scroll_offset.is_some() {
                Some(b.node.id)
            } else {
                scroll
            };
            let visible = b.rect.intersect(local_clip);
            nodes.push(serde_json::json!({
                "paint_order": nodes.len(),
                "source": b.node.source,
                "owner": b.node.owner,
                "component": b.node.component,
                "id": b.node.app_id,
                "node": b.node.id,
                "kind": format!("{:?}", b.node.kind),
                "role": b.node.role,
                "text": b.node.text_content(),
                "editing": b.node.editing,
                "rect": [b.rect.x0, b.rect.y0, b.rect.width(), b.rect.height()],
                "visible_rect": [
                    visible.x0, visible.y0, visible.width().max(0.), visible.height().max(0.),
                ],
                "scroll_parent": scroll,
                "position": b.node.position,
                "drawing_count": b.node.drawing.as_ref().map_or(0, |drawing| drawing.len()),
            }));
            for child in &b.children {
                walk(child, nodes, local_clip, scroll);
            }
        }
        let (w, h) = self.engine.viewport();
        if let Some(b) = &self.engine.boxes {
            walk(
                b,
                &mut nodes,
                rustx_engine::vello::kurbo::Rect::new(0., 0., w as f64, h as f64),
                None,
            );
        }
        // Semantic controls follow logical construction/Tab order, while their
        // transparent hit surfaces use the Rust paint order for overlap picking.
        fn logical(node: &rustx_core::Snapshot, order: &mut std::collections::HashMap<u64, usize>) {
            order.insert(node.id, order.len());
            for child in &node.children {
                logical(child, order);
            }
        }
        let mut order = std::collections::HashMap::new();
        logical(&self.engine.runtime.shared_snapshot(), &mut order);
        nodes.sort_by_key(|node| {
            order
                .get(&node["node"].as_u64().unwrap())
                .copied()
                .unwrap_or(0)
        });
        let text_cache = self.engine.text.cache_stats();
        let resources = self.engine.painter.resource_stats();
        let glyphs = self.cpu.glyph_stats();
        serde_json::json!({
            "owners": self.engine.runtime.ownership(),
            "nodes": nodes,
            "focused": self.engine.focused_node(),
            "service_pending": self.services.pending(),
            "services": self.services.capabilities(),
            "tasks": self.tasks.pending(),
            "counts": self.engine.runtime.counts(),
            "pending": self.http.pending(),
            "host": self.http.capabilities(),
            "queued_commands": self.http.queued(),
            "theme": format!("{:06x}", self.engine.layout.theme.background),
            "metrics": {
                "layout_nodes": self.engine.layout.node_count(),
                "layout_changed": self.engine.layout.changed,
                "shapes_visible": self.engine.painter.drawing_visible,
                "scene_painted": self.engine.painter.painted,
                "scene_reused": self.engine.painter.reused,
                "text_shapes": self.engine.text.shape_count,
                "text_cache_entries": text_cache.0,
                "text_cache_bytes": text_cache.1,
                "image_entries": resources.0,
                "image_bytes": resources.1,
                "scene_cache_entries": resources.2,
                "scene_cache_bytes": resources.3,
                "glyph_entries": glyphs.0,
                "glyph_bytes": glyphs.1,
                "cpu_visited": self.cpu.visited,
                "cpu_culled": self.cpu.culled,
            },
        })
        .to_string()
    }
    pub fn response(&mut self, id: u64, status: u16, body: Vec<u8>, error: &str, version: u32) {
        self.response_with_headers(id, status, body, vec![], error, version);
    }
    pub fn response_with_headers(
        &mut self,
        id: u64,
        status: u16,
        body: Vec<u8>,
        headers: Vec<(String, String)>,
        error: &str,
        version: u32,
    ) -> bool {
        let result = match error {
            "" => Ok(HttpResponse {
                status,
                body,
                headers,
            }),
            "cancelled" => Err(HostError::Cancelled),
            "timeout" => Err(HostError::Timeout),
            "too_large" => Err(HostError::TooLarge),
            "busy" => Err(HostError::Busy),
            e => Err(HostError::Transport(e.into())),
        };
        self.http.complete(version, id, result)
    }
}
#[cfg(target_arch = "wasm32")]
pub use web_sys::HtmlCanvasElement;
#[cfg(target_arch = "wasm32")]
pub mod gpu {
    use rustx_engine::{
        vello::{
            wgpu::{
                self, util::TextureBlitter, Device, Queue, Surface, SurfaceConfiguration, Texture,
                TextureFormat, TextureView,
            },
            AaConfig, AaSupport, RenderParams, Renderer, RendererOptions,
        },
        Engine,
    };

    fn create_target(width: u32, height: u32, device: &Device) -> (Texture, TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            format: TextureFormat::Rgba8Unorm,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    pub struct WebGpu {
        device: Device,
        queue: Queue,
        surface: Surface<'static>,
        config: SurfaceConfiguration,
        _target_texture: Texture,
        target_view: TextureView,
        blitter: TextureBlitter,
        renderer: Renderer,
    }
    impl WebGpu {
        pub async fn new(canvas: web_sys::HtmlCanvasElement) -> Result<Self, String> {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
                .map_err(|e| e.to_string())?;
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    compatible_surface: Some(&surface),
                    ..Default::default()
                })
                .await
                .ok_or_else(|| "No compatible WebGPU adapter".to_owned())?;
            let features = adapter.features()
                & (wgpu::Features::CLEAR_TEXTURE | wgpu::Features::PIPELINE_CACHE);
            let (device, queue) = adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        label: None,
                        required_features: features,
                        required_limits: wgpu::Limits::default(),
                        memory_hints: wgpu::MemoryHints::MemoryUsage,
                    },
                    None,
                )
                .await
                .map_err(|e| e.to_string())?;
            let capabilities = surface.get_capabilities(&adapter);
            let format = capabilities
                .formats
                .into_iter()
                .find(|it| matches!(it, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm))
                .ok_or_else(|| "Unsupported WebGPU surface format".to_owned())?;
            let config = SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: 1,
                height: 1,
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: 1,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
            };
            surface.configure(&device, &config);
            let (target_texture, target_view) = create_target(1, 1, &device);
            let blitter = TextureBlitter::new(&device, format);
            let renderer = Renderer::new(
                &device,
                RendererOptions {
                    antialiasing_support: AaSupport::area_only(),
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
            Ok(Self {
                device,
                queue,
                surface,
                config,
                _target_texture: target_texture,
                target_view,
                blitter,
                renderer,
            })
        }
        pub fn destroy(&self) {
            self.device.destroy();
        }
        pub fn draw(&mut self, e: &Engine, w: u32, h: u32) -> Result<(), String> {
            let w = w.max(1);
            let h = h.max(1);
            if self.config.width != w || self.config.height != h {
                let (texture, view) = create_target(w, h, &self.device);
                self._target_texture = texture;
                self.target_view = view;
                self.config.width = w;
                self.config.height = h;
                self.surface.configure(&self.device, &self.config);
            }
            let frame = match self.surface.get_current_texture() {
                Ok(f) => f,
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                    self.surface.configure(&self.device, &self.config);
                    self.surface
                        .get_current_texture()
                        .map_err(|e| e.to_string())?
                }
                Err(e) => return Err(e.to_string()),
            };
            self.renderer
                .render_to_texture(
                    &self.device,
                    &self.queue,
                    &e.scene,
                    &self.target_view,
                    &RenderParams {
                        base_color: rustx_engine::color(e.root_background()),
                        width: w,
                        height: h,
                        antialiasing_method: AaConfig::Area,
                    },
                )
                .map_err(|e| e.to_string())?;
            let mut enc = self.device.create_command_encoder(&Default::default());
            self.blitter.copy(
                &self.device,
                &mut enc,
                &self.target_view,
                &frame.texture.create_view(&Default::default()),
            );
            self.queue.submit([enc.finish()]);
            frame.present();
            Ok(())
        }
    }
}
