//! Fixed-height virtualization with bounded scopes and one retained focused row.
use crate::*;
use std::{ops::Range, rc::Rc};

fn clamp_offset(offset: f64, count: usize, row_height: f32, height: f32) -> f64 {
    if offset.is_finite() {
        offset.clamp(
            0.,
            (count as f64 * f64::from(row_height) - f64::from(height)).max(0.),
        )
    } else {
        0.
    }
}

fn row_range(offset: f64, count: usize, row_height: f32, height: f32) -> Range<usize> {
    let visible = (height / row_height).ceil() as usize;
    let first = (offset / f64::from(row_height)).floor() as usize;
    first.saturating_sub(visible.saturating_mul(2)).min(count)
        ..first
            .saturating_add(visible.saturating_mul(3))
            .saturating_add(1)
            .min(count)
}

fn indices(range: Range<usize>, retained: Option<usize>) -> Vec<usize> {
    let mut indices: Vec<_> = range.collect();
    indices.extend(retained);
    indices.sort_unstable();
    indices.dedup();
    indices
}

fn reveal_row(index: usize, offset: f64, row_height: f32, height: f32) -> f64 {
    let row = index as f64 * f64::from(row_height);
    if row < offset {
        row
    } else {
        offset.max(row + f64::from(row_height) - f64::from(height))
    }
}

fn virtual_content(
    count: usize,
    row_height: f32,
    offset: f64,
    rows: impl IntoIterator<Item = (usize, View)>,
) -> View {
    let mut children = Vec::new();
    let mut cursor = 0;
    for (index, row) in rows {
        if index > cursor {
            children.push(
                Node::new(Kind::Div).key(format!("gap-{cursor}")).style(
                    Style::column()
                        .gap(0.)
                        .height((index - cursor) as f32 * row_height),
                ),
            );
        }
        children.push(row);
        cursor = index + 1;
    }
    if cursor < count {
        children.push(
            Node::new(Kind::Div)
                .key("tail")
                .style(Style::column().height((count - cursor) as f32 * row_height)),
        );
    }
    Node::new(Kind::Div)
        .style(
            Style::column()
                .gap(0.)
                .height((count as f32 * row_height).max(1.))
                .translate(0., -offset as f32),
        )
        .children(children)
}

#[derive(Clone)]
pub struct VirtualListState {
    pub offset: Signal<f64>,
    pub focused: Signal<Option<usize>>,
    pub count: usize,
    pub row_height: f32,
    pub height: f32,
}
impl VirtualListState {
    pub fn new(cx: &Scope, count: usize, row_height: f32, height: f32) -> Self {
        assert!(
            count <= 1_000_000
                && row_height.is_finite()
                && row_height >= 1.
                && height.is_finite()
                && height >= 1.
        );
        Self {
            offset: cx.signal(0.),
            focused: cx.signal(None),
            count,
            row_height,
            height,
        }
    }
    pub fn scroll_to(&self, offset: f64) {
        if offset.is_finite() {
            let _ = self.offset.set(clamp_offset(
                offset,
                self.count,
                self.row_height,
                self.height,
            ));
        }
    }
    pub fn scroll_by(&self, delta: f64) {
        self.scroll_to(self.offset.get() + delta);
    }
    pub fn effective_offset(&self) -> f64 {
        clamp_offset(self.offset.get(), self.count, self.row_height, self.height)
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        row_range(
            self.effective_offset(),
            self.count,
            self.row_height,
            self.height,
        )
    }
}
pub fn virtual_list(state: VirtualListState, render: impl Fn(usize) -> View + 'static) -> View {
    let render = std::rc::Rc::new(render);
    dynamic(move || {
        let rows = indices(
            state.range(),
            state.focused.get().filter(|i| *i < state.count),
        )
        .into_iter()
        .map(|index| {
            let draw = render.clone();
            let height = state.row_height;
            let total = state.count;
            let focus = state.focused.clone();
            let list = state.clone();
            let row = Node::component("VirtualRow", move |_| {
                Node::new(Kind::Div)
                    .role("listitem")
                    .position(index + 1, total)
                    .style(Style::column().height(height).gap(0.).clip())
                    .on_focus({
                        let focus = focus.clone();
                        let list = list.clone();
                        move || {
                            let _ = focus.set(Some(index));
                            let offset = list.effective_offset();
                            let next = reveal_row(index, offset, height, list.height);
                            if next != offset {
                                list.scroll_to(next);
                            }
                        }
                    })
                    .children(vec![draw(index)])
            })
            .key(format!("row-{index}"));
            (index, row)
        });
        let mut node = Node::new(Kind::Div)
            .role("list")
            .label(format!("{} records", state.count))
            .style(Style::column().gap(0.).height(state.height).clip())
            .on_scroll({
                let state = state.clone();
                move |delta| state.scroll_by(delta)
            })
            .on_scroll_to({
                let state = state.clone();
                move |offset| state.scroll_to(offset)
            })
            .children(vec![virtual_content(
                state.count,
                state.row_height,
                state.effective_offset(),
                rows,
            )]);
        node.control.scroll_offset = Some(state.effective_offset());
        node
    })
}

