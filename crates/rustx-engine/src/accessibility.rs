//! Native semantic projection through AccessKit (Windows UI Automation and
//! macOS NSAccessibility). Actual assistive-technology tasks remain platform
//! acceptance gates; portable tree tests cannot certify a screen reader.
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod live_regions;

use crate::{layout::BoxNode, Engine};
use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler,
    Invalid, Live, Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection, Toggled,
    TreeId, TreeInfo, TreeUpdate,
};
use rustx_core::{Kind, Snapshot};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{mpsc, Arc, Mutex},
};
use unicode_segmentation::UnicodeSegmentation;
use winit::{
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::Window,
};

const ROOT: NodeId = NodeId(0);
const MAX_QUEUED_ACTIONS: usize = 128;
const TEXT_NODE_FLAG: u64 = 1 << 63;
fn text_id(owner: u64, line: usize) -> NodeId {
    NodeId(TEXT_NODE_FLAG | (owner << 10) | line as u64)
}
fn text_owner(id: NodeId) -> Option<u64> {
    (id.0 & TEXT_NODE_FLAG != 0).then_some((id.0 & !TEXT_NODE_FLAG) >> 10)
}
fn text_lines(value: &str) -> Vec<&str> {
    let mut lines: Vec<_> = value.split_inclusive('\n').collect();
    if value.is_empty() || value.ends_with('\n') {
        lines.push("");
    }
    lines
}

fn semantic_role(node: &Snapshot) -> &'static str {
    if node.control.selectable {
        "textbox"
    } else {
        node.role.unwrap_or(match node.kind {
            Kind::Button => "button",
            Kind::Input => "textbox",
            Kind::Text => "text",
            Kind::Image | Kind::Canvas => "img",
            _ => "group",
        })
    }
}

fn semantic_label(node: &Snapshot) -> Cow<'_, str> {
    if let Some(label) = node.label.as_deref() {
        Cow::Borrowed(label)
    } else if matches!(node.kind, Kind::Button | Kind::Text) {
        if node.children.is_empty() {
            Cow::Borrowed(node.control.value_text.as_deref().unwrap_or(&node.text))
        } else {
            Cow::Owned(node.text_content())
        }
    } else {
        Cow::Borrowed(&node.text)
    }
}

fn semantic_value(node: &Snapshot) -> &str {
    if node.control.password() {
        ""
    } else if node.kind == Kind::Input || node.control.editable || node.role == Some("slider") {
        &node.text
    } else {
        ""
    }
}

fn role(node: &Snapshot, role_name: &str) -> Role {
    if node.control.password() {
        return Role::PasswordInput;
    }
    match role_name {
        "button" => Role::Button,
        "link" => Role::Link,
        "textbox" if node.control.multiline => Role::MultilineTextInput,
        "textbox" => Role::TextInput,
        "checkbox" => Role::CheckBox,
        "radio" => Role::RadioButton,
        "radiogroup" => Role::RadioGroup,
        "switch" => Role::Switch,
        "slider" => Role::Slider,
        "combobox" if node.control.options.is_empty() => Role::EditableComboBox,
        "combobox" => Role::ComboBox,
        "option" => Role::ListBoxOption,
        "listbox" => Role::ListBox,
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "heading" => Role::Heading,
        "paragraph" => Role::Paragraph,
        "img" => Role::Image,
        "text" | "label" => Role::Label,
        "table" => Role::Table,
        "row" => Role::Row,
        "cell" => Role::Cell,
        "columnheader" => Role::ColumnHeader,
        "rowheader" => Role::RowHeader,
        "dialog" => Role::Dialog,
        "alertdialog" => Role::AlertDialog,
        "alert" => Role::Alert,
        "status" => Role::Status,
        "tooltip" => Role::Tooltip,
        "progressbar" => Role::ProgressIndicator,
        "tablist" => Role::TabList,
        "tab" => Role::Tab,
        "tabpanel" => Role::TabPanel,
        "menu" => Role::Menu,
        "menuitem" => Role::MenuItem,
        "navigation" => Role::Navigation,
        "form" => Role::Form,
        "separator" => Role::Splitter,
        "main" => Role::Main,
        "banner" => Role::Banner,
        "region" => Role::Region,
        "group" => Role::Group,
        _ => Role::GenericContainer,
    }
}

fn scaled_rect(rect: vello::kurbo::Rect, scale: f64) -> Rect {
    Rect {
        x0: rect.x0 * scale,
        y0: rect.y0 * scale,
        x1: rect.x1 * scale,
        y1: rect.y1 * scale,
    }
}

fn bounds(node: &BoxNode, scale: f64, out: &mut HashMap<u64, Rect>) {
    out.insert(node.node.id, scaled_rect(node.rect, scale));
    for child in &node.children {
        bounds(child, scale, out);
    }
}

fn find_visible_snapshot(node: &Snapshot, id: u64) -> Option<&Snapshot> {
    if node.control.hidden {
        return None;
    }
    if node.id == id {
        Some(node)
    } else {
        node.children
            .iter()
            .find_map(|child| find_visible_snapshot(child, id))
    }
}

fn snapshot_at_path<'a>(mut node: &'a Snapshot, path: &[usize]) -> Option<&'a Snapshot> {
    for &slot in path {
        node = node.children.get(slot)?;
    }
    Some(node)
}

fn box_at_path<'a>(mut node: &'a BoxNode, path: &[usize]) -> Option<&'a BoxNode> {
    for &slot in path {
        node = node.children.get(slot)?;
    }
    Some(node)
}

fn tree_info() -> TreeInfo {
    let mut tree = TreeInfo::new(ROOT);
    tree.toolkit_name = Some("RustX".into());
    tree.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
    tree
}

