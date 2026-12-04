use crate::{Engine, Point, Rect};
use rustx_core::{DispatchResult, DragItem, EventData, EventKind, NodeId};
use vello::kurbo::{RoundedRect, Vec2};

pub(crate) const PREVIEW_RADIUS: f64 = 6.;

pub(crate) struct DragGesture {
    pub(crate) source: NodeId,
    pub(crate) receiver: NodeId,
    pub(crate) pointer: u64,
    press: Point,
    position: Point,
    active: bool,
    item: Option<DragItem>,
}

impl Engine {
    pub(crate) fn prepare_drag(
        &mut self,
        target: NodeId,
        pointer: u64,
        press: Point,
        result: &mut DispatchResult,
    ) {
        if self.drag.is_some()
            || self.runtime.captured_pointer(pointer).is_some()
            || result.default_prevented
            || result.pointer_capture.is_some()
        {
            return;
        }
        let Some((source, item)) = self.runtime.prepare_drag(target, self.modal) else {
            return;
        };
        if self.runtime.capture_pointer(pointer, target) {
            self.drag = Some(DragGesture {
                source,
                receiver: target,
                pointer,
                press,
                position: press,
                active: false,
                item: Some(item),
            });
            result.pointer_capture = Some(target);
            result.drag_capture = true;
        }
    }

    pub(crate) fn drag_event(&mut self, event: &EventData) -> Option<DispatchResult> {
        if event.kind == EventKind::KeyDown
            && event.key == "Escape"
            && !event.composing
            && self.cancel_drag()
        {
            return Some(DispatchResult {
                handled: true,
                default_prevented: true,
                ..DispatchResult::default()
            });
        }
        let drag = self
            .drag
            .as_mut()
            .filter(|drag| drag.pointer == event.pointer_id)?;
        let point = Point::new(event.x, event.y);
        match event.kind {
            EventKind::PointerDown => {
                self.drag = None;
                self.runtime.release_pointer(event.pointer_id);
                self.dirty = true;
                None
            }
            EventKind::PointerMove => {
                drag.active |= point.distance(drag.press) >= 5.;
                if drag.active && drag.item.is_some() {
                    drag.position = point;
                    self.dirty = true;
                }
                Some(DispatchResult {
                    handled: true,
                    default_prevented: true,
                    ..DispatchResult::default()
                })
            }
            EventKind::PointerUp | EventKind::PointerCancel => {
                let drag = self.drag.take().unwrap();
                if event.kind == EventKind::PointerUp && !drag.active && drag.item.is_some() {
                    return None;
                }
                let pointer_released = self.runtime.release_pointer(drag.pointer);
                if event.kind == EventKind::PointerUp {
                    let (width, height) = self.viewport();
                    let viewport = Rect::new(0., 0., f64::from(width), f64::from(height));
                    if viewport.contains(point) {
                        if let (Some(item), Some(target)) = (drag.item, self.painter.hit(point)) {
                            self.runtime.drop_drag(target, self.modal, item);
                        }
                    }
                }
                self.dirty = true;
                Some(DispatchResult {
                    handled: true,
                    default_prevented: true,
                    pointer_released,
                    suppress_click: true,
                    ..DispatchResult::default()
                })
            }
            _ => None,
        }
    }

    pub(crate) fn cancel_drag(&mut self) -> bool {
        let cancelled = self
            .drag
            .as_mut()
            .is_some_and(|drag| drag.item.take().is_some());
        self.dirty |= cancelled;
        cancelled
    }