/// A fixed-height table with stable record keys and one retained focused row.
#[derive(Clone)]
pub struct VirtualTableState<K: Clone + 'static> {
    rows: Signal<Rc<Vec<K>>>,
    offset: Signal<f64>,
    focused: Signal<Option<usize>>,
    row_height: f32,
    height: f32,
}

impl<K: Clone + Eq + 'static> VirtualTableState<K> {
    pub fn new(cx: &Scope, rows: Vec<K>, row_height: f32, height: f32) -> Self {
        assert!(
            rows.len() <= 1_000_000
                && row_height.is_finite()
                && row_height >= 1.
                && height.is_finite()
                && height >= 1.
        );
        Self {
            rows: cx.signal(Rc::new(rows)),
            offset: cx.signal(0.),
            focused: cx.signal(None),
            row_height,
            height,
        }
    }

    /// Replace the order or filter. With `reveal_focused`, a surviving focused
    /// record stays visible at its new position. Otherwise reset scrolling to the top.
    pub fn replace_rows(&self, rows: Vec<K>, reveal_focused: bool) {
        assert!(rows.len() <= 1_000_000);
        let old = self.rows.get();
        let focused = self
            .focused
            .get()
            .and_then(|index| old.get(index))
            .and_then(|key| rows.iter().position(|row| row == key));
        let offset = self.offset.get();
        let _ = self.rows.set(Rc::new(rows));
        let _ = self.focused.set(focused);
        let next = if reveal_focused {
            focused.map_or(0., |index| {
                reveal_row(index, offset, self.row_height, self.height)
            })
        } else {
            0.
        };
        self.scroll_to(next);
    }

    /// Bring a record in the current result set into view.
    pub fn reveal(&self, key: &K) -> bool {
        let Some(index) = self.rows.get().iter().position(|row| row == key) else {
            return false;
        };
        self.scroll_to(reveal_row(
            index,
            self.offset.get(),
            self.row_height,
            self.height,
        ));
        true
    }

    pub fn row_count(&self) -> usize {
        self.rows.get().len()
    }

    fn scroll_to(&self, offset: f64) {
        if offset.is_finite() {
            let _ = self.offset.set(clamp_offset(
                offset,
                self.row_count(),
                self.row_height,
                self.height,
            ));
        }
    }
}

/// Render a virtual table of keyed rows. The renderer supplies a row node and
/// its cells. Keys must have unique string representations within the table.
pub fn virtual_table<K: Clone + Eq + ToString + 'static>(
    state: VirtualTableState<K>,
    id: impl Into<String>,
    label: impl Into<String>,
    render: impl Fn(K) -> View + 'static,
) -> View {
    let (id, label) = (id.into(), label.into());
    dynamic(move || {
        let rows = state.rows.get();
        let count = rows.len();
        let height = state.row_height;
        let offset = state.offset.get();
        let window = indices(
            row_range(offset, count, height, state.height),
            state.focused.get(),
        );
        let visible = window.into_iter().map(|index| {
            let record = rows[index].clone();
            let key = record.to_string();
            let mut row = render(record);
            row.style = row.style.height(height).clip();
            let focus_state = state.clone();
            (
                index,
                row.role("row")
                    .key(format!("row-{key}"))
                    .id(format!("{id}-row-{key}"))
                    .position(index + 1, count)
                    .on_focus(move || {
                        if focus_state.focused.get() != Some(index) {
                            let _ = focus_state.focused.set(Some(index));
                        }
                        let offset = focus_state.offset.get();
                        let next = reveal_row(index, offset, height, focus_state.height);
                        if next != offset {
                            focus_state.scroll_to(next);
                        }
                    }),
            )
        });
        let mut node = Node::new(Kind::Div)
            .role("table")
            .id(&id)
            .label(&label)
            .style(Style::column().gap(0.).height(state.height).clip())
            .on_scroll({
                let state = state.clone();
                move |delta| state.scroll_to(state.offset.get() + delta)
            })
            .on_scroll_to({
                let state = state.clone();
                move |offset| state.scroll_to(offset)
            })
            .children(vec![virtual_content(count, height, offset, visible)]);
        node.control.scroll_offset = Some(offset);
        node.control.row_count = Some(count);
        node
    })
}