#[allow(clippy::too_many_arguments)]
fn build_node<'a>(
    node: &'a Snapshot,
    engine: &Engine,
    rect: Option<Rect>,
    resolve_id: &impl Fn(&str) -> Option<(&'a Snapshot, bool)>,
    record_dep: &mut impl FnMut(u64),
    nodes: &mut Vec<(NodeId, Node)>,
) {
    let role_name = semantic_role(node);
    let label = semantic_label(node);
    let value = semantic_value(node);
    let mut accessible = Node::new(role(node, role_name));
    if accessible.role() == Role::Label && !node.control.password() {
        // AccessKit derives a static text node's platform name from its value.
        accessible.set_value(label.as_ref().to_owned());
    }
    // Password text is never published to platform diagnostics or AT.
    if !node.control.password() && !value.is_empty() {
        accessible.set_value(value.to_owned());
    }
    if let Some(rect) = rect {
        accessible.set_bounds(rect);
    }
    if node.control.disabled {
        accessible.set_disabled();
    }
    if node.control.read_only {
        accessible.set_read_only();
    }
    if node.control.required {
        accessible.set_required();
    }
    if node.control.invalid {
        accessible.set_invalid(Invalid::True);
    }
    if node.control.modal {
        accessible.set_modal();
    }
    if let Some(selected) = node.control.selected {
        accessible.set_selected(selected);
    }
    if let Some(checked) = node.control.checked {
        accessible.set_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        });
    }
    if let Some(expanded) = node.control.expanded {
        accessible.set_expanded(expanded);
    }
    if let Some(level) = node.control.level {
        accessible.set_level(level.saturating_sub(1) as usize);
    }
    if let Some(language) = &node.control.lang {
        accessible.set_language(language.clone());
    }
    if let Some(direction) = node.control.direction.as_deref() {
        accessible.set_text_direction(if direction == "rtl" {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        });
    } else {
        match node.style.text_direction {
            rustx_core::TextDirection::Auto => {}
            rustx_core::TextDirection::LeftToRight => {
                accessible.set_text_direction(TextDirection::LeftToRight);
            }
            rustx_core::TextDirection::RightToLeft => {
                accessible.set_text_direction(TextDirection::RightToLeft);
            }
        }
    }
    if let Some(live) = &node.control.live {
        accessible.set_live(if live == "assertive" {
            Live::Assertive
        } else if live == "polite" {
            Live::Polite
        } else {
            Live::Off
        });
    }
    if let Some(min) = node.control.min {
        accessible.set_min_numeric_value(min);
    }
    if let Some(max) = node.control.max {
        accessible.set_max_numeric_value(max);
    }
    if let Some(step) = node.control.step {
        accessible.set_numeric_value_step(step);
    }
    let value_now = node.control.value_now.or_else(|| {
        matches!(role_name, "slider" | "progressbar").then(|| {
            node.text
                .trim_end_matches('%')
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        })?
    });
    if let Some(value_now) = value_now {
        accessible.set_numeric_value(value_now);
    }
    if let Some(url) = &node.control.href {
        accessible.set_url(url.clone());
    }
    if let Some(app_id) = &node.app_id {
        accessible.set_author_id(app_id.clone());
        accessible.set_html_id(app_id.clone());
    }
    let mut labels: Vec<String> = Vec::new();
    let mut label_outside_content = false;
    let mut descriptions: Vec<String> = Vec::new();
    for (relation, relation_value) in [
        (0, &node.control.labelled_by),
        (1, &node.control.described_by),
        (2, &node.control.controls),
    ] {
        if let Some(relation_value) = relation_value {
            for (target, projected) in relation_value
                .split_whitespace()
                .filter_map(resolve_id)
                .filter(|(target, _)| target.id != node.id)
            {
                let id = NodeId(target.id);
                match relation {
                    0 => {
                        record_dep(target.id);
                        if projected {
                            accessible.push_labelled_by(id);
                        }
                        let target_label = semantic_label(target);
                        let trimmed = target_label.trim();
                        if !trimmed.is_empty() {
                            labels.push(trimmed.to_owned());
                            label_outside_content |= !projected;
                        }
                    }
                    1 => {
                        record_dep(target.id);
                        if projected {
                            accessible.push_described_by(id);
                        }
                        let target_role = semantic_role(target);
                        if !target.control.editable
                            && !target.control.password()
                            && !matches!(target_role, "textbox" | "combobox")
                        {
                            let target_label = semantic_label(target);
                            let trimmed = target_label.trim();
                            if !trimmed.is_empty() {
                                descriptions.push(trimmed.to_owned());
                            }
                        }
                    }
                    _ if projected => accessible.push_controlled(id),
                    _ => {}
                }
            }
        }
    }
    if accessible.role() != Role::Label {
        // Preserve referenced text even if the active dialog hides its
        // source. AccessKit gives a direct label precedence over relations.
        if label_outside_content {
            accessible.set_label(labels.join(" "));
        } else if labels.is_empty() && !label.is_empty() {
            accessible.set_label(label.into_owned());
        }
    }
    // The native description is read independently of the relation IDs.
    if !descriptions.is_empty() {
        accessible.set_description(descriptions.join(" "));
    }
    if let Some((position, _)) = node.position {
        let index = position.saturating_sub(1);
        if role_name == "row" {
            accessible.set_row_index(index);
        } else {
            accessible.set_position_in_set(index);
        }
    }
    if let Some(count) = node.control.row_count {
        accessible.set_row_count(count);
    }
    if let Some(total) = node
        .children
        .iter()
        .filter_map(|c| c.position.map(|(_, total)| total))
        .max()
    {
        accessible.set_size_of_set(total);
    }
    if !node.control.disabled {
        if node.focusable() {
            accessible.add_action(Action::Focus);
            accessible.add_action(Action::ScrollIntoView);
        }
        if matches!(
            role_name,
            "button" | "link" | "checkbox" | "switch" | "radio" | "tab" | "menuitem" | "option"
        ) {
            accessible.add_action(Action::Click);
        }
        if matches!(role_name, "textbox" | "combobox" | "slider") && !node.control.read_only {
            accessible.add_action(Action::SetValue);
        }
        if role_name == "slider" {
            accessible.add_action(Action::Increment);
            accessible.add_action(Action::Decrement);
        }
        if node.control.expanded.is_some() {
            accessible.add_action(Action::Expand);
            accessible.add_action(Action::Collapse);
        }
    }
    let mut children = node
        .children
        .iter()
        .filter(|c| !c.control.hidden)
        .map(|c| NodeId(c.id))
        .collect::<Vec<_>>();
    if let Some(editor) = engine
        .runtime
        .editor(node.id)
        .filter(|editor| !editor.is_password())
    {
        let value = editor.value();
        let lines = text_lines(&value);
        // Stable synthetic IDs reserve ten bits for line identities. Very
        // long documents keep ValuePattern without claiming TextPattern.
        if lines.len() <= 1024
            && lines
                .iter()
                .all(|line| line.graphemes(true).all(|g| g.len() <= u8::MAX as usize))
        {
            let mut offset = 0;
            let selection = editor.selection();
            let mut anchor = None;
            let mut focus = None;
            for (index, line) in lines.iter().enumerate() {
                let run_id = text_id(node.id, index);
                let mut run = Node::new(Role::TextRun);
                run.set_value(line.to_string());
                run.set_character_lengths(
                    line.graphemes(true)
                        .map(|g| g.len() as u8)
                        .collect::<Vec<_>>(),
                );
                let position = |byte: usize| TextPosition {
                    node: run_id,
                    character_index: line[..byte - offset].graphemes(true).count(),
                };
                let within = |byte: usize| {
                    byte >= offset
                        && (byte < offset + line.len()
                            || index + 1 == lines.len() && byte == offset + line.len())
                };
                if anchor.is_none() && within(selection.anchor) {
                    anchor = Some(position(selection.anchor));
                }
                if focus.is_none() && within(selection.focus) {
                    focus = Some(position(selection.focus));
                }
                offset += line.len();
                children.push(run_id);
                nodes.push((run_id, run));
            }
            if let (Some(anchor), Some(focus)) = (anchor, focus) {
                accessible.set_text_selection(TextSelection { anchor, focus });
            }
            if !node.control.disabled {
                accessible.add_action(Action::SetTextSelection);
                if !node.control.read_only {
                    accessible.add_action(Action::ReplaceSelectedText);
                }
            }
        }
    }
    accessible.set_children(children);
    nodes.push((NodeId(node.id), accessible));
}

