//! Vector SVG icons, charts, and circular gauges rendered via RustX CanvasScene.

use crate::data::{to_fa, Palette, AUTHORITIES, MONTHLY_AUTH};
use rustx::drawing::{Bounds, CanvasScene, DrawShape, PathSegment, Primitive, Transform};
use rustx::{rgba, TextAlign, TRANSPARENT};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

fn bounds_for_points(pts: &[(f64, f64)]) -> Bounds {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(x, y) in pts {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let pad = 0.05;
    Bounds {
        x0: min_x - pad,
        y0: min_y - pad,
        x1: (max_x + pad).max(min_x + 1.0),
        y1: (max_y + pad).max(min_y + 1.0),
    }
}

fn arc_segments(
    cx: f64,
    cy: f64,
    r: f64,
    start_frac: f64,
    end_frac: f64,
) -> (Vec<PathSegment>, Bounds) {
    let span = (end_frac - start_frac).clamp(0.0, 1.0);
    let steps = ((span * 64.0).ceil() as usize).max(8);
    let mut pts = Vec::with_capacity(steps + 1);
    let mut segs = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let frac = start_frac + span * (i as f64 / steps as f64);
        let a = -FRAC_PI_2 + frac * TAU;
        let p = (cx + r * a.cos(), cy + r * a.sin());
        pts.push(p);
        if i == 0 {
            segs.push(PathSegment::Move(p.0, p.1));
        } else {
            segs.push(PathSegment::Line(p.0, p.1));
        }
    }
    (segs, bounds_for_points(&pts))
}

fn circle_shape(
    id: u64,
    cx: f64,
    cy: f64,
    r: f64,
    fill: u32,
    stroke: Option<(f64, u32)>,
) -> DrawShape {
    let steps = 20;
    let mut segs = Vec::with_capacity(steps + 2);
    for i in 0..steps {
        let a = (i as f64 / steps as f64) * TAU;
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
    DrawShape {
        id,
        bounds: Bounds {
            x0: cx - r - pad,
            y0: cy - r - pad,
            x1: cx + r + pad,
            y1: cy + r + pad,
        },
        fill,
        primitive: Primitive::Path {
            segments: segs,
            stroke,
        },
        transform: Transform::default(),
    }
}

fn stroke_polyline(id: u64, pts: &[(f64, f64)], closed: bool, width: f64, color: u32) -> DrawShape {
    let mut segs = Vec::with_capacity(pts.len() + 1);
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            segs.push(PathSegment::Move(x, y));
        } else {
            segs.push(PathSegment::Line(x, y));
        }
    }
    if closed {
        segs.push(PathSegment::Close);
    }
    DrawShape {
        id,
        bounds: bounds_for_points(pts),
        fill: TRANSPARENT,
        primitive: Primitive::StrokePath {
            segments: segs,
            width,
            color,
            round_cap: true,
            dash: None,
        },
        transform: Transform::default(),
    }
}

fn stroke_circle(id: u64, cx: f64, cy: f64, r: f64, width: f64, color: u32) -> DrawShape {
    let steps = 24;
    let mut pts = Vec::with_capacity(steps);
    for i in 0..steps {
        let a = (i as f64 / steps as f64) * TAU;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    stroke_polyline(id, &pts, true, width, color)
}

// ================= CRISP 24x24 VECTOR SVG ICONS (matching index.html) =================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockIcon {
    Layers,
    Overview,
    ShieldCheck,
    Recovery,
    Search,
    Download,
    Sun,
    Moon,
}

