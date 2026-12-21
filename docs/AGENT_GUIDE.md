# RustX agent guide

Read the [roadmap](ROADMAP.md), [features](FEATURES.md), and [README](../README.md). Use the [vision implementation guide](VISION_IMPLEMENTATION.md) to connect the active milestone to the reference applications and performance targets. Start with the next unchecked task in the roadmap. Keep the demos and CLI usable from a fresh checkout.

## Where to work

| Area | Source |
| --- | --- |
| Markup expansion and the public API | `crates/rustx-macros`, `crates/rustx` |
| Mount-once scopes, state, events, and typed services | `crates/rustx-core` |
| Layout, shaped text, scene, native event loop, and AccessKit | `crates/rustx-engine` |
| Browser bindings and platform adapters | `crates/rustx-web`, `web` |
| Scaffolding, builds, development server, and local compiler | `crates/rustx-cli`, `playground` |
| Demo pages, sample people, and editor | `examples/lab`, `fixtures/users.json`, `editors/vscode` |

Keep visible UI layout, text, and editing in Rust. Keep platform APIs at the host boundaries. Preserve keyed identity and release scoped work when its owner is unmounted. Treat bundled fonts and demo data as runtime assets.

Use application workflows to decide what to build. For web performance, compare RustX with optimized plain JavaScript drawing the same UI to canvas. For native performance, replay the same workloads against the browser builds on the same desktop. Record measurements using the protocol in the [vision implementation guide](VISION_IMPLEMENTATION.md).

## Follow the V00 workloads

