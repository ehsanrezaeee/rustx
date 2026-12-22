//! Retained per-node Vello fragments and clipping-aware spatial hit testing.
use crate::{color, layout::BoxNode, text::TextEngine, world::World};
use rustx_core::{Kind, NodeId, Style};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};
use vello::{
    kurbo::{Affine, Point, Rect, RoundedRect, Shape, Stroke},
    peniko::{Fill, Gradient, Image, Mix},
    Scene,
};
#[derive(PartialEq)]
struct PaintKey {
    style: Style,
    editing: bool,
    text: String,
    placeholder: bool,
    paint_text: bool,
    size: (f64, f64),
    kind: Kind,
    label_inset: f32,
    text_scroll: f32,
    epoch: u64,
}
impl PaintKey {
    #[allow(clippy::too_many_arguments)]
    fn matches(
        &self,
        style: &Style,
        editing: bool,
        text: &str,
        placeholder: bool,
        paint_text: bool,
        size: (f64, f64),
        kind: Kind,
        label_inset: f32,
        text_scroll: f32,
        epoch: u64,
    ) -> bool {
        self.kind == kind
            && self.editing == editing
            && self.placeholder == placeholder
            && self.paint_text == paint_text
            && self.epoch == epoch
            && self.size == size
            && self.label_inset == label_inset
            && self.text_scroll == text_scroll
            && self.text == text
            && self.style == *style
    }
}

