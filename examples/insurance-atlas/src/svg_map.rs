//! Exact 31-province Iran SVG map parser and RustX CanvasScene builder.

use crate::data::{find_province, MapLens, Palette};
use rustx::drawing::{Bounds, CanvasScene, DrawShape, PathSegment, Primitive, Transform};
use rustx::{rgba, TextAlign, TRANSPARENT};
use std::rc::Rc;
use std::sync::OnceLock;

const IRAN_PATHS_JSON: &str = include_str!("../assets/iran_paths.json");

const CASPIAN_D: &str = "M 160.5,64.0 L 164.0,44.9 L 171.5,27.5 L 184.0,15.7 L 184.0,-7.6 L 198.6,-24.0 L 306.0,-24.0 L 303.8,-10.7 L 310.6,14.4 L 324.1,27.5 L 334.3,64.4 L 338.0,103.0 L 339.0,126.0 L 315.7,145.0 L 254.6,155.0 L 190.1,125.0 Z";
const GULF_D: &str = "M 156.2,378.0 L 152.8,406.7 L 137.6,406.7 L 133.1,414.5 L 126.4,428.9 L 139.2,430.1 L 142.0,441.7 L 152.1,464.9 L 156.9,477.6 L 174.9,499.4 L 192.8,520.0 L 208.8,534.1 L 210.5,548.8 L 206.4,573.3 L 222.4,593.9 L 230.2,582.7 L 237.0,560.1 L 245.1,551.5 L 255.3,568.8 L 257.3,585.3 L 255.9,597.6 L 249.5,610.7 L 264.8,628.5 L 296.3,627.8 L 321.8,627.8 L 352.0,615.2 L 382.5,588.3 L 388.6,578.9 L 405.6,566.1 L 412.3,552.6 L 420.8,543.9 L 423.5,556.4 L 416.4,572.5 L 419.5,591.3 L 432.7,619.6 L 456.4,636.7 L 493.8,647.1 L 624.4,648.0 L 624.4,586.4 L 593.8,582.0 L 549.7,558.0 L 471.7,530.0 L 417.4,492.0 L 346.2,502.0 L 285.1,472.0 L 224.1,408.0 L 183.4,378.0 Z";

// Offset so viewBox "-8 -24 665 675" maps into positive coordinates [0..665, 0..675]
const MAP_OFFSET_X: f64 = 16.0;
const MAP_OFFSET_Y: f64 = 32.0;

pub struct ParsedProvince {
    pub id: String,
    pub shape_id: u64,
    pub segments: Vec<PathSegment>,
    pub bounds: Bounds,
}

struct ParsedMap {
    caspian: (Vec<PathSegment>, Bounds),
    gulf: (Vec<PathSegment>, Bounds),
    provinces: Vec<ParsedProvince>,
}

static PARSED_MAP: OnceLock<ParsedMap> = OnceLock::new();

pub fn parse_svg_path(d: &str, ox: f64, oy: f64) -> (Vec<PathSegment>, Bounds) {
    let mut segments = Vec::new();
    let mut cur_x = 0.0_f64;
    let mut cur_y = 0.0_f64;
    let mut start_x = 0.0_f64;
    let mut start_y = 0.0_f64;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut record = |x: f64, y: f64| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };

    let mut cmd = '\0';
    let mut first_move = true;
    let tokens: Vec<&str> = d.split_whitespace().collect();
    let mut i = 0;

    while i < tokens.len() {
        let tok = tokens[i];
        if tok.len() == 1 && tok.as_bytes()[0].is_ascii_alphabetic() {
            cmd = tok.as_bytes()[0] as char;
            if cmd == 'z' || cmd == 'Z' {
                segments.push(PathSegment::Close);
                cur_x = start_x;
                cur_y = start_y;
            }
            i += 1;
            continue;
        }
        let mut parts = tok.split(',');
        if let (Some(xs), Some(ys)) = (parts.next(), parts.next()) {
            if let (Ok(vx), Ok(vy)) = (xs.parse::<f64>(), ys.parse::<f64>()) {
                match cmd {
                    'M' => {
                        cur_x = vx;
                        cur_y = vy;
                        start_x = cur_x;
                        start_y = cur_y;
                        let px = cur_x + ox;
                        let py = cur_y + oy;
                        record(px, py);
                        segments.push(PathSegment::Move(px, py));
                        cmd = 'L';
                        first_move = false;
                    }
                    'm' => {
                        if first_move {
                            cur_x = vx;
                            cur_y = vy;
                            first_move = false;
                        } else {
                            cur_x += vx;
                            cur_y += vy;
                        }
                        start_x = cur_x;
                        start_y = cur_y;
                        let px = cur_x + ox;
                        let py = cur_y + oy;
                        record(px, py);
                        segments.push(PathSegment::Move(px, py));
                        cmd = 'l';
                    }
                    'L' => {
                        cur_x = vx;
                        cur_y = vy;
                        let px = cur_x + ox;
                        let py = cur_y + oy;
                        record(px, py);
                        segments.push(PathSegment::Line(px, py));
                    }
                    'l' => {
                        cur_x += vx;
                        cur_y += vy;
                        let px = cur_x + ox;
                        let py = cur_y + oy;
                        record(px, py);
                        segments.push(PathSegment::Line(px, py));
                    }
                    _ => {}
                }
            }
        }
        i += 1;
    }

    let pad = 0.01;
    let bounds = Bounds {
        x0: min_x - pad,
        y0: min_y - pad,
        x1: (max_x + pad).max(min_x + 1.0),
        y1: (max_y + pad).max(min_y + 1.0),
    };
    (segments, bounds)
}