/// Convert one committed snapshot and Rust layout into an atomic AccessKit
/// update. All geometry is in physical pixels relative to the native client area.
pub fn project(engine: &Engine, scale: f64) -> TreeUpdate {
    let snapshot = engine.runtime.shared_snapshot();
    // The same modal that owns keyboard focus owns native accessibility
    // navigation. Its coordinates remain relative to the window.
    let content = engine
        .modal
        .and_then(|id| find_visible_snapshot(&snapshot, id))
        .unwrap_or(&snapshot);
    let capacity = engine.layout.node_count();
    let mut rects = HashMap::with_capacity(capacity);
    if let Some(boxes) = &engine.boxes {
        bounds(boxes, scale, &mut rects);
    }
    let mut ids = HashMap::new();
    type SnapshotIds<'a> = HashMap<&'a str, (&'a Snapshot, bool)>;
    fn index<'a>(node: &'a Snapshot, content_id: u64, projected: bool, ids: &mut SnapshotIds<'a>) {
        if node.control.hidden {
            return;
        }
        let projected = projected || node.id == content_id;
        if let Some(id) = node.app_id.as_deref() {
            ids.insert(id, (node, projected));
        }
        for child in &node.children {
            index(child, content_id, projected, ids);
        }
    }
    index(&snapshot, content.id, false, &mut ids);
    let mut nodes = Vec::with_capacity(capacity + 1);
    let wanted_focus = engine.focused_node();
    let mut focus_valid = false;
    fn walk<'a>(
        node: &'a Snapshot,
        engine: &Engine,
        rects: &HashMap<u64, Rect>,
        ids: &SnapshotIds<'a>,
        wanted_focus: Option<u64>,
        focus_valid: &mut bool,
        nodes: &mut Vec<(NodeId, Node)>,
    ) {
        if node.control.hidden {
            return;
        }
        if wanted_focus == Some(node.id) {
            *focus_valid = true;
        }
        let resolve = |id: &str| ids.get(id).copied();
        let mut ignore_dep = |_| {};
        build_node(
            node,
            engine,
            rects.get(&node.id).copied(),
            &resolve,
            &mut ignore_dep,
            nodes,
        );
        for child in &node.children {
            walk(child, engine, rects, ids, wanted_focus, focus_valid, nodes);
        }
    }
    walk(
        content,
        engine,
        &rects,
        &ids,
        wanted_focus,
        &mut focus_valid,
        &mut nodes,
    );
    let mut window = Node::new(Role::Window);
    window.set_label("RustX");
    if !content.control.hidden {
        window.set_children(vec![NodeId(content.id)]);
    }
    nodes.push((ROOT, window));
    let focus = wanted_focus
        .filter(|_| focus_valid)
        .map(NodeId)
        .unwrap_or(ROOT);
    TreeUpdate {
        nodes,
        tree: Some(tree_info()),
        tree_id: TreeId::ROOT,
        focus,
    }
}

/// Retained AccessKit projector that emits minimal incremental `TreeUpdate`s on
/// content-only frames while falling back to a full projection on structural,
/// modal, scroll, or scale changes.
pub struct AccessibilityProjector {
    last_sequence: u64,
    scale: f64,
    nodes: HashMap<NodeId, Node>,
    snapshot_paths: HashMap<u64, Vec<usize>>,
    box_paths: HashMap<u64, Vec<usize>>,
    app_id_paths: HashMap<String, (Vec<usize>, bool)>,
    dependents: HashMap<u64, Vec<u64>>,
    projected_ids: HashSet<u64>,
    live_inherited: HashMap<u64, Live>,
    focus: NodeId,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    live_regions: live_regions::LiveRegions,
}