pub(crate) fn gradient_endpoints(
    angle_deg: Option<f32>,
    w: f64,
    h: f64,
) -> ((f64, f64), (f64, f64)) {
    match angle_deg {
        None => ((0., 0.), (w, h)),
        Some(deg) => {
            let rad = f64::from(deg - 90.).to_radians();
            let (sin, cos) = rad.sin_cos();
            let cx = w * 0.5;
            let cy = h * 0.5;
            let dx = cos * cx;
            let dy = sin * cy;
            ((cx - dx, cy - dy), (cx + dx, cy + dy))
        }
    }
}
struct Cached {
    key: PaintKey,
    scene: Scene,
}
#[derive(PartialEq)]
struct CanvasCacheKey {
    camera: rustx_core::drawing::Camera,
    size: (f64, f64),
    text_epoch: u64,
    image_epoch: u64,
}
enum CanvasLayers {
    Whole {
        scene: Scene,
        visible: usize,
    },
    Split {
        pivot: usize,
        before: Scene,
        after: Scene,
        static_visible: usize,
    },
}
struct CachedCanvas {
    scene_id: u64,
    revision: u64,
    key: CanvasCacheKey,
    layers: CanvasLayers,
}
struct Hit {
    id: NodeId,
    shape: RoundedRect,
    clips: Vec<RoundedRect>,
}
#[derive(Default)]
pub struct SceneEngine {
    cache: HashMap<NodeId, Cached>,
    canvas_cache: HashMap<NodeId, CachedCanvas>,
    seen: HashSet<NodeId>,
    pub(crate) images: HashMap<String, Image>,
    pub(crate) epoch: u64,
    hits: Vec<Hit>,
    grid: HashMap<(i32, i32), Vec<usize>>,
    pub painted: usize,
    pub reused: usize,
    pub drawing_visible: usize,
}
impl SceneEngine {
    pub fn image(&mut self, key: impl Into<String>, image: Image) -> Result<(), &'static str> {
        let key = key.into();
        let bytes = image.data.data().len();
        let used: usize = self
            .images
            .iter()
            .filter(|(k, _)| *k != &key)
            .map(|(_, i)| i.data.data().len())
            .sum();
        if image.width == 0
            || image.height == 0
            || image.width > 4096
            || image.height > 4096
            || bytes != image.width as usize * image.height as usize * 4
            || used + bytes > 32 * 1024 * 1024
            || (!self.images.contains_key(&key) && self.images.len() >= 64)
        {
            return Err("image resource budget exceeded or invalid RGBA");
        }
        self.images.insert(key, image);
        self.epoch += 1;
        self.cache.clear();
        self.canvas_cache.clear();
        Ok(())
    }
    pub fn remove_image(&mut self, key: &str) {
        self.images.remove(key);
        self.epoch += 1;
        self.cache.clear();
        self.canvas_cache.clear();
    }
    pub fn resource_stats(&self) -> (usize, usize, usize, usize) {
        (
            self.images.len(),
            self.images.values().map(|i| i.data.data().len()).sum(),
            self.cache.len() + self.canvas_cache.len(),
            self.cache_bytes(),
        )
    }
    fn scene_bytes(scene: &Scene) -> usize {
        fn bytes<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        let e = scene.encoding();
        bytes(&e.path_tags)
            + bytes(&e.path_data)
            + bytes(&e.draw_tags)
            + bytes(&e.draw_data)
            + bytes(&e.transforms)
            + bytes(&e.styles)
            + bytes(&e.resources.patches)
            + bytes(&e.resources.color_stops)
            + bytes(&e.resources.glyphs)
            + bytes(&e.resources.glyph_runs)
            + bytes(&e.resources.normalized_coords)
    }
    fn cache_bytes(&self) -> usize {
        let ui: usize = self
            .cache
            .values()
            .map(|c| c.key.text.capacity() + Self::scene_bytes(&c.scene))
            .sum();
        let canvas: usize = self
            .canvas_cache
            .values()
            .map(|c| match &c.layers {
                CanvasLayers::Whole { scene, .. } => Self::scene_bytes(scene),
                CanvasLayers::Split { before, after, .. } => {
                    Self::scene_bytes(before) + Self::scene_bytes(after)
                }
            })
            .sum();
        ui + canvas
    }
    pub fn hit(&self, p: Point) -> Option<NodeId> {
        self.grid
            .get(&((p.x / 128.).floor() as i32, (p.y / 128.).floor() as i32))?
            .iter()
            .rev()
            .find_map(|i| {
                let h = &self.hits[*i];
                (h.shape.winding(p) != 0 && h.clips.iter().all(|c| c.winding(p) != 0))
                    .then_some(h.id)
            })
    }
    pub fn buttons(&self) -> Vec<NodeId> {
        self.hits.iter().map(|h| h.id).collect()
    }
    fn local_scene(&self, key: &PaintKey, text: &mut TextEngine) -> Scene {
        let s = &key.style;
        let mut own = Scene::new();
        let rect = Rect::new(0., 0., key.size.0, key.size.1);
        let rounded = RoundedRect::from_rect(rect, f64::from(s.radius));
        if let Some(shadow) = s.shadow {
            own.draw_blurred_rounded_rect(
                Affine::translate((f64::from(shadow.offset.0), f64::from(shadow.offset.1))),
                rect,
                color(shadow.color),
                f64::from(s.radius),
                f64::from(shadow.blur),
            );
        }
        if !s.gradient_stops.is_empty() {
            let (p0, p1) = gradient_endpoints(s.gradient_angle, rect.width(), rect.height());
            let stops: Vec<(f32, vello::peniko::Color)> = s
                .gradient_stops
                .iter()
                .map(|&(pos, col)| (pos, color(col)))
                .collect();
            own.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                &Gradient::new_linear(p0, p1).with_stops(stops.as_slice()),
                None,
                &rounded,
            );
        } else if let Some((a, b)) = s.gradient {
            let (p0, p1) = gradient_endpoints(s.gradient_angle, rect.width(), rect.height());
            own.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                &Gradient::new_linear(p0, p1).with_stops([color(a), color(b)]),
                None,
                &rounded,
            );
        } else if let Some(c) = s.background {
            own.fill(Fill::NonZero, Affine::IDENTITY, color(c), None, &rounded);
        }
        if let Some((width, c)) = s.border {
            own.stroke(
                &Stroke::new(f64::from(width)),
                Affine::IDENTITY,
                color(c),
                None,
                &RoundedRect::from_rect(rect.inset(-f64::from(width) * 0.5), f64::from(s.radius)),
            );
        }
        if key.paint_text && !key.text.is_empty() {
            let mut typography = s.typography.clone();
            if key.editing {
                typography.max_lines = None;
            }
            let shaped = text.shape_with_typography(
                &key.text,
                s.font_size,
                (rect.width() as f32 - s.padding_horizontal() - key.label_inset).max(1.),
                s.text_align,
                s.text_direction,
                &typography,
            );
            let inner_h = (rect.height() as f32 - s.padding_vertical()).max(0.);
            let center_y = key.kind == Kind::Button
                || (key.kind == Kind::Text
                    && (s.align == rustx_core::Align::Center
                        || s.justify == rustx_core::Justify::Center));
            let y_extra = if center_y {
                ((inner_h - shaped.height) * 0.5).max(0.)
            } else {
                0.
            };
            let ink = if key.placeholder {
                color(s.color).with_alpha(0.45)
            } else {
                color(s.color)
            };
            TextEngine::paint(
                &mut own,
                &shaped,
                Affine::translate((
                    f64::from(s.padding_left() + key.label_inset),
                    f64::from(s.padding_top() + y_extra - key.text_scroll),
                )),
                ink,
            );
        }
        if key.kind == Kind::Image {
            own.push_layer(Mix::Clip, 1., Affine::IDENTITY, &rounded);
            if let Some(image) = self.images.get(&key.text) {
                own.draw_image(
                    image,
                    Affine::scale_non_uniform(
                        rect.width() / f64::from(image.width),
                        rect.height() / f64::from(image.height),
                    ),
                );
            }
            own.pop_layer();
        }
        own
    }
    fn begin_frame(&mut self) {
        self.painted = 0;
        self.drawing_visible = 0;
        self.reused = 0;
        self.hits.clear();
        self.grid.clear();
    }

    pub(crate) fn update_hits(&mut self, root: &BoxNode, viewport: Rect) {
        self.begin_frame();
        self.cache.clear();
        self.canvas_cache.clear();
        self.index_hits(root, viewport, &mut Vec::new());
    }

    fn index_hits(&mut self, b: &BoxNode, viewport: Rect, clips: &mut Vec<RoundedRect>) {
        let visible = Self::visible(b, viewport);
        if !visible && b.node.style.clip {
            return;
        }
        let shape = RoundedRect::from_rect(b.rect, f64::from(b.node.style.radius));
        if visible
            && (b.node.interactive
                || b.node.style.hover.is_some()
                || b.node.style.cursor != rustx_core::Cursor::Default)
        {
            self.add_hit(b, viewport, shape, clips);
        }
        if b.node.style.clip {
            clips.push(shape);
        }
        let viewport = b.clip_bounds(viewport);
        for child in &b.children {
            self.index_hits(child, viewport, clips);
        }
        if b.node.style.clip {
            clips.pop();
        }
    }

    fn visible(b: &BoxNode, viewport: Rect) -> bool {
        let extent = b.node.style.shadow.map_or(0., |v| {
            f64::from(v.blur * 2.5 + v.offset.0.abs() + v.offset.1.abs())
        });
        b.rect.inflate(extent, extent).intersect(viewport).area() > 0.
    }

    fn add_hit(&mut self, b: &BoxNode, viewport: Rect, shape: RoundedRect, clips: &[RoundedRect]) {
        let i = self.hits.len();
        self.hits.push(Hit {
            id: b.node.id,
            shape,
            clips: clips.to_vec(),
        });
        let bounds = b.rect.intersect(viewport);
        for x in (bounds.x0 / 128.).floor() as i32..=(bounds.x1 / 128.).floor() as i32 {
            for y in (bounds.y0 / 128.).floor() as i32..=(bounds.y1 / 128.).floor() as i32 {
                self.grid.entry((x, y)).or_default().push(i)
            }
        }
    }

    pub fn build(
        &mut self,
        root: &BoxNode,
        text: &mut TextEngine,
        world: &mut Option<World>,
        viewport: Rect,
        focus: Option<NodeId>,
    ) -> Scene {
        let mut scene = Scene::new();
        self.build_into_scaled(&mut scene, root, text, world, viewport, focus, 1.);
        scene
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_into_scaled(
        &mut self,
        scene: &mut Scene,
        root: &BoxNode,
        text: &mut TextEngine,
        world: &mut Option<World>,
        viewport: Rect,
        focus: Option<NodeId>,
        scale: f64,
    ) {
        self.build_into_scaled_with_hover(scene, root, text, world, viewport, focus, None, scale);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_into_scaled_with_hover(
        &mut self,
        scene: &mut Scene,
        root: &BoxNode,
        text: &mut TextEngine,
        world: &mut Option<World>,
        viewport: Rect,
        focus: Option<NodeId>,
        hovered: Option<NodeId>,
        scale: f64,
    ) {
        self.begin_frame();
        let mut seen = std::mem::take(&mut self.seen);
        seen.clear();
        let scale_transform = if scale == 1. {
            Affine::IDENTITY
        } else {
            Affine::scale(scale)
        };
        let mut canvas_rebuilt = false;
        self.walk(
            root,
            text,
            world,
            viewport,
            &mut vec![],
            scene,
            &mut seen,
            focus,
            hovered,
            scale_transform,
            &mut canvas_rebuilt,
        );
        self.cache.retain(|id, _| seen.contains(id));
        self.canvas_cache.retain(|id, _| seen.contains(id));
        self.seen = seen;
        if self.cache.len() > 2048
            || ((self.painted > 0 || canvas_rebuilt) && self.cache_bytes() > 4 * 1024 * 1024)
        {
            self.cache.clear();
            self.canvas_cache.clear();
        }
    }

    fn encode_canvas_shape(
        images: &HashMap<String, Image>,
        text: &mut TextEngine,
        target: &mut Scene,
        item: &rustx_core::drawing::DrawShape,
        camera: rustx_core::drawing::Camera,
        prefix: Affine,
    ) {
        let transform = prefix * crate::drawing::canvas_transform(item, camera, (0., 0.));
        match &item.primitive {
            rustx_core::drawing::Primitive::Rect { radius } => {
                let rect =
                    RoundedRect::new(0., 0., item.bounds.width(), item.bounds.height(), *radius);
                target.fill(Fill::NonZero, transform, color(item.fill), None, &rect)
            }
            rustx_core::drawing::Primitive::Path { stroke, .. } => {
                let path = crate::drawing::shape_path(item);
                if rustx_core::color_parts(item.fill).3 > 0 {
                    target.fill(Fill::NonZero, transform, color(item.fill), None, &path);
                }
                if let Some((width, c)) = stroke {
                    target.stroke(&Stroke::new(*width), transform, color(*c), None, &path);
                }
            }
            rustx_core::drawing::Primitive::StrokePath {
                width,
                color: stroke_col,
                round_cap,
                dash,
                ..
            } => {
                let path = crate::drawing::shape_path(item);
                let mut stroke = Stroke::new(*width).with_caps(vello::kurbo::Cap::Butt);
                if *round_cap {
                    stroke = stroke
                        .with_caps(vello::kurbo::Cap::Round)
                        .with_join(vello::kurbo::Join::Round);
                }
                if let Some((on, off)) = dash {
                    stroke = stroke.with_dashes(0., [*on, *off]);
                }
                target.stroke(&stroke, transform, color(*stroke_col), None, &path);
            }
            rustx_core::drawing::Primitive::GradientPath {
                start,
                end,
                stops,
                stroke,
                ..
            } => {
                let path = crate::drawing::shape_path(item);
                let b = item.bounds;
                let p0 = (start.0 - b.x0, start.1 - b.y0);
                let p1 = (end.0 - b.x0, end.1 - b.y0);
                let grad_stops: Vec<(f32, vello::peniko::Color)> =
                    stops.iter().map(|&(pos, col)| (pos, color(col))).collect();
                target.fill(
                    Fill::NonZero,
                    transform,
                    &Gradient::new_linear(p0, p1).with_stops(grad_stops.as_slice()),
                    None,
                    &path,
                );
                if let Some((width, c)) = stroke {
                    target.stroke(&Stroke::new(*width), transform, color(*c), None, &path);
                }
            }
            rustx_core::drawing::Primitive::Text {
                text: content,
                size,
            } => {
                let shaped = text.shape(content, *size, item.bounds.width() as f32);
                TextEngine::paint(target, &shaped, transform, color(item.fill));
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
                    item.bounds.width() as f32,
                    *align,
                    rustx_core::TextDirection::Auto,
                    &typography,
                );
                let y_off = ((item.bounds.height() - f64::from(shaped.height)) * 0.5).max(0.);
                let placed = transform * Affine::translate((0., y_off));
                if let Some(sh) = shadow {
                    TextEngine::paint(
                        target,
                        &shaped,
                        placed * Affine::translate((0., 1.0)),
                        color(*sh),
                    );
                }
                TextEngine::paint(target, &shaped, placed, color(item.fill));
            }
            rustx_core::drawing::Primitive::Image { key } => {
                if let Some(image) = images.get(key) {
                    target.draw_image(
                        image,
                        transform
                            * Affine::scale_non_uniform(
                                item.bounds.width() / image.width as f64,
                                item.bounds.height() / image.height as f64,
                            ),
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_canvas_drawing(
        &mut self,
        node_id: NodeId,
        drawing: &rustx_core::drawing::CanvasScene,
        camera: rustx_core::drawing::Camera,
        rect: Rect,
        scale_transform: Affine,
        text: &mut TextEngine,
        dest: &mut Scene,
        canvas_rebuilt: &mut bool,
    ) {
        let (scene_id, revision) = drawing.identity();
        let size = (rect.width(), rect.height());
        let key = CanvasCacheKey {
            camera,
            size,
            text_epoch: text.epoch,
            image_epoch: self.epoch,
        };
        let canvas_origin = scale_transform * Affine::translate(rect.origin().to_vec2());
        let world_bounds = camera.valid().then(|| {
            rustx_core::drawing::Bounds::new(
                camera.x,
                camera.y,
                size.0 / camera.zoom,
                size.1 / camera.zoom,
            )
        });

        enum Action {
            ReuseWhole,
            ReuseSplit(usize),
            BuildSplit(usize),
            BuildWhole,
        }
        let action = match self.canvas_cache.get(&node_id) {
            Some(c) if c.key == key && c.scene_id == scene_id && c.revision == revision => {
                match c.layers {
                    CanvasLayers::Whole { .. } => Action::ReuseWhole,
                    CanvasLayers::Split { pivot, .. } => Action::ReuseSplit(pivot),
                }
            }
            Some(c) if c.key == key => {
                if let Some(pivot) = drawing.single_changed_since(c.scene_id, c.revision) {
                    match c.layers {
                        CanvasLayers::Split {
                            pivot: cached_pivot,
                            ..
                        } if cached_pivot == pivot => Action::ReuseSplit(pivot),
                        _ => Action::BuildSplit(pivot),
                    }
                } else {
                    Action::BuildWhole
                }
            }
            _ => Action::BuildWhole,
        };

        match action {
            Action::ReuseWhole => {
                if let Some(CachedCanvas {
                    layers: CanvasLayers::Whole { scene, visible },
                    ..
                }) = self.canvas_cache.get(&node_id)
                {
                    self.drawing_visible += *visible;
                    dest.append(scene, Some(canvas_origin));
                }
            }
            Action::ReuseSplit(pivot) => {
                let item = drawing.shape(pivot);
                let active_visible =
                    world_bounds.is_some_and(|bounds| item.paint_bounds().intersects(bounds));
                if let Some(cached) = self.canvas_cache.get_mut(&node_id) {
                    cached.revision = revision;
                    if let CanvasLayers::Split {
                        before,
                        after,
                        static_visible,
                        ..
                    } = &cached.layers
                    {
                        self.drawing_visible += *static_visible + usize::from(active_visible);
                        dest.append(before, Some(canvas_origin));
                        if active_visible {
                            Self::encode_canvas_shape(
                                &self.images,
                                text,
                                dest,
                                item,
                                camera,
                                canvas_origin,
                            );
                        }
                        dest.append(after, Some(canvas_origin));
                    }
                }
            }
            Action::BuildSplit(pivot) => {
                let ids = drawing.visible(camera, size.0, size.1);
                let mut before = Scene::new();
                let mut after = Scene::new();
                let mut static_visible = 0usize;
                let mut active_visible = false;
                for id in ids {
                    if id == pivot {
                        active_visible = true;
                        continue;
                    }
                    static_visible += 1;
                    let target = if id < pivot { &mut before } else { &mut after };
                    Self::encode_canvas_shape(
                        &self.images,
                        text,
                        target,
                        drawing.shape(id),
                        camera,
                        Affine::IDENTITY,
                    );
                }
                self.drawing_visible += static_visible + usize::from(active_visible);
                dest.append(&before, Some(canvas_origin));
                if active_visible {
                    Self::encode_canvas_shape(
                        &self.images,
                        text,
                        dest,
                        drawing.shape(pivot),
                        camera,
                        canvas_origin,
                    );
                }
                dest.append(&after, Some(canvas_origin));
                self.canvas_cache.insert(
                    node_id,
                    CachedCanvas {
                        scene_id,
                        revision,
                        key,
                        layers: CanvasLayers::Split {
                            pivot,
                            before,
                            after,
                            static_visible,
                        },
                    },
                );
                *canvas_rebuilt = true;
            }
            Action::BuildWhole => {
                let ids = drawing.visible(camera, size.0, size.1);
                let visible = ids.len();
                let mut whole = Scene::new();
                for id in ids {
                    Self::encode_canvas_shape(
                        &self.images,
                        text,
                        &mut whole,
                        drawing.shape(id),
                        camera,
                        Affine::IDENTITY,
                    );
                }
                self.drawing_visible += visible;
                dest.append(&whole, Some(canvas_origin));
                self.canvas_cache.insert(
                    node_id,
                    CachedCanvas {
                        scene_id,
                        revision,
                        key,
                        layers: CanvasLayers::Whole {
                            scene: whole,
                            visible,
                        },
                    },
                );
                *canvas_rebuilt = true;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        b: &BoxNode,
        text: &mut TextEngine,
        world: &mut Option<World>,
        viewport: Rect,
        clips: &mut Vec<RoundedRect>,
        scene: &mut Scene,
        seen: &mut HashSet<NodeId>,
        focus: Option<NodeId>,
        hovered: Option<NodeId>,
        scale_transform: Affine,
        canvas_rebuilt: &mut bool,
    ) {
        seen.insert(b.node.id);
        let is_hovered = hovered == Some(b.node.id) && b.node.style.hover.is_some();
        let effective_style: Cow<'_, Style> = if is_hovered {
            Cow::Owned(b.node.style.with_hover())
        } else {
            Cow::Borrowed(&b.node.style)
        };
        let s = effective_style.as_ref();
        let visible = Self::visible(b, viewport);
        if !visible && s.clip {
            return;
        }
        let shape = RoundedRect::from_rect(b.rect, f64::from(s.radius));
        if s.opacity < 1. {
            scene.push_layer(Mix::Normal, s.opacity, scale_transform, &viewport);
        }
        if visible {
            let paint_text = (matches!(b.node.kind, Kind::Text | Kind::Input)
                || (b.node.kind == Kind::Button && !crate::layout::has_element_children(&b.node)))
                && b.node.role != Some("slider");
            let raw_content: Cow<'_, str> = if paint_text {
                if b.node.children.is_empty() {
                    Cow::Borrowed(b.node.control.value_text.as_deref().unwrap_or(&b.node.text))
                } else {
                    Cow::Owned(b.node.text_content())
                }
            } else {
                Cow::Borrowed(&b.node.text)
            };
            let (content, placeholder): (Cow<'_, str>, bool) = if b.node.kind == Kind::Input
                && raw_content.is_empty()
                && b.node.control.placeholder.is_some()
            {
                (
                    Cow::Borrowed(b.node.control.placeholder.as_deref().unwrap_or("")),
                    true,
                )
            } else {
                (raw_content, false)
            };
            let editing = b.node.editing.is_some();
            let size = (b.rect.width(), b.rect.height());
            let label_inset = crate::controls::label_inset(&b.node);
            let text_scroll = b.node.editing.as_ref().map_or(0., |e| e.scroll_y);
            let epoch = if paint_text {
                text.epoch
            } else if b.node.kind == Kind::Image {
                self.epoch
            } else {
                0
            };
            if self.cache.get(&b.node.id).is_some_and(|c| {
                c.key.matches(
                    s,
                    editing,
                    &content,
                    placeholder,
                    paint_text,
                    size,
                    b.node.kind,
                    label_inset,
                    text_scroll,
                    epoch,
                )
            }) {
                self.reused += 1;
            } else {
                let key = PaintKey {
                    style: s.clone(),
                    editing,
                    text: content.into_owned(),
                    placeholder,
                    paint_text,
                    size,
                    kind: b.node.kind,
                    label_inset,
                    text_scroll,
                    epoch,
                };
                let own = self.local_scene(&key, text);
                self.cache.insert(b.node.id, Cached { key, scene: own });
                self.painted += 1;
            }
            scene.append(
                &self.cache[&b.node.id].scene,
                Some(
                    scale_transform
                        * Affine::translate((
                            b.rect.x0 + f64::from(s.translate.0 - b.node.style.translate.0),
                            b.rect.y0 + f64::from(s.translate.1 - b.node.style.translate.1),
                        )),
                ),
            );
            for (rect, ink) in crate::controls::decorations(b) {
                scene.fill(Fill::NonZero, scale_transform, color(ink), None, &rect);
            }
            if b.node.interactive
                || b.node.style.hover.is_some()
                || b.node.style.cursor != rustx_core::Cursor::Default
            {
                self.add_hit(b, viewport, shape, clips);
            }
            if focus == Some(b.node.id) {
                scene.push_layer(Mix::Clip, 1., scale_transform, &shape);
                for (rect, ink, alpha) in crate::editing::decorations(b, text) {
                    scene.fill(
                        Fill::NonZero,
                        scale_transform,
                        color(ink).with_alpha(alpha),
                        None,
                        &rect,
                    );
                }
                scene.pop_layer();
                scene.stroke(
                    &Stroke::new(2.),
                    scale_transform,
                    color(s.focus_color),
                    None,
                    &RoundedRect::from_rect(b.rect.inset(2.), f64::from(s.radius)),
                );
            }
        }
        if s.clip {
            scene.push_layer(Mix::Clip, 1., scale_transform, &shape);
            clips.push(shape);
        }
        if b.node.kind == Kind::Canvas && visible {
            scene.push_layer(Mix::Clip, 1., scale_transform, &shape);
            if let Some(drawing) = &b.node.drawing {
                self.paint_canvas_drawing(
                    b.node.id,
                    drawing,
                    b.node.camera,
                    b.rect,
                    scale_transform,
                    text,
                    scene,
                    canvas_rebuilt,
                );
            }
            if let Some(world) = world {
                world.paint_with_transform(scene, b.rect, scale_transform)
            }
            scene.pop_layer();
        }
        let viewport = b.clip_bounds(viewport);
        for c in &b.children {
            self.walk(
                c,
                text,
                world,
                viewport,
                clips,
                scene,
                seen,
                focus,
                hovered,
                scale_transform,
                canvas_rebuilt,
            );
        }
        if s.clip {
            clips.pop();
            scene.pop_layer();
        }
        if s.opacity < 1. {
            scene.pop_layer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use rustx_core::{
        drawing::{Bounds, Camera, CanvasScene, DrawShape},
        dynamic, Node as ViewNode, Style, Widget,
    };

    #[test]
    fn split_canvas_cache_and_direct_scaled_encoding_match_fresh_scene() {
        let shapes = vec![
            DrawShape::rect(1, Bounds::new(0., 0., 40., 30.), 0x64b5f6),
            DrawShape::rect(2, Bounds::new(20., 10., 40., 30.), 0xb5f36b),
            DrawShape::rect(3, Bounds::new(40., 20., 40., 30.), 0xf2ab70),
        ];
        let initial = std::rc::Rc::new(CanvasScene::new(shapes).unwrap());
        let saved = std::rc::Rc::new(std::cell::RefCell::new(None));
        let out = saved.clone();
        let mut engine = Engine::new(move |cx| {
            let scene = cx.signal(initial.clone());
            let camera = cx.signal(Camera::default());
            *out.borrow_mut() = Some((scene.clone(), camera.clone()));
            ViewNode::widget(Widget::Column).children(vec![dynamic({
                let scene = scene.clone();
                let camera = camera.clone();
                move || {
                    ViewNode::widget(Widget::Canvas)
                        .style(Style::column().width(200.).height(120.))
                        .drawing(scene.get())
                        .camera(camera.get())
                }
            })])
        });
        let (scene_sig, camera_sig) = saved.take().unwrap();
        let assert_matches = |engine: &mut Engine, scale: f64| {
            let viewport = Rect::new(0., 0., 320., 200.);
            let focus = engine.focused_node();
            let boxes = engine.boxes.as_ref().unwrap();
            let mut fresh = SceneEngine::default();
            let mut expected = Scene::new();
            fresh.build_into_scaled(
                &mut expected,
                boxes,
                &mut engine.text,
                &mut engine.world,
                viewport,
                focus,
                scale,
            );
            assert_eq!(engine.painter.drawing_visible, fresh.drawing_visible);
            let a = engine.scene.encoding();
            let b = expected.encoding();
            assert_eq!(a.n_paths, b.n_paths);
            assert_eq!(a.n_clips, b.n_clips);
            assert_eq!(a.path_data, b.path_data);
            assert_eq!(a.draw_data, b.draw_data);
            assert_eq!(a.transforms, b.transforms);
            assert!(a.draw_tags == b.draw_tags);
        };

        for scale in [1., 2.] {
            assert!(engine.frame(320., 200., scale));
            assert_matches(&mut engine, scale);

            // Two independent edits of the same snapshot must not share layers.
            let base = scene_sig.get();
            for (id, dx) in [(2, 6.), (3, 500.)] {
                let _ = scene_sig.set(std::rc::Rc::new(base.translate_shape(id, dx, 0.).unwrap()));
                assert!(engine.frame(320., 200., scale));
                assert_matches(&mut engine, scale);
            }
            let _ = scene_sig.set(base);
            assert!(engine.frame(320., 200., scale));
            assert_matches(&mut engine, scale);

            // Fork after undo, build split layers and then reuse them.
            for _ in 0..3 {
                let next = std::rc::Rc::new(scene_sig.get().translate_shape(2, 6., 4.).unwrap());
                let _ = scene_sig.set(next);
                assert!(engine.frame(320., 200., scale));
                assert_matches(&mut engine, scale);
            }

            // Move shape 3 (switches Split pivot).
            let next = std::rc::Rc::new(scene_sig.get().translate_shape(3, -10., 5.).unwrap());
            let _ = scene_sig.set(next);
            assert!(engine.frame(320., 200., scale));
            assert_matches(&mut engine, scale);

            // Pan camera (invalidates cached geometry cleanly).
            let _ = camera_sig.set(Camera {
                x: 12.,
                y: -4.,
                zoom: 1.25,
            });
            assert!(engine.frame(320., 200., scale));
            assert_matches(&mut engine, scale);
        }
    }
}
