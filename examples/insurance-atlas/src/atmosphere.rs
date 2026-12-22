//! Low-resolution color washes scale independently of the 28 logical pixel grid.
use rustx::drawing::{Bounds, CanvasScene, DrawShape, Primitive, Transform};
use rustx::prelude::*;
use rustx_engine::vello::peniko::{Blob, Image, ImageFormat};
use std::{rc::Rc, sync::Arc};

const SKY: &str = "atlas-sky";
const MAP: &str = "atlas-water";

pub fn install(engine: &mut rustx_engine::Engine) {
    for name in [SKY, MAP] {
        let mut pixels = Vec::with_capacity(256 * 256 * 4);
        for y in 0..256 {
            for x in 0..256 {
                let x = (x as f32 + 0.5) / 256.;
                let y = (y as f32 + 0.5) / 256.;
                let falloff = |cx, cy, rx, ry| {
                    let dx: f32 = (x - cx) / rx;
                    let dy: f32 = (y - cy) / ry;
                    (1. - (dx * dx + dy * dy).sqrt()).max(0.)
                };
                let (rgb, alpha) = if name == MAP {
                    ([14, 116, 144], 31. * falloff(0.5, 0.45, 0.52, 0.52))
                } else {
                    let cyan = falloff(0.8, 0.1, 0.36, 0.27);
                    let violet = falloff(0.15, 0.85, 0.3, 0.24);
                    if cyan > 0. {
                        ([34, 211, 238], 28. * cyan)
                    } else if violet > 0. {
                        ([139, 92, 246], 26. * violet)
                    } else {
                        ([16, 185, 129], 13. * falloff(0.5, 0.5, 0.2925, 0.2275))
                    }
                };
                pixels.extend_from_slice(&rgb);
                pixels.push(alpha.round() as u8);
            }
        }
        engine
            .painter
            .image(
                name,
                Image::new(Blob::new(Arc::new(pixels)), ImageFormat::Rgba8, 256, 256),
            )
            .expect("small procedural texture");
    }
}

pub fn map_glow() -> View {
    Node::new(Kind::Image).value(MAP).style(
        Style::column()
            .absolute()
            .left(Length::Px(0.))
            .top(Length::Px(0.))
            .width_percent(100.)
            .height_percent(100.),
    )
}

pub fn sky(viewport: Signal<(f32, f32)>) -> View {
    Node::component("AtlasSky", move |_| {
        let viewport = viewport.clone();
        dynamic(move || {
            let (w, h) = viewport.get();
            if w <= 0. || h <= 0. {
                return Node::fragment(vec![]);
            }
            let mut shapes = vec![DrawShape {
                id: 1,
                bounds: Bounds::new(0., 0., w.into(), h.into()),
                fill: rustx::TRANSPARENT,
                primitive: Primitive::Image { key: SKY.into() },
                transform: Transform::default(),
            }];
            for y in (14..h as u32).step_by(28) {
                for x in (14..w as u32).step_by(28) {
                    shapes.push(DrawShape {
                        id: shapes.len() as u64 + 1,
                        bounds: Bounds::new(f64::from(x) - 1., f64::from(y) - 1., 2., 2.),
                        fill: rgba(0x94A3B8, 22),
                        primitive: Primitive::Rect { radius: 1. },
                        transform: Transform::default(),
                    });
                }
            }
            Node::widget(Widget::Canvas)
                .role("presentation")
                .drawing(Rc::new(
                    CanvasScene::new(shapes).expect("viewport grid").cached(),
                ))
                .style(
                    Style::column()
                        .absolute()
                        .left(Length::Px(0.))
                        .top(Length::Px(0.))
                        .width(w)
                        .height(h),
                )
        })
    })
}