impl Default for AccessibilityProjector {
    fn default() -> Self {
        Self {
            last_sequence: 0,
            scale: 0.,
            nodes: HashMap::new(),
            snapshot_paths: HashMap::new(),
            box_paths: HashMap::new(),
            app_id_paths: HashMap::new(),
            dependents: HashMap::new(),
            projected_ids: HashSet::new(),
            live_inherited: HashMap::new(),
            focus: ROOT,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            live_regions: live_regions::LiveRegions::default(),
        }
    }
}

impl AccessibilityProjector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Materialize the full retained tree for parity checks or activation.
    pub fn retained_tree(&self) -> Option<TreeUpdate> {
        if self.nodes.is_empty() {
            return None;
        }
        Some(TreeUpdate {
            nodes: self
                .nodes
                .iter()
                .map(|(id, node)| (*id, node.clone()))
                .collect(),
            tree: Some(tree_info()),
            tree_id: TreeId::ROOT,
            focus: self.focus,
        })
    }

    pub fn update(&mut self, engine: &Engine, scale: f64) -> TreeUpdate {
        let delta = engine.frame_delta();
        if !self.nodes.is_empty()
            && delta.sequence != 0
            && delta.sequence == self.last_sequence.wrapping_add(1)
            && !delta.full
            && self.scale == scale
        {
            if let Some(incremental) = self.update_incremental(engine, scale) {
                return incremental;
            }
        }
        self.update_full(engine, scale)
    }

    fn update_incremental(&mut self, engine: &Engine, scale: f64) -> Option<TreeUpdate> {
        let delta = engine.frame_delta();
        let snapshot = engine.runtime.shared_snapshot();
        let boxes = engine.boxes.as_ref()?;
        let mut dirty = Vec::with_capacity(delta.changed_nodes.len() + delta.changed_rects.len());
        let mut push_dirty = |id: u64| {
            if self.projected_ids.contains(&id) && !dirty.contains(&id) {
                dirty.push(id);
            }
        };
        for &id in &delta.changed_nodes {
            push_dirty(id);
        }
        for &id in &delta.changed_nodes {
            if let Some(deps) = self.dependents.get(&id) {
                for &dep in deps {
                    push_dirty(dep);
                }
            }
        }
        for &id in &delta.changed_rects {
            push_dirty(id);
        }
        let mut updated = Vec::new();
        let mut scratch = Vec::new();
        let resolve = |id: &str| {
            let (path, projected) = self.app_id_paths.get(id)?;
            Some((snapshot_at_path(&snapshot, path)?, *projected))
        };
        for id in dirty {
            let path = self.snapshot_paths.get(&id)?;
            let node = snapshot_at_path(&snapshot, path)?;
            if node.id != id || node.control.hidden {
                return None;
            }
            let rect = self.box_paths.get(&id).and_then(|box_path| {
                box_at_path(boxes, box_path)
                    .filter(|b| b.node.id == id)
                    .map(|b| scaled_rect(b.rect, scale))
            });
            scratch.clear();
            let mut ignore_dep = |_| {};
            build_node(node, engine, rect, &resolve, &mut ignore_dep, &mut scratch);
            // If an editor's line count changed unexpectedly, rebuild fully so
            // removed synthetic TextRun nodes are cleaned up cleanly.
            if scratch.len() > 1 {
                let old_runs = self.nodes.get(&NodeId(id)).map_or(0, |old| {
                    old.children()
                        .iter()
                        .filter(|child| text_owner(**child) == Some(id))
                        .count()
                });
                if old_runs + 1 != scratch.len() {
                    return None;
                }
            }
            for (nid, mut acc) in scratch.drain(..) {
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                if nid == NodeId(id) {
                    let inherited = self.live_inherited.get(&id).copied().unwrap_or(Live::Off);
                    if inherited != Live::Off
                        || matches!(acc.live(), Some(Live::Polite | Live::Assertive))
                        || self.live_regions.has_tracked()
                    {
                        self.live_regions.update_node(
                            nid,
                            &mut acc,
                            inherited,
                            engine.modal_openers.len(),
                            |target_id| {
                                self.nodes.get(&target_id).and_then(|n| {
                                    if n.role() == Role::Label {
                                        n.value().map(str::to_owned)
                                    } else {
                                        n.label().map(str::to_owned)
                                    }
                                })
                            },
                        );
                    }
                }
                if self.nodes.get(&nid) != Some(&acc) {
                    self.nodes.insert(nid, acc.clone());
                    updated.push((nid, acc));
                }
            }
        }
        let focus = engine
            .focused_node()
            .map(NodeId)
            .filter(|id| self.nodes.contains_key(id))
            .unwrap_or(ROOT);
        self.focus = focus;
        self.last_sequence = delta.sequence;
        Some(TreeUpdate {
            nodes: updated,
            tree: None,
            tree_id: TreeId::ROOT,
            focus,
        })
    }

    fn update_full(&mut self, engine: &Engine, scale: f64) -> TreeUpdate {
        let snapshot = engine.runtime.shared_snapshot();
        let content = engine
            .modal
            .and_then(|id| find_visible_snapshot(&snapshot, id))
            .unwrap_or(&snapshot);
        self.snapshot_paths.clear();
        self.box_paths.clear();
        self.app_id_paths.clear();
        self.dependents.clear();
        self.projected_ids.clear();
        self.live_inherited.clear();
        self.nodes.clear();

        let capacity = engine.layout.node_count();
        let mut rects = HashMap::with_capacity(capacity);
        if let Some(boxes) = &engine.boxes {
            fn index_boxes(
                b: &BoxNode,
                scale: f64,
                path: &mut Vec<usize>,
                rects: &mut HashMap<u64, Rect>,
                box_paths: &mut HashMap<u64, Vec<usize>>,
            ) {
                rects.insert(b.node.id, scaled_rect(b.rect, scale));
                box_paths.insert(b.node.id, path.clone());
                for (slot, child) in b.children.iter().enumerate() {
                    path.push(slot);
                    index_boxes(child, scale, path, rects, box_paths);
                    path.pop();
                }
            }
            index_boxes(
                boxes,
                scale,
                &mut Vec::new(),
                &mut rects,
                &mut self.box_paths,
            );
        }

        type SnapshotIds<'a> = HashMap<&'a str, (&'a Snapshot, bool)>;
        let mut ids: SnapshotIds<'_> = HashMap::new();
        fn index_snapshot<'a>(
            node: &'a Snapshot,
            content_id: u64,
            projected: bool,
            path: &mut Vec<usize>,
            ids: &mut SnapshotIds<'a>,
            snapshot_paths: &mut HashMap<u64, Vec<usize>>,
            app_id_paths: &mut HashMap<String, (Vec<usize>, bool)>,
            projected_ids: &mut HashSet<u64>,
        ) {
            if node.control.hidden {
                return;
            }
            let projected = projected || node.id == content_id;
            snapshot_paths.insert(node.id, path.clone());
            if projected {
                projected_ids.insert(node.id);
            }
            if let Some(id) = node.app_id.as_deref() {
                ids.insert(id, (node, projected));
                app_id_paths.insert(id.to_owned(), (path.clone(), projected));
            }
            for (slot, child) in node.children.iter().enumerate() {
                path.push(slot);
                index_snapshot(
                    child,
                    content_id,
                    projected,
                    path,
                    ids,
                    snapshot_paths,
                    app_id_paths,
                    projected_ids,
                );
                path.pop();
            }
        }
        index_snapshot(
            &snapshot,
            content.id,
            false,
            &mut Vec::new(),
            &mut ids,
            &mut self.snapshot_paths,
            &mut self.app_id_paths,
            &mut self.projected_ids,
        );

        let mut nodes = Vec::with_capacity(capacity + 1);
        let wanted_focus = engine.focused_node();
        let mut focus_valid = false;
        #[allow(clippy::too_many_arguments)]
        fn walk<'a>(
            node: &'a Snapshot,
            engine: &Engine,
            rects: &HashMap<u64, Rect>,
            ids: &SnapshotIds<'a>,
            inherited_live: Live,
            wanted_focus: Option<u64>,
            focus_valid: &mut bool,
            dependents: &mut HashMap<u64, Vec<u64>>,
            live_inherited: &mut HashMap<u64, Live>,
            nodes: &mut Vec<(NodeId, Node)>,
        ) {
            if node.control.hidden {
                return;
            }
            if wanted_focus == Some(node.id) {
                *focus_valid = true;
            }
            if inherited_live != Live::Off {
                live_inherited.insert(node.id, inherited_live);
            }
            let own_live = match node.control.live.as_deref() {
                Some("assertive") => Live::Assertive,
                Some("polite") => Live::Polite,
                Some(_) => Live::Off,
                None => inherited_live,
            };
            let resolve = |id: &str| ids.get(id).copied();
            let owner = node.id;
            let mut record_dep = |target: u64| {
                let list = dependents.entry(target).or_default();
                if !list.contains(&owner) {
                    list.push(owner);
                }
            };
            build_node(
                node,
                engine,
                rects.get(&node.id).copied(),
                &resolve,
                &mut record_dep,
                nodes,
            );
            for child in &node.children {
                walk(
                    child,
                    engine,
                    rects,
                    ids,
                    own_live,
                    wanted_focus,
                    focus_valid,
                    dependents,
                    live_inherited,
                    nodes,
                );
            }
        }
        walk(
            content,
            engine,
            &rects,
            &ids,
            Live::Off,
            wanted_focus,
            &mut focus_valid,
            &mut self.dependents,
            &mut self.live_inherited,
            &mut nodes,
        );
        let mut window = Node::new(Role::Window);
        window.set_label("RustX");
        if !content.control.hidden {
            window.set_children(vec![NodeId(content.id)]);
        }
        nodes.push((ROOT, window));
        let focus = wanted_focus
            .filter(|_| focus_valid)
            .map(NodeId)
            .unwrap_or(ROOT);
        let mut update = TreeUpdate {
            nodes,
            tree: Some(tree_info()),
            tree_id: TreeId::ROOT,
            focus,
        };
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.live_regions
            .update(&mut update, engine.modal_openers.len());
        self.nodes.reserve(update.nodes.len());
        for (id, node) in &update.nodes {
            self.nodes.insert(*id, node.clone());
        }
        self.scale = scale;
        self.focus = focus;
        self.last_sequence = engine.frame_delta().sequence;
        update
    }
}

