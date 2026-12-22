//! Portable retained drawing data. Backend geometry is derived from these values.
use kurbo::{BezPath, Rect, RoundedRect, Shape, Stroke, StrokeOpts};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Bounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}
impl Bounds {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }
    pub fn width(self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(self) -> f64 {
        self.y1 - self.y0
    }
    pub fn intersects(self, b: Self) -> bool {
        self.x0 < b.x1 && self.x1 > b.x0 && self.y0 < b.y1 && self.y1 > b.y0
    }
    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    fn valid(self) -> bool {
        [self.x0, self.y0, self.x1, self.y1]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1e12)
            && self.width() > 0.
            && self.height() > 0.
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Transform(pub [f64; 6]);
impl Default for Transform {
    fn default() -> Self {
        Self([1., 0., 0., 1., 0., 0.])
    }
}
impl Transform {
    pub fn translate(x: f64, y: f64) -> Self {
        Self([1., 0., 0., 1., x, y])
    }
    pub fn rotate(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self([c, s, -s, c, 0., 0.])
    }
    pub fn point(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
    pub fn inverse_point(self, x: f64, y: f64) -> Option<(f64, f64)> {
        let [a, b, c, d, e, f] = self.0;
        let det = a * d - b * c;
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        Some((
            (d * (x - e) - c * (y - f)) / det,
            (-b * (x - e) + a * (y - f)) / det,
        ))
    }
    pub fn bounds(self, r: Bounds) -> Bounds {
        if let [1., 0., 0., 1., dx, dy] = self.0 {
            return Bounds {
                x0: r.x0 + dx,
                y0: r.y0 + dy,
                x1: r.x1 + dx,
                y1: r.y1 + dy,
            };
        }
        let points = [
            self.point(r.x0, r.y0),
            self.point(r.x1, r.y0),
            self.point(r.x1, r.y1),
            self.point(r.x0, r.y1),
        ];
        Bounds {
            x0: points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
            y0: points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min),
            x1: points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max),
            y1: points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            zoom: 1.,
        }
    }
}
impl Camera {
    pub fn valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.zoom.is_finite()
            && (0.05..=20.).contains(&self.zoom)
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.x = (self.x - dx / self.zoom).clamp(-1e12, 1e12);
            self.y = (self.y - dy / self.zoom).clamp(-1e12, 1e12);
        }
    }
    pub fn zoom_at(&mut self, x: f64, y: f64, factor: f64) {
        if !factor.is_finite() || factor <= 0. || !x.is_finite() || !y.is_finite() {
            return;
        }
        let z = (self.zoom * factor).clamp(0.05, 20.);
        self.x += x / self.zoom - x / z;
        self.y += y / self.zoom - y / z;
        self.zoom = z;
    }
    pub fn project(self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x) * self.zoom, (y - self.y) * self.zoom)
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub enum PathSegment {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}
#[derive(Clone, Debug, serde::Serialize)]
pub enum Primitive {
    Rect {
        radius: f64,
    },
    Path {
        segments: Vec<PathSegment>,
        stroke: Option<(f64, u32)>,
    },
    StrokePath {
        segments: Vec<PathSegment>,
        width: f64,
        color: u32,
        round_cap: bool,
        dash: Option<(f64, f64)>,
    },
    GradientPath {
        segments: Vec<PathSegment>,
        start: (f64, f64),
        end: (f64, f64),
        stops: Vec<(f32, u32)>,
        stroke: Option<(f64, u32)>,
    },
    Text {
        text: String,
        size: f32,
    },
    StyledText {
        text: String,
        size: f32,
        align: crate::TextAlign,
        weight: u16,
        family: Option<String>,
        shadow: Option<u32>,
    },
    Image {
        key: String,
    },
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct DrawShape {
    pub id: u64,
    pub bounds: Bounds,
    pub fill: u32,
    pub primitive: Primitive,
    pub transform: Transform,
}
impl DrawShape {
    pub fn path(&self) -> BezPath {
        let mut path = BezPath::new();
        match &self.primitive {
            Primitive::Rect { radius } => {
                return RoundedRect::from_rect(
                    Rect::new(
                        self.bounds.x0,
                        self.bounds.y0,
                        self.bounds.x1,
                        self.bounds.y1,
                    ),
                    *radius,
                )
                .to_path(0.01)
            }
            Primitive::Path { segments, .. }
            | Primitive::StrokePath { segments, .. }
            | Primitive::GradientPath { segments, .. } => {
                for p in segments {
                    match *p {
                        PathSegment::Move(x, y) => path.move_to((x, y)),
                        PathSegment::Line(x, y) => path.line_to((x, y)),
                        PathSegment::Quad(a, b, c, d) => path.quad_to((a, b), (c, d)),
                        PathSegment::Cubic(a, b, c, d, e, f) => {
                            path.curve_to((a, b), (c, d), (e, f))
                        }
                        PathSegment::Close => path.close_path(),
                    }
                }
            }
            _ => {
                return Rect::new(
                    self.bounds.x0,
                    self.bounds.y0,
                    self.bounds.x1,
                    self.bounds.y1,
                )
                .to_path(0.01)
            }
        }
        path
    }
    pub fn paint_bounds(&self) -> Bounds {
        let mut b = self.bounds;
        match &self.primitive {
            Primitive::Path {
                stroke: Some((width, _)),
                ..
            }
            | Primitive::GradientPath {
                stroke: Some((width, _)),
                ..
            } => {
                b.x0 -= width / 2.;
                b.y0 -= width / 2.;
                b.x1 += width / 2.;
                b.y1 += width / 2.;
            }
            Primitive::StrokePath { width, .. } => {
                b.x0 -= width / 2.;
                b.y0 -= width / 2.;
                b.x1 += width / 2.;
                b.y1 += width / 2.;
            }
            _ => {}
        }
        self.transform.bounds(b)
    }
    pub fn rect(id: u64, bounds: Bounds, fill: u32) -> Self {
        Self {
            id,
            bounds,
            fill,
            primitive: Primitive::Rect { radius: 6. },
            transform: Default::default(),
        }
    }
}
// The index and unchanged pages are shared by all retained snapshots.
const PAGE: usize = 64;
static NEXT_SCENE_ID: AtomicU64 = AtomicU64::new(1);
type Cell = (i64, i64);
type Buckets = HashMap<Cell, Arc<Vec<usize>>>;

#[derive(Clone, Copy, PartialEq)]
struct Cells {
    first: Cell,
    last: Cell,
}
impl Cells {
    fn new(b: Bounds) -> Self {
        let cell = |x: f64, y: f64| ((x / 256.).floor() as i64, (y / 256.).floor() as i64);
        Self {
            first: cell(b.x0, b.y0),
            last: cell(b.x1, b.y1),
        }
    }
    fn count(self) -> i64 {
        (self.last.0 - self.first.0 + 1).saturating_mul(self.last.1 - self.first.1 + 1)
    }
    fn keys(self) -> impl Iterator<Item = Cell> {
        (self.first.0..=self.last.0)
            .flat_map(move |x| (self.first.1..=self.last.1).map(move |y| (x, y)))
    }
    fn indexed(self) -> Option<Self> {
        (self.count() <= 64).then_some(self)
    }
}

#[derive(Clone, Debug)]
pub struct CanvasScene {
    pub cache_raster: bool,
    id: u64,
    revision: u64,
    // Only one child can continue a linear history. Other edits of a saved
    // snapshot start a new history without retaining any ancestor scenes.
    tip: Arc<AtomicU64>,
    last_changed: Option<usize>,
    streak_start_rev: u64,
    pages: Vec<Arc<Vec<DrawShape>>>,
    by_id: Arc<HashMap<u64, usize>>,
    buckets: Arc<Buckets>,
    large: Arc<Vec<usize>>,
}
impl CanvasScene {
    pub fn new(shapes: Vec<DrawShape>) -> Result<Self, &'static str> {
        if shapes.len() > 100_000 {
            return Err("drawing limit: 100,000 shapes");
        }
        let mut by_id = HashMap::with_capacity(shapes.len());
        let mut buckets = Buckets::new();
        let mut large = vec![];
        for (i, s) in shapes.iter().enumerate() {
            if by_id.insert(s.id, i).is_some()
                || !s.bounds.valid()
                || !s.transform.0.iter().all(|v| v.is_finite())
                || s.transform.inverse_point(0., 0.).is_none()
            {
                return Err("invalid bounds, transform or duplicate drawing ID");
            }
            match &s.primitive {
                Primitive::Path { segments, stroke }
                | Primitive::GradientPath {
                    segments, stroke, ..
                } => {
                    if segments.len() > 4096
                        || stroke.is_some_and(|(w, _)| !w.is_finite() || w < 0.)
                    {
                        return Err("invalid path");
                    }
                    for p in segments {
                        let coords = match p {
                            PathSegment::Move(x, y) | PathSegment::Line(x, y) => vec![*x, *y],
                            PathSegment::Quad(a, b, c, d) => vec![*a, *b, *c, *d],
                            PathSegment::Cubic(a, b, c, d, e, f) => vec![*a, *b, *c, *d, *e, *f],
                            PathSegment::Close => vec![],
                        };
                        if coords.iter().any(|v| !v.is_finite() || v.abs() > 1e12) {
                            return Err("invalid path coordinate");
                        }
                        if coords
                            .chunks_exact(2)
                            .any(|p| !s.bounds.contains(p[0], p[1]))
                        {
                            return Err("path control point outside declared bounds");
                        }
                    }
                }
                Primitive::StrokePath {
                    segments, width, ..
                } => {
                    if segments.len() > 4096 || !width.is_finite() || *width < 0. {
                        return Err("invalid stroke path");
                    }
                    for p in segments {
                        let coords = match p {
                            PathSegment::Move(x, y) | PathSegment::Line(x, y) => vec![*x, *y],
                            PathSegment::Quad(a, b, c, d) => vec![*a, *b, *c, *d],
                            PathSegment::Cubic(a, b, c, d, e, f) => vec![*a, *b, *c, *d, *e, *f],
                            PathSegment::Close => vec![],
                        };
                        if coords.iter().any(|v| !v.is_finite() || v.abs() > 1e12) {
                            return Err("invalid path coordinate");
                        }
                        if coords
                            .chunks_exact(2)
                            .any(|p| !s.bounds.contains(p[0], p[1]))
                        {
                            return Err("path control point outside declared bounds");
                        }
                    }
                }
                Primitive::Text { text, size } | Primitive::StyledText { text, size, .. }
                    if text.len() > 8192 || !size.is_finite() || *size < 1. || *size > 256. =>
                {
                    return Err("invalid drawing text")
                }
                Primitive::Rect { radius } if !radius.is_finite() || *radius < 0. => {
                    return Err("invalid radius")
                }
                _ => (),
            }
            let b = s.paint_bounds();
            if !b.valid() {
                return Err("invalid transformed bounds");
            }
            if let Some(cells) = Cells::new(b).indexed() {
                for key in cells.keys() {
                    Arc::make_mut(buckets.entry(key).or_default()).push(i);
                }
            } else {
                large.push(i);
            }
        }
        let mut items = shapes.into_iter();
        let pages = (0..by_id.len().div_ceil(PAGE))
            .map(|_| Arc::new(items.by_ref().take(PAGE).collect()))
            .collect();
        Ok(Self {
            cache_raster: false,
            id: NEXT_SCENE_ID.fetch_add(1, Ordering::Relaxed),
            revision: 0,
            tip: Arc::new(AtomicU64::new(0)),
            last_changed: None,
            streak_start_rev: 0,
            pages,
            by_id: Arc::new(by_id),
            buckets: Arc::new(buckets),
            large: Arc::new(large),
        })
    }
    /// Allow software renderers to composite an immutable drawing as a
    /// transparent layer, snapping panning to physical pixels.
    pub fn cached(mut self) -> Self {
        self.cache_raster = true;
        self
    }
    pub fn identity(&self) -> (u64, u64) {
        (self.id, self.revision)
    }
    /// Return the translated index only within a known linear history.
    /// A fork conservatively requires a full rebuild.
    pub fn single_changed_since(&self, scene_id: u64, revision: u64) -> Option<usize> {
        (self.id == scene_id && self.revision > revision && revision >= self.streak_start_rev)
            .then_some(self.last_changed)?
    }
    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        let shapes = self
            .pages
            .iter()
            .flat_map(|page| page.iter())
            .collect::<Vec<_>>();
        serde_json::to_string(&serde_json::json!({"version":1,"shapes":shapes}))
    }
    pub fn len(&self) -> usize {
        self.by_id.len()
    }
    /// Return a new retained scene with one object's world translation changed.
    pub fn translate_shape(&self, id: u64, dx: f64, dy: f64) -> Result<Self, &'static str> {
        if !dx.is_finite() || !dy.is_finite() {
            return Err("invalid translation");
        }
        let &i = self.by_id.get(&id).ok_or("unknown shape")?;
        let mut next = self.clone();
        let shape = &mut Arc::make_mut(&mut next.pages[i / PAGE])[i % PAGE];
        let old = Cells::new(shape.paint_bounds()).indexed();
        shape.transform.0[4] += dx;
        shape.transform.0[5] += dy;
        let bounds = shape.paint_bounds();
        if !bounds.valid() {
            return Err("invalid transformed bounds");
        }
        let new = Cells::new(bounds).indexed();
        if old != new {
            let buckets = Arc::make_mut(&mut next.buckets);
            if let Some(cells) = old {
                for key in cells.keys() {
                    let members = Arc::make_mut(buckets.get_mut(&key).expect("indexed shape"));
                    members.retain(|&index| index != i);
                    if members.is_empty() {
                        buckets.remove(&key);
                    }
                }
            } else {
                Arc::make_mut(&mut next.large).retain(|&index| index != i);
            }
            if let Some(cells) = new {
                for key in cells.keys() {
                    Arc::make_mut(buckets.entry(key).or_default()).push(i);
                }
            } else {
                Arc::make_mut(&mut next.large).push(i);
            }
        }
        // The atomic only allocates identities. Geometry stays immutable.
        if self.revision != u64::MAX
            && self
                .tip
                .compare_exchange(
                    self.revision,
                    self.revision + 1,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
        {
            next.revision += 1;
            if next.last_changed != Some(i) {
                next.streak_start_rev = self.revision;
            }
        } else {
            next.id = NEXT_SCENE_ID.fetch_add(1, Ordering::Relaxed);
            next.revision = 0;
            next.tip = Arc::new(AtomicU64::new(0));
            next.streak_start_rev = 0;
        }
        next.last_changed = Some(i);
        Ok(next)
    }
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }
    pub fn shape(&self, index: usize) -> &DrawShape {
        &self.pages[index / PAGE][index % PAGE]
    }
    pub fn query(&self, b: Bounds) -> Vec<usize> {
        if !b.valid() {
            return vec![];
        }
        let cells = Cells::new(b);
        // A wide viewport can touch nearly every bucket. Walk pages in
        // paint order instead of sorting and deduplicating a dense list.
        let scan = || {
            self.pages
                .iter()
                .flat_map(|page| page.iter())
                .enumerate()
                .filter_map(|(i, shape)| shape.paint_bounds().intersects(b).then_some(i))
                .collect()
        };
        if cells.count() > 4096 {
            return scan();
        }
        let mut ids = self.large.as_ref().clone();
        for key in cells.keys() {
            if let Some(v) = self.buckets.get(&key) {
                if ids.len() + v.len() >= self.len() / 2 {
                    return scan();
                }
                ids.extend_from_slice(v);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.retain(|i| self.shape(*i).paint_bounds().intersects(b));
        ids
    }
    pub fn visible(&self, camera: Camera, width: f64, height: f64) -> Vec<usize> {
        if !camera.valid() {
            return vec![];
        }
        self.query(Bounds::new(
            camera.x,
            camera.y,
            width / camera.zoom,
            height / camera.zoom,
        ))
    }
    pub fn hit(&self, camera: Camera, x: f64, y: f64) -> Option<u64> {
        self.hit_where(camera, x, y, |_| true)
    }

    /// Pick in reverse paint order, skipping decorative shapes before testing geometry.
    pub fn hit_where(
        &self,
        camera: Camera,
        x: f64,
        y: f64,
        accept: impl Fn(u64) -> bool,
    ) -> Option<u64> {
        if !camera.valid() {
            return None;
        }
        let (x, y) = (camera.x + x / camera.zoom, camera.y + y / camera.zoom);
        self.query(Bounds::new(x, y, 0.01, 0.01))
            .iter()
            .rev()
            .find_map(|i| {
                let s = self.shape(*i);
                if !accept(s.id) {
                    return None;
                }
                let p = s.transform.inverse_point(x, y)?;
                let path = s.path();
                let point = kurbo::Point::new(p.0, p.1);
                let filled = match &s.primitive {
                    Primitive::StrokePath { .. } => false,
                    _ => crate::color_parts(s.fill).3 > 0 && path.winding(point) != 0,
                };
                if filled {
                    return Some(s.id);
                }
                let stroked = match &s.primitive {
                    Primitive::Path {
                        stroke: Some((width, _)),
                        ..
                    }
                    | Primitive::GradientPath {
                        stroke: Some((width, _)),
                        ..
                    }
                    | Primitive::StrokePath { width, .. } => {
                        kurbo::stroke(
                            path.iter(),
                            &Stroke::new(*width),
                            &StrokeOpts::default(),
                            0.01,
                        )
                        .winding(point)
                            != 0
                    }
                    _ => false,
                };
                stroked.then_some(s.id)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_queries_preserve_order_across_bucket_and_page_boundaries() {
        let shapes = (0..140)
            .map(|i| {
                let mut shape = DrawShape::rect(i, Bounds::new(i as f64 * 8., 4., 30., 20.), 0);
                if i % 3 == 0 {
                    shape.transform = Transform::rotate(0.1);
                }
                shape
            })
            .collect();
        let scene = CanvasScene::new(shapes)
            .unwrap()
            .translate_shape(130, -930., 0.)
            .unwrap();
        for width in [15., 800., 2_000_000.] {
            let area = Bounds::new(50., 0., width, 80.);
            let expected: Vec<_> = (0..scene.len())
                .filter(|&i| scene.shape(i).paint_bounds().intersects(area))
                .collect();
            assert_eq!(scene.query(area), expected);
        }
    }

    #[test]
    fn incremental_moves_match_rebuilding_the_scene() {
        let mut shapes: Vec<_> = (0..130)
            .map(|i| DrawShape::rect(1000 + i, Bounds::new(i as f64 * 20., 0., 18., 18.), 0))
            .collect();
        shapes[0].bounds = Bounds::new(0., 0., 2040., 2040.);
        let original = CanvasScene::new(shapes.clone()).unwrap();
        let mut scene = original.clone();
        let initial = scene.export_json().unwrap();
        for (index, dx, dy) in [
            (65, 1., 1.),
            (65, -1320., -50.),
            (65, 99., 50.),
            (0, 20., 10.),
            (0, -20., -10.),
            (129, -2500., 0.),
        ] {
            let s = &mut shapes[index];
            s.transform.0[4] += dx;
            s.transform.0[5] += dy;
            scene = scene.translate_shape(s.id, dx, dy).unwrap();
            let full = CanvasScene::new(shapes.clone()).unwrap();
            assert_eq!(scene.export_json().unwrap(), full.export_json().unwrap());
            for x in [-12., 85., 300., 1310., 2050., 2588.] {
                for y in [-42., 8., 1999.] {
                    let b = Bounds::new(x, y, 32., 32.);
                    assert_eq!(scene.query(b), full.query(b));
                    assert_eq!(
                        scene.hit(Camera::default(), x, y),
                        full.hit(Camera::default(), x, y)
                    );
                }
            }
            assert!(Arc::ptr_eq(&original.by_id, &scene.by_id));
        }
        assert_eq!(original.export_json().unwrap(), initial);
        assert!(scene.translate_shape(1000, 1e12, 0.).is_err());
        assert!(scene.translate_shape(1000, f64::NAN, 0.).is_err());
        assert!(scene.translate_shape(999, 0., 0.).is_err());
    }

    #[test]
    fn single_changed_since_tracks_single_shape_streaks_and_resets_on_other_shapes() {
        let shapes = vec![
            DrawShape::rect(1, Bounds::new(0., 0., 20., 20.), 0x112233),
            DrawShape::rect(2, Bounds::new(30., 0., 20., 20.), 0x445566),
        ];
        let base = CanvasScene::new(shapes.clone()).unwrap();
        let (id, rev0) = base.identity();
        let m1 = base.translate_shape(2, 4., 2.).unwrap();
        assert_eq!(m1.single_changed_since(id, rev0), Some(1));
        let (_, rev1) = m1.identity();
        let m2 = m1.translate_shape(2, 4., 2.).unwrap();
        assert_eq!(m2.single_changed_since(id, rev0), Some(1));
        assert_eq!(m2.single_changed_since(id, rev1), Some(1));
        let (_, rev2) = m2.identity();
        let m3 = m2.translate_shape(1, 2., 0.).unwrap();
        assert_eq!(m3.single_changed_since(id, rev2), Some(0));
        assert_eq!(m3.single_changed_since(id, rev1), None);
        let other = CanvasScene::new(shapes).unwrap();
        assert_eq!(other.single_changed_since(id, rev0), None);
        let fork = base.clone().translate_shape(1, 3., 0.).unwrap();
        assert_ne!(fork.identity(), m1.identity());
        let (fork_id, fork_rev) = fork.identity();
        let later = fork
            .translate_shape(1, 2., 0.)
            .unwrap()
            .translate_shape(1, 1., 0.)
            .unwrap();
        assert_eq!(later.single_changed_since(id, rev1), None);
        assert_eq!(later.single_changed_since(fork_id, fork_rev), Some(0));
    }
}
#[derive(Clone, Copy, Debug)]
pub enum CanvasEvent {
    Pan { dx: f64, dy: f64 },
    Zoom { x: f64, y: f64, factor: f64 },
    Pick { x: f64, y: f64 },
    Hover { x: f64, y: f64 },
    Leave,
}