fn parsed_map() -> &'static ParsedMap {
    PARSED_MAP.get_or_init(|| {
        let raw: Vec<serde_json::Value> =
            serde_json::from_str(IRAN_PATHS_JSON).expect("valid iran_paths.json");
        let mut provinces = Vec::with_capacity(raw.len());
        for (idx, item) in raw.iter().enumerate() {
            let id = item["id"].as_str().unwrap_or_default().to_owned();
            let d = item["d"].as_str().unwrap_or_default();
            let (segments, bounds) = parse_svg_path(d, MAP_OFFSET_X, MAP_OFFSET_Y);
            provinces.push(ParsedProvince {
                id,
                shape_id: 100 + idx as u64,
                segments,
                bounds,
            });
        }
        ParsedMap {
            caspian: parse_svg_path(CASPIAN_D, MAP_OFFSET_X, MAP_OFFSET_Y),
            gulf: parse_svg_path(GULF_D, MAP_OFFSET_X, MAP_OFFSET_Y),
            provinces,
        }
    })
}

pub fn province_id_from_shape(shape_id: u64) -> Option<&'static str> {
    let map = parsed_map();
    let idx = shape_id.checked_sub(100)? as usize;
    map.provinces.get(idx).map(|p| p.id.as_str())
}

fn brighten_rgb(rgb: u32, factor: f32) -> u32 {
    let r = (((rgb >> 16) & 0xFF) as f32 * factor).min(255.) as u32;
    let g = (((rgb >> 8) & 0xFF) as f32 * factor).min(255.) as u32;
    let b = ((rgb & 0xFF) as f32 * factor).min(255.) as u32;
    (r << 16) | (g << 8) | b
}

fn circle_outline(cx: f64, cy: f64, r: f64, steps: usize) -> (Vec<PathSegment>, Bounds) {
    let mut segs = Vec::with_capacity(steps + 2);
    for i in 0..steps {
        let a = (i as f64 / steps as f64) * std::f64::consts::TAU;
        let x = cx + r * a.cos();
        let y = cy + r * a.sin();
        if i == 0 {
            segs.push(PathSegment::Move(x, y));
        } else {
            segs.push(PathSegment::Line(x, y));
        }
    }
    segs.push(PathSegment::Close);
    let pad = 0.05;
    (
        segs,
        Bounds {
            x0: cx - r - pad,
            y0: cy - r - pad,
            x1: cx + r + pad,
            y1: cy + r + pad,
        },
    )
}

fn rotate_around(angle_deg: f64, cx: f64, cy: f64) -> Transform {
    if angle_deg.abs() < 0.01 {
        return Transform::default();
    }
    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let tx = cx - c * cx + s * cy;
    let ty = cy - s * cx - c * cy;
    Transform([c, s, -s, c, tx, ty])
}