The [roadmap](ROADMAP.md#v00-reference-workloads) maps the reference workloads to the current demos. Run the Engine scene replay with `cargo test -p rustx-lab --lib --locked scene_workspace`. [Retained CPU rendering](ROADMAP.md#v08-retained-cpu-scene-rendering) reduced frame work for the 10,000-shape drag. The [V08 probe](ROADMAP.md#v08-interactive-scene-probe) verifies board parity and records Chromium and Metal presentation endpoints for isolated drag updates. The [M3 trials](ROADMAP.md#v08-m3-scene-comparison) cover the 60 Hz replay at scale 2. Read the timing boundaries and parity gaps before using the numbers. The 2,000-shape CPU benchmark remains a rendering-only workload.

Run the Data workspace replays with `cargo test -p rustx-lab --lib --locked data_workspace`. Run the route from source at `#/data` on web or with `RUSTX_DEMO=data` on native. The replays verify bounded mounting, draft and selection retention across reorder, and save recovery across route changes. Use an isolated browser profile or native storage directory for tests that edit records. V05 filter scheduling remains open. [Data workspace evidence](ROADMAP.md#v05-recoverable-record-edits)

Run the Live telemetry replay with `cargo test -p rustx-lab --lib --locked telemetry_workspace`. Open `#/telemetry` or set `RUSTX_DEMO=telemetry` for the timed local feed. The Rust replay uses a controllable monotonic clock and service completions to verify the scenario, including stale completion rejection and timer cancellation on route exit. [Telemetry evidence](ROADMAP.md#v03-live-telemetry)

## Continue RP-010

Apple M3 Metal presentation and Windows Direct3D 12 / Vulkan smoke checks passed. Native fixtures on both hosts passed a drawable timeout retry and CPU recovery after intentional device destruction. For native smoke runs, `RUSTX_SMOKE_FRAMES` reports the renderer that completed each frame. The 2,000-shape CPU benchmark matches output across native RustX, RustX Wasm, and software Canvas 2D, and the rewritten Windows native CPU renderer beat software Canvas 2D on that grid workload.

[Incremental projection and browser sync](ROADMAP.md#incremental-projection-and-browser-sync) and [split GPU canvas caching, HiDPI encoding, and layout short-circuiting](ROADMAP.md#split-gpu-canvas-cache-hidpi-encoding-and-layout-short-circuit) added zero-copy/incremental native AccessKit projection (`AccessibilityProjector`), `Engine::cpu_frame` + `semantics_sync()` + zero-copy `pixels_ptr()`/`pixels_len()` browser CPU uploads, split `(before, after)` GPU canvas caching, direct scaled Vello encoding (`scale != 1.0`), `desired_maximum_frame_latency = 1`, and unchanged-size Taffy short-circuiting. Run the windowless release probes with `cargo test --release -p rustx-lab --lib --locked scene_workspace -- --ignored --nocapture --test-threads=1`.

Follow the [prioritized engineering improvements](ROADMAP.md#prioritized-engineering-improvements) for the next slices:

1. Use the [Windows measurements](ROADMAP.md#windows-drag-and-browser-measurements-after-cache-fixes) as a baseline for interleaved desktop trials. Repeat the browser and native checks on M3 at scale 2.
2. Run the `scene_workspace_drag_profile` release test for phase timings and retained cache capacity. Measure heavier scenes at 60 Hz to determine maximum load and isolate queue depth from scene preparation.
3. Advance V05 responsive scheduling (Data filter scheduling and high-rate telemetry coalescing) and V06/V07 native services.
4. Keep comparable GPU/presentation measurements, Linux GPU validation, and driver-induced loss recovery tracked as open evidence items.

## Finish RP-009 platform checks

The Apple Silicon AppKit fixture verified marked-text selection and candidate anchors. A hands-on Japanese – Romaji replay checked candidate placement, and the live native input-context fixture checked cancel, commit, and undo. NSAccessibility and Windows UI Automation replays verified stable field names, validation descriptions, modal confinement and focus restoration, and one announcement request per new form message. Verify spoken VoiceOver and Narrator announcements. Track Windows and Linux live IME sessions separately.

## Finish RP-008 platform checks

The Applications demo passed nested focus reveal, wheel chaining, Enter selection, and Escape restoration on Windows using CPU and Direct3D 12 with UI Automation readback. The nested form also passed on Debian 12 under Xvfb. Replay the multi-control form on a physical Linux X11 desktop. Check forward and reverse Tab, off-screen focus reveal, disabled controls, dialog focus confinement, and Escape restoration. GitHub Actions runs the Linux X11 CPU startup check. Record the OS, renderer, input method, and expected versus actual results. For hardware or screen-reader coverage, record the device and assistive technology used.

The Applications demo includes Workspace shortcuts with two nested scroll regions. Headless Edge 158 on Windows passed Tab and Shift+Tab through Workspace 01 to Workspace 12, Enter selection, independent wheel scrolling, chaining into outer shortcuts, dialog restoration, and retained form editing at wide and narrow sizes. A Debian 12 X11 CPU form also passed nested focus reveal and dialog restoration under Xvfb using xdotool. Preserve offset clamping, dialog opener restoration, and manual scrolling after focus reveal.

macOS CPU startup passed on Intel in CI and on Apple Silicon locally. The Apple Silicon form replay used app-local AppKit events and read focused control identifiers and bounds through NSAccessibility in the fixture. Host-wide input and external assistive-technology checks remain open. Shared Rust checks and Chrome and Playwright WebKit CPU replays verify that Tab and Shift+Tab skip controls inside disabled groups.

## Validate and hand off

- Use `rustx_engine::testing::TestApp` for windowless application scenarios. The lab tests drive the current Engine and Runtime Lab routes and assert state, focus, layout, and shared semantics. Replay host-specific behavior on the relevant platform.
- Run `cargo fmt --all -- --check`, `cargo test --workspace --locked`, and `npm run format:check` after installing the contributor Node dependencies with `npm ci`.
- Rebuild the CLI after editing the embedded web host, templates, or feature guide. Build a fresh web bundle and replay the changed demo in a browser. Check native behavior in a native window.
- Put standalone test harnesses and logs in `.rustx/validation/`. The prior local suites were moved to `.rustx/validation/legacy/` on the cleanup machine. A fresh checkout can recover the old files from Git history when needed. Inline Rust unit checks stay with their implementation.
- Record verified behavior and pending checks in the roadmap. Keep rebuilt bundles, archives, local reports, and screenshots out of Git. CI builds the demo from the checked-out revision.
