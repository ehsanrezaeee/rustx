#[path = "app.rustx"]
pub mod app;
pub mod charts;
pub mod data;
pub mod svg_map;

pub const VAZIRMATN_TTF: &[u8] = include_bytes!("../assets/Vazirmatn-Regular.ttf");

pub fn configure_engine(engine: &mut rustx_engine::Engine) {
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
    rustx_engine::host::run_with_services(engine, http, services, tasks)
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
        let plus = app.visible_bounds("sim-plus").unwrap().center();
        app.click_at(plus);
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