pub fn icon_scene(icon: DockIcon, size: f64, color: u32) -> Rc<CanvasScene> {
    let s = size / 24.0;
    let pt = |x: f64, y: f64| (x * s, y * s);
    let sw = 2.0 * s;
    let mut shapes = Vec::new();
    match icon {
        DockIcon::Layers => {
            shapes.push(stroke_polyline(
                1,
                &[pt(12., 2.), pt(2., 7.), pt(12., 12.), pt(22., 7.)],
                true,
                sw,
                color,
            ));
            shapes.push(stroke_polyline(
                2,
                &[pt(2., 12.), pt(12., 17.), pt(22., 12.)],
                false,
                sw,
                color,
            ));
            shapes.push(stroke_polyline(
                3,
                &[pt(2., 17.), pt(12., 22.), pt(22., 17.)],
                false,
                sw,
                color,
            ));
        }
        DockIcon::Overview => {
            shapes.push(stroke_circle(1, 12. * s, 12. * s, 9. * s, 1.9 * s, color));
            shapes.push(stroke_polyline(
                2,
                &[pt(12., 3.), pt(12., 12.), pt(18., 15.)],
                false,
                1.9 * s,
                color,
            ));
        }
        DockIcon::ShieldCheck => {
            shapes.push(stroke_polyline(
                1,
                &[
                    pt(12., 22.),
                    pt(17.5, 18.8),
                    pt(20., 13.2),
                    pt(20., 5.),
                    pt(12., 2.),
                    pt(4., 5.),
                    pt(4., 13.2),
                    pt(6.5, 18.8),
                ],
                true,
                1.9 * s,
                color,
            ));
            shapes.push(stroke_polyline(
                2,
                &[pt(9., 12.), pt(11., 14.), pt(15., 10.)],
                false,
                1.9 * s,
                color,
            ));
        }
        DockIcon::Recovery => {
            shapes.push(stroke_polyline(
                1,
                &[pt(9., 14.), pt(5., 10.), pt(9., 6.)],
                false,
                1.9 * s,
                color,
            ));
            let mut curve = vec![pt(5., 10.), pt(14.5, 10.)];
            for i in 1..=10 {
                let a = -FRAC_PI_2 + (i as f64 / 10.0) * std::f64::consts::PI;
                curve.push(pt(14.5 + 4.5 * a.cos(), 14.5 + 4.5 * a.sin()));
            }
            curve.push(pt(11., 19.));
            shapes.push(stroke_polyline(2, &curve, false, 1.9 * s, color));
        }
        DockIcon::Search => {
            shapes.push(stroke_circle(1, 11. * s, 11. * s, 7. * s, sw, color));
            shapes.push(stroke_polyline(
                2,
                &[pt(21., 21.), pt(16.65, 16.65)],
                false,
                sw,
                color,
            ));
        }
        DockIcon::Download => {
            shapes.push(stroke_polyline(
                1,
                &[
                    pt(21., 15.),
                    pt(21., 19.),
                    pt(19., 21.),
                    pt(5., 21.),
                    pt(3., 19.),
                    pt(3., 15.),
                ],
                false,
                sw,
                color,
            ));
            shapes.push(stroke_polyline(
                2,
                &[pt(7., 10.), pt(12., 15.), pt(17., 10.)],
                false,
                sw,
                color,
            ));
            shapes.push(stroke_polyline(
                3,
                &[pt(12., 15.), pt(12., 3.)],
                false,
                sw,
                color,
            ));
        }
        DockIcon::Sun => {
            shapes.push(stroke_circle(1, 12. * s, 12. * s, 4. * s, sw, color));
            let rays = [
                (pt(12., 2.), pt(12., 4.)),
                (pt(12., 20.), pt(12., 22.)),
                (pt(4.93, 4.93), pt(6.34, 6.34)),
                (pt(17.66, 17.66), pt(19.07, 19.07)),
                (pt(2., 12.), pt(4., 12.)),
                (pt(20., 12.), pt(22., 12.)),
                (pt(6.34, 17.66), pt(4.93, 19.07)),
                (pt(19.07, 4.93), pt(17.66, 6.34)),
            ];
            for (i, (a, b)) in rays.into_iter().enumerate() {
                shapes.push(stroke_polyline(2 + i as u64, &[a, b], false, sw, color));
            }
        }
        DockIcon::Moon => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = (-0.35 + (i as f64 / 16.0) * 1.45) * std::f64::consts::PI;
                pts.push(pt(12. + 8. * a.cos(), 12. + 8. * a.sin()));
            }
            for i in (0..=12).rev() {
                let a = (-0.2 + (i as f64 / 12.0) * 1.15) * std::f64::consts::PI;
                pts.push(pt(15.5 + 5.8 * a.cos(), 9.5 + 5.8 * a.sin()));
            }
            shapes.push(stroke_polyline(1, &pts, true, sw, color));
        }
    }
    Rc::new(CanvasScene::new(shapes).expect("valid icon scene").cached())
}

