//! Mount-once components; owned signals and automatically tracked reactive bindings.
pub mod allocation;
mod assets;
pub use assets::*;
mod commands;
pub use commands::*;
mod drag;
pub mod drawing;
pub use drag::{DragItem, DragPreview};
mod errors;
pub mod events;
pub mod widgets;
pub use errors::*;
pub mod editing;
mod external_store;
pub mod forms;
pub use external_store::*;
mod resources;
mod router;
mod services;
pub use editing::*;
pub use events::*;
pub use forms::*;
pub use resources::*;
pub use router::*;
pub use services::*;
pub use widgets::*;
mod host;
mod style;
mod virtual_list;
pub use host::*;
use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap, HashSet},
    rc::{Rc, Weak},
};
pub use style::*;
pub use virtual_list::*;
pub type NodeId = u64;
pub const MAX_HOST_ID: u64 = 9_007_199_254_740_991;
#[derive(Clone, Default)]
pub struct NodeRef(Rc<Cell<Option<NodeId>>>);
impl NodeRef {
    fn clear_if_bound(&self, id: NodeId) {
        if self.get() == Some(id) {
            self.0.set(None);
        }
    }
    pub fn get(&self) -> Option<NodeId> {
        self.0.get()
    }
}

pub type View = Node;
type Cleanup = Box<dyn FnOnce()>;
type Mount = Rc<RefCell<Mounted>>;
type Factory = Rc<dyn Fn(Scope) -> View>;
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickEvent {
    pub target: u64,
    pub x: f32,
    pub y: f32,
}
#[derive(Clone)]
pub struct InputEvent {
    pub target: u64,
    pub value: String,
    pub composing: bool,
}
impl std::fmt::Debug for InputEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputEvent")
            .field("target", &self.target)
            .field("value", &"[redacted]")
            .field("composing", &self.composing)
            .finish()
    }
}
#[derive(Clone)]
pub struct Node {
    pub source: Option<SourceLocation>,
    pub control: ControlState,
    pub editing: Option<Editor>,
    pub listeners: Vec<EventListener>,
    pub commands: Vec<Command>,
    #[doc(hidden)]
    pub drag_source: Option<drag::DragSource>,
    #[doc(hidden)]
    pub drop_target: Option<drag::DropTarget>,
    pub role: Option<&'static str>,
    pub position: Option<(usize, usize)>,
    pub drawing: Option<Rc<drawing::CanvasScene>>,
    pub camera: drawing::Camera,
    pub on_scroll: Option<Rc<dyn Fn(f64)>>,
    pub on_scroll_to: Option<Rc<dyn Fn(f64)>>,
    pub on_focus: Option<Rc<dyn Fn()>>,
    pub on_canvas: Option<Rc<dyn Fn(drawing::CanvasEvent)>>,
    pub node_ref: Option<NodeRef>,
    pub kind: Kind,
    pub key: Option<String>,
    pub text: String,
    pub style: Style,
    pub id: Option<String>,
    pub label: Option<String>,
    pub on_click: Option<Rc<dyn Fn(ClickEvent)>>,
    pub on_input: Option<Rc<dyn Fn(InputEvent)>>,
    pub children: Vec<Node>,
    pub component: Option<(&'static str, Factory)>,
    pub binding: Option<Rc<dyn Fn() -> View>>,
}
impl Node {
    pub fn new(kind: Kind) -> Self {
        Self {
            source: None,
            control: ControlState::default(),
            editing: None,
            listeners: vec![],
            commands: vec![],
            drag_source: None,
            drop_target: None,
            role: None,
            position: None,
            drawing: None,
            camera: Default::default(),
            on_scroll: None,
            on_scroll_to: None,
            on_focus: None,
            on_canvas: None,
            node_ref: None,
            kind,
            key: None,
            text: String::new(),
            style: Style::default(),
            id: None,
            label: None,
            on_click: None,
            on_input: None,
            children: vec![],
            component: None,
            binding: None,
        }
    }
    pub fn text(v: impl ToString) -> Self {
        Self {
            text: v.to_string(),
            ..Self::new(Kind::Text)
        }
    }
    pub fn source(mut self, file: &'static str, line: u32, column: u32) -> Self {
        self.source = Some(SourceLocation { file, line, column });
        self
    }
    pub fn editing(mut self, editor: Editor) -> Self {
        self.control.read_only = editor.snapshot().read_only;
        if editor.snapshot().password {
            self.control.input_type = Some("password".into());
        }
        self.editing = Some(editor);
        self
    }
    pub fn on_event(mut self, kind: EventKind, f: impl Fn(Event) + 'static) -> Self {
        self.listeners.push(EventListener {
            kind,
            capture: false,
            callback: Rc::new(f),
        });
        self
    }
    pub fn on_event_capture(mut self, kind: EventKind, f: impl Fn(Event) + 'static) -> Self {
        self.listeners.push(EventListener {
            kind,
            capture: true,
            callback: Rc::new(f),
        });
        self
    }
    /// Resolve matching shortcuts from the focused node toward this ancestor.
    pub fn commands(mut self, commands: impl IntoIterator<Item = Command>) -> Self {
        self.commands.extend(commands);
        self
    }
    pub fn fragment(children: Vec<View>) -> Self {
        Self {
            children,
            ..Self::new(Kind::Fragment)
        }
    }
    pub fn component(name: &'static str, f: impl Fn(Scope) -> View + 'static) -> Self {
        Self {
            component: Some((name, Rc::new(f))),
            ..Self::new(Kind::Fragment)
        }
    }
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }
    pub fn position(mut self, index: usize, total: usize) -> Self {
        self.position = Some((index, total));
        self
    }
    pub fn drawing(mut self, scene: Rc<drawing::CanvasScene>) -> Self {
        self.drawing = Some(scene);
        self
    }
    pub fn camera(mut self, camera: drawing::Camera) -> Self {
        self.camera = camera;
        self
    }
    pub fn on_canvas(mut self, f: impl Fn(drawing::CanvasEvent) + 'static) -> Self {
        self.on_canvas = Some(Rc::new(f));
        self
    }
    pub fn on_focus(mut self, f: impl Fn() + 'static) -> Self {
        self.on_focus = Some(Rc::new(f));
        self
    }
    pub fn on_scroll(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_scroll = Some(Rc::new(f));
        self
    }
    /// Accept an absolute logical scroll offset, clamped by the owning state.
    pub fn on_scroll_to(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_scroll_to = Some(Rc::new(f));
        self
    }
    pub fn node_ref(mut self, r: NodeRef) -> Self {
        self.node_ref = Some(r);
        self
    }
    pub fn style(mut self, v: Style) -> Self {
        self.style = v;
        self
    }
    pub fn id(mut self, v: impl ToString) -> Self {
        self.id = Some(v.to_string());
        self
    }
    pub fn key(mut self, v: impl ToString) -> Self {
        self.key = Some(v.to_string());
        self
    }
    pub fn label(mut self, v: impl ToString) -> Self {
        self.label = Some(v.to_string());
        self
    }
    pub fn value(mut self, v: impl ToString) -> Self {
        self.text = v.to_string();
        self
    }
    pub fn src(self, v: impl ToString) -> Self {
        self.value(v)
    }
    pub fn on_click(mut self, f: impl Fn(ClickEvent) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
    pub fn on_input(mut self, f: impl Fn(InputEvent) + 'static) -> Self {
        self.on_input = Some(Rc::new(f));
        self
    }
    pub fn children(mut self, v: Vec<View>) -> Self {
        self.children = v;
        self
    }
}
pub trait IntoView {
    fn into_view(self) -> View;
}
impl IntoView for View {
    fn into_view(self) -> View {
        self
    }
}
impl IntoView for String {
    fn into_view(self) -> View {
        Node::text(self)
    }
}
impl IntoView for &str {
    fn into_view(self) -> View {
        Node::text(self)
    }
}
impl IntoView for Vec<View> {
    fn into_view(self) -> View {
        Node::fragment(self)
    }
}
impl IntoView for Option<View> {
    fn into_view(self) -> View {
        self.unwrap_or_else(|| Node::fragment(vec![]))
    }
}
pub fn into_view(v: impl IntoView) -> View {
    v.into_view()
}
pub fn dynamic<T: IntoView>(f: impl Fn() -> T + 'static) -> View {
    Node {
        binding: Some(Rc::new(move || f().into_view())),
        ..Node::new(Kind::Fragment)
    }
}
pub fn keyed<T, K: ToString>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
    render: impl Fn(T) -> View,
) -> View {
    Node::fragment(
        items
            .into_iter()
            .map(|item| {
                let k = key(&item).to_string();
                render(item).key(k)
            })
            .collect(),
    )
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct SourceLocation {
    pub file: &'static str,
    pub line: u32,
    pub column: u32,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub source: Option<SourceLocation>,
    pub owner: u64,
    pub component: Option<&'static str>,
    pub control: ControlState,
    pub editing: Option<EditingState>,
    pub role: Option<&'static str>,
    pub position: Option<(usize, usize)>,
    pub drawing: Option<Rc<drawing::CanvasScene>>,
    pub camera: drawing::Camera,
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    pub style: Style,
    pub app_id: Option<String>,
    pub label: Option<String>,
    pub interactive: bool,
    pub draggable: bool,
    pub children: Vec<Snapshot>,
}
impl Snapshot {
    /// Child indices in this projection, including fragments and inline text.
    /// Rebuild after structural changes or moving overlays into paint order.
    pub fn content_paths(&self) -> HashMap<NodeId, Vec<usize>> {
        fn walk(s: &Snapshot, path: &mut Vec<usize>, index: &mut HashMap<NodeId, Vec<usize>>) {
            if s.children.is_empty() && matches!(s.kind, Kind::Text | Kind::Canvas) {
                index.insert(s.id, path.clone());
            }
            for (slot, child) in s.children.iter().enumerate() {
                path.push(slot);
                walk(child, path, index);
                path.pop();
            }
        }
        let mut index = HashMap::new();
        walk(self, &mut Vec::new(), &mut index);
        index
    }

    pub fn focusable(&self) -> bool {
        !self.control.disabled
            && !self.control.hidden
            && (matches!(self.kind, Kind::Button | Kind::Input)
                || (self.kind == Kind::Canvas && self.role != Some("presentation"))
                || (self.role == Some("button") && self.interactive)
                || self.control.editable
                || self.control.tab_index.is_some()
                || matches!(self.role, Some("tab" | "radio" | "option" | "menuitem")))
    }
    pub fn text_content(&self) -> String {
        let mut s = self
            .control
            .value_text
            .clone()
            .unwrap_or_else(|| self.text.clone());
        for c in &self.children {
            s.push_str(&c.text_content());
        }
        s
    }
    pub fn find(&self, id: &str) -> Option<&Self> {
        if self.app_id.as_deref() == Some(id) {
            Some(self)
        } else {
            self.children.iter().find_map(|c| c.find(id))
        }
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct SemanticNode {
    pub control: ControlState,
    pub focusable: bool,
    pub draggable: bool,
    pub position: Option<(usize, usize)>,
    pub id: u64,
    pub role: &'static str,
    pub label: String,
    pub value: String,
    pub app_id: Option<String>,
    pub children: Vec<SemanticNode>,
}
impl SemanticNode {
    /// Find a semantic node by its author-provided ID.
    pub fn find(&self, app_id: &str) -> Option<&Self> {
        if self.app_id.as_deref() == Some(app_id) {
            Some(self)
        } else {
            self.children.iter().find_map(|child| child.find(app_id))
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Commit {
    pub components_rendered: usize,
    pub nodes_changed: usize,
    pub scopes_unmounted: usize,
}
/// A binding replaced just the content of an existing leaf. The mount still
/// receives the full new node, including any replacement event handlers.
pub struct LeafUpdate {
    pub id: NodeId,
    pub text: String,
    pub drawing: Option<Rc<drawing::CanvasScene>>,
    pub camera: drawing::Camera,
}
impl LeafUpdate {
    /// The caller must supply a path in the destination tree's own order.
    pub fn apply(&self, mut node: &mut Snapshot, path: &[usize]) -> bool {
        for &slot in path {
            let Some(child) = node.children.get_mut(slot) else {
                return false;
            };
            node = child;
        }
        if node.id != self.id {
            return false;
        }
        node.text.clone_from(&self.text);
        node.drawing.clone_from(&self.drawing);
        node.camera = self.camera;
        true
    }
}

struct RetainedSnapshot {
    root: Rc<Snapshot>,
    paths: HashMap<NodeId, Vec<usize>>,
    editors: Vec<(Editor, editing::EditorStamp)>,
}

impl RetainedSnapshot {
    fn apply(&mut self, updates: &[LeafUpdate]) -> bool {
        // Never mutate a snapshot still held by a reader. Rebuild lazily
        // instead of eagerly copying a tree the next frame may replace.
        let Some(root) = Rc::get_mut(&mut self.root) else {
            return false;
        };
        updates.iter().all(|update| {
            self.paths
                .get(&update.id)
                .is_some_and(|path| update.apply(root, path))
        })
    }
}

impl Node {
    fn interactive(&self) -> bool {
        self.on_click.is_some()
            || self.on_input.is_some()
            || self.on_canvas.is_some()
            || self.on_scroll.is_some()
            || self.on_scroll_to.is_some()
            || self.control.editable
            || self.drag_source.is_some()
            || self.drop_target.is_some()
            || !self.listeners.is_empty()
            || matches!(self.kind, Kind::Button | Kind::Input)
    }

    fn leaf_update(&self, parent: &Mounted) -> Option<LeafUpdate> {
        let [child] = parent.children.as_slice() else {
            return None;
        };
        let child = child.borrow();
        let old = &child.node;
        if !matches!(self.kind, Kind::Text | Kind::Canvas)
            || self.binding.is_some()
            || self.component.is_some()
            || !self.children.is_empty()
            || !child.children.is_empty()
            || !compatible(old, self)
            || self.editing.is_some()
            || old.editing.is_some()
            || self.control.editable
            || self.control.selectable
            || self.control.password()
            || self.control != old.control
            || self.style != old.style
            || self.id != old.id
            || self.label != old.label
            || self.role != old.role
            || self.position != old.position
            || self.source != old.source
            || self.interactive() != old.interactive()
            || self.drag_source.is_some() != old.drag_source.is_some()
        {
            return None;
        }
        Some(LeafUpdate {
            id: child.id,
            text: self.text.clone(),
            drawing: self.drawing.clone(),
            camera: self.camera,
        })
    }
}
struct Owner {
    parent: Option<u64>,
    signals: Vec<u64>,
    observers: Vec<u64>,
    cleanups: HashMap<u64, Cleanup>,
    context: HashMap<TypeId, Rc<dyn Any>>,
}
struct Value {
    value: Option<Rc<dyn Any>>,
    subscribers: HashSet<u64>,
}
#[derive(Clone)]
enum Job {
    View(Rc<dyn Fn() -> View>, Weak<RefCell<Mounted>>),
    Memo(Rc<dyn Fn()>),
    Effect(Rc<dyn Fn() -> Cleanup>),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Phase {
    Memo,
    View,
    Effect,
}
impl Job {
    fn phase(&self) -> Phase {
        match self {
            Self::Memo(_) => Phase::Memo,
            Self::View(..) => Phase::View,
            Self::Effect(_) => Phase::Effect,
        }
    }
}
struct Observer {
    job: Job,
    cleanup: Option<Cleanup>,
    dependencies: HashSet<u64>,
}
struct CommitGuard(Rc<Cell<bool>>);
impl CommitGuard {
    fn enter(flag: Rc<Cell<bool>>) -> Self {
        assert!(!flag.replace(true), "runtime commit is reentrant");
        Self(flag)
    }
}
impl Drop for CommitGuard {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
struct Inner {
    committing: Rc<Cell<bool>>,
    next: u64,
    owners: HashMap<u64, Owner>,
    editors: HashMap<NodeId, Editor>,
    values: HashMap<u64, Value>,
    observers: HashMap<u64, Observer>,
    dirty: BTreeSet<(Phase, u64)>,
    wake: Option<Rc<dyn Fn()>>,
    stats: Commit,
}
impl Inner {
    fn mark_dirty(&mut self, ids: impl IntoIterator<Item = u64>) {
        self.dirty.extend(
            ids.into_iter()
                .filter_map(|id| self.observers.get(&id).map(|o| (o.job.phase(), id))),
        );
    }

    fn unsubscribe(&mut self, id: u64, dependencies: HashSet<u64>) {
        for signal in dependencies {
            if let Some(value) = self.values.get_mut(&signal) {
                value.subscribers.remove(&id);
            }
        }
    }
}
thread_local! {static TRACK:RefCell<Option<(Weak<RefCell<Inner>>,u64)>>=const{RefCell::new(None)};}
struct TrackGuard(Option<(Weak<RefCell<Inner>>, u64)>);
impl Drop for TrackGuard {
    fn drop(&mut self) {
        TRACK.with(|t| *t.borrow_mut() = self.0.take());
    }
}
fn track(inner: &Rc<RefCell<Inner>>, id: u64) -> TrackGuard {
    TrackGuard(TRACK.with(|t| t.replace(Some((Rc::downgrade(inner), id)))))
}
fn untracked() -> TrackGuard {
    TrackGuard(TRACK.with(|t| t.replace(None)))
}
fn next(i: &Rc<RefCell<Inner>>) -> u64 {
    let mut b = i.borrow_mut();
    let id = b.next;
    assert!(id <= MAX_HOST_ID, "host ID space exhausted");
    b.next = b.next.checked_add(1).expect("ID space exhausted");
    id
}
fn owner(i: &Rc<RefCell<Inner>>, parent: Option<u64>) -> Scope {
    let id = next(i);
    i.borrow_mut().owners.insert(
        id,
        Owner {
            parent,
            signals: vec![],
            observers: vec![],
            cleanups: HashMap::new(),
            context: HashMap::new(),
        },
    );
    Scope {
        inner: Rc::downgrade(i),
        id,
    }
}
#[derive(Clone)]
pub struct Scope {
    inner: Weak<RefCell<Inner>>,
    id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disposed;
pub struct Signal<T> {
    inner: Weak<RefCell<Inner>>,
    id: u64,
    _type: std::marker::PhantomData<T>,
}
impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            id: self.id,
            _type: std::marker::PhantomData,
        }
    }
}
impl Scope {
    pub fn node_ref(&self) -> NodeRef {
        NodeRef::default()
    }
    pub fn is_alive(&self) -> bool {
        self.inner
            .upgrade()
            .is_some_and(|i| i.borrow().owners.contains_key(&self.id))
    }
    pub fn signal<T: 'static>(&self, value: T) -> Signal<T> {
        self.signal_slot(Some(value))
    }
    fn signal_slot<T: 'static>(&self, value: Option<T>) -> Signal<T> {
        let i = self.inner.upgrade().expect("disposed scope");
        assert!(self.is_alive(), "disposed scope");
        let id = next(&i);
        let mut b = i.borrow_mut();
        b.values.insert(
            id,
            Value {
                value: value.map(|value| Rc::new(value) as Rc<dyn Any>),
                subscribers: HashSet::new(),
            },
        );
        b.owners.get_mut(&self.id).unwrap().signals.push(id);
        Signal {
            inner: self.inner.clone(),
            id,
            _type: std::marker::PhantomData,
        }
    }
    fn observer(&self, job: Job) -> u64 {
        let i = self.inner.upgrade().expect("disposed scope");
        assert!(self.is_alive(), "disposed scope");
        let id = next(&i);
        let mut b = i.borrow_mut();
        let phase = job.phase();
        b.observers.insert(
            id,
            Observer {
                job,
                cleanup: None,
                dependencies: HashSet::new(),
            },
        );
        b.owners.get_mut(&self.id).unwrap().observers.push(id);
        b.dirty.insert((phase, id));
        id
    }
    pub fn memo<T: Clone + PartialEq + 'static>(&self, f: impl Fn() -> T + 'static) -> Signal<T> {
        let signal = self.signal_slot(None);
        let out = signal.clone();
        let id = self.observer(Job::Memo(Rc::new(move || {
            let v = f();
            if out.peek().ok().as_ref() != Some(&v) {
                let _ = out.set(v);
            }
        })));
        let i = self.inner.upgrade().unwrap();
        run_job(&i, id);
        signal
    }
    pub fn effect(&self, f: impl Fn() -> Cleanup + 'static) {
        self.observer(Job::Effect(Rc::new(f)));
    }
    pub fn on_cleanup(&self, f: impl FnOnce() + 'static) -> u64 {
        let i = self.inner.upgrade().expect("disposed scope");
        let id = next(&i);
        i.borrow_mut()
            .owners
            .get_mut(&self.id)
            .expect("disposed scope")
            .cleanups
            .insert(id, Box::new(f));
        id
    }
    fn remove_cleanup(&self, id: u64) {
        if let Some(i) = self.inner.upgrade() {
            let removed = i
                .borrow_mut()
                .owners
                .get_mut(&self.id)
                .and_then(|owner| owner.cleanups.remove(&id));
            drop(removed);
        }
    }
    pub fn cleanup_count(&self) -> usize {
        self.inner
            .upgrade()
            .and_then(|i| i.borrow().owners.get(&self.id).map(|o| o.cleanups.len()))
            .unwrap_or(0)
    }
    /// Provide a value in this owner, replacing only its entry of the same type.
    /// Replacement does not notify consumers. Provide a `Signal<T>` for reactive reads.
    /// Panics with `disposed scope` if this owner is no longer alive.
    pub fn provide<T: 'static>(&self, value: T) {
        let i = self.inner.upgrade().expect("disposed scope");
        let previous = {
            let mut b = i.borrow_mut();
            b.owners
                .get_mut(&self.id)
                .expect("disposed scope")
                .context
                .insert(TypeId::of::<T>(), Rc::new(value))
        };
        // A context destructor is user code and may inspect the runtime.
        drop(previous);
    }
    /// Clone the nearest provided value, or return None for missing/disposed owners.
    /// Lookup itself is not reactive; reading a returned signal tracks normally.
    /// User-defined Clone code runs outside the runtime borrow.
    pub fn context<T: Clone + 'static>(&self) -> Option<T> {
        let i = self.inner.upgrade()?;
        let value = {
            let b = i.borrow();
            let mut id = self.id;
            loop {
                let o = b.owners.get(&id)?;
                if let Some(v) = o.context.get(&TypeId::of::<T>()) {
                    break Rc::clone(v);
                }
                id = o.parent?;
            }
        };
        value.downcast_ref::<T>().cloned()
    }
}
impl<T: Clone + 'static> Signal<T> {
    pub fn try_get(&self) -> Result<T, Disposed> {
        let i = self.inner.upgrade().ok_or(Disposed)?;
        let tracker = TRACK.with(|t| t.borrow().clone());
        let value = {
            let mut inner = i.borrow_mut();
            let value = inner
                .values
                .get(&self.id)
                .and_then(|entry| entry.value.clone())
                .ok_or(Disposed)?;
            if let Some((_, id)) = tracker.filter(|(other, _)| Weak::ptr_eq(other, &self.inner)) {
                if let Some(observer) = inner.observers.get_mut(&id) {
                    if observer.dependencies.insert(self.id) {
                        inner
                            .values
                            .get_mut(&self.id)
                            .unwrap()
                            .subscribers
                            .insert(id);
                    }
                }
            }
            value
        };
        value.downcast_ref::<T>().cloned().ok_or(Disposed)
    }
    pub fn get(&self) -> T {
        self.try_get().expect("signal read after scope disposal")
    }
    pub fn peek(&self) -> Result<T, Disposed> {
        let _g = untracked();
        self.try_get()
    }
    pub fn set(&self, value: T) -> Result<(), Disposed> {
        let i = self.inner.upgrade().ok_or(Disposed)?;
        let (previous, wake) = {
            let mut b = i.borrow_mut();
            let v = b.values.get_mut(&self.id).ok_or(Disposed)?;
            let previous = v.value.replace(Rc::new(value));
            let subscribers = v.subscribers.clone();
            b.mark_dirty(subscribers);
            (previous, b.wake.clone())
        };
        {
            let _tracking = untracked();
            drop(previous);
        }
        if let Some(f) = wake {
            f()
        }
        Ok(())
    }
    pub fn update(&self, f: impl FnOnce(&mut T)) -> Result<(), Disposed> {
        let mut v = self.peek()?;
        f(&mut v);
        self.set(v)
    }
}
struct Mounted {
    id: u64,
    node: Node,
    scope: Scope,
    children: Vec<Mount>,
}
fn dispose(i: &Rc<RefCell<Inner>>, m: &Mount) {
    let (children, id) = {
        let b = m.borrow();
        if let Some(r) = &b.node.node_ref {
            r.clear_if_bound(b.id);
        }
        (b.children.clone(), b.scope.id)
    };
    for c in children {
        dispose(i, &c)
    }
    let (values, observers, cleanups, context) = {
        let mut b = i.borrow_mut();
        b.editors.remove(&m.borrow().id);
        let Some(mut o) = b.owners.remove(&id) else {
            return;
        };
        let values = o
            .signals
            .into_iter()
            .filter_map(|id| b.values.remove(&id))
            .collect::<Vec<_>>();
        let mut observers = Vec::with_capacity(o.observers.len());
        for id in o.observers {
            if let Some(mut obs) = b.observers.remove(&id) {
                b.dirty.remove(&(obs.job.phase(), id));
                b.unsubscribe(id, std::mem::take(&mut obs.dependencies));
                if let Some(c) = obs.cleanup.take() {
                    o.cleanups.insert(id, c);
                }
                observers.push(obs);
            }
        }
        b.stats.scopes_unmounted += 1;
        (values, observers, o.cleanups, o.context)
    };
    // User destructors can read other live scopes after this owner is invalidated.
    let _tracking = untracked();
    drop(values);
    drop(observers);
    drop(context);
    for (_, cleanup) in cleanups {
        cleanup()
    }
}
fn compatible(a: &Node, b: &Node) -> bool {
    a.key == b.key
        && match (&a.component, &b.component, &a.binding, &b.binding) {
            (Some((a, _)), Some((b, _)), _, _) => a == b,
            (None, None, Some(_), Some(_)) => true,
            (None, None, None, None) => a.kind == b.kind,
            _ => false,
        }
}
fn reconcile(
    i: &Rc<RefCell<Inner>>,
    old: Option<Mount>,
    mut node: Node,
    parent: Option<u64>,
) -> Mount {
    if node.control.selectable {
        node.control.editable = true;
        node.control.read_only = true;
        node.control.multiline = true;
    }
    if let Some(editor) = &node.editing {
        editor.set_read_only(node.control.read_only);
        let _ = editor.clone().with_password(node.control.password());
    }
    let old = old.filter(|m| {
        let same = compatible(&m.borrow().node, &node);
        if !same {
            dispose(i, m)
        }
        same
    });
    if let Some(m) = old {
        if node.component.is_some() {
            return m;
        }
        if (node.kind == Kind::Input || node.control.editable) && node.editing.is_none() {
            let old = m.borrow();
            if let Some(editor) = &old.node.editing {
                if node.text != old.node.text && editor.value() != node.text {
                    let _ = editor.set_controlled_value(node.text.clone());
                }
                node.editing = Some(editor.clone().with_password(node.control.password()));
                editor.set_read_only(node.control.read_only);
            }
        }
        {
            let b = m.borrow();
            if let Some(r) = &b.node.node_ref {
                r.clear_if_bound(b.id);
            }
            if let Some(r) = &node.node_ref {
                r.0.set(Some(b.id));
            }
        }
        let retired = std::mem::replace(&mut m.borrow_mut().node, node.clone());
        if let Some(editor) = &node.editing {
            i.borrow_mut().editors.insert(m.borrow().id, editor.clone());
        } else if retired.editing.is_some() {
            i.borrow_mut().editors.remove(&m.borrow().id);
        }
        drop(retired);
        if let Some(f) = node.binding {
            let scope = m.borrow().scope.clone();
            let ids = i.borrow().owners[&scope.id].observers.clone();
            for id in ids {
                let retired = {
                    let mut b = i.borrow_mut();
                    b.observers
                        .get_mut(&id)
                        .filter(|o| matches!(o.job, Job::View(..)))
                        .map(|o| {
                            std::mem::replace(&mut o.job, Job::View(f.clone(), Rc::downgrade(&m)))
                        })
                        .inspect(|_| {
                            b.dirty.insert((Phase::View, id));
                        })
                };
                drop(retired);
            }
        } else {
            reconcile_children(i, &m, node.children)
        }
        i.borrow_mut().stats.nodes_changed += 1;
        return m;
    }
    let scope = owner(i, parent);
    if (node.kind == Kind::Input || node.control.editable) && node.editing.is_none() {
        node.editing = Some(
            Editor::new(node.text.clone())
                .with_password(node.control.password())
                .with_read_only(node.control.read_only),
        );
    }
    let m = Rc::new(RefCell::new(Mounted {
        id: next(i),
        node: node.clone(),
        scope: scope.clone(),
        children: vec![],
    }));
    if let Some(editor) = &node.editing {
        i.borrow_mut().editors.insert(m.borrow().id, editor.clone());
    }
    if let Some(r) = &node.node_ref {
        r.0.set(Some(m.borrow().id));
    }
    if let Some((_, factory)) = node.component {
        let view = {
            let _g = untracked();
            factory(scope)
        };
        reconcile_children(i, &m, vec![view]);
        i.borrow_mut().stats.components_rendered += 1;
    } else if let Some(f) = node.binding {
        let id = scope.observer(Job::View(f, Rc::downgrade(&m)));
        run_job(i, id);
    } else {
        reconcile_children(i, &m, node.children)
    }
    i.borrow_mut().stats.nodes_changed += 1;
    m
}
fn reconcile_children(i: &Rc<RefCell<Inner>>, parent: &Mount, nodes: Vec<Node>) {
    let mut seen = HashSet::new();
    for n in &nodes {
        if let Some(k) = &n.key {
            assert!(seen.insert(k.clone()), "duplicate sibling key: {k}");
        }
    }
    let old = std::mem::take(&mut parent.borrow_mut().children);
    let keyed: HashMap<_, _> = old
        .iter()
        .enumerate()
        .filter_map(|(index, m)| m.borrow().node.key.clone().map(|key| (key, index)))
        .collect();
    let mut slots: Vec<Option<Mount>> = old.into_iter().map(Some).collect();
    let mut result = Vec::with_capacity(nodes.len());
    let scope = parent.borrow().scope.id;
    for (index, node) in nodes.into_iter().enumerate() {
        let pos = if let Some(k) = &node.key {
            keyed.get(k).copied()
        } else {
            Some(index).filter(|x| {
                slots
                    .get(*x)
                    .and_then(Option::as_ref)
                    .is_some_and(|m| m.borrow().node.key.is_none())
            })
        };
        result.push(reconcile(
            i,
            pos.and_then(|x| slots[x].take()),
            node,
            Some(scope),
        ));
    }
    for old in slots.into_iter().flatten() {
        dispose(i, &old)
    }
    parent.borrow_mut().children = result;
}
fn run_job(i: &Rc<RefCell<Inner>>, id: u64) -> Option<LeafUpdate> {
    let (job, cleanup) = {
        let mut b = i.borrow_mut();
        let o = b.observers.get_mut(&id)?;
        let (job, cleanup, dependencies) = (
            o.job.clone(),
            o.cleanup.take(),
            std::mem::take(&mut o.dependencies),
        );
        b.dirty.remove(&(job.phase(), id));
        b.unsubscribe(id, dependencies);
        (job, cleanup)
    };
    if let Some(c) = cleanup {
        let _g = untracked();
        c()
    }
    let _g = track(i, id);
    match job {
        Job::View(f, m) => {
            if let Some(m) = m.upgrade() {
                let node = f();
                let update = node.leaf_update(&m.borrow());
                reconcile_children(i, &m, vec![node]);
                i.borrow_mut().stats.components_rendered += 1;
                return update;
            }
        }
        Job::Memo(f) => f(),
        Job::Effect(f) => {
            let c = f();
            let mut b = i.borrow_mut();
            if let Some(o) = b.observers.get_mut(&id) {
                o.cleanup = Some(c)
            } else {
                drop(b);
                c()
            }
        }
    }
    None
}
pub struct Runtime {
    inner: Rc<RefCell<Inner>>,
    root: Mount,
    effect_cascade: usize,
    pointer_captures: HashMap<u64, NodeId>,
    model_epoch: u64,
    view_epoch: u64,
    retained: RefCell<Option<RetainedSnapshot>>,
}
impl Runtime {
    pub fn new(f: impl Fn(Scope) -> View + 'static) -> Self {
        let i = Rc::new(RefCell::new(Inner {
            committing: Rc::new(Cell::new(false)),
            next: 1,
            owners: HashMap::new(),
            editors: HashMap::new(),
            values: HashMap::new(),
            observers: HashMap::new(),
            dirty: BTreeSet::new(),
            wake: None,
            stats: Commit::default(),
        }));
        let root = {
            let _commit = CommitGuard::enter(i.borrow().committing.clone());
            reconcile(&i, None, Node::component("$root", f), None)
        };
        let mut rt = Self {
            inner: i,
            root,
            effect_cascade: 0,
            pointer_captures: HashMap::new(),
            model_epoch: 0,
            view_epoch: 0,
            retained: RefCell::new(None),
        };
        rt.flush();
        rt
    }
    pub fn set_waker(&mut self, f: impl Fn() + 'static) {
        let previous = self.inner.borrow_mut().wake.replace(Rc::new(f));
        drop(previous);
    }
    pub fn flush(&mut self) -> Commit {
        self.flush_with_updates().0
    }
    /// A retained layout can only apply deltas from consecutive view commits.
    pub fn view_epoch(&self) -> u64 {
        self.view_epoch
    }
    /// Returns updates only when they cover the entire view commit. A single
    /// structural change or nested mount requires a fresh snapshot instead.
    pub fn flush_with_updates(&mut self) -> (Commit, Option<Vec<LeafUpdate>>) {
        let _commit = CommitGuard::enter(self.inner.borrow().committing.clone());
        self.inner.borrow_mut().stats = Commit::default();
        let mut updates = Vec::new();
        let mut runs = HashMap::<u64, usize>::new();
        let mut total = 0;
        loop {
            let next = self.inner.borrow().dirty.first().copied();
            let Some((phase, id)) = next else {
                break;
            };
            if phase == Phase::Effect {
                break;
            }
            let count = runs.entry(id).or_default();
            *count += 1;
            total += 1;
            assert!(
                *count <= 1000,
                "reactive observer {id} exceeded 1000 runs in one commit"
            );
            // A runaway view can keep creating observers with new IDs.
            assert!(
                total <= 1_000_000,
                "reactive commit exceeded its work limit"
            );
            if let Some(update) = run_job(&self.inner, id) {
                updates.push(update);
            }
        }
        let effects = {
            let b = self.inner.borrow();
            b.dirty
                .iter()
                .filter_map(|&(phase, id)| (phase == Phase::Effect).then_some(id))
                .collect::<Vec<_>>()
        };
        for id in effects {
            run_job(&self.inner, id);
        }
        if self.needs_update() {
            self.effect_cascade += 1;
            assert!(
                self.effect_cascade <= 100,
                "effect update cycle exceeded 100 commits"
            );
        } else {
            self.effect_cascade = 0;
        }
        if !self.pointer_captures.is_empty() {
            fn ids(m: &Mount, out: &mut HashSet<NodeId>) {
                let b = m.borrow();
                out.insert(b.id);
                for c in &b.children {
                    ids(c, out);
                }
            }
            let mut alive = HashSet::new();
            ids(&self.root, &mut alive);
            self.pointer_captures.retain(|_, id| alive.contains(id));
        }
        let stats = self.inner.borrow().stats;
        if stats.components_rendered != 0 {
            self.view_epoch = self.view_epoch.wrapping_add(1);
        }
        let complete = !updates.is_empty()
            && stats.components_rendered == updates.len()
            && stats.nodes_changed == updates.len()
            && stats.scopes_unmounted == 0;
        if stats.components_rendered != 0 {
            let cache = self.retained.get_mut();
            if !complete || !cache.as_mut().is_some_and(|tree| tree.apply(&updates)) {
                *cache = None;
            }
        }
        (stats, complete.then_some(updates))
    }
    pub fn needs_update(&self) -> bool {
        !self.inner.borrow().dirty.is_empty()
    }
    pub fn snapshot(&self) -> Snapshot {
        self.build_snapshot(&mut |_: &Editor| {})
    }

