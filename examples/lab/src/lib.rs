#[path = "app.rustx"]
mod app;
#[cfg(feature = "instrumentation")]
#[global_allocator]
static ALLOCATOR: rustx::allocation::CountingAllocator<std::alloc::System> =
    rustx::allocation::CountingAllocator(std::alloc::System);
#[path = "applications.rustx"]
pub mod applications;
#[path = "capabilities.rustx"]
pub mod capabilities;
#[path = "data_workspace.rustx"]
mod data_workspace;
#[path = "playground.rustx"]
pub mod playground;
#[path = "store.rustx"]
pub mod store;
#[path = "telemetry.rustx"]
mod telemetry;
#[path = "visual.rustx"]
pub mod visual;
use rustx::prelude::*;
pub fn start_page() -> i32 {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("RUSTX_DEMO").as_deref() == Ok("store") {
        return 8;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("RUSTX_DEMO").as_deref() == Ok("engine") {
        return 3;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("RUSTX_DEMO").as_deref() == Ok("applications") {
        return 4;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("RUSTX_DEMO").as_deref() == Ok("data") {
        return 9;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("RUSTX_DEMO").as_deref() == Ok("telemetry") {
        return 10;
    }
    0
}
pub fn engine() -> (rustx_engine::Engine, HttpClient) {
    engine_with_host(HostCapabilities::get_cancel()).expect("native GET/cancel host")
}
pub fn engine_with_host(
    capabilities: HostCapabilities,
) -> Result<(rustx_engine::Engine, HttpClient), HostError> {
    engine_with_environment(capabilities, ServiceClient::default(), TaskQueue::default())
}
pub fn engine_with_environment(
    capabilities: HostCapabilities,
    services: ServiceClient,
    tasks: TaskQueue,
) -> Result<(rustx_engine::Engine, HttpClient), HostError> {
    let h = HttpClient::default();
    h.connect(capabilities)?;
    let client = h.clone();
    Ok((
        rustx_engine::Engine::new(move |cx| {
            let endpoint = cx.signal(String::new());
            cx.provide(playground::CompilerEndpoint(endpoint));
            cx.provide(services.clone());
            cx.provide(tasks.clone());
            app::root(cx, client.clone())
        }),
        h,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustx_engine::testing::{Modifiers, TestApp};

    use rustx_engine::vello::kurbo::{Point, Vec2};

    fn scene_drag_fixture() -> (TestApp, [Point; 5], u64) {
        let mut app = TestApp::from_engine((960., 760.), engine().0);
        assert!(app.focus("nav-engine"));
        assert!(app.press_key("Enter"));

        assert!(app.focus("board-object-id"));
        let input = app.focused().unwrap();
        assert!(app.visible_bounds("board-object-id").is_some());
        assert!(app.type_text("12"));
        {
            let semantics = app.semantics();
            let field = semantics.find("board-object-id").unwrap();
            assert_eq!(field.role, "textbox");
            assert_eq!(field.label, "Object ID");
            assert_eq!(field.value, "12");
            assert_eq!(field.id, input);
        }
        assert!(app.press_key("Enter"));
        let selection = |app: &TestApp| app.snapshot().find("board-picked").unwrap().text_content();
        assert_eq!(selection(&app), "Selected object: 12 · x 660, y 0");

        let drawing = |app: &TestApp| {
            app.snapshot()
                .find("drawing-board")
                .unwrap()
                .drawing
                .clone()
                .unwrap()
        };
        assert_eq!(drawing(&app).len(), 10_000);
        assert!(app.focus("board-edit"));
        app.click_at(app.visible_bounds("board-edit").unwrap().center());
        assert!(app.focus("drawing-board"));
        let board = app.bounds("drawing-board").unwrap();
        let start = board.origin() + Vec2::new(32., 32.);
        let path = [0., 1., 2., 3., 4.].map(|step| start + Vec2::new(6. * step, 4. * step));
        assert!(path
            .iter()
            .all(|&point| app.visible_bounds("drawing-board").unwrap().contains(point)));
        (app, path, input)
    }

    #[test]
    fn scene_workspace_content_updates_match_full_layout() {
        use rustx_engine::layout::BoxNode;
        fn compare(a: &BoxNode, b: &BoxNode) {
            assert_eq!(a.node.id, b.node.id);
            assert_eq!(a.rect, b.rect);
            assert_eq!(a.node.text_content(), b.node.text_content());
            assert_eq!(a.node.camera, b.node.camera);
            if let Some(scene) = &a.node.drawing {
                assert_eq!(
                    scene.shape(11).transform,
                    b.node.drawing.as_ref().unwrap().shape(11).transform
                );
            }
            assert_eq!(a.children.len(), b.children.len());
            for (a, b) in a.children.iter().zip(&b.children) {
                compare(a, b);
            }
        }
        let (app, path, _) = scene_drag_fixture();
        let mut retained = app.into_engine();
        let mut full = scene_drag_fixture().0.into_engine();
        for engine in [&mut retained, &mut full] {
            engine.pointer_down(path[0]);
            engine.frame(960., 760., 1.);
        }
        retained.diagnostics.enable(true);
        for point in &path[1..] {
            retained.pointer_move(*point);
            full.pointer_move(*point);
            full.boxes = None;
            assert!(full.frame(960., 760., 1.));
            assert!(retained.frame(960., 760., 1.));
            compare(
                retained.boxes.as_ref().unwrap(),
                full.boxes.as_ref().unwrap(),
            );
            assert_eq!(retained.focused_node(), full.focused_node());
            let trace: serde_json::Value =
                serde_json::from_str(&retained.diagnostics.json()).unwrap();
            let frame = trace["frames"].as_array().unwrap().last().unwrap();
            assert!(
                frame["invalidation"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r == "content"),
                "{frame}"
            );
            assert_eq!(frame["layout_changed"], 1);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn scene_workspace_incremental_projection_matches_full_tree() {
        use std::collections::HashMap;
        let (app, path, _) = scene_drag_fixture();
        let mut engine = app.into_engine();
        let mut projector = rustx_engine::accessibility::AccessibilityProjector::new();
        engine.pointer_down(path[0]);
        engine.frame(960., 760., 1.);
        let initial = projector.update(&engine, 1.);
        assert!(initial.tree.is_some());
        for point in &path[1..] {
            engine.pointer_move(*point);
            assert!(engine.frame(960., 760., 1.));
            assert!(!engine.frame(960., 760., 1.));
            let delta = projector.update(&engine, 1.);
            assert!(
                delta.tree.is_none(),
                "drag move should project incrementally"
            );
            assert!(
                delta.nodes.len() <= 2,
                "expected minimal delta, got {} nodes",
                delta.nodes.len()
            );
            let retained = projector.retained_tree().unwrap();
            let full = rustx_engine::accessibility::project(&engine, 1.);
            assert_eq!(retained.focus, full.focus);
            let a: HashMap<_, _> = retained.nodes.into_iter().collect();
            let b: HashMap<_, _> = full.nodes.into_iter().collect();
            assert_eq!(a.len(), b.len());
            for (id, expected) in b {
                let actual = a.get(&id).unwrap_or_else(|| panic!("missing {id:?}"));
                assert_eq!(actual.role(), expected.role(), "{id:?}");
                assert_eq!(actual.label(), expected.label(), "{id:?}");
                assert_eq!(actual.value(), expected.value(), "{id:?}");
                assert_eq!(actual.description(), expected.description(), "{id:?}");
                assert_eq!(actual.bounds(), expected.bounds(), "{id:?}");
                assert_eq!(actual.children(), expected.children(), "{id:?}");
            }
        }
    }

    #[test]
    fn scene_workspace_web_sync_emits_incremental_drag_updates() {
        let (app, path, _) = scene_drag_fixture();
        let mut web = rustx_web::WebApp::new(app.into_engine(), HttpClient::default());
        web.engine.pointer_down(path[0]);
        assert!(web.engine.frame(960., 760., 1.));
        let full = web.semantics_sync();
        let legacy = web.inspect().len()
            + serde_json::to_string(&web.engine.runtime.semantics())
                .unwrap()
                .len();
        assert!(
            full.len() * 2 < legacy,
            "full compact sync ({}) should be less than half of legacy inspect+semantics ({})",
            full.len(),
            legacy
        );
        for point in &path[1..] {
            web.engine.pointer_move(*point);
            assert!(web.engine.frame(960., 760., 1.));
            let raw = web.semantics_sync();
            let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(json["incremental"], true);
            let nodes = json["nodes"].as_array().unwrap();
            assert_eq!(
                nodes.len(),
                1,
                "expected only board-picked to update: {raw}"
            );
            assert_eq!(nodes[0]["app_id"], "board-picked");
        }
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    #[ignore = "release diagnostics for drag phases and retained Vello cache capacity"]
    fn scene_workspace_drag_profile() {
        use std::time::Instant;
        let mut samples = [Vec::new(), Vec::new()];
        for trial in 0..=50 {
            let (app, path, _) = scene_drag_fixture();
            let mut engine = app.into_engine();
            engine.pointer_down(path[0]);
            engine.frame(960., 760., 1.);
            engine.diagnostics.enable(true);
            let mut dispatch = Vec::with_capacity(4);
            for point in &path[1..] {
                let start = Instant::now();
                engine.pointer_move(*point);
                dispatch.push(start.elapsed().as_secs_f64() * 1e6);
                assert!(engine.frame(960., 760., 1.));
            }
            if trial != 0 {
                let trace: serde_json::Value =
                    serde_json::from_str(&engine.diagnostics.json()).unwrap();
                let frames = trace["frames"].as_array().unwrap();
                assert_eq!(frames.len(), dispatch.len());
                for (i, frame) in frames.iter().enumerate() {
                    let micros = |key: &str| frame[key].as_f64().unwrap() * 1000.;
                    samples[usize::from(i != 0)].push([
                        dispatch[i],
                        micros("reactive_ms"),
                        micros("layout_ms"),
                        micros("scene_ms"),
                    ]);
                }
            }
        }
        for (name, mut rows) in ["first", "later"].into_iter().zip(samples) {
            for (i, phase) in ["pointer", "reactive", "layout", "scene"]
                .iter()
                .enumerate()
            {
                rows.sort_unstable_by(|a, b| a[i].total_cmp(&b[i]));
                eprintln!(
                    "{name} {phase} n={} median={:.2}us p95={:.2}us",
                    rows.len(),
                    rows[rows.len() / 2][i],
                    rows[(rows.len() * 95).div_ceil(100) - 1][i]
                );
            }
        }

        // Keep a single mount alive. Sampling the caches is outside the phase timings.
        let (app, path, _) = scene_drag_fixture();
        let mut engine = app.into_engine();
        engine.pointer_down(path[0]);
        engine.frame(960., 760., 1.);
        let initial = engine.painter.resource_stats().3;
        let mut peak = initial;
        for (i, point) in path[1..].iter().cycle().take(3600).enumerate() {
            engine.pointer_move(*point);
            assert!(engine.frame(960., 760., 1.));
            let (_, _, entries, bytes) = engine.painter.resource_stats();
            peak = peak.max(bytes);
            if matches!(i + 1, 1 | 600 | 3600) {
                eprintln!(
                    "move={} entries={entries} cache_bytes={bytes} initial={initial} peak={peak}",
                    i + 1
                );
            }
        }
        engine.pointer_up(path[4]);
        assert_eq!(
            engine
                .boxes
                .as_ref()
                .unwrap()
                .find("board-picked")
                .unwrap()
                .node
                .text_content(),
            "Selected object: 12 · x 684, y 16"
        );
    }

    #[test]
    #[ignore = "release timing probe, excludes GPU execution and presentation"]
    fn scene_workspace_drag_cost() {
        drag_cost_at_scale(1., |_| {});
    }

    #[test]
    #[ignore = "release timing probe at scale 2, excludes GPU execution and presentation"]
    fn scene_workspace_hidpi_drag_cost() {
        drag_cost_at_scale(2., |_| {});
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "release timing probe including AccessKit projection, excludes platform delivery"]
    fn scene_workspace_projection_cost() {
        drag_cost_at_scale(1., |engine| {
            std::hint::black_box(rustx_engine::accessibility::project(engine, 1.));
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "release timing probe including incremental AccessKit projection, excludes platform delivery"]
    fn scene_workspace_incremental_projection_cost() {
        let mut first = Vec::new();
        let mut later = Vec::new();
        for trial in 0..=50 {
            let (app, path, _) = scene_drag_fixture();
            let mut engine = app.into_engine();
            let mut projector = rustx_engine::accessibility::AccessibilityProjector::new();
            engine.pointer_down(path[0]);
            engine.frame(960., 760., 1.);
            std::hint::black_box(projector.update(&engine, 1.));
            for (step, point) in path[1..].iter().enumerate() {
                let start = std::time::Instant::now();
                engine.pointer_move(*point);
                assert!(engine.frame(960., 760., 1.));
                std::hint::black_box(projector.update(&engine, 1.));
                let elapsed = start.elapsed();
                if trial != 0 {
                    if step == 0 {
                        first.push(elapsed)
                    } else {
                        later.push(elapsed)
                    }
                }
            }
            engine.pointer_up(path[4]);
            let boxes = engine.boxes.as_ref().unwrap();
            assert_eq!(
                boxes.find("board-picked").unwrap().node.text_content(),
                "Selected object: 12 · x 684, y 16"
            );
        }
        for (name, mut samples) in [("first", first), ("later", later)] {
            samples.sort_unstable();
            eprintln!(
                "{name} n={} median={:?} p95={:?}",
                samples.len(),
                samples[samples.len() / 2],
                samples[(samples.len() * 95).div_ceil(100) - 1]
            );
        }
    }

    #[test]
    #[ignore = "release timing probe comparing legacy web inspect+semantics vs incremental semantics_sync"]
    fn scene_workspace_web_sync_cost() {
        let mut legacy_bytes = 0usize;
        let mut sync_bytes = 0usize;
        let mut legacy_times = Vec::new();
        let mut sync_times = Vec::new();
        for trial in 0..=50 {
            let (app, path, _) = scene_drag_fixture();
            let mut web = rustx_web::WebApp::new(app.into_engine(), HttpClient::default());
            web.engine.pointer_down(path[0]);
            web.engine.frame(960., 760., 1.);
            std::hint::black_box(web.semantics_sync());
            for point in &path[1..] {
                web.engine.pointer_move(*point);
                assert!(web.engine.frame(960., 760., 1.));
                let t0 = std::time::Instant::now();
                let a = web.inspect();
                let b = serde_json::to_string(&web.engine.runtime.semantics()).unwrap();
                let legacy_elapsed = t0.elapsed();
                let t1 = std::time::Instant::now();
                let c = web.semantics_sync();
                let sync_elapsed = t1.elapsed();
                std::hint::black_box((&a, &b, &c));
                if trial != 0 {
                    legacy_bytes = a.len() + b.len();
                    sync_bytes = c.len();
                    legacy_times.push(legacy_elapsed);
                    sync_times.push(sync_elapsed);
                }
            }
        }
        for (name, mut samples, bytes) in [
            ("legacy inspect+semantics", legacy_times, legacy_bytes),
            ("incremental semantics_sync", sync_times, sync_bytes),
        ] {
            samples.sort_unstable();
            eprintln!(
                "{name} n={} bytes={bytes} median={:?} p95={:?}",
                samples.len(),
                samples[samples.len() / 2],
                samples[(samples.len() * 95).div_ceil(100) - 1]
            );
        }
    }

    fn drag_cost_at_scale(scale: f64, project: impl Fn(&rustx_engine::Engine)) {
        let mut first = Vec::new();
        let mut later = Vec::new();
        for trial in 0..=50 {
            let (app, path, _) = scene_drag_fixture();
            let mut engine = app.into_engine();
            engine.pointer_down(path[0]);
            engine.frame(960., 760., scale);
            project(&engine);
            for (step, point) in path[1..].iter().enumerate() {
                let start = std::time::Instant::now();
                engine.pointer_move(*point);
                assert!(engine.frame(960., 760., scale));
                project(&engine);
                let elapsed = start.elapsed();
                if trial != 0 {
                    if step == 0 {
                        first.push(elapsed)
                    } else {
                        later.push(elapsed)
                    }
                }
            }
            engine.pointer_up(path[4]);
            let boxes = engine.boxes.as_ref().unwrap();
            assert_eq!(
                boxes.find("board-picked").unwrap().node.text_content(),
                "Selected object: 12 · x 684, y 16"
            );
        }
        for (name, mut samples) in [("first", first), ("later", later)] {
            samples.sort_unstable();
            eprintln!(
                "{name} n={} median={:?} p95={:?}",
                samples.len(),
                samples[samples.len() / 2],
                samples[(samples.len() * 95).div_ceil(100) - 1]
            );
        }
    }

    #[test]
    fn scene_workspace_replays_lookup_drag_edit_and_palette() {
        let (mut app, path, input) = scene_drag_fixture();
        let selection = |app: &TestApp| app.snapshot().find("board-picked").unwrap().text_content();
        let drawing = |app: &TestApp| {
            app.snapshot()
                .find("drawing-board")
                .unwrap()
                .drawing
                .clone()
                .unwrap()
        };
        let neighbor = drawing(&app).shape(12).transform;
        let canvas = app.focused().unwrap();
        app.drag_along(&path);
        assert_eq!(selection(&app), "Selected object: 12 · x 684, y 16");
        assert_eq!(app.focused(), Some(canvas));
        assert_eq!(drawing(&app).shape(12).transform, neighbor);
        assert!(app.press_key("ArrowRight"));
        assert_eq!(selection(&app), "Selected object: 12 · x 694, y 16");

        let camera = |app: &TestApp| app.snapshot().find("drawing-board").unwrap().camera;
        assert!(app.press_key("j"));
        assert_eq!(camera(&app).x, 520.);
        assert!(app.press_key("z"));
        assert_eq!(
            app.snapshot().find("camera-state").unwrap().text_content(),
            "Camera 552.0, 4.0 · zoom 1.25"
        );
        assert!(app.press_key("k"));
        let semantics = app.semantics();
        let search = semantics.find("scene-command-search").unwrap();
        assert_eq!(app.focused(), Some(search.id));
        assert_eq!(search.role, "textbox");
        assert_eq!(search.label, "Search scene commands");
        assert_eq!(
            app.visible_bounds("scene-command-search"),
            app.bounds("scene-command-search")
        );
        assert!(app.visible_bounds("scene-command-search").is_some());
        assert!(!app.focus("drawing-board"));

        for key in ["r", "e", "s"] {
            assert!(app.press_key(key));
        }
        let semantics = app.semantics();
        assert_eq!(semantics.find("scene-command-search").unwrap().value, "res");
        assert!(semantics.find("palette-board-zoom").is_none());
        assert_eq!(camera(&app).zoom, 1.25);
        assert!(app.press_key("Tab"));
        let reset = semantics.find("palette-board-reset").unwrap();
        assert_eq!(reset.role, "button");
        assert_eq!(app.focused(), Some(reset.id));
        app.press_key("r");
        assert_eq!(camera(&app).zoom, 1.25);
        assert!(app.press_key_with_modifiers(
            "Tab",
            Modifiers {
                shift: true,
                ..Modifiers::default()
            }
        ));
        assert_eq!(app.focused(), Some(search.id));
        assert!(app.press_key("Tab"));
        assert!(app.press_key("Enter"));
        assert_eq!(camera(&app), rustx::drawing::Camera::default());
        assert!(app.semantics().find("scene-command-search").is_none());
        assert_eq!(app.focused(), Some(canvas));

        assert!(app.press_key("k"));
        assert!(app.press_key("Escape"));
        assert!(app.semantics().find("scene-command-search").is_none());
        assert_eq!(app.focused(), Some(canvas));
        let tree = app.snapshot();
        assert_eq!(tree.find("board-object-id").unwrap().id, input);
        assert_eq!(selection(&app), "Selected object: 12 · x 694, y 16");
        assert_eq!(drawing(&app).shape(12).transform, neighbor);
    }

    #[test]
    fn runtime_lab_reorder_preserves_the_edited_component() {
        let mut app = TestApp::from_engine((960., 600.), engine().0);
        assert!(app.focus("nav-lab"));
        assert!(app.press_key("Enter"));

        assert!(app.focus("edit-ALPHA"));
        let editor = app.focused().unwrap();
        assert!(app.press_key("End"));
        assert!(app.type_text(" updated"));
        let before = app.bounds("edit-ALPHA").unwrap();
        assert!(app.focus("reverse"));
        assert!(app.press_key("Enter"));
        let tree = app.semantics();
        assert_eq!(tree.find("edit-ALPHA").unwrap().id, editor);
        assert_eq!(tree.find("edit-ALPHA").unwrap().value, "Task ALPHA updated");
        assert_eq!(tree.find("edit-BETA").unwrap().value, "Task BETA");
        assert_ne!(app.bounds("edit-ALPHA").unwrap().x0, before.x0);
        assert!(app.focus("edit-ALPHA"));
        app.resize((390., 620.), 2.);
        assert_eq!(app.focused(), Some(editor));
    }

    #[test]
    fn data_workspace_preserves_the_focused_draft_and_bounds_mounted_rows() {
        let services = ServiceClient::default();
        let (engine, _) = engine_with_environment(
            HostCapabilities::get_cancel(),
            services.clone(),
            TaskQueue::default(),
        )
        .unwrap();
        let mut app = TestApp::from_engine((960., 760.), engine);
        assert!(app.focus("nav-data"));
        assert!(app.press_key("Enter"));
        let load = services
            .drain()
            .into_iter()
            .find(|cmd| matches!(cmd.operation, ServiceOperation::StorageGet { .. }))
            .unwrap();
        assert!(services.complete(SERVICE_VERSION, load.id, Err(ServiceError::Unavailable)));
        app.update();
        let expect_rows = |app: &TestApp, count| {
            fn mounted_rows(node: &SemanticNode) -> usize {
                usize::from(node.role == "row")
                    + node.children.iter().map(mounted_rows).sum::<usize>()
            }
            let tree = app.semantics();
            let table = tree.find("records-table").unwrap();
            assert_eq!(table.role, "table");
            assert_eq!(table.control.row_count, Some(count));
            let mounted = mounted_rows(table);
            assert!(mounted <= 32 && (mounted > 0) == (count > 0));
        };
        expect_rows(&app, 10_000);
        assert!(app.focus("records-filter"));
        assert!(app.type_text("Team 03"));
        expect_rows(&app, 500);
        assert!(app.focus("records-jump"));
        assert!(app.type_text("5004"));
        assert!(app.press_key("Enter"));
        let row_id = "records-table-row-5004";
        assert!(app.visible_bounds(row_id).is_some());
        let tree = app.semantics();
        let row = tree.find(row_id).unwrap();
        assert_eq!(row.label, "Record 05004");
        assert_eq!(row.position, Some((251, 500)));
        let row_identity = row.id;
        let name_id = "record-name-5004";
        assert!(app.focus(name_id));
        let editor_id = app.focused().unwrap();
        assert!(app.press_key("End"));
        assert!(app.type_text(" revised"));
        assert!(app.press_key_with_modifiers(
            "ArrowLeft",
            Modifiers {
                shift: true,
                ..Modifiers::default()
            }
        ));
        let selection = |app: &TestApp| {
            app.snapshot()
                .find(name_id)
                .unwrap()
                .editing
                .as_ref()
                .unwrap()
                .selection
        };
        let draft_selection = selection(&app);
        assert_ne!(draft_selection.anchor, draft_selection.focus);
        assert!(app.press_key("F2"));
        let tree = app.semantics();
        let row = tree.find(row_id).unwrap();
        assert_eq!(row.position, Some((250, 500)));
        assert_eq!(row.id, row_identity);
        assert_eq!(tree.find(name_id).unwrap().value, "Record 05004 revised");
        assert_eq!(app.focused(), Some(editor_id));
        assert_eq!(selection(&app), draft_selection);
        assert!(app.visible_bounds(name_id).is_some());
        assert!(app.press_key("Enter"));
        assert_eq!(
            app.semantics().find("records-status").unwrap().label,
            "Updated record 05004."
        );

        assert!(app.focus("records-filter"));
        let select_all = |app: &mut TestApp| {
            assert!(app.press_key_with_modifiers(
                "a",
                Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                }
            ));
        };
        for _ in 0..20 {
            select_all(&mut app);
            assert!(app.press_key("Backspace"));
            expect_rows(&app, 10_000);
            assert!(app.type_text("Team 03"));
            expect_rows(&app, 500);
        }
        select_all(&mut app);
        assert!(app.type_text("no team"));
        expect_rows(&app, 0);
        select_all(&mut app);
        assert!(app.press_key("Backspace"));
        assert!(app.focus("records-jump"));
        assert!(app.press_key("Enter"));
        let tree = app.semantics();
        assert_eq!(tree.find(name_id).unwrap().value, "Record 05004 revised");
        assert_eq!(tree.find("record-name-5005").unwrap().value, "Record 05005");
        assert_eq!(
            tree.find("records-saved").unwrap().label,
            "1 changed record"
        );
        assert!(app.focus(name_id));
        select_all(&mut app);
        assert!(app.press_key("Backspace"));
        assert!(app.press_key("Enter"));
        assert!(app.semantics().find(name_id).unwrap().control.invalid);
        assert!(app.press_key("Escape"));
        assert_eq!(
            app.semantics().find(name_id).unwrap().value,
            "Record 05004 revised"
        );
    }

    #[test]
    fn data_workspace_restores_and_retries_serialized_saves() {
        let open = |services: &ServiceClient| {
            let (engine, _) = engine_with_environment(
                HostCapabilities::get_cancel(),
                services.clone(),
                TaskQueue::default(),
            )
            .unwrap();
            TestApp::from_engine((960., 760.), engine)
        };
        let click = |app: &mut TestApp, id| {
            assert!(app.focus(id), "{id}");
            assert!(app.press_key("Enter"), "{id}");
        };
        let complete = |app: &mut TestApp, services: &ServiceClient, id, result| {
            assert!(services.complete(SERVICE_VERSION, id, result));
            app.update();
        };
        let reads = |services: &ServiceClient| {
            services
                .drain()
                .into_iter()
                .filter(|cmd| matches!(cmd.operation, ServiceOperation::StorageGet { .. }))
                .collect::<Vec<_>>()
        };
        let writes = |services: &ServiceClient| {
            services
                .drain()
                .into_iter()
                .filter_map(|cmd| match cmd.operation {
                    ServiceOperation::StorageSet {
                        version: 1, value, ..
                    } => Some((cmd.id, value)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let edit = |app: &mut TestApp, id, suffix| {
            assert!(app.focus(id), "{id}");
            assert!(app.press_key("End"));
            assert!(app.type_text(suffix));
            assert!(app.press_key("Enter"));
        };
        let services = ServiceClient::default();
        let mut app = open(&services);
        click(&mut app, "nav-data");
        let load = reads(&services);
        assert_eq!(load.len(), 1);
        assert!(app.semantics().find("records-table").is_none());
        complete(
            &mut app,
            &services,
            load[0].id,
            Ok(ServiceValue::Storage {
                version: 99,
                value: "{}".into(),
            }),
        );
        assert!(app.semantics().find("records-table").is_none());
        assert!(writes(&services).is_empty());
        click(&mut app, "records-retry");
        let retry = reads(&services);
        assert_eq!(retry.len(), 1);
        complete(
            &mut app,
            &services,
            retry[0].id,
            Ok(ServiceValue::Storage {
                version: 1,
                value: r#"{"1":"Restored name"}"#.into(),
            }),
        );
        assert_eq!(
            app.semantics().find("record-name-1").unwrap().value,
            "Restored name"
        );
        edit(&mut app, "record-name-1", " first");
        let first = writes(&services);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].1, r#"{"1":"Restored name first"}"#);
        edit(&mut app, "record-name-2", " second");
        assert!(writes(&services).is_empty());
        click(&mut app, "nav-home");
        complete(&mut app, &services, first[0].0, Ok(ServiceValue::Unit));
        let merged = writes(&services);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].1,
            r#"{"1":"Restored name first","2":"Record 00002 second"}"#
        );
        complete(&mut app, &services, merged[0].0, Err(ServiceError::Busy));
        click(&mut app, "nav-data");
        assert!(reads(&services).is_empty());
        assert_eq!(
            app.semantics().find("record-name-2").unwrap().value,
            "Record 00002 second"
        );
        click(&mut app, "records-retry");
        let retried = writes(&services);
        assert_eq!(retried.len(), 1);
        assert_eq!(retried[0].1, merged[0].1);
        complete(&mut app, &services, retried[0].0, Ok(ServiceValue::Unit));
        assert!(app.semantics().find("records-retry").is_none());

        let restarted = ServiceClient::default();
        let mut app = open(&restarted);
        click(&mut app, "nav-data");
        let load = reads(&restarted);
        assert_eq!(load.len(), 1);
        complete(
            &mut app,
            &restarted,
            load[0].id,
            Ok(ServiceValue::Storage {
                version: 1,
                value: retried[0].1.clone(),
            }),
        );
        assert_eq!(
            app.semantics().find("record-name-1").unwrap().value,
            "Restored name first"
        );
        assert_eq!(
            app.semantics().find("record-name-2").unwrap().value,
            "Record 00002 second"
        );
        assert_eq!(
            app.semantics().find("record-name-3").unwrap().value,
            "Record 00003"
        );
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::*;
    use rustx_web::WebApp;
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;
    thread_local! {static APP:RefCell<Option<WebApp>>=const{RefCell::new(None)};}
    #[wasm_bindgen]
    pub fn dispose_app() {
        reset_renderer();
        let app = APP.with(|a| a.borrow_mut().take());
        drop(app);
    }
    #[wasm_bindgen]
    pub fn init_app(capabilities: &str) -> Result<(), JsValue> {
        let capabilities = serde_json::from_str(capabilities)
            .map_err(|e| JsValue::from_str(&format!("Invalid host report: {e}")))?;
        let services = ServiceClient::default();
        let tasks = TaskQueue::default();
        let (e, h) = engine_with_environment(capabilities, services.clone(), tasks.clone())
            .map_err(|e| JsValue::from_str(&format!("Host handshake failed: {e:?}")))?;
        reset_renderer();
        let mut app = WebApp::new(e, h);
        app.services = services;
        app.tasks = tasks;
        APP.with(|a| a.replace(Some(app)));
        Ok(())
    }
    rustx_web::export_renderer!();
    #[wasm_bindgen]
    pub fn set_theme(light: bool) {
        APP.with(|a| {
            a.borrow_mut().as_mut().unwrap().engine.set_theme(if light {
                Theme::LIGHT
            } else {
                Theme::DARK
            })
        });
    }
    #[wasm_bindgen]
    pub fn canvas_pan(id: f64, dx: f64, dy: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .engine
                .canvas_event(id, rustx::drawing::CanvasEvent::Pan { dx, dy });
        });
    }
    #[wasm_bindgen]
    pub fn canvas_zoom(id: f64, x: f64, y: f64, factor: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let e = &mut a.as_mut().unwrap().engine;
            if let Some(rect) = e.canvas_at(id) {
                e.canvas_event(
                    id,
                    rustx::drawing::CanvasEvent::Zoom {
                        x: x - rect.x0,
                        y: y - rect.y0,
                        factor,
                    },
                );
            }
        });
    }
    #[wasm_bindgen]
    pub fn canvas_pick(id: f64, x: f64, y: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let e = &mut a.as_mut().unwrap().engine;
            if let Some(rect) = e.canvas_at(id) {
                if rect.contains(rustx_engine::vello::kurbo::Point::new(x, y)) {
                    e.canvas_event(
                        id,
                        rustx::drawing::CanvasEvent::Pick {
                            x: x - rect.x0,
                            y: y - rect.y0,
                        },
                    );
                }
            }
        });
    }
    #[wasm_bindgen]
    pub fn scroll_node(id: f64, dy: f64) -> bool {
        let Some(id) = rustx_web::host_id(id) else {
            return false;
        };
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .engine
                .runtime
                .scroll(id, dy)
        })
    }
    #[wasm_bindgen]
    pub fn pixels() -> Vec<u8> {
        APP.with(|a| a.borrow().as_ref().unwrap().cpu.pixmap.data().to_vec())
    }
    #[wasm_bindgen]
    pub fn pixels_ptr() -> *const u8 {
        APP.with(|a| a.borrow().as_ref().unwrap().cpu.pixmap.data().as_ptr())
    }
    #[wasm_bindgen]
    pub fn pixels_len() -> usize {
        APP.with(|a| a.borrow().as_ref().unwrap().cpu.pixmap.data().len())
    }
    #[wasm_bindgen]
    pub fn set_diagnostics(enabled: bool) {
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .engine
                .diagnostics
                .enable(enabled)
        });
    }
    #[wasm_bindgen]
    pub fn configure_playground(origin: &str) {
        APP.with(|a| {
            let a = a.borrow();
            let a = a.as_ref().unwrap();
            if let Some(scope) = a
                .engine
                .runtime
                .scope_for_node(a.engine.runtime.snapshot().id)
            {
                if let Some(config) = scope.context::<crate::playground::CompilerEndpoint>() {
                    let _ = config.0.set(origin.to_owned());
                }
            }
        });
    }
    #[wasm_bindgen]
    pub fn allocations() -> String {
        serde_json::to_string(&rustx::allocation::stats()).unwrap()
    }
    #[wasm_bindgen]
    pub fn profile() -> String {
        APP.with(|a| a.borrow().as_ref().unwrap().engine.diagnostics.json())
    }
    #[wasm_bindgen]
    pub fn inspect() -> String {
        APP.with(|a| a.borrow().as_ref().unwrap().inspect())
    }
    #[wasm_bindgen]
    pub fn semantics() -> String {
        APP.with(|a| {
            serde_json::to_string(&a.borrow().as_ref().unwrap().engine.runtime.semantics()).unwrap()
        })
    }
    #[wasm_bindgen]
    pub fn semantics_sync() -> String {
        APP.with(|a| a.borrow_mut().as_mut().unwrap().semantics_sync())
    }
    #[wasm_bindgen]
    pub fn activate(id: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .engine
                .dispatch(id, EventData::new(EventKind::Click));
        });
    }
    #[wasm_bindgen]
    pub fn focus(id: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| a.borrow_mut().as_mut().unwrap().engine.focus_node(id));
    }
    #[wasm_bindgen]
    pub fn input(id: f64, value: String, composing: bool) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .engine
                .runtime
                .input(id, value, composing);
        });
    }
    #[wasm_bindgen]
    pub fn dispatch(id: f64, event: &str) -> String {
        let Some(id) = rustx_web::host_id(id) else {
            return "{}".into();
        };
        let Ok(event) = serde_json::from_str::<EventData>(event) else {
            return "{}".into();
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let result = a.engine.dispatch(id, event);
            a.engine.invalidate();
            a.tasks.poll();
            serde_json::to_string(&result).unwrap()
        })
    }
    #[wasm_bindgen]
    pub fn edit_sync(id: f64, value: String, anchor: u32, focus: u32, composing: bool) -> bool {
        let Some(id) = rustx_web::host_id(id) else {
            return false;
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let changed =
                a.engine
                    .runtime
                    .edit_sync(id, value, anchor as usize, focus as usize, composing);
            // Keep committed hit-test geometry until the next frame. The model
            // epoch already requests layout; clearing boxes here would lose
            // pointer selection moves arriving before that frame.
            a.engine.invalidate();
            changed
        })
    }
    #[wasm_bindgen]
    pub fn edit_value(id: f64) -> String {
        let Some(id) = rustx_web::host_id(id) else {
            return String::new();
        };
        APP.with(|a| {
            a.borrow()
                .as_ref()
                .unwrap()
                .engine
                .runtime
                .edit_value(id)
                .unwrap_or_default()
        })
    }
    /// Read the live input model after a synchronous editing default. Layout
    /// inspection is a committed-frame snapshot and can still hold the prior
    /// caret until the next render.
    #[wasm_bindgen]
    pub fn edit_selection(id: f64) -> String {
        let Some(id) = rustx_web::host_id(id) else {
            return "null".into();
        };
        APP.with(|a| {
            let a = a.borrow();
            let selection = a
                .as_ref()
                .unwrap()
                .engine
                .runtime
                .editor(id)
                .map(|editor| editor.selection_utf16());
            serde_json::to_string(&selection).unwrap()
        })
    }
    #[wasm_bindgen]
    pub fn key_event(id: f64, key: &str, shift: bool, ctrl: bool, alt: bool, meta: bool) -> bool {
        let Some(id) = rustx_web::host_id(id) else {
            return false;
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let handled = a.engine.key_target(id, key, shift, ctrl, alt, meta);
            a.tasks.poll();
            handled
        })
    }
    #[wasm_bindgen]
    pub fn blur(id: f64) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| a.borrow_mut().as_mut().unwrap().engine.blur_node(id));
    }
    #[wasm_bindgen]
    pub fn service_commands() -> String {
        APP.with(|a| {
            let a = a.borrow();
            let a = a.as_ref().unwrap();
            a.tasks.poll();
            serde_json::to_string(&a.services.drain()).unwrap()
        })
    }
    #[wasm_bindgen]
    pub fn service_response(version: u32, id: f64, result: &str) -> bool {
        let Some(id) = rustx_web::host_id(id) else {
            return false;
        };
        APP.with(|a| {
            let a = a.borrow();
            let a = a.as_ref().unwrap();
            let accepted = a.services.complete_json(version, id, result);
            a.tasks.poll();
            accepted
        })
    }
    #[wasm_bindgen]
    pub fn service_capabilities(report: &str) -> Result<(), JsValue> {
        let report = serde_json::from_str(report)
            .map_err(|_| JsValue::from_str("Invalid service report"))?;
        APP.with(|a| a.borrow().as_ref().unwrap().services.connect(report))
            .map_err(|_| JsValue::from_str("Service handshake failed"))
    }
    #[wasm_bindgen]
    pub fn scroll(dy: f64) {
        APP.with(|a| a.borrow_mut().as_mut().unwrap().engine.scroll(dy));
    }
    #[wasm_bindgen]
    pub fn commands() -> String {
        APP.with(|a| serde_json::to_string(&a.borrow().as_ref().unwrap().http.drain()).unwrap())
    }
    #[wasm_bindgen]
    pub fn response(id: f64, status: u16, body: Vec<u8>, error: String, version: u32) {
        let Some(id) = rustx_web::host_id(id) else {
            return;
        };
        APP.with(|a| {
            a.borrow_mut()
                .as_mut()
                .unwrap()
                .response(id, status, body, &error, version)
        });
    }
    #[wasm_bindgen]
    pub fn response_meta(
        id: f64,
        status: u16,
        body: Vec<u8>,
        error: String,
        version: u32,
        headers: &str,
    ) -> bool {
        let Some(id) = rustx_web::host_id(id) else {
            return false;
        };
        let headers = serde_json::from_str::<Vec<(String, String)>>(headers).unwrap_or_default();
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let accepted = a.response_with_headers(id, status, body, headers, &error, version);
            a.tasks.poll();
            accepted
        })
    }
    #[wasm_bindgen]
    pub fn host_event(event: &str) -> String {
        if event.len() > 65536 {
            return "{}".into();
        }
        let Ok(event) = serde_json::from_str::<EventData>(event) else {
            return "{}".into();
        };
        APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let result = a.engine.host_event(event);
            a.tasks.poll();
            serde_json::to_string(&result).unwrap()
        })
    }
    #[wasm_bindgen]
    pub fn needs_update() -> bool {
        APP.with(|a| a.borrow().as_ref().unwrap().engine.runtime.needs_update())
    }
}