pub fn build_iran_map_scene(
    palette: Palette,
    lens: MapLens,
    selected_prov: &str,
    hovered_prov: Option<&str>,
) -> Rc<CanvasScene> {
    let map = parsed_map();
    let mut shapes = Vec::with_capacity(160);

    // 1. Caspian Sea & Persian Gulf with linear gradients matching index.html
    let cb = map.caspian.1;
    shapes.push(DrawShape {
        id: 1,
        bounds: cb,
        fill: TRANSPARENT,
        primitive: Primitive::GradientPath {
            segments: map.caspian.0.clone(),
            start: ((cb.x0 + cb.x1) * 0.5, cb.y1),
            end: ((cb.x0 + cb.x1) * 0.5, cb.y0),
            stops: vec![(0.0, palette.map_sea_1), (1.0, palette.map_sea_2)],
            stroke: None,
        },
        transform: Transform::default(),
    });
    let gb = map.gulf.1;
    shapes.push(DrawShape {
        id: 2,
        bounds: gb,
        fill: TRANSPARENT,
        primitive: Primitive::GradientPath {
            segments: map.gulf.0.clone(),
            start: (gb.x0 + gb.width() * 0.15, gb.y0 + gb.height() * 0.10),
            end: (gb.x0 + gb.width() * 0.88, gb.y0 + gb.height() * 0.95),
            stops: vec![(0.0, palette.map_sea_1), (1.0, palette.map_sea_2)],
            stroke: None,
        },
        transform: Transform::default(),
    });

    // 2. 31 Provinces (hit-testable with shape_id 100..130)
    // Paint non-hovered/non-selected first, then hovered, then selected on top so bright strokes stay crisp
    let mut deferred_hover = None;
    let mut deferred_selected = None;

    for prov in &map.provinces {
        let is_selected = selected_prov == prov.id;
        let is_hovered = hovered_prov == Some(prov.id.as_str());
        if is_selected {
            deferred_selected = Some(prov);
            continue;
        }
        if is_hovered {
            deferred_hover = Some(prov);
            continue;
        }
        let data = find_province(&prov.id);
        let lvl = data.lens_level(lens);
        shapes.push(DrawShape {
            id: prov.shape_id,
            bounds: prov.bounds,
            fill: palette.heat_color(lvl),
            primitive: Primitive::Path {
                segments: prov.segments.clone(),
                stroke: Some((1.1, palette.map_stroke)),
            },
            transform: Transform::default(),
        });
    }
    if let Some(prov) = deferred_hover {
        let data = find_province(&prov.id);
        let fill = brighten_rgb(palette.heat_color(data.lens_level(lens)), 1.20);
        shapes.push(DrawShape {
            id: prov.shape_id,
            bounds: prov.bounds,
            fill,
            primitive: Primitive::Path {
                segments: prov.segments.clone(),
                stroke: Some((2.1, palette.cyan)),
            },
            transform: Transform::default(),
        });
    }
    if let Some(prov) = deferred_selected {
        let data = find_province(&prov.id);
        let fill = brighten_rgb(palette.heat_color(data.lens_level(lens)), 1.24);
        shapes.push(DrawShape {
            id: prov.shape_id,
            bounds: prov.bounds,
            fill,
            primitive: Primitive::Path {
                segments: prov.segments.clone(),
                stroke: Some((2.8, 0x38BDF8)),
            },
            transform: Transform::default(),
        });
    }

    // 3. Hotspot radar beacons (IDs >= 500, translucent concentric rings + core dot)
    let mut next_decor_id = 500_u64;
    for prov in &map.provinces {
        let data = find_province(&prov.id);
        if data.beacon {
            let cx = data.lx + MAP_OFFSET_X;
            let cy = data.ly + MAP_OFFSET_Y - 11.0;

            let (outer_s, outer_b) = circle_outline(cx, cy, 14.5, 24);
            shapes.push(DrawShape {
                id: next_decor_id,
                bounds: outer_b,
                fill: TRANSPARENT,
                primitive: Primitive::StrokePath {
                    segments: outer_s,
                    width: 1.4,
                    color: rgba(0x22D3EE, 72),
                    round_cap: true,
                    dash: None,
                },
                transform: Transform::default(),
            });
            next_decor_id += 1;

            let (mid_s, mid_b) = circle_outline(cx, cy, 9.0, 24);
            shapes.push(DrawShape {
                id: next_decor_id,
                bounds: mid_b,
                fill: TRANSPARENT,
                primitive: Primitive::StrokePath {
                    segments: mid_s,
                    width: 1.8,
                    color: rgba(0x22D3EE, 170),
                    round_cap: true,
                    dash: None,
                },
                transform: Transform::default(),
            });
            next_decor_id += 1;

            let (c_s, c_b) = circle_outline(cx, cy, 3.6, 16);
            shapes.push(DrawShape {
                id: next_decor_id,
                bounds: c_b,
                fill: 0x22D3EE,
                primitive: Primitive::Path {
                    segments: c_s,
                    stroke: Some((1.4, 0x0B1120)),
                },
                transform: Transform::default(),
            });
            next_decor_id += 1;
        }
    }

    // 4. Province labels (centered Vazirmatn StyledText + rotation + dark contrast shadow)
    for prov in &map.provinces {
        let data = find_province(&prov.id);
        let lvl = data.lens_level(lens);
        let label_color = if palette.dark || lvl >= 4 {
            0xF8FAFC
        } else {
            0x1E293B
        };
        let font_size: f32 = match data.size {
            "xs" => 8.2,
            "sm" => 9.4,
            _ => 11.0,
        };
        let cx = data.lx + MAP_OFFSET_X;
        let cy = data.ly + MAP_OFFSET_Y;
        let label_text = if let Some((l1, l2)) = data.lines {
            format!("{l1}\n{l2}")
        } else {
            data.fa.to_owned()
        };
        let w = 110.0;
        let h = if data.lines.is_some() { 26.0 } else { 16.0 };
        shapes.push(DrawShape {
            id: next_decor_id,
            bounds: Bounds::new(cx - w * 0.5, cy - h * 0.5, w, h),
            fill: label_color,
            primitive: Primitive::StyledText {
                text: label_text,
                size: font_size,
                align: TextAlign::Center,
                weight: 600,
                family: Some("Vazirmatn".into()),
                shadow: if palette.dark {
                    Some(rgba(0x000000, 140))
                } else {
                    None
                },
            },
            transform: rotate_around(data.rot, cx, cy),
        });
        next_decor_id += 1;
    }

    Rc::new(CanvasScene::new(shapes).expect("valid Iran map CanvasScene"))
}
