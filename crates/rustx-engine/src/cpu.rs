//! Explicit software backend; layout and shaped glyph positions stay in Rust.
mod backdrop;
mod canvas_raster;

use self::canvas_raster::{CanvasFrame, CanvasRaster};
use crate::{layout::BoxNode, text::TextEngine};
use rustx_core::{drawing::Primitive, Kind};
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::*;
use vello::kurbo::{Affine, PathEl, Point as LayoutPoint, RoundedRect, Shape};
pub struct CpuRenderer {
    pub pixmap: Pixmap,
    fonts: HashMap<u64, fontdue::Font>,
    glyphs: crate::cache::BudgetCache<(u64, u16, u32), (fontdue::Metrics, Vec<u8>)>,
    canvas_clips: crate::cache::BudgetCache<CanvasClipKey, Rc<Mask>>,
    backdrop: Option<backdrop::Backdrop>,
    layers: crate::cache::BudgetCache<LayerKey, Rc<Pixmap>>,
    shadows: crate::cache::BudgetCache<ShadowKey, Pixmap>,
    canvas_raster: Option<CanvasRaster>,
    retained_canvas_this_frame: bool,
    focused: Option<u64>,
    hovered: Option<u64>,
    pub visited: usize,
    pub culled: usize,
    pub drawing_visible: usize,
    pub clear_color: u32,
    images: HashMap<String, Pixmap>,
    image_epoch: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LayerKey {
    scene: (u64, u64),
    zoom: u64,
    scale: u32,
    fonts: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ShadowKey {
    bounds: [u32; 4],
    dimensions: (u32, u32),
    radius: u32,
    blur: u32,
    color: u32,
    alpha: u32,
}

// Three box filters approximate a Gaussian in linear time. Transpose the
// output so both axes use contiguous reads, including for large panels.
fn blur_rows(src: &[u8], dst: &mut [u8], width: usize, radius: usize) {
    let height = src.len() / width;
    let diameter = (radius * 2 + 1) as u32;
    for (y, row) in src.chunks_exact(width).enumerate() {
        let mut sum = row[..radius.min(width)]
            .iter()
            .map(|&x| u32::from(x))
            .sum::<u32>();
        for x in 0..width {
            if let Some(&next) = row.get(x + radius) {
                sum += u32::from(next);
            }
            dst[x * height + y] = ((sum + diameter / 2) / diameter) as u8;
            if x >= radius {
                sum -= u32::from(row[x - radius]);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CanvasClipKey {
    bounds: [u64; 4],
    radius: u32,
    scale: u32,
    target: (u32, u32),
    repeated: bool,
}
struct CanvasClip<'a> {
    path: &'a Path,
    ancestor: Option<&'a Mask>,
    retain_pixels: bool,
}
fn path(rect: vello::kurbo::Rect, radius: f32, scale: f32) -> Path {
    let p = RoundedRect::from_rect(rect, radius as f64).to_path(0.1);
    geometry_path(&p, scale)
}
fn geometry_path(p: &vello::kurbo::BezPath, scale: f32) -> Path {
    let mut b = PathBuilder::new();
    for e in p.elements() {
        match e {
            PathEl::MoveTo(p) => b.move_to(p.x as f32 * scale, p.y as f32 * scale),
            PathEl::LineTo(p) => b.line_to(p.x as f32 * scale, p.y as f32 * scale),
            PathEl::QuadTo(p, q) => b.quad_to(
                p.x as f32 * scale,
                p.y as f32 * scale,
                q.x as f32 * scale,
                q.y as f32 * scale,
            ),
            PathEl::CurveTo(p, q, r) => b.cubic_to(
                p.x as f32 * scale,
                p.y as f32 * scale,
                q.x as f32 * scale,
                q.y as f32 * scale,
                r.x as f32 * scale,
                r.y as f32 * scale,
            ),
            PathEl::ClosePath => b.close(),
        }
    }
    b.finish().unwrap()
}
fn color(v: u32, alpha: f32) -> Color {
    let (r, g, b, a) = rustx_core::color_parts(v);
    let combined = ((f32::from(a) / 255.) * alpha.clamp(0., 1.) * 255.).round() as u8;
    Color::from_rgba8(r, g, b, combined)
}

fn axis_aligned_rect(transform: Affine, width: f64, height: f64, scale: f32) -> Option<Rect> {
    let [_, y_axis_skew, x_axis_skew, _, _, _] = transform.as_coeffs();
    if y_axis_skew != 0. || x_axis_skew != 0. {
        return None;
    }
    let start = transform * LayoutPoint::ORIGIN;
    let end = transform * LayoutPoint::new(width, height);
    let [x0, y0, x1, y1] = [
        start.x as f32 * scale,
        start.y as f32 * scale,
        end.x as f32 * scale,
        end.y as f32 * scale,
    ];
    Rect::from_ltrb(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
}

fn pixel_aligned(rect: Rect, limit: f32) -> bool {
    // Both limits fit exactly in i32. A round trip tests the scanner's
    // actual integer edges without computing four floating remainders.
    [rect.left(), rect.top(), rect.right(), rect.bottom()]
        .iter()
        .all(|edge| edge.abs() <= limit && *edge == (*edge as i32) as f32)
}

// With integral edges, opaque paint and no mask every covered pixel is
// replaced. Clip to the actual target too (it may be an opacity layer).
#[inline(always)]
fn fill_opaque(target: &mut Pixmap, rect: Rect, rgb: u32) {
    let stride = target.width() as usize;
    let left = (rect.left() as usize).min(stride);
    let right = (rect.right() as usize).min(stride);
    let top = (rect.top() as usize).min(target.height() as usize);
    let bottom = (rect.bottom() as usize).min(target.height() as usize);
    let ink = PremultipliedColorU8::from_rgba((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
        .unwrap();
    let pixels = &mut target.pixels_mut()[top * stride..bottom * stride];
    if left == 0 && right == stride {
        pixels.fill(ink);
    } else {
        for row in pixels.chunks_exact_mut(stride) {
            row[left..right].fill(ink);
        }
    }
}

// Unit-scale, integer translations are common for cached layers. Avoid
// texture sampling and skip transparent pixels altogether.
fn composite(target: &mut Pixmap, left: i32, top: i32, image: &Pixmap, mask: Option<&Mask>) {
    if mask.is_some() {
        target.draw_pixmap(
            left,
            top,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            mask,
        );
        return;
    }
    composite_region(
        target,
        left,
        top,
        image,
        IntRect::from_xywh(0, 0, image.width(), image.height()).unwrap(),
    );
}

fn composite_region(target: &mut Pixmap, left: i32, top: i32, image: &Pixmap, rect: IntRect) {
    let stride = target.width() as usize;
    let sw = image.width() as usize;
    let sx = left.saturating_neg().max(rect.left()) as usize;
    let x = (left + sx as i32) as usize;
    let width = stride
        .saturating_sub(x)
        .min((rect.right() as usize).saturating_sub(sx));
    let sy = top.saturating_neg().max(rect.top()) as usize;
    let y = (top + sy as i32) as usize;
    let height = (target.height() as usize)
        .saturating_sub(y)
        .min((rect.bottom() as usize).saturating_sub(sy));
    if width == 0 || height == 0 {
        return;
    }
    for row in 0..height {
        let start = (sy + row) * sw + sx;
        let src = &image.data()[start * 4..(start + width) * 4];
        let start = (y + row) * stride + x;
        let dst = &mut target.data_mut()[start * 4..(start + width) * 4];
        for (src, dst) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            match src[3] {
                0 => (),
                255 => dst.copy_from_slice(src),
                a => {
                    let inv = u16::from(255 - a);
                    for i in 0..4 {
                        dst[i] = src[i] + ((u16::from(dst[i]) * inv + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

impl CpuRenderer {
    pub fn drag_preview(&mut self, preview: Option<(RoundedRect, u32)>, scale: f32) {
        if let Some((shape, ink)) = preview {
            let mut paint = Paint::default();
            paint.set_color(color(ink, 1.));
            self.pixmap.fill_path(
                &geometry_path(&shape.to_path(0.1), scale),
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn new(w: u32, h: u32) -> Self {
        Self {
            pixmap: Pixmap::new(w, h).unwrap(),
            fonts: HashMap::new(),
            glyphs: crate::cache::BudgetCache::new(1024, 2 * 1024 * 1024),
            canvas_clips: crate::cache::BudgetCache::new(2, 2 * 1024 * 1024),
            backdrop: None,
            layers: crate::cache::BudgetCache::new(32, 24 * 1024 * 1024),
            shadows: crate::cache::BudgetCache::new(48, 16 * 1024 * 1024),
            canvas_raster: None,
            retained_canvas_this_frame: false,
            focused: None,
            hovered: None,
            visited: 0,
            culled: 0,
            drawing_visible: 0,
            clear_color: 0x0b1018,
            images: HashMap::new(),
            image_epoch: u64::MAX,
        }
    }
    // Standalone overlay calls must reconstruct the same clip chain as walk().
    fn overlay_target<'a>(
        &self,
        root: &'a BoxNode,
        id: u64,
        scale: f32,
    ) -> Option<(&'a BoxNode, Option<Mask>)> {
        if root.node.id == id {
            return Some((root, None));
        }
        let (target, mut clip) = root
            .children
            .iter()
            .find_map(|child| self.overlay_target(child, id, scale))?;
        if root.node.style.clip {
            let p = path(root.rect, root.node.style.radius, scale);
            if let Some(mask) = &mut clip {
                mask.intersect_path(&p, FillRule::Winding, true, Transform::identity());
            } else {
                let mut mask = Mask::new(self.pixmap.width(), self.pixmap.height())?;
                mask.fill_path(&p, FillRule::Winding, true, Transform::identity());
                clip = Some(mask);
            }
        }
        Some((target, clip))
    }
    pub fn focus(&mut self, root: &BoxNode, id: Option<u64>, scale: f32) {
        if let Some((b, clip)) = id.and_then(|id| self.overlay_target(root, id, scale)) {
            self.paint_focus(b, scale, clip.as_ref());
        }
    }
    fn paint_focus(&mut self, b: &BoxNode, scale: f32, mask: Option<&Mask>) {
        let p = path(b.rect.inset(2.), b.node.style.radius, scale);
        let mut paint = Paint::default();
        paint.set_color(color(b.node.style.focus_color, 1.));
        self.pixmap.stroke_path(
            &p,
            &paint,
            &Stroke {
                width: 2. * scale,
                ..Default::default()
            },
            Transform::identity(),
            mask,
        );
    }
    pub fn editing(&mut self, root: &BoxNode, id: Option<u64>, text: &mut TextEngine, scale: f32) {
        if let Some((b, clip)) = id.and_then(|id| self.overlay_target(root, id, scale)) {
            self.paint_editing(b, text, scale, clip.as_ref());
        }
    }
    fn paint_editing(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
        ancestor: Option<&Mask>,
    ) {
        let decorations = crate::editing::decorations(b, text);
        if decorations.is_empty() {
            return;
        }
        let mut clip = Mask::new(self.pixmap.width(), self.pixmap.height()).unwrap();
        clip.fill_path(
            &path(b.rect, b.node.style.radius, scale),
            FillRule::Winding,
            true,
            Transform::identity(),
        );
        if let Some(parent) = ancestor {
            for (a, b) in clip.data_mut().iter_mut().zip(parent.data()) {
                *a = ((*a as u16 * *b as u16) / 255) as u8;
            }
        }
        for (rect, ink, alpha) in decorations {
            let mut paint = Paint::default();
            paint.set_color(color(ink, alpha));
            self.pixmap.fill_path(
                &path(rect, 0., scale),
                &paint,
                FillRule::Winding,
                Transform::identity(),
                Some(&clip),
            );
        }
    }
    pub fn sync_images(&mut self, scene: &crate::scene::SceneEngine) {
        if self.image_epoch != scene.epoch {
            self.layers.clear();
            self.backdrop = None;
            self.images.clear();
            for (key, image) in &scene.images {
                self.image(key.clone(), image.width, image.height, {
                    let mut bytes = image.data.data().to_vec();
                    for p in bytes.chunks_exact_mut(4) {
                        p[3] = (p[3] as f32 * image.alpha.clamp(0., 1.)).round() as u8;
                    }
                    bytes
                });
            }
            self.image_epoch = scene.epoch;
        }
    }
    pub fn image(&mut self, key: impl Into<String>, w: u32, h: u32, mut rgba: Vec<u8>) {
        for p in rgba.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] = ((p[c] as u16 * p[3] as u16 + 127) / 255) as u8;
            }
        }
        if let Some(p) = IntSize::from_wh(w, h).and_then(|size| Pixmap::from_vec(rgba, size)) {
            self.layers.clear();
            self.backdrop = None;
            self.images.insert(key.into(), p);
        }
    }
    pub fn draw(&mut self, root: &BoxNode, text: &mut TextEngine, w: u32, h: u32, scale: f32) {
        self.draw_with_focus(root, text, w, h, scale, None)
    }
    pub fn draw_with_focus(
        &mut self,
        root: &BoxNode,
        text: &mut TextEngine,
        w: u32,
        h: u32,
        scale: f32,
        focused: Option<u64>,
    ) {
        self.draw_with_state(root, text, w, h, scale, focused, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with_state(
        &mut self,
        root: &BoxNode,
        text: &mut TextEngine,
        w: u32,
        h: u32,
        scale: f32,
        focused: Option<u64>,
        hovered: Option<u64>,
    ) {
        self.focused = focused;
        self.hovered = hovered;
        if self.pixmap.width() != w || self.pixmap.height() != h {
            self.pixmap = Pixmap::new(w.max(1), h.max(1)).unwrap();
        }
        self.visited = 0;
        self.culled = 0;
        self.drawing_visible = 0;
        self.retained_canvas_this_frame = false;
        if self.draw_over_backdrop(root, text, scale).is_none() {
            self.backdrop = None;
            self.pixmap.fill(color(self.clear_color, 1.));
            self.walk(root, text, scale, None, 1.);
        }
        if !self.retained_canvas_this_frame {
            self.canvas_raster = None;
        }
    }
    fn walk(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
        mask: Option<&Mask>,
        alpha: f32,
    ) {
        self.visited += 1;
        let viewport = vello::kurbo::Rect::new(
            0.,
            0.,
            self.pixmap.width() as f64 / scale as f64,
            self.pixmap.height() as f64 / scale as f64,
        );
        let extent = b.node.style.shadow.map_or(b.rect, |s| {
            b.rect.union(
                (b.rect + vello::kurbo::Vec2::new(s.offset.0 as f64, s.offset.1 as f64))
                    .inflate(s.blur as f64 * 3., s.blur as f64 * 3.),
            )
        });
        if extent.intersect(viewport).area() <= 0. && b.node.style.clip {
            self.culled += 1;
            return;
        }
        if b.node.style.opacity < 1. {
            fn extent(b: &BoxNode) -> vello::kurbo::Rect {
                let mut r = b.rect;
                if let Some(s) = b.node.style.shadow {
                    r = r.union(
                        (b.rect + vello::kurbo::Vec2::new(s.offset.0 as f64, s.offset.1 as f64))
                            .inflate(s.blur as f64 * 3., s.blur as f64 * 3.),
                    );
                }
                if !b.node.style.clip {
                    for c in &b.children {
                        r = r.union(extent(c));
                    }
                }
                r
            }
            let r = extent(b).intersect(viewport);
            if r.area() <= 0. {
                return;
            }
            let left = (r.x0 * scale as f64).floor().max(0.) as u32;
            let top = (r.y0 * scale as f64).floor().max(0.) as u32;
            let width = ((r.x1 * scale as f64).ceil() as u32 - left).max(1);
            let height = ((r.y1 * scale as f64).ceil() as u32 - top).max(1);
            let mut layer = Pixmap::new(width, height).unwrap();
            let mut shifted = b.clone();
            shifted.translate(vello::kurbo::Vec2::new(
                -(left as f64) / scale as f64,
                -(top as f64) / scale as f64,
            ));
            let cropped = mask.map(|mask| {
                let mut m = Mask::new(width, height).unwrap();
                for y in 0..height {
                    let from = ((top + y) * mask.width() + left) as usize;
                    let to = (y * width) as usize;
                    m.data_mut()[to..to + width as usize]
                        .copy_from_slice(&mask.data()[from..from + width as usize]);
                }
                m
            });
            std::mem::swap(&mut self.pixmap, &mut layer);
            self.paint_node(&shifted, text, scale, cropped.as_ref(), 1., true);
            std::mem::swap(&mut self.pixmap, &mut layer);
            self.pixmap.draw_pixmap(
                left as i32,
                top as i32,
                layer.as_ref(),
                &PixmapPaint {
                    opacity: (alpha * b.node.style.opacity).clamp(0., 1.),
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        } else {
            self.paint_node(b, text, scale, mask, alpha, true);
        }
    }
    fn paint_node(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
        mask: Option<&Mask>,
        alpha: f32,
        descend: bool,
    ) {
        let is_hovered = self.hovered == Some(b.node.id) && b.node.style.hover.is_some();
        let eff_style: std::borrow::Cow<'_, rustx_core::Style> = if is_hovered {
            std::borrow::Cow::Owned(b.node.style.with_hover())
        } else {
            std::borrow::Cow::Borrowed(&b.node.style)
        };
        let s = eff_style.as_ref();
        let rect = if s.translate != b.node.style.translate {
            b.rect
                + vello::kurbo::Vec2::new(
                    f64::from(s.translate.0 - b.node.style.translate.0),
                    f64::from(s.translate.1 - b.node.style.translate.1),
                )
        } else {
            b.rect
        };
        let p = path(rect, s.radius, scale);
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if s.backdrop_blur > 0. {
            self.blur_backdrop(&p, mask, s.backdrop_blur * scale);
        }
        if let Some(shadow) = s.shadow {
            self.paint_shadow(b, shadow, scale, mask, alpha);
        }
        if !s.gradient_stops.is_empty() {
            let ((x0, y0), (x1, y1)) =
                crate::scene::gradient_endpoints(s.gradient_angle, rect.width(), rect.height());
            let stops: Vec<GradientStop> = s
                .gradient_stops
                .iter()
                .map(|&(pos, col)| GradientStop::new(pos, color(col, alpha)))
                .collect();
            if let Some(shader) = LinearGradient::new(
                Point::from_xy((rect.x0 + x0) as f32 * scale, (rect.y0 + y0) as f32 * scale),
                Point::from_xy((rect.x0 + x1) as f32 * scale, (rect.y0 + y1) as f32 * scale),
                stops,
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = shader;
                self.pixmap
                    .fill_path(&p, &paint, FillRule::Winding, Transform::identity(), mask);
            }
        } else if let Some((a, z)) = s.gradient {
            let ((x0, y0), (x1, y1)) =
                crate::scene::gradient_endpoints(s.gradient_angle, rect.width(), rect.height());
            if let Some(shader) = LinearGradient::new(
                Point::from_xy((rect.x0 + x0) as f32 * scale, (rect.y0 + y0) as f32 * scale),
                Point::from_xy((rect.x0 + x1) as f32 * scale, (rect.y0 + y1) as f32 * scale),
                vec![
                    GradientStop::new(0., color(a, alpha)),
                    GradientStop::new(1., color(z, alpha)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = shader;
                self.pixmap
                    .fill_path(&p, &paint, FillRule::Winding, Transform::identity(), mask);
            }
        } else if let Some(c) = s.background {
            if mask.is_none()
                && alpha == 1.
                && rustx_core::color_parts(c).3 == 255
                && s.radius == 0.
                && pixel_aligned(p.bounds(), 8191.)
            {
                fill_opaque(&mut self.pixmap, p.bounds(), c);
            } else {
                paint.set_color(color(c, alpha));
                self.pixmap
                    .fill_path(&p, &paint, FillRule::Winding, Transform::identity(), mask);
            }
        }
        if let Some((w, c)) = s.border {
            paint.set_color(color(c, alpha));
            let border = path(rect.inset(-f64::from(w) * 0.5), s.radius, scale);
            self.pixmap.stroke_path(
                &border,
                &paint,
                &Stroke {
                    width: w * scale,
                    ..Default::default()
                },
                Transform::identity(),
                mask,
            );
        }
        let decorations = crate::controls::decorations(b);
        let canvas_owns_clip =
            b.node.kind == Kind::Canvas && b.children.is_empty() && decorations.is_empty();
        let clip = if (s.clip && !canvas_owns_clip) || b.node.kind == Kind::Image {
            let mut clip = Mask::new(self.pixmap.width(), self.pixmap.height()).unwrap();
            clip.fill_path(&p, FillRule::Winding, true, Transform::identity());
            if let Some(parent) = mask {
                for (a, b) in clip.data_mut().iter_mut().zip(parent.data()) {
                    *a = ((*a as u16 * *b as u16) / 255) as u8;
                }
            }
            Some(clip)
        } else {
            None
        };
        let child_mask = clip.as_ref().or(mask);
        let paint_text = (matches!(b.node.kind, Kind::Text | Kind::Input)
            || (b.node.kind == Kind::Button && !crate::layout::has_element_children(&b.node)))
            && b.node.role != Some("slider");
        if paint_text {
            let label_inset = crate::controls::label_inset(&b.node);
            let raw_text = b.node.text_content();
            let (display_text, is_placeholder) = if b.node.kind == Kind::Input
                && raw_text.is_empty()
                && b.node.control.placeholder.is_some()
            {
                (b.node.control.placeholder.clone().unwrap_or_default(), true)
            } else {
                (raw_text, false)
            };
            if !display_text.is_empty() {
                let mut typography = s.typography.clone();
                if b.node.editing.is_some() {
                    typography.max_lines = None;
                }
                let shaped = text.shape_with_typography(
                    &display_text,
                    s.font_size,
                    (rect.width() as f32 - s.padding_horizontal() - label_inset).max(1.),
                    s.text_align,
                    s.text_direction,
                    &typography,
                );
                let inner_h = (rect.height() as f32 - s.padding_vertical()).max(0.);
                let center_y = b.node.kind == Kind::Button
                    || (b.node.kind == Kind::Text
                        && (s.align == rustx_core::Align::Center
                            || s.justify == rustx_core::Justify::Center));
                let y_extra = if center_y {
                    ((inner_h - shaped.height) * 0.5).max(0.)
                } else {
                    0.
                };
                let text_alpha = if is_placeholder { alpha * 0.45 } else { alpha };
                self.paint_text(
                    &shaped,
                    vello::kurbo::Affine::translate((
                        rect.x0 + f64::from(s.padding_left() + label_inset),
                        rect.y0 + f64::from(s.padding_top() + y_extra)
                            - f64::from(b.node.editing.as_ref().map_or(0., |e| e.scroll_y)),
                    )),
                    s.color,
                    child_mask,
                    text_alpha,
                    scale,
                );
            }
        }
        if b.node.kind == Kind::Image {
            if let Some(image) = self.images.get(&b.node.text) {
                let t = Transform::from_scale(
                    b.rect.width() as f32 * scale / image.width() as f32,
                    b.rect.height() as f32 * scale / image.height() as f32,
                )
                .post_translate(b.rect.x0 as f32 * scale, b.rect.y0 as f32 * scale);
                self.pixmap.draw_pixmap(
                    0,
                    0,
                    image.as_ref(),
                    &PixmapPaint {
                        opacity: alpha,
                        quality: FilterQuality::Bilinear,
                        ..Default::default()
                    },
                    t,
                    child_mask,
                );
            }
        }
        for (rect, ink) in decorations {
            let mut control_paint = Paint::default();
            control_paint.set_color(color(ink, alpha));
            self.pixmap.fill_path(
                &geometry_path(&rect, scale),
                &control_paint,
                FillRule::Winding,
                Transform::identity(),
                child_mask,
            );
        }
        if self.focused == Some(b.node.id) {
            self.paint_editing(b, text, scale, mask);
            self.paint_focus(b, scale, mask);
        }
        if b.node.kind == Kind::Canvas {
            self.paint_canvas(
                b,
                text,
                scale,
                CanvasClip {
                    path: &p,
                    ancestor: mask,
                    retain_pixels: canvas_owns_clip,
                },
                alpha,
            );
        }
        if descend {
            for c in &b.children {
                self.walk(c, text, scale, child_mask, alpha)
            }
        }
    }
    fn paint_shadow(
        &mut self,
        b: &BoxNode,
        shadow: rustx_core::Shadow,
        scale: f32,
        mask: Option<&Mask>,
        alpha: f32,
    ) {
        let shifted =
            b.rect + vello::kurbo::Vec2::new(shadow.offset.0 as f64, shadow.offset.1 as f64);
        let extent = shifted.inflate(shadow.blur as f64 * 3. + 1., shadow.blur as f64 * 3. + 1.);
        let left = (extent.x0 * scale as f64).floor() as i32;
        let top = (extent.y0 * scale as f64).floor() as i32;
        let w = (extent.width() * scale as f64).ceil().max(1.) as u32;
        let h = (extent.height() * scale as f64).ceil().max(1.) as u32;
        if w as u64 * h as u64 > 16_777_216 {
            return;
        }
        let local = shifted
            + vello::kurbo::Vec2::new(-(left as f64) / scale as f64, -(top as f64) / scale as f64);
        if left >= self.pixmap.width() as i32
            || top >= self.pixmap.height() as i32
            || left + w as i32 <= 0
            || top + h as i32 <= 0
        {
            return;
        }
        let key = ShadowKey {
            bounds: [local.x0, local.y0, local.x1, local.y1].map(|v| (v as f32 * scale).to_bits()),
            dimensions: (w, h),
            radius: (b.node.style.radius * scale).to_bits(),
            blur: (shadow.blur * scale).to_bits(),
            color: shadow.color,
            alpha: alpha.to_bits(),
        };
        let draw = |target: &mut Pixmap, image: &Pixmap| {
            composite(target, left, top, image, mask);
        };
        if let Some(image) = self.shadows.get(&key) {
            draw(&mut self.pixmap, image);
            return;
        }
        let mut m = Mask::new(w, h).unwrap();
        m.fill_path(
            &path(local, b.node.style.radius, scale),
            FillRule::Winding,
            true,
            Transform::identity(),
        );
        let sigma = shadow.blur * scale;
        let mut tmp = vec![0; m.data().len()];
        // Each box of radius r contributes r*(r+1)/3 to the variance.
        let small = ((sigma * sigma + 0.25).sqrt() - 0.5).floor();
        let wide = ((sigma * sigma - small * (small + 1.)) * 1.5 / (small + 1.)).round() as usize;
        for i in 0..3 {
            let radius = small as usize + usize::from(i < wide);
            if radius > 0 {
                blur_rows(m.data(), &mut tmp, w as usize, radius);
                blur_rows(&tmp, m.data_mut(), h as usize, radius);
            }
        }
        let mut image = Pixmap::new(w, h).unwrap();
        let (sr, sg, sb, sa) = rustx_core::color_parts(shadow.color);
        let shadow_alpha = alpha * (f32::from(sa) / 255.);
        for (pixel, &a) in image.data_mut().chunks_exact_mut(4).zip(m.data()) {
            let a = (f32::from(a) * shadow_alpha).clamp(0., 255.) as u16;
            pixel[0] = (u16::from(sr) * a / 255) as u8;
            pixel[1] = (u16::from(sg) * a / 255) as u8;
            pixel[2] = (u16::from(sb) * a / 255) as u8;
            pixel[3] = a as u8;
        }
        draw(&mut self.pixmap, &image);
        let bytes = image.data().len();
        self.shadows.insert(key, image, bytes);
    }
    pub fn glyph_stats(&self) -> (usize, usize) {
        (self.glyphs.len(), self.glyphs.bytes())
    }
    fn paint_text(
        &mut self,
        shaped: &crate::text::Shaped,
        transform: vello::kurbo::Affine,
        ink: u32,
        mask: Option<&Mask>,
        alpha: f32,
        scale: f32,
    ) {
        for run in &shaped.runs {
            let font_id = run.font.data.id();
            if !self.fonts.contains_key(&font_id) {
                if self.fonts.len() >= 16 {
                    self.fonts.clear();
                }
                if let Ok(font) = fontdue::Font::from_bytes(
                    run.font.data.data(),
                    fontdue::FontSettings {
                        collection_index: run.font.index,
                        ..Default::default()
                    },
                ) {
                    self.fonts.insert(font_id, font);
                } else {
                    continue;
                }
            }
            for g in &run.glyphs {
                let size = run.size * scale;
                let key = (font_id, g.id as u16, size.to_bits());
                if self.glyphs.get(&key).is_none() {
                    let data = self.fonts[&font_id].rasterize_indexed(g.id as u16, size);
                    let n = data.1.len() + std::mem::size_of::<fontdue::Metrics>();
                    self.glyphs.insert(key, data, n);
                }
                let Some((m, bytes)) = self.glyphs.get(&key) else {
                    continue;
                };
                if m.width == 0 || m.height == 0 {
                    continue;
                }
                let local = vello::kurbo::Affine::translate((
                    g.x as f64 + m.xmin as f64 / scale as f64,
                    g.y as f64 - (m.height as f64 + m.ymin as f64) / scale as f64,
                )) * vello::kurbo::Affine::scale(1. / scale as f64);
                let t = (vello::kurbo::Affine::scale(scale as f64) * transform * local).as_coeffs();
                // Long pages still contain text outside the target. Reject
                // translated glyphs before allocating and tinting their bitmap.
                if let [1., 0., 0., 1., x, y] = t {
                    if x + (m.width as f64) < -1.
                        || y + (m.height as f64) < -1.
                        || x > self.pixmap.width() as f64 + 1.
                        || y > self.pixmap.height() as f64 + 1.
                    {
                        continue;
                    }
                }
                let (ir, ig, ib, ia) = rustx_core::color_parts(ink);
                let eff_alpha = alpha * (f32::from(ia) / 255.);
                let mut glyph = Pixmap::new(m.width as u32, m.height as u32).unwrap();
                for (dst, a) in glyph.data_mut().chunks_exact_mut(4).zip(bytes) {
                    let a = (*a as f32 * eff_alpha) as u16;
                    dst[0] = (u16::from(ir) * a / 255) as u8;
                    dst[1] = (u16::from(ig) * a / 255) as u8;
                    dst[2] = (u16::from(ib) * a / 255) as u8;
                    dst[3] = a as u8;
                }
                let paint_cfg = PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                };
                self.pixmap.draw_pixmap(
                    0,
                    0,
                    glyph.as_ref(),
                    &paint_cfg,
                    Transform::from_row(
                        t[0] as f32,
                        t[1] as f32,
                        t[2] as f32,
                        t[3] as f32,
                        t[4] as f32,
                        t[5] as f32,
                    ),
                    mask,
                );
                if run.fake_bold {
                    self.pixmap.draw_pixmap(
                        0,
                        0,
                        glyph.as_ref(),
                        &paint_cfg,
                        Transform::from_row(
                            t[0] as f32,
                            t[1] as f32,
                            t[2] as f32,
                            t[3] as f32,
                            t[4] as f32 + 0.55 * scale,
                            t[5] as f32,
                        ),
                        mask,
                    );
                }
            }
        }
    }
    // Cache in world coordinates, independent of the current viewport and
    // ancestor clips. Apply clipping only when compositing the layer.
    fn cached_layer(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
        clip: &CanvasClip<'_>,
    ) -> Option<()> {
        let scene = b.node.drawing.as_ref()?;
        let camera = b.node.camera;
        let key = LayerKey {
            scene: scene.identity(),
            zoom: camera.zoom.to_bits(),
            scale: scale.to_bits(),
            fonts: text.epoch,
        };
        let mut bounds = scene.shape(0).paint_bounds();
        for index in 1..scene.len() {
            let r = scene.shape(index).paint_bounds();
            bounds.x0 = bounds.x0.min(r.x0);
            bounds.x1 = bounds.x1.max(r.x1);
            bounds.y0 = bounds.y0.min(r.y0);
            bounds.y1 = bounds.y1.max(r.y1);
        }
        let density = camera.zoom * f64::from(scale);
        let x = (bounds.x0 * density).floor() - 2.;
        let y = (bounds.y0 * density).floor() - 2.;
        let w = ((bounds.x1 * density).ceil() - x + 2.) as u32;
        let h = ((bounds.y1 * density).ceil() - y + 2.) as u32;
        if w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 4_194_304 {
            return None;
        }
        let layer = if let Some(image) = self.layers.get(&key) {
            self.drawing_visible += scene.len();
            image.clone()
        } else {
            let mut local = b.clone();
            local.rect = vello::kurbo::Rect::new(
                0.,
                0.,
                f64::from(w) / f64::from(scale),
                f64::from(h) / f64::from(scale),
            );
            local.node.camera.x = x / density;
            local.node.camera.y = y / density;
            local.node.style.radius = 0.;
            local.node.style.clip = false;
            let mut layer = Pixmap::new(w, h)?;
            std::mem::swap(&mut self.pixmap, &mut layer);
            self.paint_canvas(
                &local,
                text,
                scale,
                CanvasClip {
                    path: &path(local.rect, 0., scale),
                    ancestor: None,
                    retain_pixels: false,
                },
                1.,
            );
            std::mem::swap(&mut self.pixmap, &mut layer);
            let image = Rc::new(layer);
            self.layers.insert(key, image.clone(), image.data().len());
            image
        };
        let left = (b.rect.x0 * f64::from(scale) + x - camera.x * density).round();
        let top = (b.rect.y0 * f64::from(scale) + y - camera.y * density).round();
        let r = clip.path.bounds();
        if left >= f64::from(r.right())
            || top >= f64::from(r.bottom())
            || left + f64::from(w) <= f64::from(r.left())
            || top + f64::from(h) <= f64::from(r.top())
        {
            return Some(());
        }
        let inset = b.node.style.radius * scale;
        let mask =
            if b.node.style.radius == 0. && pixel_aligned(r, 8191.) && clip.ancestor.is_none() {
                let Some(rect) = IntRect::from_ltrb(
                    (r.left() as i32 - left as i32).max(0),
                    (r.top() as i32 - top as i32).max(0),
                    (r.right() as i32 - left as i32).min(w as i32),
                    (r.bottom() as i32 - top as i32).min(h as i32),
                ) else {
                    return Some(());
                };
                composite_region(&mut self.pixmap, left as i32, top as i32, &layer, rect);
                return Some(());
            } else if left >= f64::from(r.left() + inset)
                && top >= f64::from(r.top() + inset)
                && left + f64::from(w) <= f64::from(r.right() - inset)
                && top + f64::from(h) <= f64::from(r.bottom() - inset)
            {
                None
            } else {
                Some(self.canvas_clip(b, scale, clip.path, clip.ancestor))
            };
        composite(
            &mut self.pixmap,
            left as i32,
            top as i32,
            &layer,
            mask.as_deref().or(clip.ancestor),
        );
        Some(())
    }

    fn paint_canvas(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
        clip: CanvasClip<'_>,
        alpha: f32,
    ) {
        let Some(scene) = &b.node.drawing else {
            return;
        };
        if clip.retain_pixels
            && scene.cache_raster
            && !scene.is_empty()
            && alpha == 1.
            && self.cached_layer(b, text, scale, &clip).is_some()
        {
            return;
        }
        let ids = scene.visible(b.node.camera, b.rect.width(), b.rect.height());
        self.drawing_visible += ids.len();
        let clip_bounds = clip.path.bounds();
        let integral_clip = alpha == 1. && pixel_aligned(clip_bounds, 8191.);
        let rect_clip = (integral_clip && b.node.style.radius == 0.).then_some(clip_bounds);
        // For square rectangles the row fills are cheaper than building a
        // second list of transforms and copying a retained canvas raster.
        let direct = rect_clip.is_some()
            && clip.ancestor.is_none()
            && ids
                .iter()
                .all(|&id| matches!(scene.shape(id).primitive, Primitive::Rect { radius: 0. }));
        let frame = if clip.retain_pixels
            && !direct
            && clip.ancestor.is_none()
            && alpha == 1.
            && !self.retained_canvas_this_frame
            && !ids.is_empty()
        {
            CanvasFrame::prepare(
                self.canvas_raster.as_ref(),
                &self.pixmap,
                b,
                scale,
                clip_bounds,
                scene,
                &ids,
            )
        } else {
            None
        };
        let mut canvas_mask = None;
        for (index, id) in ids.into_iter().enumerate() {
            if frame.as_ref().is_some_and(|frame| !frame.paints(index)) {
                continue;
            }
            let shape = scene.shape(id);
            let t = crate::drawing::canvas_transform(shape, b.node.camera, (b.rect.x0, b.rect.y0));
            let fill_rect = if matches!(shape.primitive, Primitive::Rect { radius: 0. }) {
                axis_aligned_rect(t, shape.bounds.width(), shape.bounds.height(), scale)
                    // The rectangle scanner converts device edges to integers.
                    .filter(|rect| pixel_aligned(*rect, (1 << 23) as f32))
            } else {
                None
            };
            let (rect, mask) = match (fill_rect, rect_clip) {
                (Some(rect), Some(scissor)) => {
                    // Inside this integral clip, coverage comes entirely from the parent.
                    let Some(clipped) = rect.intersect(&scissor) else {
                        continue;
                    };
                    if clip.ancestor.is_none() && rustx_core::color_parts(shape.fill).3 == 255 {
                        fill_opaque(&mut self.pixmap, clipped, shape.fill);
                        continue;
                    }
                    (Some(clipped), clip.ancestor)
                }
                _ => {
                    let mask = canvas_mask.get_or_insert_with(|| {
                        self.canvas_clip(b, scale, clip.path, clip.ancestor)
                    });
                    (fill_rect, Some(&**mask))
                }
            };
            let mut paint = Paint::default();
            paint.set_color(color(shape.fill, alpha));
            if let Some(rect) = rect {
                self.pixmap
                    .fill_rect(rect, &paint, Transform::identity(), mask);
                continue;
            }
            let geometry = crate::drawing::shape_path(shape);
            let mut builder = PathBuilder::new();
            let map = |p: vello::kurbo::Point| {
                let p = t * p;
                (p.x as f32 * scale, p.y as f32 * scale)
            };
            for el in geometry.elements() {
                match *el {
                    PathEl::MoveTo(p) => {
                        let (x, y) = map(p);
                        builder.move_to(x, y);
                    }
                    PathEl::LineTo(p) => {
                        let (x, y) = map(p);
                        builder.line_to(x, y);
                    }
                    PathEl::QuadTo(p, q) => {
                        let (x, y) = map(p);
                        let (a, b) = map(q);
                        builder.quad_to(x, y, a, b);
                    }
                    PathEl::CurveTo(p, q, r) => {
                        let (x, y) = map(p);
                        let (a, b) = map(q);
                        let (c, d) = map(r);
                        builder.cubic_to(x, y, a, b, c, d);
                    }
                    PathEl::ClosePath => builder.close(),
                }
            }
            let Some(path) = builder.finish() else {
                continue;
            };
            match &shape.primitive {
                rustx_core::drawing::Primitive::Rect { .. } => self.pixmap.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    mask,
                ),
                rustx_core::drawing::Primitive::Path { stroke, .. } => {
                    if rustx_core::color_parts(shape.fill).3 > 0 {
                        self.pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            mask,
                        );
                    }
                    if let Some((width, c)) = stroke {
                        paint.set_color(color(*c, alpha));
                        let outline = vello::kurbo::stroke(
                            geometry.iter(),
                            &vello::kurbo::Stroke::new(*width),
                            &vello::kurbo::StrokeOpts::default(),
                            0.01,
                        );
                        let mut outline_builder = PathBuilder::new();
                        for el in outline.elements() {
                            match *el {
                                PathEl::MoveTo(p) => {
                                    let (x, y) = map(p);
                                    outline_builder.move_to(x, y);
                                }
                                PathEl::LineTo(p) => {
                                    let (x, y) = map(p);
                                    outline_builder.line_to(x, y);
                                }
                                PathEl::QuadTo(p, q) => {
                                    let (x, y) = map(p);
                                    let (a, b) = map(q);
                                    outline_builder.quad_to(x, y, a, b);
                                }
                                PathEl::CurveTo(p, q, r) => {
                                    let (x, y) = map(p);
                                    let (a, b) = map(q);
                                    let (c, d) = map(r);
                                    outline_builder.cubic_to(x, y, a, b, c, d);
                                }
                                PathEl::ClosePath => outline_builder.close(),
                            }
                        }
                        if let Some(path) = outline_builder.finish() {
                            self.pixmap.fill_path(
                                &path,
                                &paint,
                                FillRule::Winding,
                                Transform::identity(),
                                mask,
                            );
                        }
                    }
                }
                rustx_core::drawing::Primitive::StrokePath {
                    width,
                    color: stroke_col,
                    round_cap,
                    dash,
                    ..
                } => {
                    paint.set_color(color(*stroke_col, alpha));
                    let mut st =
                        vello::kurbo::Stroke::new(*width).with_caps(vello::kurbo::Cap::Butt);
                    if *round_cap {
                        st = st
                            .with_caps(vello::kurbo::Cap::Round)
                            .with_join(vello::kurbo::Join::Round);
                    }
                    if let Some((on, off)) = dash {
                        st = st.with_dashes(0., [*on, *off]);
                    }
                    let outline = vello::kurbo::stroke(
                        geometry.iter(),
                        &st,
                        &vello::kurbo::StrokeOpts::default(),
                        0.05,
                    );
                    let mut outline_builder = PathBuilder::new();
                    for el in outline.elements() {
                        match *el {
                            PathEl::MoveTo(p) => {
                                let (x, y) = map(p);
                                outline_builder.move_to(x, y);
                            }
                            PathEl::LineTo(p) => {
                                let (x, y) = map(p);
                                outline_builder.line_to(x, y);
                            }
                            PathEl::QuadTo(p, q) => {
                                let (x, y) = map(p);
                                let (a, b) = map(q);
                                outline_builder.quad_to(x, y, a, b);
                            }
                            PathEl::CurveTo(p, q, r) => {
                                let (x, y) = map(p);
                                let (a, b) = map(q);
                                let (c, d) = map(r);
                                outline_builder.cubic_to(x, y, a, b, c, d);
                            }
                            PathEl::ClosePath => outline_builder.close(),
                        }
                    }
                    if let Some(path) = outline_builder.finish() {
                        self.pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            mask,
                        );
                    }
                }
                rustx_core::drawing::Primitive::GradientPath {
                    start,
                    end,
                    stops,
                    stroke,
                    ..
                } => {
                    let b_shape = shape.bounds;
                    let (x0, y0) = map(vello::kurbo::Point::new(
                        start.0 - b_shape.x0,
                        start.1 - b_shape.y0,
                    ));
                    let (x1, y1) = map(vello::kurbo::Point::new(
                        end.0 - b_shape.x0,
                        end.1 - b_shape.y0,
                    ));
                    let grad_stops: Vec<GradientStop> = stops
                        .iter()
                        .map(|&(pos, col)| GradientStop::new(pos, color(col, alpha)))
                        .collect();
                    if let Some(shader) = LinearGradient::new(
                        Point::from_xy(x0, y0),
                        Point::from_xy(x1, y1),
                        grad_stops,
                        SpreadMode::Pad,
                        Transform::identity(),
                    ) {
                        paint.shader = shader;
                        self.pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            mask,
                        );
                    }
                    if let Some((width, c)) = stroke {
                        let mut sp = Paint::default();
                        sp.anti_alias = true;
                        sp.set_color(color(*c, alpha));
                        let outline = vello::kurbo::stroke(
                            geometry.iter(),
                            &vello::kurbo::Stroke::new(*width),
                            &vello::kurbo::StrokeOpts::default(),
                            0.05,
                        );
                        let mut ob = PathBuilder::new();
                        for el in outline.elements() {
                            match *el {
                                PathEl::MoveTo(p) => {
                                    let (x, y) = map(p);
                                    ob.move_to(x, y);
                                }
                                PathEl::LineTo(p) => {
                                    let (x, y) = map(p);
                                    ob.line_to(x, y);
                                }
                                PathEl::QuadTo(p, q) => {
                                    let (x, y) = map(p);
                                    let (a, b) = map(q);
                                    ob.quad_to(x, y, a, b);
                                }
                                PathEl::CurveTo(p, q, r) => {
                                    let (x, y) = map(p);
                                    let (a, b) = map(q);
                                    let (c, d) = map(r);
                                    ob.cubic_to(x, y, a, b, c, d);
                                }
                                PathEl::ClosePath => ob.close(),
                            }
                        }
                        if let Some(p) = ob.finish() {
                            self.pixmap.fill_path(
                                &p,
                                &sp,
                                FillRule::Winding,
                                Transform::identity(),
                                mask,
                            );
                        }
                    }
                }
                rustx_core::drawing::Primitive::Text {
                    text: content,
                    size,
                } => {
                    let shaped = text.shape(content, *size, shape.bounds.width() as f32);
                    self.paint_text(&shaped, t, shape.fill, mask, alpha, scale);
                }
                rustx_core::drawing::Primitive::StyledText {
                    text: content,
                    size,
                    align,
                    weight,
                    family,
                    shadow,
                } => {
                    let typography = rustx_core::Typography {
                        family: family.clone(),
                        weight: *weight,
                        line_height: None,
                        max_lines: None,
                    };
                    let shaped = text.shape_with_typography(
                        content,
                        *size,
                        shape.bounds.width() as f32,
                        *align,
                        rustx_core::TextDirection::Auto,
                        &typography,
                    );
                    let y_off = ((shape.bounds.height() - f64::from(shaped.height)) * 0.5).max(0.);
                    let placed = t * vello::kurbo::Affine::translate((0., y_off));
                    if let Some(sh) = shadow {
                        self.paint_text(
                            &shaped,
                            placed * vello::kurbo::Affine::translate((0., 1.0)),
                            *sh,
                            mask,
                            alpha,
                            scale,
                        );
                    }
                    self.paint_text(&shaped, placed, shape.fill, mask, alpha, scale);
                }
                rustx_core::drawing::Primitive::Image { key } => {
                    if let Some(image) = self.images.get(key) {
                        let t = (vello::kurbo::Affine::scale(scale as f64)
                            * t
                            * vello::kurbo::Affine::scale_non_uniform(
                                shape.bounds.width() / image.width() as f64,
                                shape.bounds.height() / image.height() as f64,
                            ))
                        .as_coeffs();
                        self.pixmap.draw_pixmap(
                            0,
                            0,
                            image.as_ref(),
                            &PixmapPaint {
                                opacity: alpha,
                                quality: FilterQuality::Bilinear,
                                ..Default::default()
                            },
                            Transform::from_row(
                                t[0] as f32,
                                t[1] as f32,
                                t[2] as f32,
                                t[3] as f32,
                                t[4] as f32,
                                t[5] as f32,
                            ),
                            mask,
                        );
                    }
                }
            }
        }
        if let Some(frame) = frame {
            self.retained_canvas_this_frame = true;
            self.canvas_raster = frame.finish(self.canvas_raster.take(), &mut self.pixmap);
        }
    }

    fn canvas_clip(
        &mut self,
        b: &BoxNode,
        scale: f32,
        clip_path: &Path,
        parent: Option<&Mask>,
    ) -> Rc<Mask> {
        let b_rect = b.rect;
        let key = CanvasClipKey {
            bounds: [b_rect.x0, b_rect.y0, b_rect.x1, b_rect.y1].map(f64::to_bits),
            radius: b.node.style.radius.to_bits(),
            scale: scale.to_bits(),
            target: (self.pixmap.width(), self.pixmap.height()),
            repeated: b.node.style.clip,
        };
        // An ancestor mask can change even when the canvas geometry is stable.
        if parent.is_none() {
            if let Some(mask) = self.canvas_clips.get(&key) {
                return mask.clone();
            }
        }
        let mut mask = Mask::new(key.target.0, key.target.1).unwrap();
        mask.fill_path(clip_path, FillRule::Winding, true, Transform::identity());
        if let Some(parent) = parent {
            for (coverage, parent) in mask.data_mut().iter_mut().zip(parent.data()) {
                let own = u16::from(*coverage);
                let inherited = own * u16::from(*parent) / 255;
                // Keep the same rounding when both the node and its canvas paint clip.
                *coverage = if key.repeated {
                    (own * inherited / 255) as u8
                } else {
                    inherited as u8
                };
            }
        } else if key.repeated {
            for coverage in mask.data_mut() {
                let own = u16::from(*coverage);
                *coverage = (own * own / 255) as u8;
            }
        }
        let mask = Rc::new(mask);
        if parent.is_none() {
            self.canvas_clips
                .insert(key, mask.clone(), mask.data().len());
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_core::{
        drawing::{Bounds, Camera, CanvasScene, DrawShape, Transform as DrawingTransform},
        Node, Style, Widget,
    };
    use std::rc::Rc;

    #[test]
    fn software_and_gpu_frames_share_clipped_hits_and_can_switch_while_idle() {
        let mut engine = crate::Engine::new(|_| {
            let button = Node::widget(Widget::Button)
                .id("child")
                .style(Style::row().width(80.).height(40.).background(0x456789));
            Node::new(Kind::Div)
                .style(Style::column().width(40.).height(40.).clip().radius(12.))
                .children(vec![button])
        });
        let hits = |app: &crate::Engine| {
            [(1., 1.), (20., 20.), (55., 20.)].map(|p| app.painter.hit(p.into()))
        };
        assert!(engine.cpu_frame(120., 80., 1.));
        let id = engine
            .boxes
            .as_ref()
            .unwrap()
            .find("child")
            .unwrap()
            .node
            .id;
        assert_eq!(hits(&engine), [None, Some(id), None]);
        assert!(engine.scene.encoding().draw_tags.is_empty());
        assert!(!engine.cpu_frame(120., 80., 1.));
        assert!(engine.frame(120., 80., 1.));
        assert_eq!(hits(&engine), [None, Some(id), None]);
        assert!(!engine.scene.encoding().draw_tags.is_empty());
        assert!(!engine.frame(120., 80., 1.));
        engine.focus_node(id);
        assert!(engine.cpu_frame(120., 80., 1.));
        assert_eq!(engine.focused_node(), Some(id));
        assert_eq!(hits(&engine), [None, Some(id), None]);
        assert!(engine.scene.encoding().draw_tags.is_empty());
        assert!(engine.frame(120., 80., 2.));
        assert_eq!(hits(&engine), [None, Some(id), None]);
    }

    #[test]
    fn opaque_spans_match_rasterizer_at_target_edges() {
        let mut actual = Pixmap::new(31, 23).unwrap();
        let mut reference = actual.clone();
        for (x, y, w, h, rgb) in [
            (-4., -8., 50., 40., 0x123456),
            (-5., 5., 18., 20., 0xff8040),
            (7., -3., 12., 11., 0x0102fe),
            (30., 22., 3., 5., 0x27da63),
            (45., 0., 8., 5., 0xffffff),
        ] {
            let rect = Rect::from_xywh(x, y, w, h).unwrap();
            let mut paint = Paint::default();
            paint.set_color(color(rgb, 1.));
            reference.fill_rect(rect, &paint, Transform::identity(), None);
            fill_opaque(&mut actual, rect, rgb);
            assert_eq!(reference.data(), actual.data());
        }
    }

    #[test]
    fn focus_and_selection_respect_ancestor_clips() {
        use crate::Engine;
        use rustx_core::{Editor, Length};
        let mut app = Engine::new(|_| {
            let e = Editor::new("MMMM");
            e.select_all();
            let input = Node::widget(Widget::TextInput)
                .id("input")
                .editing(e)
                .style(
                    Style::row()
                        .absolute()
                        .left(Length::Px(40.))
                        .top(Length::Px(10.))
                        .width(65.)
                        .height(25.),
                );
            let clip = Node::new(Kind::Div)
                .style(Style::column().width(60.).height(35.).clip())
                .children(vec![input]);
            Node::new(Kind::Div)
                .style(Style::column().height(80.))
                .children(vec![clip])
        });
        app.frame(120., 80., 1.);
        let id = app.runtime.snapshot().find("input").unwrap().id;
        app.focus_node(id);
        app.frame(120., 80., 1.);
        let mut cpu = CpuRenderer::new(120, 80);
        let root = app.boxes.as_ref().unwrap();
        cpu.draw(root, &mut app.text, 120, 80, 1.);
        for editing in [false, true] {
            let before = cpu.pixmap.clone();
            if editing {
                cpu.editing(root, app.focused_node(), &mut app.text, 1.);
            } else {
                cpu.focus(root, app.focused_node(), 1.);
            }
            assert!(before.data() != cpu.pixmap.data());
            let outside = before
                .pixels()
                .iter()
                .zip(cpu.pixmap.pixels())
                .enumerate()
                .filter(|(i, (a, b))| i % 120 >= 60 && a != b)
                .count();
            assert_eq!(outside, 0);
        }
        let expected = cpu.pixmap.clone();
        let focus = app.focused_node();
        cpu.draw_with_focus(root, &mut app.text, 120, 80, 1., focus);
        assert!(cpu.pixmap.data() == expected.data());
    }
    #[test]
    fn pixel_aligned_rectangles_match_antialiased_paths_with_a_mask() {
        let mut mask = Mask::new(48, 32).unwrap();
        for (i, coverage) in mask.data_mut().iter_mut().enumerate() {
            *coverage = (i % 256) as u8;
        }

        let mut shape = DrawShape::rect(1, Bounds::new(0., 0., 8., 6.), 0xca762b);
        shape.primitive = Primitive::Rect { radius: 0. };
        for transform in [
            DrawingTransform::translate(-1., 1.),
            DrawingTransform([-1., 0., 0., 2., 5., -2.]),
        ] {
            shape.transform = transform;
            let (geometry, transform) =
                crate::drawing::geometry(&shape, Camera::default(), (0., 0.));
            let path = geometry_path(&(transform * geometry), 2.);
            let rect =
                axis_aligned_rect(transform, shape.bounds.width(), shape.bounds.height(), 2.)
                    .unwrap();
            assert!(pixel_aligned(rect, (1 << 23) as f32));
            let mut paint = Paint::default();
            paint.set_color(color(shape.fill, 0.6));
            let mut expected = Pixmap::new(48, 32).unwrap();
            expected.fill(color(0x102030, 1.));
            let mut actual = expected.clone();
            expected.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                Some(&mask),
            );
            actual.fill_rect(rect, &paint, Transform::identity(), Some(&mask));
            for (i, (expected, actual)) in expected
                .data()
                .chunks_exact(4)
                .zip(actual.data().chunks_exact(4))
                .enumerate()
            {
                assert_eq!(expected, actual, "pixel ({}, {})", i % 48, i / 48);
            }
        }
    }

    #[test]
    fn fractional_and_skewed_rectangles_keep_the_path_rasterizer() {
        let rect = axis_aligned_rect(Affine::translate((0.25, 0.)), 8., 8., 1.).unwrap();
        assert!(!pixel_aligned(rect, (1 << 23) as f32));
        assert!(axis_aligned_rect(Affine::rotate(0.2), 8., 8., 1.).is_none());
        assert!(axis_aligned_rect(Affine::IDENTITY, f64::INFINITY, 8., 1.).is_none());
    }

    #[test]
    fn cached_pan_preserves_transparency_clipping_and_changing_backgrounds() {
        let scene = Rc::new(
            CanvasScene::new(vec![
                DrawShape::rect(
                    1,
                    Bounds::new(-8., 4., 22., 12.),
                    rustx_core::rgba(0xff0000, 128),
                ),
                DrawShape::rect(2, Bounds::new(12., 9., 8., 5.), 0x123456),
            ])
            .unwrap()
            .cached(),
        );
        let mut engine = crate::Engine::new(move |_| {
            Node::new(Kind::Div)
                .style(Style::column().width(64.).height(32.).padding(4.))
                .children(vec![Node::widget(Widget::Canvas)
                    .drawing(scene.clone())
                    .style(
                        Style::column()
                            .width(48.)
                            .height(20.)
                            .clip()
                            .retain_backdrop(),
                    )
                    .on_canvas(|_| {})])
        });
        engine.cpu_frame(64., 32., 1.);
        let root = &mut engine.boxes.as_mut().unwrap().children[0];
        let mut cpu = CpuRenderer::new(64, 32);
        for (x, bg) in [
            (0., 0x003366),
            (-12., 0x003366),
            (-12., 0x224466),
            (24., 0x224466),
        ] {
            root.node.style.background = Some(bg);
            root.children[0].node.camera.x = x;
            cpu.draw(root, &mut engine.text, 64, 32, 1.);
            assert!(cpu.backdrop.is_some());
            let mut reference = CpuRenderer::new(64, 32);
            reference.pixmap.fill(color(reference.clear_color, 1.));
            reference.walk(root, &mut engine.text, 1., None, 1.);
            assert!(cpu.pixmap.data() == reference.pixmap.data());
        }
    }

    #[test]
    fn canvas_rect_clip_matches_the_mask_for_mixed_shapes() {
        let mut square = DrawShape::rect(1, Bounds::new(-2., -2., 10., 8.), 0xca762b);
        square.primitive = Primitive::Rect { radius: 0. };
        let mut fractional = DrawShape::rect(2, Bounds::new(0.25, 1.5, 6., 5.), 0x226688);
        fractional.primitive = Primitive::Rect { radius: 0. };
        let rounded = DrawShape::rect(3, Bounds::new(4., 1., 8., 9.), 0x7833aa);
        let interior = DrawShape::rect(4, Bounds::new(4.125, 3.125, 3., 1.), 0x85e879);
        let scene = Rc::new(CanvasScene::new(vec![square, fractional, rounded, interior]).unwrap());
        let engine = crate::Engine::new(move |_| {
            Node::widget(Widget::Canvas)
                .style(Style::column())
                .drawing(scene.clone())
                .into()
        });
        let mut b = BoxNode {
            node: engine.runtime.snapshot().children.remove(0),
            rect: vello::kurbo::Rect::ZERO,
            children: Vec::new(),
        };
        let mut text = TextEngine::default();
        let mut parent = Mask::new(32, 24).unwrap();
        for (i, coverage) in parent.data_mut().iter_mut().enumerate() {
            *coverage = (i % 256) as u8;
        }

        for (origin, radius, alpha, clipped) in [
            (2., 0., 1., false),
            (2.125, 0., 1., false),
            (2., 2., 1., false),
            (2., 2., 1., true),
            (2., 2., 0.6, true),
        ] {
            let scale = 2.;
            b.rect = vello::kurbo::Rect::new(origin, 2., origin + 10., 9.);
            b.node.style.radius = radius;
            b.node.style.clip = clipped;
            let clip_path = path(b.rect, radius, scale);
            for parent in [None, Some(&parent)] {
                let mut mask = Mask::new(32, 24).unwrap();
                mask.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                if let Some(parent) = parent {
                    for (coverage, parent) in mask.data_mut().iter_mut().zip(parent.data()) {
                        *coverage = ((*coverage as u16 * *parent as u16) / 255) as u8;
                    }
                }
                if clipped {
                    let mut repeated = Mask::new(32, 24).unwrap();
                    repeated.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                    for (coverage, own) in mask.data_mut().iter_mut().zip(repeated.data()) {
                        *coverage = (u16::from(*coverage) * u16::from(*own) / 255) as u8;
                    }
                }
                let mut expected = Pixmap::new(32, 24).unwrap();
                expected.fill(color(0x102030, 1.));
                let scene = b.node.drawing.as_ref().unwrap();
                for id in scene.visible(b.node.camera, b.rect.width(), b.rect.height()) {
                    let shape = scene.shape(id);
                    let (geometry, transform) =
                        crate::drawing::geometry(shape, b.node.camera, (b.rect.x0, b.rect.y0));
                    let mut paint = Paint::default();
                    paint.set_color(color(shape.fill, alpha));
                    expected.fill_path(
                        &geometry_path(&(transform * geometry), scale),
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        Some(&mask),
                    );
                }
                let mut actual = CpuRenderer::new(32, 24);
                actual.pixmap.fill(color(0x102030, 1.));
                actual.paint_canvas(
                    &b,
                    &mut text,
                    scale,
                    CanvasClip {
                        path: &clip_path,
                        ancestor: parent,
                        retain_pixels: false,
                    },
                    alpha,
                );
                assert!(
                    actual.pixmap.data() == expected.data(),
                    "origin {origin}, radius {radius}, alpha {alpha}, repeated clip {clipped}, parent mask {}",
                    parent.is_some()
                );
            }
        }
    }

    #[test]
    fn retained_canvas_rows_match_full_rasterization_after_edits() {
        let scene = CanvasScene::new(vec![
            DrawShape::rect(1, Bounds::new(24.125, 22., 20., 14.), 0xf2ab70),
            DrawShape::rect(2, Bounds::new(43., 28., 24., 20.), 0xb5f36b),
            DrawShape::rect(3, Bounds::new(16., 67., 54., 26.), 0x64b5f6),
            DrawShape::rect(4, Bounds::new(-6., 64., 22., 40.), 0xc98a6e),
        ])
        .unwrap();
        let scenes = Rc::new([
            Rc::new(scene.translate_shape(1, 0., 0.).unwrap()),
            Rc::new(scene.translate_shape(1, 16., 3.125).unwrap()),
            Rc::new(scene.translate_shape(1, 76., 3.125).unwrap()),
        ]);
        let engine = crate::Engine::new({
            let scenes = scenes.clone();
            move |_| {
                Node::widget(Widget::Canvas)
                    .style(Style::column().clip().radius(10.).background(0x102030))
                    .drawing(scenes[0].clone())
                    .into()
            }
        });
        let bounds = vello::kurbo::Rect::new(8., 4., 128., 112.);
        let mut b = BoxNode {
            node: engine.runtime.snapshot().children.remove(0),
            rect: bounds,
            children: Vec::new(),
        };
        let mut actual = CpuRenderer::new(300, 240);
        let mut text = TextEngine::default();
        for (index, camera, scale) in [
            (0, Camera::default(), 2.),
            (1, Camera::default(), 2.),
            (1, Camera::default(), 2.),
            (2, Camera::default(), 2.),
            (
                2,
                Camera {
                    x: 8.,
                    y: 4.,
                    zoom: 1.25,
                },
                2.,
            ),
            (1, Camera::default(), 1.),
        ] {
            b.node.drawing = Some(scenes[index].clone());
            b.node.camera = camera;
            if index == 1 && scale == 2. {
                let clip = path(bounds, 10., scale);
                let ids = scenes[index].visible(camera, bounds.width(), bounds.height());
                let frame = CanvasFrame::prepare(
                    actual.canvas_raster.as_ref(),
                    &actual.pixmap,
                    &b,
                    scale,
                    clip.bounds(),
                    &scenes[index],
                    &ids,
                )
                .unwrap();
                assert!(
                    !frame.paints(2),
                    "an unrelated interior row should be reused"
                );
                assert!(frame.paints(3), "the edge must always be painted");
            }
            let mut expected = CpuRenderer::new(300, 240);
            expected.draw(&b, &mut text, 300, 240, scale);
            actual.draw(&b, &mut text, 300, 240, scale);
            assert!(
                actual.pixmap.data() == expected.pixmap.data(),
                "scene {index}, camera {camera:?}, scale {scale}"
            );
        }
    }
}
