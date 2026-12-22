#[path = "app.rustx"]
pub mod app;
mod atmosphere;
pub mod charts;
pub mod data;
pub mod svg_map;

pub const VAZIRMATN_TTF: &[u8] = include_bytes!("../assets/Vazirmatn-Regular.ttf");

pub fn configure_engine(engine: &mut rustx_engine::Engine) {
    atmosphere::install(engine);
    if engine.text.add_font(VAZIRMATN_TTF.to_vec()).is_ok() {
        engine.text.set_default_sans_serif("Vazirmatn");
    }
}

rustx_web::export_app!(crate::app::app, crate::configure_engine);

#[cfg(not(target_arch = "wasm32"))]
pub fn native() {
    let http = rustx::HttpClient::default();
    http.connect(rustx::HostCapabilities::get_cancel()).unwrap();
    let services = rustx::ServiceClient::default();
    let tasks = rustx::TaskQueue::default();
    let host_http = http.clone();
    let host_services = services.clone();
    let host_tasks = tasks.clone();
    let mut engine = rustx_engine::Engine::new(move |cx| {
        cx.provide(host_http.clone());
        cx.provide(host_services.clone());
        cx.provide(host_tasks.clone());
        app::app(cx)
    });
    configure_engine(&mut engine);
    rustx_engine::host::run_with_window(
        engine,
        http,
        services,
        tasks,
        "اطلس هوشمند بیمه | مرکز فرماندهی تحلیلی",
        (1440., 900.),
    )
    .expect("Native host failed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_engine::testing::TestApp;

    fn test_app() -> TestApp {
        let mut engine = rustx_engine::Engine::new(|cx| {
            cx.provide(rustx::ServiceClient::default());
            app::app(cx)
        });
        configure_engine(&mut engine);
        TestApp::from_engine((1440., 900.), engine)
    }

    /// Run in release mode. Times input through software painting, excluding presentation.
    #[test]
    #[ignore = "manual release timing"]
    fn measure_drag_redraws() {
        use rustx_engine::cpu::CpuRenderer;
        use std::time::Instant;
        let mut engine = test_app().into_engine();
        let mut cpu = CpuRenderer::new(1440, 900);
        cpu.sync_images(&engine.painter);
        let paint = |engine: &mut rustx_engine::Engine, cpu: &mut CpuRenderer| {
            if !engine.cpu_frame(1440., 900., 1.) {
                return false;
            }
            let focus = engine.paint_focus();
            let hover = engine.hovered_node();
            cpu.draw_with_state(
                engine.boxes.as_ref().unwrap(),
                &mut engine.text,
                1440,
                900,
                1.,
                focus,
                hover,
            );
            true
        };
        for (name, x, mut y, dy) in [("map", 900., 410., 1.), ("slider", 840., 360., 0.)] {
            if name == "slider" {
                let nav = engine
                    .boxes
                    .as_ref()
                    .unwrap()
                    .find("nav-recovery")
                    .unwrap()
                    .rect
                    .center();
                engine.pointer_down(nav);
                engine.pointer_up(nav);
                paint(&mut engine, &mut cpu);
            }
            if name == "slider" {
                let b = engine
                    .boxes
                    .as_ref()
                    .unwrap()
                    .find("rec-sim-slider")
                    .unwrap();
                y = b.rect.center().y;
                assert_eq!(
                    engine.painter.hit((x, y).into()),
                    Some(b.node.id),
                    "slider at {:?}",
                    b.rect
                );
            }
            engine.pointer_down((x, y).into());
            paint(&mut engine, &mut cpu);
            let mut times = Vec::new();
            for i in 1..=30 {
                let start = Instant::now();
                engine.pointer_move((x + 4. * i as f64, y + dy * i as f64).into());
                if paint(&mut engine, &mut cpu) {
                    times.push(start.elapsed());
                }
            }
            engine.pointer_up((x + 120., y + 30. * dy).into());
            assert!(
                times.len() >= 14,
                "{name} only updated {} times",
                times.len()
            );
            times.sort();
            println!(
                "{name}: {} redraws, median {:?}, p95 {:?}",
                times.len(),
                times[times.len() / 2],
                times[(times.len() * 95).div_ceil(100) - 1]
            );
        }
    }

    fn click(app: &mut TestApp, id: &str) {
        let center = app
            .visible_bounds(id)
            .unwrap_or_else(|| panic!("{id} outside viewport"))
            .center();
        app.click_at(center);
    }

    #[test]
    fn drag_preserves_scene_and_pick_through_beacon_tracks_camera() {
        let mut app = test_app();
        let map = |app: &TestApp| {
            let tree = app.snapshot();
            let node = tree.find("iran-map-canvas").unwrap();
            (node.drawing.as_ref().unwrap().identity(), node.camera)
        };
        let (scene, start) = map(&app);
        let point = (843., 461.);
        app.hover_at(point);
        assert!(app.snapshot().find("map-hover-tooltip").is_some());
        app.drag_along(&[point.into(), (859., 470.).into(), (883., 481.).into()]);
        let (after, camera) = map(&app);
        assert_eq!(scene, after);
        assert!(((start.x - camera.x) * start.zoom - 40.).abs() < 0.001);
        assert!(((start.y - camera.y) * start.zoom - 20.).abs() < 0.001);
        assert!(app.snapshot().find("map-hover-tooltip").is_none());
        assert_eq!(
            app.snapshot().find("insp-name").unwrap().text_content(),
            "کل کشور"
        );
        app.click_at((883., 481.));
        assert!(app
            .snapshot()
            .find("insp-name")
            .unwrap()
            .text_content()
            .contains("اصفهان"));
        click(&mut app, "map-zoom-in");
        assert!(map(&app).1.zoom > start.zoom);
        click(&mut app, "map-zoom-reset");
        assert_eq!(map(&app).1, start);
        app.resize((390., 800.), 1.);
        assert!(map(&app).1.zoom < start.zoom);
        for id in [
            "nav-overview",
            "nav-authenticity",
            "nav-recovery",
            "dock-theme",
            "dock-search",
        ] {
            assert_eq!(app.bounds(id).unwrap(), app.visible_bounds(id).unwrap());
        }
    }

    #[test]
    fn global_shortcut_and_full_tables() {
        let mut app = test_app();
        app.press_key_with_modifiers(
            "k",
            rustx_engine::testing::Modifiers {
                ctrl: true,
                ..Default::default()
            },
        );
        assert_eq!(
            app.focused(),
            Some(app.snapshot().find("cmd-palette-input").unwrap().id)
        );
        assert!(app.type_text("تهران"));
        app.press_key("Escape");
        assert!(app.snapshot().find("cmd-dialog").is_none());
        click(&mut app, "nav-authenticity");
        click(&mut app, "auth-table");
        for prefix in ["auth", "rec"] {
            if prefix == "rec" {
                click(&mut app, "nav-recovery");
            }
            let first = format!("{prefix}-row-1");
            let last = format!("{prefix}-row-31");
            assert!(app.visible_bounds(&last).is_none());
            let center = app.visible_bounds(&first).unwrap().center();
            app.wheel_at(center, 0., 1600.);
            assert!(app.visible_bounds(&last).is_some());
        }
        click(&mut app, "rec-sort-TotalAmount");
        assert!(app.visible_bounds("rec-row-1").is_some());
        assert!(app.focus("rec-search"));
        assert!(app.type_text("تهران"));
        assert!(app.snapshot().find("rec-row-2").is_none());
        assert!(app
            .snapshot()
            .find("rec-row-1")
            .unwrap()
            .text_content()
            .contains("تهران"));
    }

    #[test]
    fn leaving_removed_map_does_not_cancel_slider_capture() {
        let mut app = test_app();
        app.hover_at((843., 461.));
        click(&mut app, "nav-recovery");
        let track = app.visible_bounds("rec-sim-slider").unwrap();
        app.drag_along(&[
            track.center(),
            (track.x0 + 100., track.center().y).into(),
            (track.x0, track.center().y).into(),
        ]);
        let tree = app.snapshot();
        assert_eq!(
            tree.find("rec-sim-slider").unwrap().control.value_now,
            Some(95.)
        );
        assert!(tree
            .find("sim-status-label")
            .unwrap()
            .text_content()
            .contains("۹۵٪"));
    }

    #[test]
    fn renders_all_three_views_and_interactions() {
        let mut app = test_app();
        // View 1: Overview with 31-province Iran map
        assert!(app.snapshot().find("iran-map-canvas").is_some());
        assert_eq!(
            app.snapshot().find("insp-name").unwrap().text_content(),
            "کل کشور"
        );

        // Verify hover state, cursor, and floating dock tooltip on PointerMove
        let nav_auth_center = app.visible_bounds("nav-authenticity").unwrap().center();
        app.hover_at(nav_auth_center);
        assert!(app.hovered().is_some());
        assert_eq!(app.cursor(), rustx::Cursor::Pointer);

        // Verify map canvas hover dispatches CanvasEvent::Hover and shows province tooltip
        let map_rect = app.visible_bounds("iran-map-canvas").unwrap();
        let mut saw_tooltip = false;
        for step in 0..8 {
            let mx = map_rect.x0 + map_rect.width() * (0.35 + 0.04 * f64::from(step));
            let my = map_rect.y0 + map_rect.height() * 0.50;
            app.hover_at((mx, my));
            if app.snapshot().find("map-hover-tooltip").is_some() {
                saw_tooltip = true;
                break;
            }
        }
        assert!(
            saw_tooltip,
            "hovering over Iran map should show province tooltip"
        );

        // Switch to View 2: Authenticity Lab
        let auth_btn = app.visible_bounds("nav-authenticity").unwrap().center();
        app.click_at(auth_btn);
        assert!(app.snapshot().find("auth-wave-canvas").is_some());
        assert!(app.snapshot().find("polar-auth-canvas").is_some());

        // Switch to View 3: Recovery War Room + test simulator + slider presence
        let rec_btn = app.visible_bounds("nav-recovery").unwrap().center();
        app.click_at(rec_btn);
        assert!(app.snapshot().find("rec-sim-slider").is_some());
        assert_eq!(
            app.snapshot()
                .find("sim-status-label")
                .unwrap()
                .text_content(),
            "نرخ فعلی: ۵۰٪"
        );
        assert!(app.focus("rec-sim-slider"));
        app.press_key("PageUp");
        assert!(app
            .snapshot()
            .find("sim-status-label")
            .unwrap()
            .text_content()
            .contains("۵۵٪"));

        // Toggle theme
        let theme_btn = app.visible_bounds("dock-theme").unwrap().center();
        app.click_at(theme_btn);

        // Open Command Palette
        let search_btn = app.visible_bounds("dock-search").unwrap().center();
        app.click_at(search_btn);
        assert!(app.snapshot().find("cmd-palette-input").is_some());
    }
}
