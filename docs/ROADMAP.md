# RustX roadmap — GPUI integration

**Decision — Option B.** GPUI will become RustX's primary renderer. RustX keeps ownership of the application and scene. Vello will retire after replacement coverage is verified. CPU stays for compatibility and recovery.

## Current status and next action

**Phase 1 of 5 · Development · G1.1 open.** Architecture selected. The checkout still runs CPU and Vello. No GPUI revision has been accepted, linked or benchmarked. Windows and browser integration are both unverified.

**Next — G1.1.** Verify the candidate commit in the standalone GPUI repository, review its licenses and dependencies, and record the accepted SHA and provenance in [NOTICE.md](../NOTICE.md#gpui-intake) and the [handoff](#evidence-and-handoff). Then run the Windows and single-threaded Wasm examples in G1.2. A successful upstream build establishes toolchain compatibility. G1.4 must demonstrate a RustX-driven frame.

## Migration phases

Phases describe which renderer to use. The G tasks below describe the engineering work. Platforms may advance independently through validation.

| Phase | Tasks | Renderer policy | Evidence needed to advance |
| --- | --- | --- | --- |
| 1. Development | G1–G2 | Enable GPUI explicitly for experiments. Keep existing defaults. | A RustX-driven test surface on Windows and web, plus comparable baseline measurements. |
| 2. Integration | G3–G4 | Make GPUI the primary path for development and integration tests. Keep CPU and Vello for comparison and rollback. | Run the unchanged lab and Atlas through the shared display list. Verify actual GPUI presentation and state-preserving fallback. |
| 3. Validation | G5.1–G5.3 | Make GPUI the release default on each verified platform. Keep the previous default on blocked targets. | Record parity, performance, recovery, accessibility and distribution results for every supported target. |
| 4. Completion | G5.4 | Remove Vello once every supported target has verified replacement coverage. | Clean builds, packages and recovery tests pass without the Vello renderer. |
| 5. Long term | G5.5 | Maintain GPUI as primary and CPU for hardware compatibility and failure recovery. | Continuously verify both paths on upgrades and releases. |

## How to work

Read [AGENTS.md](../AGENTS.md), the [Option B implementation contract](FEATURES.md#option-b-implementation-contract) and [third-party terms](../NOTICE.md). Follow explicit user requests. For open-ended work pick the first unchecked item whose prerequisites are met. Finish one testable change at a time. Update this file with evidence, blockers and the next action. If a target is unavailable, advance an independent task. Keep standalone probes, downloaded sources, traces and build output outside the repository.

Keep the lab and Insurance Atlas runnable from source. Preserve RustX syntax, mount-once setup, keyed identity, signals and scoped cleanup. RustX owns layout, shaping, editing, hit testing and the scene. Keep the web semantics bridge and native AccessKit projection operational. Python remains unnecessary. Defer unrelated demos and rendering rewrites during the evaluation.

## G1 — Bring in upstream GPUI

- [ ] **G1.1 · Verify and pin upstream.** Inspect [Zed's manifest](https://github.com/zed-industries/zed/blob/main/Cargo.toml) and the [standalone GPUI workspace](https://github.com/zed-industries/gpui). Start with the revision used by Zed. The research candidate is `ae352876787d0f3ec39592b7ba8fc6186eb4700e`. Verify it resolves. Review its actual license files, manifests, features and transitive Git dependencies. Record the accepted SHA, date and rationale below. Complete [GPUI intake](../NOTICE.md#gpui-intake) before importing files.
- [ ] **G1.2 · Build upstream first.** In an external checkout at the selected SHA, launch a Windows example and the [web example](https://gpui.rs/docs/platforms/web/). Start with single-threaded Wasm. Record commands, toolchain, features and actual render API. Check RustX's Rust 1.90.0 and wasm-bindgen 0.2.100 pins against upstream. Isolate incompatible tools. Test multithreading separately with nightly, worker startup and cross-origin isolation.
- [ ] **G1.3 · Add the experimental adapter.** Introduce a minimal `rustx-gpui` crate behind a temporary opt-in switch. Use a separate Cargo workspace if toolchain or dependency resolution conflicts arise. Pin GPUI crates to one full SHA, enable only the target features needed and commit the appropriate lockfile. Verify a default checkout still builds without experimental tooling. Document any upstream patches and their removal path.
- [ ] **G1.4 · Prove the renderer boundary.** Render a clipped rounded card with a shadow, image, vector path and mixed Persian and Latin text. Try direct scene submission to [D3D11](https://github.com/zed-industries/gpui/tree/main/crates/gpui_renderer_d3d11) and [WGPU](https://github.com/zed-industries/gpui/tree/main/crates/gpui_renderer_wgpu). Check public access to surface creation, sprite atlases, glyph identities, clipping and device recovery. Where blocked, try a single GPUI custom element hosting RustX painting. Record which window, event loop and text services each route needs.

**Exit condition** — Show a RustX-driven frame on each target. Record whether the adapter uses direct submission, a single custom element or remains blocked. Both integration routes must preserve one RustX application tree. Use a small recorded command list for G1 and defer the full engine migration to G3. If an API is private, document the exact blocker and assess an upstream contribution before maintaining a fork.

## G2 — Establish the comparison

Run alongside G1 where possible. Follow the [measurement protocol](#measurement-protocol).

- [ ] Compare Insurance Atlas with an authorized local HTML reference, RustX CPU and Vello. Replay pan, zoom, picking through map labels, chart hover, slider drag, nested table scrolling, Ctrl+K, theme and resize. Identify interactions missing from the reference and report those separately.
- [ ] Replay the lab's large scene, 10,000-row table and live telemetry. Record cold and warm startup, idle cost, changed and measured nodes, shaped runs, painted primitives, allocations and presentation.
- [ ] Reproduce the same surfaces in the GPUI probe. Verify screenshots, data and interactions before interpreting timings. Track developer effort and the number of engine changes required per application.

## G3 — Decouple painting from Vello

- [ ] In `crates/rustx-engine/src/lib.rs` and `scene.rs`, separate Vello's scene from a RustX-owned display list. Define stable resource IDs, ordered clips, transforms, opacity groups, quads, shadows, paths, images and glyph runs. Add a recording backend for deterministic ordering and invalidation tests.
- [ ] Port one panel through CPU and Vello first. Compare with existing output. Cover nested clipping, transparency, z-order, fractional scale, scroll, font and image changes, resize and stale caches. Extend to both applications.
- [ ] Separate layout, hit-region preparation, paint and composition invalidation. Study [GPUI cached views](https://github.com/zed-industries/gpui/blob/main/crates/gpui/src/view.rs). Test that panning changes a transform, hover repaints its highlight and slider updates reach dependent values while static siblings skip work. Bound retained memory and release resources on unmount and device loss.

**Exit condition** — Both existing renderers can run the same app through the shared interface without changing component setup or adding application-specific renderer branches.

## G4 — Connect GPUI to real applications

- [ ] Implement the G1 route in the GPUI adapter. Translate commands in painter order. Map font faces and glyph IDs explicitly. Test font fallback, RTL runs, ligatures, selections and caret geometry. Replay the full frame on CPU when commands are unsupported. Report the active backend.
- [ ] **Windows** — Integrate with `rustx-engine/src/host.rs`. Assign one event-loop owner. Exercise mixed DPI, minimize and restore, pointer capture across views, keyboard traversal, IME, clipboard and device recovery. Confirm which GPU presented the frame.
- [ ] **Browser** — Integrate with `crates/rustx-web` and `web/`. Preserve DOM projection for semantics, focus, editing and services. Exercise WebGPU and WebGL2 separately, unavailable adapters, context loss, CPU fallback, high DPI, touch, offline reload and hot reload.
- [ ] **Developer experience** — Expose backend selection in the CLI and diagnostics. Run both apps unchanged. Implement missing responsive layout, RTL, animation and scrolling behavior as reusable primitives. Track [Atlas visual gaps](INSURANCE_ATLAS_PARITY_GAPS.md). Add regression tests for shared fixes.

## G5 — Roll out GPUI and retire Vello

- [ ] **G5.1 · Validate each target.** Compare G4 with G2 on the same devices. Require equivalent interactions and output, bounded cache growth, a measurable benefit and no unexplained startup, idle CPU, memory or bundle-size regressions. Verify accessibility, physical IME and CPU recovery separately. Repeat on macOS and Linux. Record blockers and the next corrective action per platform.
- [ ] **G5.2 · Verify distribution.** Complete [distribution checks](../NOTICE.md#distribution-checks) for each target's artifacts. Exercise clean SDK scaffolding, native packages and hosted Wasm. Fail release tests on missing license texts and attributions.
- [ ] **G5.3 · Switch release defaults.** For each target passing G5.1 and G5.2, enable GPUI by default and verify the actual renderer on a clean launch. Record the revision and rollback procedure. Keep Vello available for rollback during rollout.
- [ ] **G5.4 · Retire Vello.** After all supported targets pass G5.3, remove the Vello rendering path, temporary switches, obsolete dependencies, packaging and CI branches. Migrate remaining shared types before removing their dependencies. Rebuild both applications and the SDK from a clean checkout. Repeat the presentation and CPU recovery tests.
- [ ] **G5.5 · Maintain GPUI and CPU.** Add recurring CI coverage for GPUI startup, missing GPU support, device loss, CPU replay and state preservation. On each upstream upgrade review licenses, run the application benchmarks and record regressions.

## Measurement protocol

Use equal assets, data, release builds, device and power settings. Cover 1440 × 900 at scale 1, a high-DPI run and a 390 × 800 browser viewport. Record OS, CPU, GPU, driver, browser, renderer, Git SHAs and flags. Repeat at least three times. Report sample count, median, p95, dropped frames, peak and steady memory. Distinguish input, layout, paint, submission and observed presentation. Callback duration alone cannot establish input-to-display latency.

Target p95 frame work below 8 ms during map motion and below 16.7 ms during slider drag, scroll and hover at 60 Hz. Compare presentation and input latency against HTML. These are targets. Document visual discrepancies and missing measurements. Browser, Windows, GPU, IME and screen-reader claims require direct evidence on the relevant platform.

For Rust changes run `cargo fmt --all -- --check`, `cargo test --workspace --locked` and `npm run format:check`. Add target-specific build and replay commands for each backend.

## Evidence and handoff

| Date | Revision and target | Observed result | Remaining work |
| --- | --- | --- | --- |
| 2026-12-22 | Pre-GPUI Atlas, Windows Chrome CPU, 1440 × 900 | A 30-move replay measured 9.0 ms median over 30 map draw callbacks and 24.6 ms over 16 changed slider frames. | Repeat G2 with p95, presentation and equivalent HTML interactions. |
| 2026-12-22 | Pre-GPUI Atlas, Windows release CPU | Input through software painting measured map median/p95 of 2.69/5.20 ms and slider 15.48/17.43 ms. Run `cargo test --release -p insurance-atlas --locked --lib measure_drag_redraws -- --ignored --nocapture`. | Window presentation excluded. GPU and live assistive technology remain unverified for this workload. |
| 2026-12-22 | Planning from `fd374ea` | Standalone GPUI identified. No GPUI code included or benchmarked. | Next action is G1.1. Verify the candidate independently and record the approved revision, license inventory and compatibility results. |

For each completed task add the revision, exact command, target, observed result, unresolved issue and next action here. Update [current status and next action](#current-status-and-next-action) in the same change. During rollout, record the default renderer and outstanding checks separately for each platform.