    /// The current drag preview in logical viewport coordinates.
    pub fn drag_preview(&self) -> Option<(RoundedRect, u32)> {
        let drag = self.drag.as_ref().filter(|drag| drag.active)?;
        let preview = drag.item.as_ref()?.preview;
        let rect = Rect::from_origin_size(
            drag.position + Vec2::new(10., 10.),
            (preview.width, preview.height),
        );
        (rect.is_finite() && preview.width > 0. && preview.height > 0.)
            .then(|| (RoundedRect::from_rect(rect, PREVIEW_RADIUS), preview.color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_core::{dynamic, DragPreview, Node, Style, Widget};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    fn button(id: &str) -> Node {
        Node::widget(Widget::Button)
            .id(id)
            .style(Style::row().width(80.).height(40.))
            .value(id)
    }

    fn preview() -> DragPreview {
        DragPreview {
            width: 30.,
            height: 20.,
            color: 0x55cc88,
        }
    }

    #[test]
    fn captured_drag_routes_by_geometry_and_payload_type() {
        struct Object(u32);
        let received = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(Cell::new(0));
        let unexpected = Rc::new(Cell::new(0));
        let mut engine = Engine::new({
            let received = received.clone();
            let clicks = clicks.clone();
            let unexpected = unexpected.clone();
            move |_| {
                let received = received.clone();
                let clicks = clicks.clone();
                let unexpected = unexpected.clone();
                Node::widget(Widget::Row)
                    .style(Style::row().gap(20.))
                    .children(vec![
                        button("source")
                            .drag_source(|| Some(DragItem::new(Object(42), preview())))
                            .on_click(move |_| clicks.set(clicks.get() + 1)),
                        button("incompatible")
                            .on_drop(move |_: &u32| unexpected.set(unexpected.get() + 1)),
                        Node::widget(Widget::Column)
                            .children(vec![button("child")])
                            .on_drop(move |object: &Object| received.borrow_mut().push(object.0)),
                    ])
                    .into()
            }
        });
        engine.frame(380., 200., 1.);
        let boxes = engine.boxes.as_ref().unwrap();
        let source = boxes.find("source").unwrap();
        let source_id = source.node.id;
        let press = source.rect.center();
        let incompatible = boxes.find("incompatible").unwrap().rect.center();
        let target = boxes.find("child").unwrap().rect.center();

        engine.pointer_down(press);
        engine.pointer_move(press + Vec2::new(3., 0.));
        assert!(engine.drag_preview().is_none());
        engine.pointer_up(press);
        assert_eq!(clicks.get(), 1);

        // A browser continues to send the captured source ID over the target.
        let pointer = |kind, point: Point| EventData::pointer(kind, 17, point.x, point.y);
        assert!(
            engine
                .dispatch(source_id, pointer(EventKind::PointerDown, press))
                .drag_capture
        );
        assert!(
            engine
                .dispatch(source_id, pointer(EventKind::PointerMove, target))
                .default_prevented
        );
        let (preview, color) = engine.drag_preview().unwrap();
        assert_eq!(preview.rect().origin(), target + Vec2::new(10., 10.));
        assert_eq!(color, 0x55cc88);
        let release = engine.dispatch(source_id, pointer(EventKind::PointerUp, target));
        assert!(release.pointer_released && release.suppress_click);
        assert_eq!(*received.borrow(), [42]);
        assert!(engine.drag_preview().is_none());

        for end in [incompatible, Point::new(-1., target.y)] {
            engine.pointer_down(press);
            engine.pointer_move(end);
            engine.pointer_up(end);
        }
        engine.pointer_down(press);
        engine.pointer_move(target);
        assert!(engine.key("Escape", false, false, false, false));
        assert!(engine.drag_preview().is_none());
        engine.pointer_up(target);
        assert_eq!(*received.borrow(), [42]);
        assert_eq!(unexpected.get(), 0);
        assert_eq!(clicks.get(), 1);
        assert_eq!(engine.runtime.captured_pointer(0), None);
    }

    #[test]
    fn removing_the_source_cancels_the_drag_and_releases_the_payload() {
        struct Payload(Rc<Cell<bool>>);
        impl Drop for Payload {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }
        let saved = Rc::new(RefCell::new(None));
        let disposed = Rc::new(Cell::new(false));
        let mut engine = Engine::new({
            let saved = saved.clone();
            let disposed = disposed.clone();
            move |cx| {
                let show = cx.signal(true);
                *saved.borrow_mut() = Some(show.clone());
                let disposed = disposed.clone();
                dynamic(move || {
                    if show.get() {
                        let disposed = disposed.clone();
                        button("source").drag_source(move || {
                            Some(DragItem::new(Payload(disposed.clone()), preview()))
                        })
                    } else {
                        Node::fragment(vec![])
                    }
                })
            }
        });
        engine.frame(200., 100., 1.);
        engine.pointer_down(Point::new(10., 10.));
        engine.pointer_move(Point::new(60., 55.));
        assert!(engine.drag_preview().is_some());
        saved.borrow().as_ref().unwrap().set(false).unwrap();
        engine.frame(200., 100., 1.);
        assert!(disposed.get());
        assert!(engine.drag_preview().is_none());
        assert_eq!(engine.runtime.captured_pointer(0), None);
    }
}
