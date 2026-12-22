//! Retain opaque canvas pixels between rectangle edits at the same camera.
use super::axis_aligned_rect;
use crate::layout::BoxNode;
use rustx_core::{
    drawing::{Camera, CanvasScene, Primitive},
    NodeId,
};
use std::ops::Range;
use tiny_skia::{IntRect, Pixmap, Rect};
use vello::kurbo::{Affine, Rect as LogicalRect};

#[derive(PartialEq)]
struct CanvasKey {
    id: NodeId,
    target: (u32, u32),
    rect: LogicalRect,
    camera: Camera,
    scale: f32,
    color: u32,
    radius: f32,
    clip: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Shape {
    transform: Affine,
    size: (f64, f64),
    fill: u32,
    radius: f64,
    pixels: IntRect,
}

pub(super) struct CanvasRaster {
    key: CanvasKey,
    shapes: Vec<Shape>,
    pixels: Pixmap,
}

pub(super) struct CanvasFrame {
    key: CanvasKey,
    region: IntRect,
    shapes: Vec<Shape>,
    // None means there is no compatible snapshot. A compatible frame with
    // unchanged shapes has an empty range.
    dirty_rows: Option<Range<i32>>,
}

impl CanvasFrame {
    pub(super) fn prepare(
        previous: Option<&CanvasRaster>,
        target: &Pixmap,
        b: &BoxNode,
        scale: f32,
        clip_bounds: Rect,
        scene: &CanvasScene,
        ids: &[usize],
    ) -> Option<Self> {
        let style = &b.node.style;
        let color = style.background?;
        if rustx_core::color_parts(color).3 != 255
            || !style.gradient_stops.is_empty()
            || style.gradient.is_some()
            || style.border.is_some()
            || style.opacity != 1.
            || ids.len() > 4096
            || target.width() > 8191
            || target.height() > 8191
            || [
                clip_bounds.left(),
                clip_bounds.top(),
                clip_bounds.right(),
                clip_bounds.bottom(),
            ]
            .iter()
            .any(|edge| edge.abs() > 8191.)
        {
            return None;
        }
        // The freshly painted background is fully opaque here, so reuse
        // does not depend on pixels painted by ancestors or siblings.
        let inset = style.radius.max(0.) * scale + 2.;
        let region = IntRect::from_ltrb(
            (clip_bounds.left() + inset).ceil().max(0.) as i32,
            (clip_bounds.top() + inset).ceil().max(0.) as i32,
            (clip_bounds.right() - inset)
                .floor()
                .min(target.width() as f32) as i32,
            (clip_bounds.bottom() - inset)
                .floor()
                .min(target.height() as f32) as i32,
        )?;
        if u64::from(region.width()) * u64::from(region.height()) * 4 > 8 * 1024 * 1024 {
            return None;
        }
        let key = CanvasKey {
            id: b.node.id,
            target: (target.width(), target.height()),
            rect: b.rect,
            camera: b.node.camera,
            scale,
            color,
            radius: style.radius,
            clip: style.clip,
        };

        let mut shapes = Vec::with_capacity(ids.len());
        for &id in ids {
            let shape = scene.shape(id);
            if rustx_core::color_parts(shape.fill).3 != 255 {
                return None;
            }
            let Primitive::Rect { radius } = shape.primitive else {
                return None;
            };
            let transform =
                crate::drawing::canvas_transform(shape, b.node.camera, (b.rect.x0, b.rect.y0));
            let size = (shape.bounds.width(), shape.bounds.height());
            let bounds = axis_aligned_rect(transform, size.0, size.1, scale)?;
            let bounds = Rect::from_ltrb(
                bounds.left() - 1.,
                bounds.top() - 1.,
                bounds.right() + 1.,
                bounds.bottom() + 1.,
            )?;
            shapes.push(Shape {
                transform,
                size,
                fill: shape.fill,
                radius,
                pixels: bounds.round_out()?,
            });
        }
        let dirty_rows = previous
            .filter(|old| old.key == key && old.shapes.len() == shapes.len())
            .map(|old| {
                let mut top = region.bottom();
                let mut bottom = region.top();
                for (prior, current) in old.shapes.iter().zip(&shapes) {
                    if prior != current {
                        top = top.min(prior.pixels.top().min(current.pixels.top()));
                        bottom = bottom.max(prior.pixels.bottom().max(current.pixels.bottom()));
                    }
                }
                top..bottom
            });
        Some(Self {
            key,
            region,
            shapes,
            dirty_rows,
        })
    }

    pub(super) fn paints(&self, index: usize) -> bool {
        let Some(dirty) = &self.dirty_rows else {
            return true;
        };
        let pixels = &self.shapes[index].pixels;
        // Outside the retained interior, always preserve the original paint.
        !self.region.contains(pixels) || (pixels.top() < dirty.end && pixels.bottom() > dirty.start)
    }

    pub(super) fn finish(
        self,
        previous: Option<CanvasRaster>,
        target: &mut Pixmap,
    ) -> Option<CanvasRaster> {
        let region = self.region;
        if let Some(mut old) = previous.filter(|old| {
            old.pixels.width() == region.width() && old.pixels.height() == region.height()
        }) {
            let dirty = self
                .dirty_rows
                .unwrap_or_else(|| region.top()..region.bottom());
            let stride = target.width() as usize * 4;
            let left = region.left() as usize * 4;
            let span = region.width() as usize * 4;
            let rows = target
                .data_mut()
                .chunks_exact_mut(stride)
                .skip(region.top() as usize)
                .take(region.height() as usize);
            for (row, (dest, saved)) in rows
                .zip(old.pixels.data_mut().chunks_exact_mut(span))
                .enumerate()
            {
                let dest = &mut dest[left..left + span];
                if dirty.contains(&(region.top() + row as i32)) {
                    saved.copy_from_slice(dest);
                } else {
                    dest.copy_from_slice(saved);
                }
            }
            old.key = self.key;
            old.shapes = self.shapes;
            return Some(old);
        }
        Some(CanvasRaster {
            key: self.key,
            shapes: self.shapes,
            pixels: target.clone_rect(region)?,
        })
    }
}
