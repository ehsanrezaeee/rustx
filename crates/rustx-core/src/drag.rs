use crate::Node;
use std::{any::Any, rc::Rc};

/// A colored drag preview in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct DragPreview {
    pub width: f64,
    pub height: f64,
    pub color: u32,
}

/// The Rust value and visual carried by an in-app drag.
pub struct DragItem {
    pub preview: DragPreview,
    payload: Box<dyn Any>,
}

impl DragItem {
    pub fn new<T: 'static>(payload: T, preview: DragPreview) -> Self {
        Self {
            preview,
            payload: Box::new(payload),
        }
    }

    pub(crate) fn payload(&self) -> &dyn Any {
        self.payload.as_ref()
    }
}

pub type DragSource = Rc<dyn Fn() -> Option<DragItem>>;
pub type DropTarget = Rc<dyn Fn(&dyn Any) -> bool>;

impl Node {
    /// Prepare a payload on pointer press. Returning `None` lets the
    /// pointer follow its ordinary click and movement behavior.
    pub fn drag_source(mut self, prepare: impl Fn() -> Option<DragItem> + 'static) -> Self {
        self.drag_source = Some(Rc::new(prepare));
        self
    }

    /// Accept drops carrying a Rust value of type `T`.
    pub fn on_drop<T: 'static>(mut self, drop: impl Fn(&T) + 'static) -> Self {
        self.drop_target = Some(Rc::new(move |payload| {
            if let Some(value) = payload.downcast_ref::<T>() {
                drop(value);
                true
            } else {
                false
            }
        }));
        self
    }
}