/// Revalidate every platform request against the current committed tree. Stale,
/// hidden, disabled and read-only nodes cannot be activated by a queued action.
pub fn dispatch_action(engine: &mut Engine, request: ActionRequest) -> bool {
    if request.target_tree != TreeId::ROOT {
        return false;
    }
    let snapshot = engine.runtime.shared_snapshot();
    fn find(n: &rustx_core::Snapshot, id: u64) -> Option<&rustx_core::Snapshot> {
        if n.control.hidden || n.control.disabled {
            return None;
        }
        if n.id == id {
            Some(n)
        } else {
            n.children.iter().find_map(|c| find(c, id))
        }
    }
    let id = request.target_node.0;
    let Some(node) = find(&snapshot, id) else {
        return false;
    };
    fn modal(node: &rustx_core::Snapshot) -> Option<&rustx_core::Snapshot> {
        if node.control.hidden {
            return None;
        }
        node.children
            .iter()
            .rev()
            .find_map(modal)
            .or_else(|| node.control.modal.then_some(node))
    }
    if modal(&snapshot).is_some_and(|modal| find(modal, id).is_none()) {
        return false;
    }
    match request.action {
        Action::Focus | Action::ScrollIntoView if node.focusable() => {
            engine.focus_node(id);
            engine.focused_node() == Some(id)
        }
        Action::Click
            if matches!(node.kind, Kind::Button)
                || matches!(node.role, Some("radio" | "tab" | "menuitem" | "option")) =>
        {
            engine.runtime.click(id, 0., 0.)
        }
        Action::SetValue
            if !node.control.read_only
                && (node.kind == Kind::Input || node.role == Some("slider")) =>
        {
            let value = match request.data {
                Some(ActionData::Value(value)) => value.to_string(),
                Some(ActionData::NumericValue(value)) if value.is_finite() => value.to_string(),
                _ => return false,
            };
            engine.runtime.input(id, value, false)
        }
        Action::ReplaceSelectedText if node.kind == Kind::Input && !node.control.read_only => {
            let (Some(editor), Some(ActionData::Value(value))) =
                (engine.runtime.editor(id), request.data)
            else {
                return false;
            };
            if editor.insert(&value).is_err() {
                return false;
            }
            engine.runtime.invalidate_model();
            engine.runtime.input(id, editor.value(), false)
        }
        Action::SetTextSelection if node.kind == Kind::Input || node.control.selectable => {
            let (Some(editor), Some(ActionData::SetTextSelection(selection))) =
                (engine.runtime.editor(id), request.data)
            else {
                return false;
            };
            if editor.is_password() {
                return false;
            }
            let value = editor.value();
            let lines = text_lines(&value);
            let byte = |position: TextPosition| -> Option<usize> {
                if text_owner(position.node) != Some(id) {
                    return None;
                }
                let line_index = (position.node.0 & 1023) as usize;
                let line = lines.get(line_index)?;
                let local = if position.character_index == line.graphemes(true).count() {
                    line.len()
                } else {
                    line.grapheme_indices(true).nth(position.character_index)?.0
                };
                Some(
                    lines[..line_index]
                        .iter()
                        .map(|line| line.len())
                        .sum::<usize>()
                        + local,
                )
            };
            let (Some(anchor), Some(focus)) = (byte(selection.anchor), byte(selection.focus))
            else {
                return false;
            };
            if editor.select(anchor, focus).is_err() {
                return false;
            }
            engine.runtime.invalidate_model();
            true
        }
        Action::Increment | Action::Decrement
            if node.role == Some("slider") && !node.control.read_only =>
        {
            let step = node.control.step.unwrap_or(1.);
            let current = node.text.parse::<f64>().unwrap_or(0.);
            let value = (current
                + if request.action == Action::Increment {
                    step
                } else {
                    -step
                })
            .clamp(
                node.control.min.unwrap_or(0.),
                node.control.max.unwrap_or(100.),
            );
            engine.runtime.input(id, value.to_string(), false)
        }
        Action::Expand | Action::Collapse if node.control.expanded.is_some() => {
            let expand = request.action == Action::Expand;
            if node.control.expanded == Some(expand) {
                true
            } else {
                engine.runtime.click(id, 0., 0.)
            }
        }
        _ => false,
    }
}