// ================= CIRCULAR RING GAUGES =================

/// Single-value circular progress ring gauge with rounded stroke caps & dead-center Vazirmatn text.
pub fn ring_gauge_scene(
    size: f64,
    percent: f64,
    accent: u32,
    track: u32,
    center_text: &str,
    center_color: u32,
    center_font_size: f32,
) -> Rc<CanvasScene> {
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = size * 0.38;
    let stroke_w = size * 0.105;
    let mut shapes = Vec::new();
    shapes.push(stroke_circle(1, cx, cy, r, stroke_w, track));
    let frac = (percent / 100.0).clamp(0.01, 0.9999);
    let (arc_segs, arc_bounds) = arc_segments(cx, cy, r, 0.0, frac);
    shapes.push(DrawShape {
        id: 2,
        bounds: arc_bounds,
        fill: TRANSPARENT,
        primitive: Primitive::StrokePath {
            segments: arc_segs,
            width: stroke_w,
            color: accent,
            round_cap: true,
            dash: None,
        },
        transform: Transform::default(),
    });
    let text_w = size * 0.85;
    let text_h = (center_font_size as f64) * 1.6;
    shapes.push(DrawShape {
        id: 3,
        bounds: Bounds::new(cx - text_w * 0.5, cy - text_h * 0.5, text_w, text_h),
        fill: center_color,
        primitive: Primitive::StyledText {
            text: center_text.to_owned(),
            size: center_font_size,
            align: TextAlign::Center,
            weight: 800,
            family: Some("Vazirmatn".into()),
            shadow: None,
        },
        transform: Transform::default(),
    });
    Rc::new(CanvasScene::new(shapes).expect("valid ring gauge").cached())
}

/// Three-segment status donut gauge (Pending / Advance / Other).
pub fn three_seg_donut_scene(
    size: f64,
    p1: f64,
    p2: f64,
    p3: f64,
    track: u32,
    center_text: &str,
    center_color: u32,
) -> Rc<CanvasScene> {
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = size * 0.38;
    let stroke_w = size * 0.105;
    let mut shapes = Vec::new();
    shapes.push(stroke_circle(1, cx, cy, r, stroke_w, track));
    let f1 = (p1 / 100.0).clamp(0.0, 1.0);
    let f2 = (p2 / 100.0).clamp(0.0, 1.0);
    let f3 = (p3 / 100.0).clamp(0.0, 1.0);
    let segs_spec = [
        (2_u64, 0.0, f1, 0x8B5CF6_u32),
        (3_u64, f1, (f1 + f2).min(0.9999), 0x10B981_u32),
        (
            4_u64,
            (f1 + f2).min(0.99),
            (f1 + f2 + f3).min(0.9999),
            0xF59E0B_u32,
        ),
    ];
    for (id, a, b, col) in segs_spec {
        if b - a > 0.005 {
            let (s, bd) = arc_segments(cx, cy, r, a, b);
            shapes.push(DrawShape {
                id,
                bounds: bd,
                fill: TRANSPARENT,
                primitive: Primitive::StrokePath {
                    segments: s,
                    width: stroke_w,
                    color: col,
                    round_cap: false,
                    dash: None,
                },
                transform: Transform::default(),
            });
        }
    }
    let text_w = size * 0.85;
    shapes.push(DrawShape {
        id: 5,
        bounds: Bounds::new(cx - text_w * 0.5, cy - 11.0, text_w, 22.0),
        fill: center_color,
        primitive: Primitive::StyledText {
            text: center_text.to_owned(),
            size: 13.5,
            align: TextAlign::Center,
            weight: 800,
            family: Some("Vazirmatn".into()),
            shadow: None,
        },
        transform: Transform::default(),
    });
    Rc::new(
        CanvasScene::new(shapes)
            .expect("valid 3-seg donut")
            .cached(),
    )
}

// ================= 12-MONTH AUTHENTICITY WAVE AREA CHART =================