    /// Read the committed tree without cloning it. Later commits leave live
    /// readers unchanged. Use snapshot() for a separately owned mutable tree.
    pub fn shared_snapshot(&self) -> Rc<Snapshot> {
        let mut cache = self.retained.borrow_mut();
        if let Some(tree) = cache.as_ref() {
            if tree
                .editors
                .iter()
                .all(|(editor, stamp)| editor.stamp() == *stamp)
            {
                return tree.root.clone();
            }
        }
        let mut editors = Vec::new();
        let root = Rc::new(self.build_snapshot(&mut |editor| {
            editors.push((editor.clone(), editor.stamp()));
        }));
        *cache = Some(RetainedSnapshot {
            paths: root.content_paths(),
            root: root.clone(),
            editors,
        });
        root
    }

    fn build_snapshot(&self, watch: &mut impl FnMut(&Editor)) -> Snapshot {
        fn snap(m: &Mount, parent_disabled: bool, watch: &mut impl FnMut(&Editor)) -> Snapshot {
            let b = m.borrow();
            // Dispatch already rejects input through a disabled ancestor.
            // Focus and host semantics need the same effective control state.
            let mut control = b.node.control.clone();
            control.disabled |= parent_disabled;
            let mut children: Vec<_> = b
                .children
                .iter()
                .map(|child| snap(child, control.disabled, watch))
                .collect();
            if b.node.control.selectable {
                // Text/Paragraph children are text content, not a second
                // accessible editing representation. Retain their scopes but
                // expose a single selected string and Rust layout box.
                let mut content = b.node.text.clone();
                for child in &children {
                    content.push_str(&child.text_content());
                }
                if let Some(editor) = &b.node.editing {
                    if editor.value() != content {
                        let _ = editor.set_controlled_value(content);
                    }
                }
                children.clear();
            }
            let editing = b.node.editing.as_ref().map(|editor| {
                watch(editor);
                editor.snapshot()
            });
            let text = if let Some(state) = &editing {
                state.text.clone()
            } else if b.node.control.password() {
                "•".repeat(b.node.text.chars().count())
            } else {
                b.node.text.clone()
            };
            Snapshot {
                source: b.node.source.clone(),
                owner: b.scope.id,
                component: b.node.component.as_ref().map(|(name, _)| *name),
                control,
                editing,
                id: b.id,
                role: b.node.role,
                position: b.node.position,
                drawing: b.node.drawing.clone(),
                camera: b.node.camera,
                kind: b.node.kind,
                text,
                style: b.node.style.clone(),
                app_id: b.node.id.clone(),
                label: b.node.label.clone(),
                interactive: b.node.interactive(),
                draggable: b.node.drag_source.is_some(),
                children,
            }
        }
        snap(&self.root, false, watch)
    }
    pub fn semantics(&self) -> SemanticNode {
        fn sem(s: &Snapshot) -> SemanticNode {
            let role = if s.control.selectable {
                "textbox"
            } else {
                s.role.unwrap_or(match s.kind {
                    Kind::Button => "button",
                    Kind::Input => "textbox",
                    Kind::Text => "text",
                    Kind::Image | Kind::Canvas => "img",
                    _ => "group",
                })
            };
            let focusable = s.focusable();
            let label = s.label.clone().unwrap_or_else(|| {
                if matches!(s.kind, Kind::Button | Kind::Text) {
                    s.text_content()
                } else {
                    s.text.clone()
                }
            });
            let mut control = s.control.clone();
            if matches!(role, "slider" | "progressbar") && control.value_now.is_none() {
                control.value_now = s
                    .text
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite());
            }
            if control.direction.is_none() {
                control.direction = match s.style.text_direction {
                    TextDirection::Auto => None,
                    TextDirection::LeftToRight => Some("ltr".into()),
                    TextDirection::RightToLeft => Some("rtl".into()),
                };
            }
            SemanticNode {
                focusable,
                draggable: s.draggable,
                position: s.position,
                id: s.id,
                role,
                label,
                value: if control.password() {
                    String::new()
                } else if s.kind == Kind::Input || control.editable || s.role == Some("slider") {
                    s.text.clone()
                } else {
                    String::new()
                },
                control,
                app_id: s.app_id.clone(),
                children: s.children.iter().map(sem).collect(),
            }
        }
        sem(&self.shared_snapshot())
    }
    fn find(&self, id: u64) -> Option<Node> {
        fn find(m: &Mount, id: u64) -> Option<Node> {
            let b = m.borrow();
            if b.id == id {
                Some(b.node.clone())
            } else {
                b.children.iter().find_map(|c| find(c, id))
            }
        }
        find(&self.root, id)
    }
    pub fn scope_for_node(&self, id: NodeId) -> Option<Scope> {
        fn find(m: &Mount, id: NodeId) -> Option<Scope> {
            let b = m.borrow();
            if b.id == id {
                Some(b.scope.clone())
            } else {
                b.children.iter().find_map(|c| find(c, id))
            }
        }
        find(&self.root, id)
    }
    pub fn click(&mut self, id: u64, x: f32, y: f32) -> bool {
        let mut event = EventData::new(EventKind::Click);
        event.x = x as f64;
        event.y = y as f64;
        self.dispatch(id, event).handled
    }
    pub fn input(&mut self, id: u64, value: String, composing: bool) -> bool {
        let Some(node) = self.input_target(id) else {
            return false;
        };
        if node.control.read_only {
            return false;
        }
        if let Some(editor) = node.editing {
            if editor.value() != value {
                let end = value.encode_utf16().count();
                if editor.sync(value.clone(), end, end, composing).is_err() {
                    return false;
                }
                self.invalidate_model();
            }
        }
        let mut event = EventData::new(EventKind::Input);
        event.value = value;
        event.composing = composing;
        self.dispatch(id, event).handled
    }
    /// The input bridge is the only diagnostic-free path to a password's actual value.
    pub fn edit_value(&self, id: NodeId) -> Option<String> {
        let node = self.find(id)?;
        Some(node.editing.map_or(node.text, |editor| editor.value()))
    }
    pub fn editor(&self, id: NodeId) -> Option<Editor> {
        self.inner.borrow().editors.get(&id).cloned()
    }
    pub fn model_epoch(&self) -> u64 {
        self.model_epoch
    }
    pub fn invalidate_model(&mut self) {
        self.model_epoch = self.model_epoch.wrapping_add(1);
    }
    pub fn edit_sync(
        &mut self,
        id: NodeId,
        value: String,
        anchor_utf16: usize,
        focus_utf16: usize,
        composing: bool,
    ) -> bool {
        let Some(node) = self.input_target(id) else {
            return false;
        };
        let old = node
            .editing
            .as_ref()
            .map_or_else(|| node.text.clone(), Editor::value);
        if node.control.read_only && old != value {
            return false;
        }
        if let Some(editor) = node.editing {
            if editor
                .sync(value.clone(), anchor_utf16, focus_utf16, composing)
                .is_err()
            {
                return false;
            }
        }
        self.invalidate_model();
        if old != value {
            self.input(id, value, composing);
        }
        true
    }
    pub fn captured_pointer(&self, pointer_id: u64) -> Option<NodeId> {
        self.pointer_captures
            .get(&pointer_id)
            .copied()
            .filter(|id| self.find(*id).is_some())
    }
    pub fn capture_pointer(&mut self, pointer_id: u64, id: NodeId) -> bool {
        if self.find(id).is_none()
            || self.pointer_captures.len() >= 64 && !self.pointer_captures.contains_key(&pointer_id)
        {
            return false;
        }
        self.pointer_captures.insert(pointer_id, id);
        true
    }

    #[doc(hidden)]
    pub fn release_pointer(&mut self, pointer_id: u64) -> bool {
        self.pointer_captures.remove(&pointer_id).is_some()
    }

    fn active_modal(m: &Mount) -> Option<NodeId> {
        let b = m.borrow();
        if b.node.control.hidden {
            return None;
        }
        b.children
            .iter()
            .rev()
            .find_map(Self::active_modal)
            .or_else(|| b.node.control.modal.then_some(b.id))
    }

    /// Check the live mount tree even when changes were flushed before layout.
    #[doc(hidden)]
    pub fn outside_active_modal(&self, target: NodeId) -> bool {
        fn contains(m: &Mount, modal: NodeId, target: NodeId, inside: bool) -> bool {
            let b = m.borrow();
            let inside = inside || b.id == modal;
            (inside && b.id == target)
                || b.children
                    .iter()
                    .any(|c| contains(c, modal, target, inside))
        }
        Self::active_modal(&self.root)
            .is_some_and(|modal| !contains(&self.root, modal, target, false))
    }
    // Validate before touching the editor. Dispatch checks alone happen too late.
    fn input_target(&self, id: NodeId) -> Option<Node> {
        fn find(m: &Mount, id: NodeId, modal: Option<NodeId>) -> Option<Node> {
            let b = m.borrow();
            if b.node.control.hidden || b.node.control.disabled {
                return None;
            }
            let modal = modal.filter(|&active| active != b.id);
            if b.id == id {
                return modal.is_none().then(|| b.node.clone());
            }
            b.children.iter().find_map(|child| find(child, id, modal))
        }
        find(&self.root, id, Self::active_modal(&self.root))
    }
    fn node_path(&self, target: NodeId) -> Vec<(NodeId, Node)> {
        fn path(m: &Mount, id: NodeId, out: &mut Vec<(NodeId, Node)>) -> bool {
            let b = m.borrow();
            if b.id == id || b.children.iter().any(|c| path(c, id, out)) {
                // Only clone the matched ancestry. Event callbacks can mutate
                // the tree, so release all mount borrows before invoking them.
                out.push((b.id, b.node.clone()));
                true
            } else {
                false
            }
        }
        let mut nodes = Vec::new();
        path(&self.root, target, &mut nodes);
        nodes.reverse();
        nodes
    }

    fn drag_path(&self, target: NodeId, modal: Option<NodeId>) -> Vec<(NodeId, Node)> {
        let mut nodes = self.node_path(target);
        if nodes
            .iter()
            .any(|(_, node)| node.control.disabled || node.control.hidden)
        {
            nodes.clear();
        } else if let Some(modal) = modal {
            if let Some(index) = nodes.iter().position(|(id, _)| *id == modal) {
                nodes.drain(..index);
            } else {
                nodes.clear();
            }
        }
        nodes
    }

    #[doc(hidden)]
    pub fn prepare_drag(
        &self,
        target: NodeId,
        modal: Option<NodeId>,
    ) -> Option<(NodeId, DragItem)> {
        let (source, prepare) = self
            .drag_path(target, modal)
            .into_iter()
            .rev()
            .find_map(|(id, node)| node.drag_source.map(|prepare| (id, prepare)))?;
        Some((source, prepare()?))
    }

    #[doc(hidden)]
    pub fn drop_drag(&self, target: NodeId, modal: Option<NodeId>, item: DragItem) -> bool {
        self.drag_path(target, modal)
            .into_iter()
            .rev()
            .filter_map(|(_, node)| node.drop_target)
            .any(|drop| drop(item.payload()))
    }

    /// Dispatch against a cloned committed path. A handler may update signals without
    /// changing this event's path; the next commit observes those updates.
    pub fn dispatch(&mut self, target: NodeId, data: EventData) -> DispatchResult {
        self.dispatch_with_origins(target, data, &HashMap::new())
    }
    pub fn dispatch_with_origins(
        &mut self,
        target: NodeId,
        data: EventData,
        origins: &HashMap<NodeId, (f64, f64)>,
    ) -> DispatchResult {
        self.dispatch_with_origin(target, data, &|id| origins.get(&id).copied())
    }

    /// Resolve layout coordinates only for listeners receiving this event.
    #[doc(hidden)]
    pub fn dispatch_with_origin(
        &mut self,
        target: NodeId,
        data: EventData,
        origin_for: &dyn Fn(NodeId) -> Option<(f64, f64)>,
    ) -> DispatchResult {
        if !data.is_valid() {
            return DispatchResult {
                default_prevented: true,
                ..Default::default()
            };
        }
        let pointer = matches!(
            data.kind,
            EventKind::PointerMove | EventKind::PointerUp | EventKind::PointerCancel
        );
        let target = if pointer {
            self.captured_pointer(data.pointer_id).unwrap_or(target)
        } else {
            target
        };
        // Terminal events end capture even if the committed target can no
        // longer receive input (for example after disabling it or opening a
        // modal). Preserve the captured target for this dispatch first.
        let pointer_released = matches!(data.kind, EventKind::PointerUp | EventKind::PointerCancel)
            && self.pointer_captures.remove(&data.pointer_id).is_some();
        let nodes = self.node_path(target);
        if nodes.is_empty() {
            // A late leave for a removed surface must not release a new drag.
            if self.captured_pointer(data.pointer_id) == Some(target) {
                self.pointer_captures.remove(&data.pointer_id);
            }
            return DispatchResult {
                pointer_released,
                ..Default::default()
            };
        }
        let active_modal = Self::active_modal(&self.root);
        if let Some(modal) = active_modal {
            if !nodes.iter().any(|(id, _)| *id == modal)
                && !matches!(
                    data.kind,
                    EventKind::Blur
                        | EventKind::ResourceError
                        | EventKind::Resize
                        | EventKind::PointerCancel
                )
            {
                return DispatchResult {
                    default_prevented: true,
                    pointer_released,
                    ..Default::default()
                };
            }
        }
        if nodes
            .iter()
            .any(|(_, n)| n.control.disabled || n.control.hidden)
        {
            return DispatchResult {
                default_prevented: true,
                pointer_released,
                ..Default::default()
            };
        }
        let state = Rc::new(RefCell::new(events::DispatchState::default()));
        let invoke = |id, node: &Node, capture, phase| {
            state.borrow_mut().immediate = false;
            for listener in &node.listeners {
                if listener.kind == data.kind && listener.capture == capture {
                    state.borrow_mut().result.handled = true;
                    let origin = origin_for(id).unwrap_or((0., 0.));
                    (listener.callback)(Event {
                        target,
                        current_target: id,
                        phase,
                        local_x: data.x - origin.0,
                        local_y: data.y - origin.1,
                        data: data.clone(),
                        state: state.clone(),
                    });
                    if state.borrow().immediate {
                        break;
                    }
                }
            }
        };
        for (id, node) in nodes.iter().take(nodes.len().saturating_sub(1)) {
            invoke(*id, node, true, EventPhase::Capture);
            if state.borrow().stopped {
                break;
            }
        }
        if !state.borrow().stopped {
            let (id, node) = nodes.last().unwrap();
            invoke(*id, node, true, EventPhase::Target);
            if !state.borrow().immediate {
                invoke(*id, node, false, EventPhase::Target);
            }
        }
        if !state.borrow().stopped {
            for (id, node) in nodes.iter().rev().skip(1) {
                invoke(*id, node, false, EventPhase::Bubble);
                if state.borrow().stopped {
                    break;
                }
            }
        }
        let node = &nodes.last().unwrap().1;
        if data.kind == EventKind::KeyDown
            && !data.composing
            && node.editing.is_none()
            && !node.control.editable
            && node.kind != Kind::Input
            && !state.borrow().stopped
            && !state.borrow().result.default_prevented
        {
            let modal_start = nodes
                .iter()
                .position(|(id, _)| Some(*id) == active_modal)
                .unwrap_or(0);
            if let Some(command) = nodes[modal_start..]
                .iter()
                .rev()
                .flat_map(|(_, node)| &node.commands)
                .find(|cmd| cmd.shortcut.is_some_and(|shortcut| shortcut.matches(&data)))
            {
                command.run();
                let mut state = state.borrow_mut();
                state.result.handled = true;
                state.result.default_prevented = true;
            }
        }
        if node.control.disabled || node.control.hidden {
            state.borrow_mut().result.default_prevented = true;
        }
        if !state.borrow().result.default_prevented {
            match data.kind {
                EventKind::Click => {
                    if let Some(f) = &node.on_click {
                        f(ClickEvent {
                            target,
                            x: data.x as f32,
                            y: data.y as f32,
                        });
                        state.borrow_mut().result.handled = true;
                    }
                    if !node.control.read_only
                        && matches!(node.role, Some("checkbox" | "switch" | "radio"))
                    {
                        if let Some(f) = &node.on_input {
                            f(InputEvent {
                                target,
                                value: if node.role == Some("radio") {
                                    "true".into()
                                } else {
                                    (!node.control.checked.unwrap_or(false)).to_string()
                                },
                                composing: false,
                            });
                            state.borrow_mut().result.handled = true;
                        }
                    }
                }
                EventKind::Input if !node.control.read_only => {
                    if let Some(f) = &node.on_input {
                        f(InputEvent {
                            target,
                            value: data.value.clone(),
                            composing: data.composing,
                        });
                        state.borrow_mut().result.handled = true;
                    }
                }
                EventKind::KeyDown if !data.ctrl && !data.meta && !data.alt && !data.composing => {
                    let role = node.role.unwrap_or("");
                    if (data.key == "Enter" || data.key == " ")
                        && node.kind == Kind::Button
                        && role != "link"
                    {
                        let clicked = self.click(target, data.x as f32, data.y as f32);
                        let mut s = state.borrow_mut();
                        s.result.handled |= clicked;
                        s.result.default_prevented = clicked;
                    } else if role == "slider" && !node.control.read_only {
                        let min = node.control.min.unwrap_or(0.);
                        let max = node.control.max.unwrap_or(100.).max(min);
                        let step = node.control.step.unwrap_or(1.);
                        let old: f64 = node.text.parse().unwrap_or(min);
                        let horizontal = if node.style.text_direction == TextDirection::RightToLeft
                        {
                            -step
                        } else {
                            step
                        };
                        let next = match data.key.as_str() {
                            "ArrowRight" => Some(old + horizontal),
                            "ArrowLeft" => Some(old - horizontal),
                            "ArrowUp" => Some(old + step),
                            "ArrowDown" => Some(old - step),
                            "Home" => Some(min),
                            "End" => Some(max),
                            "PageUp" => Some(old + step * 10.),
                            "PageDown" => Some(old - step * 10.),
                            _ => None,
                        };
                        if let (Some(next), Some(f)) = (next, &node.on_input) {
                            f(InputEvent {
                                target,
                                value: next.clamp(min, max).to_string(),
                                composing: false,
                            });
                            let mut s = state.borrow_mut();
                            s.result.handled = true;
                            s.result.default_prevented = true;
                        }
                    } else if role == "combobox"
                        && !node.control.options.is_empty()
                        && !node.control.read_only
                    {
                        let choices: Vec<_> = node
                            .control
                            .options
                            .iter()
                            .filter(|c| !c.disabled)
                            .collect();
                        if !choices.is_empty() {
                            let at = choices
                                .iter()
                                .position(|c| c.value == node.text)
                                .unwrap_or(0);
                            let next = match data.key.as_str() {
                                "ArrowDown" => Some((at + 1) % choices.len()),
                                "ArrowUp" => Some((at + choices.len() - 1) % choices.len()),
                                "Home" => Some(0),
                                "End" => Some(choices.len() - 1),
                                _ => None,
                            };
                            if let (Some(next), Some(f)) = (next, &node.on_input) {
                                f(InputEvent {
                                    target,
                                    value: choices[next].value.clone(),
                                    composing: false,
                                });
                                let mut s = state.borrow_mut();
                                s.result.handled = true;
                                s.result.default_prevented = true;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let mut result = state.borrow().result.clone();
        result.pointer_released |= pointer_released;
        if let Some(id) = result.pointer_capture {
            if self.pointer_captures.len() < 64
                || self.pointer_captures.contains_key(&data.pointer_id)
            {
                self.pointer_captures.insert(data.pointer_id, id);
            } else {
                result.pointer_capture = None;
            }
        }
        if result.pointer_released
            || matches!(data.kind, EventKind::PointerUp | EventKind::PointerCancel)
        {
            result.pointer_released |= self.pointer_captures.remove(&data.pointer_id).is_some();
        }
        result
    }
    pub fn focus(&mut self, id: u64) {
        fn path(m: &Mount, id: u64, out: &mut Vec<Rc<dyn Fn()>>) -> bool {
            let b = m.borrow();
            let before = out.len();
            if let Some(f) = &b.node.on_focus {
                out.push(f.clone());
            }
            if b.id == id || b.children.iter().any(|c| path(c, id, out)) {
                return true;
            }
            out.truncate(before);
            false
        }
        let mut callbacks = vec![];
        if path(&self.root, id, &mut callbacks) {
            for f in callbacks {
                f();
            }
        }
    }
    pub fn canvas(&mut self, id: u64, event: drawing::CanvasEvent) -> bool {
        if let Some(f) = self.find(id).and_then(|n| n.on_canvas) {
            f(event);
            true
        } else {
            false
        }
    }
    pub fn scroll(&mut self, id: u64, delta: f64) -> bool {
        if !delta.is_finite() {
            return false;
        }
        fn path(m: &Mount, id: u64, out: &mut Vec<Rc<dyn Fn(f64)>>) -> bool {
            let b = m.borrow();
            let before = out.len();
            if let Some(f) = &b.node.on_scroll {
                out.push(f.clone());
            }
            if b.id == id || b.children.iter().any(|c| path(c, id, out)) {
                true
            } else {
                out.truncate(before);
                false
            }
        }
        let mut callbacks = vec![];
        if path(&self.root, id, &mut callbacks) {
            if let Some(f) = callbacks.last() {
                f(delta);
                return true;
            }
        }
        false
    }
    /// Request an offset from this exact scroll region. The next commit publishes
    /// its accepted offset and emits Scroll only if the position changed.
    pub fn scroll_to(&mut self, id: NodeId, offset: f64) -> bool {
        if !offset.is_finite() {
            return false;
        }
        if let Some(f) = self.find(id).and_then(|node| node.on_scroll_to) {
            f(offset);
            true
        } else {
            false
        }
    }
    pub fn click_id(&mut self, id: &str) -> bool {
        self.shared_snapshot()
            .find(id)
            .map(|n| n.id)
            .is_some_and(|id| self.click(id, 0., 0.))
    }
    pub fn scope_count(&self) -> usize {
        self.inner.borrow().owners.len()
    }
    pub fn counts(&self) -> (usize, usize, usize) {
        let b = self.inner.borrow();
        (b.owners.len(), b.values.len(), b.observers.len())
    }
    /// Ownership and subscriptions only; values and context payloads stay private.
    pub fn ownership(&self) -> Vec<serde_json::Value> {
        let inner = self.inner.borrow();
        let mut rows = inner
            .owners
            .iter()
            .map(|(id, owner)| {
                let subscriptions = owner
                    .signals
                    .iter()
                    .map(|id| {
                        inner
                            .values
                            .get(id)
                            .map_or(0, |value| value.subscribers.len())
                    })
                    .sum::<usize>();
                serde_json::json!({
                    "id": id,
                    "parent": owner.parent,
                    "signals": owner.signals,
                    "observers": owner.observers,
                    "cleanups": owner.cleanups.len(),
                    "subscriptions": subscriptions,
                })
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|v| v["id"].as_u64());
        rows
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        dispose(&self.inner, &self.root)
    }
}

#[cfg(test)]
mod runtime_tests {
    use super::*;

    #[test]
    fn shared_snapshots_reuse_unobserved_storage_and_isolate_readers() {
        let out = Rc::new(RefCell::new(None));
        let saved = out.clone();
        let mut rt = Runtime::new(move |cx| {
            let value = cx.signal("one");
            *saved.borrow_mut() = Some(value.clone());
            dynamic(move || Node::text(value.get()).id("label"))
        });
        let value = out.take().unwrap();
        let first = rt.shared_snapshot();
        assert!(Rc::ptr_eq(&first, &rt.shared_snapshot()));
        value.set("two").unwrap();
        rt.flush();
        assert_eq!(first.find("label").unwrap().text, "one");
        let second = rt.shared_snapshot();
        assert_eq!(second.find("label").unwrap().text, "two");
        let storage = Rc::as_ptr(&second);
        drop(second);
        value.set("three").unwrap();
        rt.flush();
        assert_eq!(
            Rc::as_ptr(&rt.retained.borrow().as_ref().unwrap().root),
            storage
        );
        assert_eq!(rt.semantics().find("label").unwrap().label, "three");
        let mut owned = rt.snapshot();
        owned.children.clear();
        assert_eq!(rt.shared_snapshot().find("label").unwrap().text, "three");
    }

    #[test]
    fn shared_snapshot_tracks_external_editor_changes_and_releases_unmounted_fields() {
        let editor = Editor::new("abc");
        let field = editor.clone();
        let out = Rc::new(RefCell::new(None));
        let saved = out.clone();
        let mut rt = Runtime::new(move |cx| {
            let show = cx.signal(true);
            *saved.borrow_mut() = Some(show.clone());
            let field = field.clone();
            dynamic(move || {
                show.get()
                    .then(|| Node::new(Kind::Input).id("field").editing(field.clone()))
            })
        });
        let state = || {
            rt.shared_snapshot()
                .find("field")
                .unwrap()
                .editing
                .clone()
                .unwrap()
        };
        assert!(!state().composing);
        editor.composition_start().unwrap();
        assert!(state().composing);
        editor.composition_cancel();
        editor.viewport(10., None, 2.);
        assert!(editor.scroll_by(5.));
        assert_eq!(state().scroll_y, 5.);
        editor.clone().with_password(true);
        assert_eq!(state().text, "•••");
        editor.set_read_only(true);
        assert!(state().read_only);
        let id = rt.shared_snapshot().find("field").unwrap().id;
        assert!(rt.editor(id).is_some());
        out.take().unwrap().set(false).unwrap();
        rt.flush();
        assert!(rt.editor(id).is_none());
        assert!(rt.shared_snapshot().find("field").is_none());
    }

    #[test]
    fn replacing_a_key_preserves_the_new_node_ref() {
        let r = NodeRef::default();
        let r2 = r.clone();
        let mut rt = Runtime::new(move |cx| {
            let k = cx.signal(1);
            let b = k.clone();
            let r = r2.clone();
            Node::fragment(vec![
                Node::widget(Widget::Button)
                    .id("change")
                    .on_click(move |_| {
                        b.set(2).unwrap();
                    }),
                dynamic(move || {
                    Node::new(Kind::Div)
                        .key(k.get())
                        .id("box")
                        .node_ref(r.clone())
                }),
            ])
        });
        let first = r.get().unwrap();
        rt.click_id("change");
        rt.flush();
        assert_eq!(r.get(), Some(rt.snapshot().find("box").unwrap().id));
        assert_ne!(r.get(), Some(first));
        drop(rt);
        assert_eq!(r.get(), None);
    }
    #[test]
    fn blocked_input_leaves_the_editor_unchanged() {
        for (disabled, hidden, modal) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let editor = Editor::new("orig");
            let field = Node::widget(Widget::TextInput)
                .id("field")
                .editing(editor.clone());
            let mut rt = Runtime::new(move |_| {
                Node::fragment(vec![
                    Node::new(Kind::Div)
                        .disabled(disabled)
                        .hidden(hidden)
                        .children(vec![field.clone()]),
                    Node::new(Kind::Div).modal(modal),
                ])
            });
            let id = rt.snapshot().find("field").unwrap().id;
            assert!(!rt.input(id, "changed".into(), true));
            assert!(!rt.edit_sync(id, "changed".into(), 7, 7, true));
            assert_eq!(editor.value(), "orig");
            assert!(!editor.is_composing());
        }
    }

    struct ReadsSignal(Signal<u32>);

    impl Clone for ReadsSignal {
        fn clone(&self) -> Self {
            assert_eq!(self.0.get(), 7);
            Self(self.0.clone())
        }
    }

    #[derive(Clone)]
    struct WritesOnDrop(Option<Signal<u32>>);

    impl Drop for WritesOnDrop {
        fn drop(&mut self) {
            if let Some(signal) = self.0.take() {
                let _ = signal.update(|value| *value += 1);
            }
        }
    }

    #[test]
    fn signal_clone_replacement_and_unmount_allow_access_to_live_scopes() {
        let saved = Rc::new(RefCell::new(None));
        let out = saved.clone();
        let mut runtime = Runtime::new(move |cx| {
            let count = cx.signal(7);
            let value = cx.signal(ReadsSignal(count.clone()));
            assert!(value.try_get().is_ok());
            let replace = cx.signal(WritesOnDrop(Some(count.clone())));
            replace.set(WritesOnDrop(None)).unwrap();
            assert_eq!(count.get(), 8);

            let show = cx.signal(true);
            *out.borrow_mut() = Some((show.clone(), count.clone()));
            dynamic(move || {
                if show.get() {
                    let count = count.clone();
                    Node::component("child", move |child| {
                        child.signal(WritesOnDrop(Some(count.clone())));
                        Node::text("child")
                    })
                } else {
                    Node::text("gone")
                }
            })
        });
        let (show, count) = saved.borrow().as_ref().unwrap().clone();
        show.set(false).unwrap();
        runtime.flush();
        assert_eq!(count.get(), 9);
    }

    #[test]
    fn many_independent_observers_settle_in_one_commit() {
        let saved = Rc::new(RefCell::new(None));
        let out = saved.clone();
        let mut runtime = Runtime::new(move |cx| {
            let value = cx.signal(0);
            *out.borrow_mut() = Some(value.clone());
            Node::fragment(
                (0..1_001)
                    .map(|_| {
                        let value = value.clone();
                        dynamic(move || Node::text(value.get().to_string()))
                    })
                    .collect(),
            )
        });
        saved.borrow().as_ref().unwrap().set(1).unwrap();
        assert_eq!(runtime.flush().components_rendered, 1_001);
        assert!(!runtime.needs_update());
    }

    #[test]
    #[should_panic(expected = "exceeded 1000 runs in one commit")]
    fn a_repeatedly_self_scheduled_observer_remains_bounded() {
        Runtime::new(|cx| {
            let value = cx.signal(0);
            dynamic(move || {
                let next = value.get() + 1;
                value.set(next).unwrap();
                Node::text(next.to_string())
            })
        });
    }

    #[test]
    fn memo_initializes_once_and_tracks_its_reads() {
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let saved = Rc::new(RefCell::new(None));
        let out = saved.clone();
        let mut runtime = Runtime::new(move |cx| {
            let input = cx.signal(2);
            let arg = input.clone();
            let counter = counter.clone();
            let output = cx.memo(move || {
                counter.set(counter.get() + 1);
                arg.get() * 2
            });
            *out.borrow_mut() = Some((input, output));
            Node::text("memo")
        });
        let (input, output) = saved.borrow().as_ref().unwrap().clone();
        assert_eq!((calls.get(), output.get()), (1, 4));
        input.set(3).unwrap();
        runtime.flush();
        assert_eq!((calls.get(), output.get()), (2, 6));
    }
}