struct RetainedTree {
    ready: bool,
    nodes: HashMap<NodeId, Node>,
    focus: NodeId,
}

impl Default for RetainedTree {
    fn default() -> Self {
        Self {
            ready: false,
            nodes: HashMap::new(),
            focus: ROOT,
        }
    }
}

impl RetainedTree {
    fn apply(&mut self, update: &TreeUpdate) {
        if update.tree.is_some() {
            self.nodes.clear();
            self.nodes.reserve(update.nodes.len());
            self.ready = true;
        }
        for (id, node) in &update.nodes {
            self.nodes.insert(*id, node.clone());
        }
        self.focus = update.focus;
    }

    fn to_tree_update(&self) -> Option<TreeUpdate> {
        if !self.ready {
            return None;
        }
        Some(TreeUpdate {
            nodes: self
                .nodes
                .iter()
                .map(|(id, node)| (*id, node.clone()))
                .collect(),
            tree: Some(tree_info()),
            tree_id: TreeId::ROOT,
            focus: self.focus,
        })
    }
}

type LatestTree = Arc<Mutex<RetainedTree>>;

struct Activation {
    latest: LatestTree,
    proxy: EventLoopProxy<()>,
}
impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self.proxy.send_event(());
        self.latest.lock().ok()?.to_tree_update()
    }
}
struct Actions {
    sender: mpsc::SyncSender<ActionRequest>,
    proxy: EventLoopProxy<()>,
}
impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        // The platform callback may run off-thread. Never block UI Automation
        // on the Rust UI owner and never accumulate an unbounded action queue.
        if self.sender.try_send(request).is_ok() {
            let _ = self.proxy.send_event(());
        }
    }
}
struct Deactivation;
impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}