pub fn auth_wave_scene(
    palette: Palette,
    mult: f64,
    is_default: bool,
    active_month: Option<usize>,
    width: f64,
) -> Rc<CanvasScene> {
    let mut shapes = Vec::new();
    let mut next_id = 1_u64;

    let pts: Vec<(f64, f64, i64, &'static str)> = MONTHLY_AUTH
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let val = if is_default {
                d.value
            } else {
                ((d.value as f64) * mult).round().max(8.0) as i64
            };
            let x = 25.0 + (i as f64) * (650.0 / 11.0);
            let y = 152.0 - (val as f64 / 210.0) * 128.0;
            (x, y, val, d.month)
        })
        .collect();

    // Vertical fading gradient area fill matching <linearGradient id="waveFill">
    let mut area_pts = Vec::with_capacity(pts.len() + 2);
    let mut area_segs = Vec::with_capacity(pts.len() + 3);
    for (i, &(x, y, _, _)) in pts.iter().enumerate() {
        area_pts.push((x, y));
        if i == 0 {
            area_segs.push(PathSegment::Move(x, y));
        } else {
            area_segs.push(PathSegment::Line(x, y));
        }
    }
    let last_x = pts.last().map(|p| p.0).unwrap_or(672.0);
    let first_x = pts.first().map(|p| p.0).unwrap_or(28.0);
    area_pts.push((last_x, 162.0));
    area_pts.push((first_x, 162.0));
    area_segs.push(PathSegment::Line(last_x, 162.0));
    area_segs.push(PathSegment::Line(first_x, 162.0));
    area_segs.push(PathSegment::Close);

    let area_bounds = bounds_for_points(&area_pts);
    shapes.push(DrawShape {
        id: next_id,
        bounds: area_bounds,
        fill: TRANSPARENT,
        primitive: Primitive::GradientPath {
            segments: area_segs,
            start: (0., area_bounds.y0),
            end: (0., 162.0),
            stops: vec![(0.0, rgba(0x22D3EE, 96)), (1.0, rgba(0x22D3EE, 0))],
            stroke: None,
        },
        transform: Transform::default(),
    });
    next_id += 1;

    // Dashed monthly average line using Primitive::StrokePath dash
    let avg_val = if is_default {
        58
    } else {
        (58.0 * mult).round() as i64
    };
    let avg_y = 152.0 - (avg_val as f64 / 210.0) * 128.0;
    shapes.push(DrawShape {
        id: next_id,
        bounds: Bounds::new(20.0, avg_y - 1.0, 660.0, 2.0),
        fill: TRANSPARENT,
        primitive: Primitive::StrokePath {
            segments: vec![
                PathSegment::Move(20.0, avg_y),
                PathSegment::Line(680.0, avg_y),
            ],
            width: 1.3,
            color: rgba(palette.emerald, 145),
            round_cap: false,
            dash: Some((5.0, 5.0)),
        },
        transform: Transform::default(),
    });
    next_id += 1;

    shapes.push(DrawShape {
        id: next_id,
        bounds: Bounds::new(520.0, (avg_y - 18.0).max(2.0), 160.0, 16.0),
        fill: palette.emerald,
        primitive: Primitive::StyledText {
            text: format!("میانگین ماهانه: {}", to_fa(&avg_val.to_string())),
            size: 10.0,
            align: TextAlign::Right,
            weight: 600,
            family: Some("Vazirmatn".into()),
            shadow: None,
        },
        transform: Transform::default(),
    });
    next_id += 1;

    // Smooth rounded-join cyan wave polyline
    let line_pts: Vec<(f64, f64)> = pts.iter().map(|&(x, y, _, _)| (x, y)).collect();
    shapes.push(stroke_polyline(
        next_id,
        &line_pts,
        false,
        3.0,
        palette.cyan,
    ));
    next_id += 1;

    // Centered Persian month labels
    for &(x, _, _, m) in &pts {
        shapes.push(DrawShape {
            id: next_id,
            bounds: Bounds::new(x - 26.0, 168.0, 52.0, 18.0),
            fill: palette.txt3,
            primitive: Primitive::StyledText {
                text: m.to_owned(),
                size: 9.8,
                align: TextAlign::Center,
                weight: 500,
                family: Some("Vazirmatn".into()),
                shadow: None,
            },
            transform: Transform::default(),
        });
        next_id += 1;
    }

    // Interactive month dots (shape_id = 200 + i)
    for (i, &(x, y, _, m)) in pts.iter().enumerate() {
        let is_peak = m == "مرداد";
        let is_active = active_month == Some(i);
        let r = if is_active {
            7.2
        } else if is_peak {
            6.0
        } else {
            4.2
        };
        let fill = if is_peak || is_active {
            palette.amber
        } else {
            palette.cyan
        };
        shapes.push(circle_shape(
            200 + i as u64,
            x,
            y,
            r,
            fill,
            Some((2.0, palette.bg1)),
        ));
    }

    for shape in &mut shapes {
        shape.transform = Transform([width / 700., 0., 0., 195. / 185., 0., 0.]);
    }
    Rc::new(
        CanvasScene::new(shapes)
            .expect("valid auth wave chart")
            .cached(),
    )
}

