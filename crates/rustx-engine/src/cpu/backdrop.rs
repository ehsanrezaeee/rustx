//! Reuse pixels behind independently changing content.
//! The prefix is in paint order. A clip or opacity group cannot be split.
use super::{BoxNode, CpuRenderer, Kind, Pixmap, TextEngine};
use rustx_core::{drawing::Camera, ControlState, Style};
use vello::kurbo::Rect;

#[derive(PartialEq)]
struct Paint {
    rect: Rect,
    style: Style,
    kind: Kind,
    role: Option<&'static str>,
    control: ControlState,
    text: String,
    composite_button: bool,
    drawing: Option<(u64, u64)>,
    camera: Camera,
    focused: bool,
    hovered: bool,
}

pub(super) struct Backdrop {
    pixels: Pixmap,
    prefix: Vec<Paint>,
    scale: f32,
    fonts: u64,
    clear: u32,
}

#[derive(Default)]
struct Split<'a> {
    prefix: Vec<&'a BoxNode>,
    suffix: Vec<&'a BoxNode>,
}

impl<'a> Split<'a> {
    fn push(&mut self, node: &'a BoxNode) -> Option<()> {
        let n = &node.node;
        if !self.suffix.is_empty() || n.style.retain_backdrop {
            self.suffix.push(node);
            return Some(());
        }
        if self.prefix.len() >= 512
            || n.editing.is_some()
            || n.style.opacity != 1.
            || (!node.children.is_empty() && (n.style.clip || n.kind == Kind::Image))
        {
            return None;
        }
        self.prefix.push(node);
        for child in &node.children {
            self.push(child)?;
        }
        Some(())
    }
}

impl CpuRenderer {
    // Sample the area behind a translucent surface at reduced resolution.
    // Clamp the sampling halo to the viewport to keep edge colors stable.
    pub(super) fn blur_backdrop(
        &mut self,
        path: &super::Path,
        parent: Option<&super::Mask>,
        sigma: f32,
    ) {
        use super::{FillRule, FilterQuality, Mask, PixmapPaint, Transform};
        let (w, h) = (self.pixmap.width(), self.pixmap.height());
        let Some(bounds) = path
            .bounds()
            .round_out()
            .and_then(|b| b.intersect(&super::IntRect::from_xywh(0, 0, w, h)?))
        else {
            return;
        };
        let step = (sigma * 0.5).floor().clamp(1., 32.) as usize;
        let radius = (sigma / step as f32).round().clamp(1., 8.) as usize;
        let margin = 3 * radius + 1;
        let cols = (bounds.width() as usize).div_ceil(step) + margin * 2;
        let rows = (bounds.height() as usize).div_ceil(step) + margin * 2;
        if cols * rows > 4_194_304 {
            return;
        }
        let Some(mut sample) = Pixmap::new(cols as u32, rows as u32) else {
            return;
        };
        let left = bounds.left() - (margin * step) as i32;
        let top = bounds.top() - (margin * step) as i32;
        let coord = |start: i32, i: usize, max: u32| {
            (start + (i * step + step / 2) as i32).clamp(0, max as i32 - 1) as usize
        };
        let mut values = vec![0; cols * rows];
        let mut tmp = vec![0; cols * rows];
        for channel in 0..4 {
            for y in 0..rows {
                let base = coord(top, y, h) * w as usize;
                for x in 0..cols {
                    values[y * cols + x] =
                        self.pixmap.data()[4 * (base + coord(left, x, w)) + channel];
                }
            }
            for _ in 0..3 {
                super::blur_rows(&values, &mut tmp, cols, radius);
                super::blur_rows(&tmp, &mut values, rows, radius);
            }
            for (pixel, &v) in sample.data_mut().chunks_exact_mut(4).zip(values.iter()) {
                pixel[channel] = v;
            }
        }
        let Some(mut clip) = Mask::new(w, h) else {
            return;
        };
        clip.fill_path(path, FillRule::Winding, true, Transform::identity());
        if let Some(parent) = parent {
            for (a, b) in clip.data_mut().iter_mut().zip(parent.data()) {
                *a = (u16::from(*a) * u16::from(*b) / 255) as u8;
            }
        }
        self.pixmap.draw_pixmap(
            0,
            0,
            sample.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                blend_mode: tiny_skia::BlendMode::Source,
                ..Default::default()
            },
            Transform::from_scale(step as f32, step as f32).post_translate(left as f32, top as f32),
            Some(&clip),
        );
    }

    pub(super) fn draw_over_backdrop(
        &mut self,
        root: &BoxNode,
        text: &mut TextEngine,
        scale: f32,
    ) -> Option<()> {
        if self.pixmap.data().len() > 24 * 1024 * 1024 {
            return None;
        }
        let mut split = Split::default();
        split.push(root)?;
        if split.suffix.is_empty() {
            return None;
        }
        let prefix: Vec<_> = split
            .prefix
            .iter()
            .map(|b| {
                let n = &b.node;
                Paint {
                    rect: b.rect,
                    style: n.style.clone(),
                    kind: n.kind,
                    role: n.role,
                    control: n.control.clone(),
                    text: if matches!(n.kind, Kind::Button | Kind::Text | Kind::Input) {
                        n.text_content()
                    } else {
                        n.text.clone()
                    },
                    composite_button: n.kind == Kind::Button
                        && crate::layout::has_element_children(n),
                    drawing: n.drawing.as_ref().map(|s| s.identity()),
                    camera: n.camera,
                    focused: self.focused == Some(n.id),
                    hovered: self.hovered == Some(n.id) && n.style.hover.is_some(),
                }
            })
            .collect();
        if let Some(old) = self.backdrop.as_ref().filter(|old| {
            old.scale == scale
                && old.clear == self.clear_color
                && old.fonts == text.epoch
                && old.pixels.width() == self.pixmap.width()
                && old.pixels.height() == self.pixmap.height()
                && old.prefix == prefix
        }) {
            self.pixmap.data_mut().copy_from_slice(old.pixels.data());
        } else {
            self.pixmap.fill(super::color(self.clear_color, 1.));
            for b in split.prefix {
                self.visited += 1;
                self.paint_node(b, text, scale, None, 1., false);
            }
            self.backdrop = Some(Backdrop {
                pixels: self.pixmap.clone(),
                prefix,
                scale,
                fonts: text.epoch,
                clear: self.clear_color,
            });
        }
        for b in split.suffix {
            self.walk(b, text, scale, None, 1.);
        }
        Some(())
    }
}