pub struct NativeAccessibility {
    adapter: accesskit_winit::Adapter,
    latest: LatestTree,
    projector: AccessibilityProjector,
    last_sent_focus: NodeId,
    receiver: mpsc::Receiver<ActionRequest>,
    scale: f64,
}
impl NativeAccessibility {
    /// The window must still be invisible, as required by AccessKit/winit.
    pub fn new(events: &ActiveEventLoop, window: &Window, proxy: EventLoopProxy<()>) -> Self {
        let latest = Arc::new(Mutex::new(RetainedTree::default()));
        let (sender, receiver) = mpsc::sync_channel(MAX_QUEUED_ACTIONS);
        let adapter = accesskit_winit::Adapter::with_direct_handlers(
            events,
            window,
            Activation {
                latest: latest.clone(),
                proxy: proxy.clone(),
            },
            Actions { sender, proxy },
            Deactivation,
        );
        Self {
            adapter,
            latest,
            projector: AccessibilityProjector::new(),
            last_sent_focus: ROOT,
            receiver,
            scale: window.scale_factor(),
        }
    }
    pub fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        self.scale = window.scale_factor();
        self.adapter.process_event(window, event);
    }
    pub fn update(&mut self, engine: &Engine) {
        // Host layout is in logical pixels; AccessKit native coordinates follow
        // the platform's client-space coordinates (physical pixels on Windows).
        self.update_at_scale(engine, self.scale);
    }
    pub fn update_at_scale(&mut self, engine: &Engine, scale: f64) {
        let update = self.projector.update(engine, scale);
        // Keep the activation snapshot current in O(changed) time without a full
        // copy on every frame when no accessibility client is listening.
        if let Ok(mut latest) = self.latest.lock() {
            latest.apply(&update);
        }
        if update.tree.is_some() || !update.nodes.is_empty() || update.focus != self.last_sent_focus
        {
            self.last_sent_focus = update.focus;
            self.adapter.update_if_active(|| update.clone());
        }
    }
    pub fn dispatch_actions(&mut self, engine: &mut Engine) -> bool {
        let mut changed = false;
        for request in self.receiver.try_iter() {
            changed |= dispatch_action(engine, request);
        }
        if changed {
            engine.invalidate();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_core::{dialog, dynamic, Node as ViewNode, OverlayState, Widget};

    #[test]
    fn native_tree_follows_stacked_dialogs_and_preserves_referenced_text() {
        let mut engine = Engine::new(|scope| {
            let outer = OverlayState::new(&scope);
            let inner = OverlayState::new(&scope);
            let open_outer = outer.clone();
            let open_inner = inner.clone();
            ViewNode::widget(Widget::Column).children(vec![
                ViewNode::text("Account").id("outside-label"),
                ViewNode::text("Use the account email.").id("outside-help"),
                ViewNode::widget(Widget::Button)
                    .id("open-outer")
                    .on_click(move |_| open_outer.show()),
                dialog(
                    outer,
                    "Review",
                    ViewNode::widget(Widget::Column).children(vec![
                        ViewNode::text("Email").id("inside-label"),
                        ViewNode::widget(Widget::TextInput)
                            .id("field")
                            .labelled_by("outside-label inside-label")
                            .described_by("outside-help"),
                        ViewNode::widget(Widget::Button)
                            .id("open-inner")
                            .on_click(move |_| open_inner.show()),
                        dialog(
                            inner,
                            "Confirm",
                            ViewNode::widget(Widget::Button).id("confirm"),
                        ),
                    ]),
                ),
            ])
        });
        let focused = |update: &TreeUpdate, id: &str| {
            let node = update.nodes.iter().find(|(id, _)| *id == update.focus);
            assert_eq!(node.and_then(|(_, node)| node.author_id()), Some(id));
        };
        let has_node = |update: &TreeUpdate, id: &str| {
            update
                .nodes
                .iter()
                .any(|(_, node)| node.author_id() == Some(id))
        };

        engine.frame(640., 480., 1.);
        let open_outer = engine.runtime.snapshot().find("open-outer").unwrap().id;
        engine.focus_node(open_outer);
        assert!(engine.key("Enter", false, false, false, false));
        engine.frame(640., 480., 1.);
        let outer = project(&engine, 1.);
        focused(&outer, "field");
        assert!(!has_node(&outer, "open-outer"));
        let (_, field) = outer
            .nodes
            .iter()
            .find(|(_, n)| n.author_id() == Some("field"))
            .unwrap();
        assert_eq!(field.label(), Some("Account Email"));
        assert_eq!(field.description(), Some("Use the account email."));
        assert!(field.described_by().is_empty());

        let open_inner = engine.runtime.snapshot().find("open-inner").unwrap().id;
        engine.focus_node(open_inner);
        assert!(engine.key("Enter", false, false, false, false));
        engine.frame(640., 480., 1.);
        let inner = project(&engine, 1.);
        focused(&inner, "confirm");
        assert!(!has_node(&inner, "field"));

        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(640., 480., 1.);
        let restored_outer = project(&engine, 1.);
        focused(&restored_outer, "open-inner");
        assert!(has_node(&restored_outer, "field"));
        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(640., 480., 1.);
        focused(&project(&engine, 1.), "open-outer");
    }

    #[test]
    fn native_names_and_descriptions_follow_visible_form_relationships() {
        let mut engine = Engine::new(|scope| {
            let error = scope.signal(true);
            let clear_error = error.clone();
            ViewNode::widget(Widget::Column).children(vec![
                ViewNode::widget(Widget::Label).id("name").value("Name"),
                ViewNode::widget(Widget::TextInput)
                    .id("field")
                    .value("Ada")
                    .labelled_by("name")
                    .described_by("help error suppressed other-field missing"),
                ViewNode::text("Use your full name.").id("help"),
                dynamic(move || {
                    ViewNode::text(if error.get() { "Name is required." } else { "" }).id("error")
                }),
                ViewNode::widget(Widget::Column)
                    .hidden(true)
                    .children(vec![ViewNode::text("Hidden").id("suppressed")]),
                ViewNode::widget(Widget::TextInput)
                    .id("other-field")
                    .value("Private draft"),
                ViewNode::widget(Widget::Button)
                    .id("clear")
                    .on_click(move |_| {
                        let _ = clear_error.set(false);
                    }),
            ])
        });
        engine.frame(640., 480., 1.);
        let snapshot = engine.runtime.snapshot();
        let field = NodeId(snapshot.find("field").unwrap().id);
        let label = NodeId(snapshot.find("name").unwrap().id);
        let clear = snapshot.find("clear").unwrap().id;
        let native_field = |engine: &Engine| {
            project(engine, 1.)
                .nodes
                .into_iter()
                .find_map(|(id, node)| (id == field).then_some(node))
                .unwrap()
        };

        let native = native_field(&engine);
        assert_eq!(native.label(), None);
        assert_eq!(native.labelled_by(), &[label]);
        assert_eq!(native.value(), Some("Ada"));
        assert_eq!(
            native.description(),
            Some("Use your full name. Name is required.")
        );

        assert!(engine.runtime.click(clear, 0., 0.));
        engine.frame(640., 480., 1.);
        assert_eq!(
            native_field(&engine).description(),
            Some("Use your full name.")
        );
    }

    #[test]
    fn incremental_projector_matches_full_projection_across_content_relation_and_modal_updates() {
        let mut engine = Engine::new(|scope| {
            let status = scope.signal("Ready".to_owned());
            let help = scope.signal("Initial help".to_owned());
            let modal = OverlayState::new(&scope);
            let next_status = status.clone();
            let next_help = help.clone();
            let open_modal = modal.clone();
            ViewNode::widget(Widget::Column).children(vec![
                ViewNode::widget(Widget::Label)
                    .id("field-label")
                    .value("Name"),
                ViewNode::widget(Widget::TextInput)
                    .id("field")
                    .value("Ada")
                    .labelled_by("field-label")
                    .described_by("help"),
                ViewNode::text("").id("help").children(vec![dynamic({
                    let help = help.clone();
                    move || ViewNode::text(help.get())
                })]),
                ViewNode::text("")
                    .id("status")
                    .role("status")
                    .live("polite")
                    .children(vec![dynamic({
                        let status = status.clone();
                        move || ViewNode::text(status.get())
                    })]),
                ViewNode::widget(Widget::Button)
                    .id("bump-status")
                    .on_click(move |_| {
                        let _ = next_status.set("Saved".to_owned());
                    }),
                ViewNode::widget(Widget::Button)
                    .id("bump-help")
                    .on_click(move |_| {
                        let _ = next_help.set("Updated help".to_owned());
                    }),
                ViewNode::widget(Widget::Button)
                    .id("open-modal")
                    .on_click(move |_| open_modal.show()),
                dialog(
                    modal,
                    "Confirm",
                    ViewNode::widget(Widget::Button).id("modal-ok"),
                ),
            ])
        });
        let assert_matches = |projector: &AccessibilityProjector, engine: &Engine, scale: f64| {
            let retained = projector.retained_tree().unwrap();
            let full = project(engine, scale);
            assert_eq!(retained.focus, full.focus);
            let a: HashMap<_, _> = retained.nodes.into_iter().collect();
            let b: HashMap<_, _> = full.nodes.into_iter().collect();
            assert_eq!(a.len(), b.len());
            for (id, expected) in b {
                let actual = a.get(&id).unwrap_or_else(|| panic!("missing {id:?}"));
                assert_eq!(actual.role(), expected.role(), "{id:?}");
                assert_eq!(actual.label(), expected.label(), "{id:?}");
                assert_eq!(actual.value(), expected.value(), "{id:?}");
                assert_eq!(actual.description(), expected.description(), "{id:?}");
                assert_eq!(actual.bounds(), expected.bounds(), "{id:?}");
                assert_eq!(actual.children(), expected.children(), "{id:?}");
            }
        };

        let mut projector = AccessibilityProjector::new();
        engine.frame(640., 480., 1.);
        let first = projector.update(&engine, 1.);
        assert!(first.tree.is_some());
        assert_matches(&projector, &engine, 1.);

        let bump_help = engine.runtime.snapshot().find("bump-help").unwrap().id;
        assert!(engine.runtime.click(bump_help, 0., 0.));
        engine.frame(640., 480., 1.);
        let inc_help = projector.update(&engine, 1.);
        assert!(inc_help.tree.is_none());
        assert!(inc_help.nodes.len() <= 3, "got {}", inc_help.nodes.len());
        assert_matches(&projector, &engine, 1.);

        let field_id = NodeId(engine.runtime.snapshot().find("field").unwrap().id);
        let updated_field = inc_help
            .nodes
            .iter()
            .find_map(|(id, node)| (*id == field_id).then_some(node))
            .expect("dependent control must be included in incremental update");
        assert_eq!(updated_field.description(), Some("Updated help"));

        let open_modal = engine.runtime.snapshot().find("open-modal").unwrap().id;
        engine.focus_node(open_modal);
        assert!(engine.key("Enter", false, false, false, false));
        engine.frame(640., 480., 1.);
        let modal_open = projector.update(&engine, 1.);
        assert!(modal_open.tree.is_some());
        assert_matches(&projector, &engine, 1.);

        assert!(engine.key("Escape", false, false, false, false));
        engine.frame(640., 480., 1.);
        let restored = projector.update(&engine, 1.);
        assert!(restored.tree.is_some());
        let status_id = NodeId(engine.runtime.snapshot().find("status").unwrap().id);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let restored_status = restored
                .nodes
                .iter()
                .find_map(|(id, node)| (*id == status_id).then_some(node))
                .unwrap();
            assert_eq!(restored_status.live(), Some(Live::Off));
        }

        let bump_status = engine.runtime.snapshot().find("bump-status").unwrap().id;
        assert!(engine.runtime.click(bump_status, 0., 0.));
        engine.frame(640., 480., 1.);
        let inc_status = projector.update(&engine, 1.);
        assert!(inc_status.tree.is_none());
        let updated_status = inc_status
            .nodes
            .iter()
            .find_map(|(id, node)| (*id == status_id).then_some(node))
            .expect("status update must be emitted incrementally");
        assert_eq!(updated_status.label(), Some("Saved"));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        assert_eq!(updated_status.live(), Some(Live::Polite));
        assert_matches(&projector, &engine, 1.);

        engine.frame(640., 480., 2.);
        let scaled = projector.update(&engine, 2.);
        assert!(scaled.tree.is_some());
        assert_matches(&projector, &engine, 2.);
    }
}