// ================= 7-SEGMENT POLAR AUTHORITY RING =================

pub fn polar_authority_scene(
    palette: Palette,
    mult: f64,
    is_default: bool,
    active_auth: Option<&str>,
) -> Rc<CanvasScene> {
    let size = 185.0;
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = 68.0;
    let values: Vec<(&'static str, &'static str, i64, u32)> = AUTHORITIES
        .iter()
        .map(|a| {
            let v = if is_default {
                a.val
            } else {
                ((a.val as f64) * mult).round().max(4.0) as i64
            };
            (a.id, a.name, v, a.color)
        })
        .collect();
    let total: i64 = values.iter().map(|v| v.2).sum::<i64>().max(1);

    let mut shapes = Vec::new();
    let mut offset = 0.0_f64;
    let gap = 0.009;

    for (i, &(id, _, val, col)) in values.iter().enumerate() {
        let frac = val as f64 / total as f64;
        let is_hi = active_auth == Some(id);
        let sw = if is_hi { 16.5 } else { 13.0 };
        let stroke_col = if active_auth.is_some() && !is_hi {
            rgba(col, 82)
        } else {
            col
        };
        let (segs, bounds) = arc_segments(
            cx,
            cy,
            r,
            offset + gap * 0.5,
            (offset + frac - gap * 0.5).max(offset + 0.006),
        );
        shapes.push(DrawShape {
            id: 300 + i as u64,
            bounds,
            fill: TRANSPARENT,
            primitive: Primitive::StrokePath {
                segments: segs,
                width: sw,
                color: stroke_col,
                round_cap: false,
                dash: None,
            },
            transform: Transform::default(),
        });
        offset += frac;
    }

    // Center readout (dead-center Vazirmatn StyledText)
    let (center_val, center_lbl) = if let Some(sel_id) = active_auth {
        if let Some(&(_, name, val, _)) = values.iter().find(|v| v.0 == sel_id) {
            let pct = ((val as f64 / total as f64) * 100.0).round() as i64;
            (
                to_fa(&val.to_string()),
                format!("{} ({}٪)", name, to_fa(&pct.to_string())),
            )
        } else {
            (to_fa(&total.to_string()), "کل درخواست‌ها".to_owned())
        }
    } else {
        (to_fa(&total.to_string()), "کل درخواست‌ها".to_owned())
    };

    shapes.push(DrawShape {
        id: 400,
        bounds: Bounds::new(cx - 50.0, cy - 22.0, 100.0, 26.0),
        fill: palette.txt1,
        primitive: Primitive::StyledText {
            text: center_val,
            size: 20.0,
            align: TextAlign::Center,
            weight: 900,
            family: Some("Vazirmatn".into()),
            shadow: None,
        },
        transform: Transform::default(),
    });
    shapes.push(DrawShape {
        id: 401,
        bounds: Bounds::new(cx - 58.0, cy + 4.0, 116.0, 20.0),
        fill: palette.txt2,
        primitive: Primitive::StyledText {
            text: center_lbl,
            size: 10.8,
            align: TextAlign::Center,
            weight: 500,
            family: Some("Vazirmatn".into()),
            shadow: None,
        },
        transform: Transform::default(),
    });

    Rc::new(
        CanvasScene::new(shapes)
            .expect("valid polar authority ring")
            .cached(),
    )
}
