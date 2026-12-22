# RustX roadmap

RustX has delivered four implementation stages. **RP-010 native rendering** has initial Metal and Direct3D 12 results. **RP-009 native text editing** and **RP-008 native interaction** still have platform checks open.

RustX uses TSX-like markup for authoring and its own runtime and renderer. The performance goals are to match or beat optimized plain JavaScript canvas rendering on the web and to deliver a substantial native speed and responsiveness advantage on equivalent desktop workloads. The [vision implementation guide](VISION_IMPLEMENTATION.md) defines the workloads and how to verify those goals.

## Current stage review

| Stage | Delivered | Stability fixes and remaining work |
| --- | --- | --- |
| 1 · Authoring and lifecycle | Typed markup, mount-once scopes, signals, keyed children, browser and native entry points | Signal callbacks and destructors can access live state without a conflicting runtime borrow. Memos initialize once, and a broad reactive update can settle in one commit. Real browser back/forward cache behavior and full cross-target lifecycle replay remain open. |
| 2 · Shared rendering | Rust layout, shaping, canvas, virtual lists, and CPU/GPU backends | Browser line- and page-mode wheel input is converted to logical pixels. Native wheel events expose both axes to Rust handlers. Native GPU recovery, driver coverage, mixed DPI, and workload-specific frame budgets remain open. |
| 3 · Interaction and services | Forms, text editing, routing, semantics, networking, and platform services | Stacked dialogs restore the correct opener, hidden descendants stay out of the tab order, and native page scrolling brings off-screen keyboard focus into view. The browser updates a projected field when its control type changes. History routing preserves queries at the root URL. Clipboard, file dialogs, pointer capture across the window boundary, physical touch, OS IME, and assistive-technology checks remain open. |
| 4 · Tooling and delivery | Scaffold, CLI, dev reload, editor, web serving, offline shell, and local playground | Windows builds use distinct library and executable names for debug symbols. Web dev reserves its port before building, and web builds protect unrelated output directories. CI builds the current demo from source. Independent onboarding, license/advisory review, and hosted compiler review remain open. |

## Project roadmap

| Milestone | State and next work |
| --- | --- |
| RP-001 | V00 defines the scene editing, data workspace, telemetry, and startup reference workloads. Engine, Data, and Live telemetry provide the interactive workflows. The first four-way scene comparison is below. Other comparative workloads and real telemetry transport remain open. |
| RP-005 | [Windows native CPU rendering](#windows-cpu-comparison) beat software Canvas 2D for the 2,000-rectangle grid. The [Windows GPU comparison](#windows-desktop-presentation) covers latency and sustained 60 Hz input. Full CPU accounting and maximum sustainable load remain open. |
| RP-002, RP-003, RP-004, and RP-006 | Browser semantics cleanup, context isolation, browser resource accounting, and external-store snapshots have shipped. Real BFCache restoration and broader device checks remain open. |
| RP-007 | Windows and macOS developer-package startup was verified. The current delivery builds from source and produces no app ZIP. Clean-machine and signed distribution checks remain open if binary distribution resumes. |
| **RP-008** | Windows Applications passed nested focus reveal, wheel chaining, and dialog restoration on CPU and Direct3D 12 with UI Automation readback. Headless Edge, Debian 12 X11 under Xvfb, and a macOS Apple Silicon form also passed nested focus reveal and dialog restoration. Disabled groups keep their descendants out of the tab order and expose disabled state to host semantics. In-app typed drag-and-drop with a Rust preview passed macOS CPU and Chrome Wasm CPU replays. Physical Linux desktop, native pointer capture across window boundaries, clipboard, files, mixed DPI, multiple windows, and Wayland remain open. |
| **RP-009** | The macOS Japanese – Romaji checks covered candidate placement, cancel, Japanese commit, and one-step undo. macOS NSAccessibility and Windows UI Automation each verified linked form labels and validation descriptions, modal confinement, and one announcement request per new form message with no duplicate after Escape. Windows and Linux live IME, human screen-reader sessions, and Linux accessibility checks remain open. |
| **RP-010** | The M3 presented through Metal. Windows passed Direct3D 12 submission checks and a Vulkan Engine replay with DXGI desktop timing. Controlled timeout retries and recovery from intentional wgpu device destruction passed on both platforms. Linux GPU validation, driver-induced loss, maximum throughput and physical input timing remain open. |
| RP-011 | Verify browser input and accessibility on desktop and physical Android/iOS, including Safari and Firefox coverage. |

## Next milestone · Reduce interactive frame cost

The [latest Windows measurements](#windows-drag-and-browser-measurements-after-cache-fixes) cover the rebuilt Wasm host, retained memory, first-move costs, desktop latency and sustained 60 Hz input. Chrome CPU frame work fell from 10.38 to 5.89 ms at p95. Native Vulkan showed 399 of 400 scheduled positions but missed the desktop latency target by 6.14 ms. The [V08 protocol](VISION_IMPLEMENTATION.md#next-slice--native-gpu-benchmark) still requires comparable CPU accounting and closer visual parity.

### Prioritized engineering improvements

| Priority | Area | Concrete change | Status / expected impact |
| --- | --- | --- | --- |
| 1 | Desktop presentation | Separate relay, compositor and GPU costs. Repeat the matched comparison on M3 at scale 2 and measure heavier scenes at the same refresh rate. | Windows native p95 was 23.04 ms against a 16.90 ms target. Measure the effect of queue depth separately. |
| 2 | First move | Compare split-layer construction and pointer dispatch under cold and warm interaction. Check startup, cache capacity and the desktop endpoint after each change. | First scene preparation took 73.7 µs median versus 16.1 µs on later moves. Desktop p95 was similar across moves. |
| 3 | V05 responsive scheduling & V06/V07 services | Add budgeted/debounced filter scheduling for the 10,000-record Data workspace and update coalescing for 40–160+ Hz telemetry; unify overlapping `HttpClient`/`ServiceClient` contracts (V06) and implement the optional native background worker / loopback Rust HTTP server path (V07). | **Open:** keeps typing and dragging responsive under heavy data/stream load and unlocks pure-Rust desktop backend workflows. |
| 4 | Platform & assistive-technology gates | Complete Windows/Linux live IME, spoken Narrator and VoiceOver sessions, physical Linux X11/Wayland desktop replays, and Firefox/Safari/mobile browser verification (RP-008, RP-009, RP-011). | **Open:** closes the remaining platform acceptance gates required for V10 release readiness. |
| 5 | UI parity & lean GPU memory | Core UI parity items (button vertical centering, child layout inside `Kind::Button`, stroke-only vector paths & icons, `TextEngine` default family + synthetic bold + `Primitive::StyledText`, `TextAlign::Left`/`Right`, `HoverStyle` + `CanvasEvent::Hover` + cursors, RGBA colors, directional multi-stop & Canvas gradients, slider track/thumb, placeholders, and viewport clear-color sync) have shipped. Remaining work includes GPU backdrop blur, general radial/text gradients, declarative transitions/keyframes, native RTL Flex auto-reversal, reusable sticky headers, and dynamically sized GPU buffers to remove Vello 0.5.1's hardcoded 157 MB floor. | **In progress:** tracked in [Insurance Atlas parity gaps](INSURANCE_ATLAS_PARITY_GAPS.md). |

## V00 reference workloads

The [reference workload specifications](VISION_IMPLEMENTATION.md#v00--define-the-reference-workloads-and-performance-contract) fix the datasets, actions, expected output, target hosts, and performance gates for future comparisons.

| Workload | Current demo and evidence | Next required work |
| --- | --- | --- |
| Scene editing | **Engine** runs the 10,000-shape workflow. The M3 trials cover Metal, Wasm WebGPU and two JavaScript paths at scale 2. Windows covers Vulkan and both JavaScript paths at scale 1. | V08 needs comparable CPU accounting, interleaved Wasm desktop trials and tighter visual parity. V04 extends platform coverage. |
| Data workspace | **Data** provides a keyed 10,000-record virtual table with team filtering, ID lookup, inline editing, and row semantics. V05 adds local save, restore, and retry. Chrome and macOS CPU passed save and restore. Chrome also passed quota failure and retry. | V05 owns filter scheduling and multi-instance conflicts. V08 owns the matching reference and key-to-presentation trials. |
| Live telemetry | **Live telemetry** runs the local 20 Hz feed with a four-channel chart, bounded history, and query, pan, pause, and stop controls. | V05 extends delivery to higher rates. V06 verifies real transport. V08 runs the matched throughput and presentation trials. |
| Open the workspace | **Engine** starts from a fixed scene and runs from source in native and web builds. | V09 instruments presentation of the first usable frame and runs the cold and warm comparisons. |

## Evidence

### Insurance Atlas interaction review, 2026-12-22

On Windows, the release CPU build of 5ba7c94 spent a median 731 ms in Chrome's draw callback during a 30-move map drag. It repainted the province geometry, labels and surrounding dashboard on each move. The updated example retains the map separately from camera motion, transient highlights and radar rings. The CPU renderer reuses static pixels and blurred shadows. Release builds optimize tiny-skia and rustx-engine for speed while retaining the workspace size setting elsewhere. The additional pixel caches trade memory for redraw time. The earlier RAM figures below predate this change.

At 1440 × 900 and scale 1, the final headless Chrome run measured **9.0 ms median** over 30 painted map frames and **24.6 ms median** over 16 painted Recovery slider frames. Each replay sent 30 pointer moves at four horizontal pixels per move, waiting 17 ms after dispatch. Slider values are integral and unchanged steps skip painting. The callback includes software drawing and submission to the browser canvas. It excludes input queueing and display latency. The slider still exceeds a 16.7 ms frame budget in Chrome.

The Windows release replay measured pointer handling through CPU rasterization, excluding window presentation. Map median was 2.69 ms and p95 was 5.20 ms. Slider median was 15.48 ms and p95 was 17.43 ms. Reproduce with `cargo test --release -p insurance-atlas --locked --lib measure_drag_redraws -- --ignored --nocapture`. The native window was also exercised for pan, Ctrl+K and Recovery navigation. The final two-frame Windows CPU smoke run exited successfully. Workspace tests, Rust and contributor formatting checks passed.

Compared the local HTML with the RustX views in Chrome, including desktop and 390 × 800 layouts. Tested the fixed dock, command palette, province selection, slider and nested table scrolling. Atlas now keeps table headings visible and supports all 31 rows. Pixel parity remains open for gradient text, some typography and spacing, glass effects and transition timing. GPU rendering, physical touch devices, IME and screen readers were not verified in this pass.

### Memory footprint reduction and Insurance Atlas parity audit

On 2026-12-21 on Windows, profiling `examples/insurance-atlas` and `examples/lab` revealed ~470–532 MB native RAM and ~967 MB total Chrome RAM under WebGPU caused by three stacked allocations: `vello::util::RenderContext` requesting `wgpu::MemoryHints::Performance`, Vello's `num_init_threads: None` spawning 18 parallel shader compilation threads, and `vello_encoding 0.5.1`'s hardcoded 157 MB `paris-30k` GPU buffer floor (`BufferSizes::new`), compounded by Windows `wgpu` selecting Vulkan (+117 MB vs Direct3D 12) and oversized engine cache limits.

`crates/rustx-engine/src/gpu.rs` and `crates/rustx-web/src/lib.rs` now construct `wgpu` directly with `MemoryHints::MemoryUsage`, single-threaded shader initialization (`num_init_threads = 1`), and Windows Direct3D 12 preference (with `PRIMARY` fallback). Default presentation in `crates/rustx-engine/src/host.rs` and `web/host.js` now uses RustX's `CpuRenderer` (opt-in GPU via `RUSTX_RENDERER=gpu` / `?renderer=gpu`), and cache caps were tightened across `CpuRenderer`, `TextEngine`, and `SceneEngine`.

| Target & renderer | Before | After | Notes |
| --- | ---: | ---: | --- |
| Windows native `insurance-atlas` (default) | 472.0 MB WS / 432.4 MB PM | 63.7 MB WS / 50.2 MB PM | Default switched from Vulkan GPU to `CpuRenderer` |
| Windows native `insurance-atlas` (DX12 GPU) | 531.9 MB WS / 519.7 MB PM | 188.1 MB WS / 182.5 MB PM | `RUSTX_RENDERER=gpu`; remaining ~157 MB is Vello's hardcoded `BufferSizes` |
| Chrome 1440 × 900 (`http://127.0.0.1:3030`) | 967.1 MB total (382.2 MB GPU) | 702.2 MB total (139.7 MB GPU) | Plain `index.html` measured 734.4 MB total (209.9 MB GPU) in the same isolated profile test |

A side-by-side 1440 × 900 visual audit of the HTML reference vs `examples/insurance-atlas` led to implementing the documented core/engine parity fixes (RGBA colors, directional multi-stop and Canvas gradients, `Primitive::StrokePath` / `StyledText`, `TextEngine::set_default_sans_serif` + synthetic bold, `TextAlign::Left`/`Right`, vertical button centering, `Kind::Button` child composition, `HoverStyle` + `CanvasEvent::Hover`/`Leave` + native/web cursors, upgraded RTL `Widget::Slider`, input placeholders, and root clear-color sync). Re-verification on Windows passed all 84 workspace unit tests + doctest, `npm run format:check`, native CPU and Direct3D 12 `RUSTX_SMOKE_FRAMES=2` runs (`63.5 MB WS / 49.9 MB PM` on default CPU), and a fresh 1440 × 900 headless Chrome side-by-side screenshot check. Remaining longer-term visual/GPU items are tracked in [Insurance Atlas parity gaps](INSURANCE_ATLAS_PARITY_GAPS.md).

### Runtime and release checks

The review fixed keyed reference replacement, editing history and composition, input blocking, CPU clipping, service lifetimes, resource checks and WebGPU teardown. The locked offline workspace suite passed 65 unit tests and one documentation test. The loopback stream and socket test passed separately. Rust and contributor formatting passed. A fresh CLI scaffold compiled for Wasm.

The final source builds included the queued-key and resource checks added after timing. The macOS Metal release passed the Engine workflow with four drawable callbacks. Chrome 158.0.8127.108 ran the release bundle `f480c1a2dfd8dd25de025e5bbc1f417183e1e3bd6ae6d2ff143d2d1be587a08a`. WebGPU passed the desktop and narrow Engine workflows, explicit device destruction with CPU recovery, and disposal during initialization. Chrome CPU passed form input, Tab and dialog restoration. Telemetry passed a short narrow replay and the wide simulated-clock replay through sample 1799 with no idle redraws. These are functional checks. The [four-way timing results](#v08-m3-scene-comparison) use the earlier build identified there.
### Windows native interaction and rendering

On Windows 11 26H1 (28000.3501) at 150% scaling, the source-built Applications demo passed Tab and Shift+Tab through Workspace 01–12, Enter selection, independent inner wheel scrolling, idle offset retention, and wheel chaining to the outer region on CPU and Direct3D 12. Posted Win32 key and wheel messages and a foreground Shift+Tab chord drove the replay. UI Automation verified focus and bounds within both scroll regions and the client viewport. Both scroll views now expose names at their keyboard stops. The form exposed stable field names and validation through UI Automation FullDescription, confined accessibility navigation to the review dialog, and restored the focused opener and edited field values after Escape.

A separate Windows UI Automation listener reproduced two validation announcements when Escape restored the form. After enabling live-region deduplication on Windows, the listener recorded one LiveRegionChanged event each for new validation, submission, and reset feedback, with no event for unchanged feedback on Escape. Narrator speech and live IME composition, candidate placement, cancellation, and undo are still open.

The Applications and Engine smoke runs each completed two frames on CPU and two frames on Direct3D 12 using the NVIDIA GeForce RTX 3060 Ti (driver 32.0.16.2147). The smoke output identifies which renderer completed each frame, including any CPU fallback. On the same adapter, a separate native fixture injected a surface timeout and recorded a subsequent Direct3D 12 frame. The fixture then called `wgpu::Device::destroy` and recorded a CPU recovery frame. UI Automation confirmed that the edited value and focus survived, and a Backspace key edited the same field afterward. The injection exercised the host's timeout branch and controlled device-loss recovery. Driver-induced loss, Windows display timing, and the matched browser benchmark remain open.

Headless Edge 158.0.4370.45 on Windows passed the Wasm CPU Applications replay from build `3f309e066c298fbd1217fd755799e8384edc3e50014a3aa312d2250b5b9df6ee` at 960 × 600 and 390 × 620, including the named scroll regions, nested keyboard focus, wheel chaining, dialog restoration, and retained edits. Workspace checks passed with 52 unit tests and one documentation test, and the existing loopback check was ignored. Rust and contributor formatting checks passed. Standalone replay files and logs are in ignored `.rustx/validation/windows-roadmap/`.

### V05 recoverable record edits

The Data workspace loads a versioned snapshot of changed names on first entry. The app owns the save session, so pending writes can finish after route navigation. Writes run one at a time. If edits arrive during a write, the next write includes the latest names. A failed write keeps the applied edits and offers a retry. The storage status confirms when the host has acknowledged a save. Concurrent app instances use the most recent completed snapshot.

The Rust replays cover a rejected storage version, retrying a read, edits submitted during a write, completing a write off-route, retrying a failed write, and restoring two edited records after restart. The virtual table replay also covers session-only editing when the storage capability is unavailable. The release Wasm build `5779c36769ba15240d416ad258e40756b8b108d47614eb34140f96ff1d6a6581` passed quota handling, retry, and restore through the JavaScript service bridge in Node with simulated IndexedDB transactions.

On the M3, headless Chrome 158.0.8127.108 ran the final release bundle above. An injected quota failure exercised the retry path. IndexedDB readback and reopening the workspace confirmed both edited names, including the latest change to record 2. In a separate macOS 27.0.1 CPU window at 960 × 760, scale 2, AppKit input changed record 1. NSAccessibility readback confirmed the save, restoration after process restart and the unchanged name of record 2. Both used isolated storage. Concurrent writers remain untested.

### V03 live telemetry

The route seeds 600 indices and accepts subsequent samples against a monotonic clock using one scoped timer. It retains 600 accepted indices and displays 300 sample positions at a time. Pausing freezes the values and leaves only the session deadline scheduled. Resuming accepts the current index, and the renderer leaves gaps for skipped indices. Query changes reseed history and cancel the outstanding service call so a delayed completion cannot update the new selection.

The Rust replay uses a controllable clock and service completions to verify the 10-second pan, 20-second query switch, rejection of a delayed completion, five-second pause, 60-second stop at index 1799, and chart navigation during the five-second idle interval. It also checks the history bound and service cancellation on unmount.

Headless Chrome 158.0.8127.89 ran the instrumented Wasm CPU build `0a18d132f83966e72e32fde081d0dda8cbc76708fc4ef201ef1501f4645842c5`. At 960 × 760 and scale 1, the replay advanced the browser clock through the V00 checkpoints. The feed resumed from sample 1403 to 1503 and stopped at 1799. The host draw counter stayed at 10 across five simulated idle seconds, and Tab and Enter still reached and activated the chart controls. A shorter wall-clock replay at 390 × 780 and scale 1 passed pan, query selection, pause, resume, and manual stop.

The macOS CPU release demo at 960 × 760 and scale 2 passed a shorter replay with AppKit keyboard events and NSAccessibility readback for pan, query switch, pause, resume, manual stop, and keyboard access to the chart controls after stop. This replay used Apple M3 with macOS 27.0.1 (26A434).

The standalone fixtures and output are in ignored `.rustx/validation/v03-telemetry/`. Real stream transport, a full wall-clock replay, higher sample rates, and the V08 comparative presentation measurements remain open.

### V03 data workspace

The Rust replay filters 10,000 records to 500, finds record 5004 at position 251, and reverses the order while its editor owns focus. The same row and editor IDs, draft, and selected character survive the move to position 250. The replay verifies one saved record, empty results, blank name validation, and Escape rollback. The table mounts at most 32 rows, including overscan and a possible retained focused row.

Headless Chrome 158.0.8127.89 ran the instrumented Wasm CPU build `e103b20036b0c0fee864bbe7421e905a6ee38a6cc5b1834a702c3a0526178269` on Apple M3 with macOS 27.0.1 (26A434). Both viewports at scale 1 passed the workflow, including DOM table and row metadata, keyboard editing and reorder, wheel scrolling, and 20 filter and clear cycles. Each mounted 19 rows at the initial and final checkpoints. The maximum observed was 31 at both sizes.

| Chrome viewport | Live Rust allocations, ready → settled (MiB) | Wasm memory capacity, ready → settled (MiB) |
| --- | ---: | ---: |
| 960 × 760 | 26.63 → 27.44 | 35.88 → 41.50 |
| 390 × 780 | 24.95 → 25.80 | 31.69 → 36.69 |

The measurements compare the first ready frame with the state after the cycles, a saved edit, and a final filter clear. Capacities and live allocations describe the Wasm runtime. A separate macOS CPU run at 960 × 760 and scale 2 verified filtering, ID lookup, focus, draft and selection retention across F2, and saving one record through AppKit keyboard events and NSAccessibility readback. The standalone replays and raw measurements are in ignored `.rustx/validation/v03-data-workspace/`. V04 platform and assistive-technology coverage, V05 recoverable edit state and scheduling, and V08 comparative presentation measurements remain open.

### First 2,000-shape CPU benchmark

The benchmark uses 2,000 opaque 8 × 8 rectangles on a 50 × 40 grid with 12-pixel spacing and a 640 × 512 pixel viewport at scale 1. In a repeating 60-frame sequence, the camera pans in 4-pixel steps and uses 1.25× zoom on frames 12–35. In the second half, 16 selected rectangles alternate between their base positions and a 4-pixel horizontal offset. The RustX paths share one retained scene implementation. The JavaScript reference reuses grouped coordinates and paints rectangles in color batches. Six full-buffer pixel hashes matched across all three paths in every trial.

Apple M3 MacBook Air on AC power, macOS 27.0.1 (26A434), Rust 1.90.0 release profile, and headless Chrome 158.0.8127.38 with the software Canvas 2D path. Each of five interleaved trials per path warmed up for 60 frames and timed 120. The primary metric is pooled p95 CPU frame time. Timed work includes the scripted scene update and rasterization through pixel readiness. Canvas 2D uses a one-pixel read to flush drawing. The benchmark excludes display presentation, browser pixel upload, pointer dispatch, and accessibility work.

| CPU path | Median (ms) | p95 (ms) | Trial p95 range (ms) |
| --- | ---: | ---: | ---: |
| Native RustX | 5.40 | 5.84 | 5.47–6.47 |
| RustX Wasm | 11.70 | 12.00 | 12.00–12.00 |
| JavaScript Canvas 2D | 0.40 | 0.50 | 0.50–0.50 |

Canvas 2D led this workload. GPU comparisons, input-to-visible latency, and sustained presentation cadence remain open. The standalone harness and per-frame timings are in ignored local validation output.

The profiling replay retained the same warm-up, frame sequence, and five trials for each RustX path. The six checkpoint hashes matched the Canvas 2D baseline in every trial. It timed the model update, `Engine::frame` preparation, and `CpuRenderer::draw` separately. Rasterization includes clearing the buffer, clipping, building CPU paths, and filling pixels.

| RustX path | Model p95 (ms) | Preparation p95 (ms) | Rasterization p95 (ms) | Rasterization share of measured time |
| --- | ---: | ---: | ---: | ---: |
| Native | 0.14 | 0.75 | 4.72 | 85.6% |
| Wasm | 0.30 | 1.70 | 10.20 | 86.0% |

The profiled total p95 was 5.59 ms on native and 12.00 ms on Wasm. Each p95 is computed separately. Raw phase samples are in ignored local validation output.

The CPU renderer now fills square-corner, axis-aligned rectangles directly when all device-pixel edges are integral. It uses the same paint and clip mask with antialiasing enabled. Fractional edges, rounded corners, and skewed or rotated rectangles use the general path renderer. A regression check compares translucent, masked rectangles against the general path, including clipping and reflection.

On the same M3 protocol, five new trials matched all original checkpoint hashes. Native overall p95 fell from 5.84 to 3.35 ms and Wasm from 12.00 to 8.50 ms. The Canvas 2D reference remained at 0.50 ms. Separate phase runs measured rasterization p95 at 2.42 ms native and 6.50 ms Wasm, down from 4.72 and 10.20 ms. The benchmark measures CPU frame work through pixel readiness. The release Engine demo passed macOS CPU and Metal startup, and Chrome passed keyboard zoom in Engine and dialog restoration in Applications. Workspace tests passed 41 checks, with the existing loopback check ignored.

The CPU renderer now intersects opaque, pixel-aligned drawing rectangles with a square-corner canvas clip when its edges also sit on device pixels. It retains any ancestor mask and creates the canvas mask on demand for other shapes and clips. A mixed-scene regression compares the resulting pixels with the mask path at scale 2, including overlapping shapes, fractional and rounded edges, translucent paint, and partial ancestor coverage.

On the M3 MacBook Air with macOS 27.0.1 (26A434), Rust 1.90.0, and Chrome 158.0.8127.89, five trials per path before and after the change matched the original six checkpoint hashes. Both builds used the same checkout based on `6b0a111`. The table compares pooled p95 CPU frame time and the rasterization p95 from the separate phase runs.

| CPU path | Frame p95 before (ms) | Frame p95 after (ms) | Rasterization p95 before (ms) | Rasterization p95 after (ms) |
| --- | ---: | ---: | ---: | ---: |
| Native RustX | 3.27 | 1.60 | 2.40 | 0.73 |
| RustX Wasm | 8.30 | 2.70 | 6.60 | 0.90 |
| JavaScript Canvas 2D | 0.50 | 0.50 | | |

After the clip change, preparation p95 was 0.76 ms native and 1.70 ms in Wasm. Canvas 2D still leads this CPU workload. The reproduction commands and raw results are in the ignored `.rustx/validation/rp010-bench/` directory, with this pass in the `clip-before` and `clip-after` logs and JSON files. GPU comparisons, presentation cadence, input-to-visible latency, and Windows and Linux GPU validation remain open.

### Windows CPU comparison

On 2026-12-15, a temporary build of `0ee6fec` used Rust 1.90.0 release and headless Chrome 158.0.8127.108 with GPU acceleration disabled on a Core i7-12700K running Windows on the Balanced power plan. The reconstructed 2,000-rectangle test used the grid and viewport above, horizontal camera offset `4 × (frame % 12)`, and a 4-pixel shift on IDs 501–516 on odd frames in the second half. All 60 full-buffer RGBA hashes matched in each of five alternating-order trials. Each path timed 120 frames per trial after warm-up.

| CPU path | Median (ms) | Pooled p95 (ms) | Trial p95 range (ms) |
| --- | ---: | ---: | ---: |
| Native RustX | 1.80 | 2.30 | 1.91–4.05 |
| JavaScript Canvas 2D | 0.40 | 0.60 | 0.50–0.90 |

Native timing includes scene changes, engine preparation and CPU drawing. JavaScript used color batches and a one-pixel readback. A separate windowless native Engine replay at 960 × 760, scale 1, measured 400 drag updates over 100 fresh mounts. Pointer dispatch through CPU drawing took 4.74 ms median and 5.80 ms p95. Object 12 reached (684, 16) on every replay. The full demo still needs matching browser trials on Windows. Neither test measures display latency, GPU performance or startup.

**Native renderer rewrite.** The Windows software host now prepares layout and hit testing without encoding a Vello scene. Opaque pixel-aligned rectangles with square corners and no mask use clipped row fills. Dense spatial queries can scan in paint order. Both backends borrow layout descendants during synchronization. GPU encoding sends rounded rectangles directly to Vello and reuses the destination scene at scale 1.

The final comparison rotated the original release, the rewrite, Chrome and a separate Vello preparation probe over five rounds on the same machine. Each path timed 600 grid frames. All 60 full-buffer hashes agreed across paths in each round. The original build was remeasured alongside the rewrite, so its timing differs from the initial run above.

| Workload and path | Median (ms) | Pooled p95 (ms) | Trial p95 range (ms) |
| --- | ---: | ---: | ---: |
| Grid · original native CPU | 1.803 | 1.963 | 1.952–1.976 |
| Grid · rewritten native CPU | 0.216 | 0.252 | 0.229–0.292 |
| Grid · JavaScript Canvas 2D | 0.40 | 0.60 | 0.50–0.60 |
| Engine drag · original native CPU | 4.750 | 5.426 | 5.297–5.494 |
| Engine drag · rewritten native CPU | 3.576 | 3.990 | 3.792–4.112 |

Native grid p95 was 42% of JavaScript p95. Four of five paired rounds met the half-time target. The drag replay used the same 100 fresh mounts per build and 400 moves as above. The initial board and four moves produced identical framebuffer hashes across native builds during each warm-up. In the separate scale 1 probe, drag input through Vello scene preparation fell from 2.250 to 1.345 ms p95. This excludes GPU submission and presentation.

The Windows Engine release completed two CPU and two GPU smoke frames. Workspace tests passed 68 unit checks and one documentation check with the loopback test ignored. Full Engine JavaScript comparisons, sustained presentation and input latency on Windows remain open.

### Incremental content updates

On 2026-12-15 the Engine replay compared `8f81f80` plus the timing probe against the same probe with incremental content updates. Windows build 28000, Core i5-12400, Rust 1.90.0 release, 960 × 760 at scale 1. Each of four runs per build warmed up once and then mounted 50 fresh 10,000-shape scenes. All baseline runs preceded the changed runs. Each sample starts before Rust pointer dispatch and ends after Vello scene preparation. The probe checks the final object 12 coordinates after each four-move drag.

| Move | Samples per run | Baseline p95 range | Incremental p95 range | Median of run p95s |
| --- | ---: | ---: | ---: | ---: |
| First | 50 | 1.004–1.219 ms | 0.458–0.552 ms | 1.123 → 0.505 ms |
| Subsequent | 150 | 0.807–1.021 ms | 0.402–0.418 ms | 0.967 → 0.412 ms |

Run `cargo test --release -p rustx-lab --lib --locked scene_workspace_drag_cost -- --ignored --nocapture`. This windowless probe excludes host dispatch, accessibility projection, GPU submission and execution, and presentation. It cannot establish a JavaScript comparison or a desktop latency improvement.

The paired layout replay checked all four moves against a full rebuild. Bounds, text, camera, selected shape transform and focus matched. Each move changed one text context. Canvas-only changes reuse geometry. The engine still visits retained snapshots and builds the scene. Structural, style, editing and viewport changes can require a full layout. Browser and native host performance remain to be measured with this revision.

The source-built Windows debug Engine demo reported two GPU frames and exited successfully with `RUSTX_SMOKE_FRAMES=2`. This checks startup only. The lab passed `cargo check` for `wasm32-unknown-unknown`. Browser execution was not tested in this run.

### Retained snapshots and indexed updates

The next 2026-12-15 comparison used the same Windows i5-12400 host and release configuration as the incremental content probe. Its baseline already included incremental content updates. Six rounds alternated which build ran first. Each probe warmed up once per run and measured 50 first and 150 later moves. The second probe also constructs and drops a complete AccessKit tree update after each scene, including the untimed pointer-down frame.

| Timed work | Move | Baseline p95 range | Indexed p95 range | Median of run p95s |
| --- | --- | ---: | ---: | ---: |
| Pointer dispatch through scene preparation | First | 0.471–0.595 ms | 0.429–0.837 ms | 0.556 → 0.476 ms |
| Same | Later | 0.406–0.546 ms | 0.343–0.647 ms | 0.471 → 0.408 ms |
| Including AccessKit projection | First | 1.105–1.461 ms | 0.542–0.905 ms | 1.271 → 0.765 ms |
| Including AccessKit projection | Later | 0.947–1.242 ms | 0.603–0.812 ms | 1.156 → 0.651 ms |

With projection included, every indexed run had lower p95 than every baseline run. The scene-only ranges overlap and the indexed build had the slowest single run. Reproduce both probes with `cargo test --release -p rustx-lab --lib --locked scene_workspace -- --ignored --nocapture --test-threads=1`. The timing excludes platform accessibility delivery, GPU submission, presentation and physical input. The builds ran without a window. A separate Windows debug startup completed two GPU frames. Neither comparison establishes a lead over JavaScript.

Read-only consumers share a committed snapshot. When no reader holds it, content commits can patch the same allocation. Older readers retain their original view. Layout indexes its own paths after flattening and overlay placement. Tests cover editor changes and removal, inline labels, z-order, detached overlays, and all four drag positions against full layout. The indexes and cached snapshot consume additional memory. Measure memory, startup, structural changes and sustained desktop latency separately. Semantic projection still builds the full output tree.

The workspace passed 76 tests with three ignored, including the two timing probes run separately above. Rust and contributor formatting checks passed. The release web build `b10236b852fd9cdd21d0c97b703389d125d5e2323f2d1b1e2f8cb2d9d5ab6695` served its manifest and both Wasm URLs over loopback with the expected byte counts. No browser was connected for the interactive replay. Verify focus order and editing in a browser before making browser behavior or speed claims.

### Incremental projection and browser sync

On 2026-12-20 (`Windows 10 build 19045`, `12th Gen Intel Core i7-12700K`, Rust 1.90.0 release, 960 × 760 scale 1), the engine, native accessibility, and browser sync paths were updated as follows:

- `Engine::prepare_frame` tracks a per-frame `FrameDelta` (changed nodes and rects), skips zero-delta scroll translation and `collect_scroll` on incremental content commits, and updates editor viewports through `LayoutEngine::editor_paths`. `SceneEngine::walk` checks cached `PaintKey` entries without cloning `Style` or leaf text on cache hits.
- `accessibility::project` reads directly from `shared_snapshot()` instead of allocating an intermediate `SemanticNode` tree, and `NativeAccessibility` uses a retained `AccessibilityProjector` that emits minimal incremental `TreeUpdate` patches on content-only frames (including dependent `labelled_by`/`described_by` controls and live-region state) while falling back to full projection on structural, modal, scroll, or scale changes.
- `WebApp::frame` uses `Engine::cpu_frame` so browser software mode does not encode an unused Vello GPU scene. `WebApp::semantics_sync` replaces per-frame `inspect() + semantics()` calls in `web/host.js` with a compact payload and incremental content patches (returning an empty string on no-op repaints), and `web/semantics.js` diffs DOM attributes, styles, and child order against per-element cached values.

Five quiet release rounds ran `cargo test --release -p rustx-lab --lib --locked scene_workspace -- --ignored --nocapture --test-threads=1` (50 first moves and 150 later moves per round; 200 drag moves per round for web sync). Before these changes, a single baseline run on the same host measured `scene_workspace_drag_cost` at `206.1 / 227.6 µs` (first median / p95) and `167.8 / 189.3 µs` (later), and `scene_workspace_projection_cost` at `351.2 / 390.1 µs` (first) and `313.0 / 423.6 µs` (later).

| Probe | Move / path | Median range across 5 runs | p95 range across 5 runs | Payload / notes |
| --- | --- | ---: | ---: | --- |
| `scene_workspace_drag_cost` | First | 199.7–204.0 µs | 226.5–303.3 µs | Pointer dispatch through Vello scene preparation |
| Same | Later | 162.0–164.7 µs | 173.0–252.6 µs | Same |
| `scene_workspace_projection_cost` | First | 295.4–306.1 µs | 311.4–364.1 µs | Zero-copy full `accessibility::project` |
| Same | Later | 255.0–262.3 µs | 277.7–301.4 µs | Same |
| `scene_workspace_incremental_projection_cost` | First | 232.3–237.4 µs | 254.7–383.6 µs | Retained `AccessibilityProjector` incremental path |
| Same | Later | 179.0–182.8 µs | 193.4–215.7 µs | Adds ~15–19 µs median over drag-only preparation |
| `scene_workspace_web_sync_cost` | Legacy `inspect() + semantics()` | 1.431–1.461 ms | 1.591–1.673 ms | 237,108 bytes per drag move |
| Same | Incremental `semantics_sync()` | 4.1–4.7 µs | 6.2–7.8 µs | 222 bytes per drag move (1 changed node) |

These probes are windowless and exclude platform accessibility delivery, GPU execution, display presentation, and browser DOM execution. The source-built Windows release `rustx-lab` binary passed two CPU frames and two GPU frames with `RUSTX_SMOKE_FRAMES=2` on both `RUSTX_DEMO=engine` and `RUSTX_DEMO=applications`. Workspace checks passed 80 unit tests and one documentation test (with the loopback TCP test and four release timing probes ignored). `cargo fmt --all -- --check`, `npm run format:check`, a fresh `rustx-cli` build, and a Node ESM check of `SemanticProjection.syncCompact` (full sync, incremental update without touching unchanged elements, and modal `inert` tab confinement) passed. Because `wasm32-unknown-unknown` and `wasm-bindgen-cli` were not installed in this environment, the Wasm bundle was not rebuilt or replayed in a live browser; rebuild the Wasm bundle and verify browser focus, editing, drag, and M3/Windows desktop timing before claiming browser speed improvements.

### Split GPU canvas cache, HiDPI encoding, and layout short-circuit

On 2026-12-21 (`Windows 10 build 19045`, `12th Gen Intel Core i7-12700K`, Rust 1.90.0 release, 960 × 760), the next performance slice landed:

- `CanvasScene` tracks scene lineage (`identity()`) and single-shape translation streaks (`single_changed_since()`). `SceneEngine` caches canvas drawings in canvas-local coordinates as either a whole `Scene` or a split `(before, after)` pair around an actively translated shape index so subsequent drag moves skip `CanvasScene::visible()` and encode only the moved shape.
- `SceneEngine::build_into_scaled` encodes directly into `Engine.scene` at arbitrary `scale` (eliminating per-frame temporary `Scene` allocation and `append` at `scale != 1.0`). `Gpu::new` configures `desired_maximum_frame_latency = 1` on the native `wgpu` surface.
- `LayoutEngine::measure` records per-node measure constraints/results and `LayoutEngine::update_content` skips full Taffy `measure` and `refresh_rects` when updated text leaves measure to identical dimensions (still running full relayout whenever wrapping or size changes).
- `crates/rustx-web` and `examples/lab` export `pixels_ptr()` and `pixels_len()`, and `web/host.js` constructs `ImageData` directly over a `Uint8ClampedArray` view into Wasm linear memory for browser CPU uploads (retaining `pixels()` as a fallback).

Five quiet release rounds ran `cargo test --release -p rustx-lab --lib --locked scene_workspace -- --ignored --nocapture --test-threads=1` (50 first moves and 150 later moves per round):

| Probe | Move / scale | Median range across 5 runs | p95 range across 5 runs | Notes |
| --- | --- | ---: | ---: | --- |
| `scene_workspace_drag_cost` | First (scale 1) | 196.9–212.0 µs | 214.3–274.3 µs | Builds split canvas cache on move 1 |
| Same | Later (scale 1) | 110.1–121.5 µs | 142.6–165.9 µs | Down from `162.0–164.7 µs` median before this slice |
| `scene_workspace_hidpi_drag_cost` | First (scale 2) | 194.3–199.0 µs | 215.3–339.2 µs | Direct scaled encoding without temporary `Scene` |
| Same | Later (scale 2) | 108.9–114.7 µs | 137.4–152.2 µs | Matches scale 1 drag preparation cost |
| `scene_workspace_incremental_projection_cost` | First (scale 1) | 226.6–234.2 µs | 244.8–364.3 µs | Pointer dispatch + layout + Vello + `AccessibilityProjector` |
| Same | Later (scale 1) | 126.4–129.2 µs | 149.1–175.9 µs | Down from `179.0–182.8 µs` prior slice (`313.0 µs` original baseline) |
| `scene_workspace_projection_cost` | First / Later (scale 1) | 296.8–303.4 / 207.7–211.5 µs | 331.0–371.1 / 238.1–280.0 µs | Full `accessibility::project` |
| `scene_workspace_web_sync_cost` | Legacy / Incremental | 1.459–1.499 ms / 4.2–4.5 µs | 1.648–1.852 ms / 6.7–8.3 µs | `237,108 B` vs `222 B` |

The source-built Windows release `rustx-lab` binary passed two CPU frames and two GPU frames (`RUSTX_SMOKE_FRAMES=2`) on both `RUSTX_DEMO=engine` and `RUSTX_DEMO=applications` with `desired_maximum_frame_latency = 1`. Workspace tests passed 83 unit checks and one documentation test (with the loopback TCP check and five timing probes ignored). `cargo fmt --all -- --check`, `npm run format:check`, and a fresh `rustx-cli` build passed. Live browser Wasm replay (including `pixels_ptr`/`pixels_len` upload and `semantics_sync()`), desktop presentation latency timing (DXGI / Metal), and sustained throughput remain open until Wasm tooling and desktop presentation harnesses are run.

### Windows drag and browser measurements after cache fixes

On 2026-12-21 the working tree based on `9a55345` fixed two correctness problems. Editing an older canvas snapshot starts an independent revision history so a sibling edit cannot reuse stale layers. An idle frame leaves the last committed geometry and content changes available to delayed accessibility and web readers. Tests compare forked, restored and repeatedly moved scenes with fresh Vello encodings at scales 1 and 2, including transforms. Web and AccessKit regressions poll an idle frame before reading an update.

The measurements below used Rust 1.90.0 release, Windows 10 build 19045, Balanced power, Core i7-12700K, Intel UHD Graphics 770 (driver 101.7088), a 1920 × 1080 desktop at 60 Hz and a 960 × 760 client at scale 1. Chrome 159.0.8154.110 ran in separate benchmark profiles. The Engine workload has 10,000 objects.

#### Chrome CPU frame breakdown

The release Wasm bundle with devtools enabled was `915d2c14e16c20bc2e72806cb7d142dc58d15bd097540770e0f0db43355fa277`. A temporary host timed the same Wasm CPU renderer with two combinations of host features. The comparison path uses `pixels()` and `inspect() + semantics()` with the current DOM projector. The other path uses a view of Wasm memory and `semantics_sync()`. Five paired rounds alternated the starting path. Each fresh mount warmed up for eight moves and measured 80 updates cycling through the four drag positions, one per animation frame.

| Phase | Copy and full sync median / pooled p95 (ms) | Direct view and incremental sync median / pooled p95 (ms) |
| --- | ---: | ---: |
| Wasm frame including rasterization | 4.880 / 5.635 | 4.825 / 5.700 |
| Pixel access through return from putImageData | 2.045 / 2.255 | 0.115 / 0.170 |
| Semantic export, JSON decoding and DOM update | 2.610 / 2.870 | 0.070 / 0.090 |
| Combined frame work | 9.545 / 10.375 | 5.000 / 5.890 |

Combined trial p95 ranges were 10.160–10.665 and 5.540–7.815 ms. All 400 direct uploads used a typed array backed by Wasm memory. The browser may still copy internally. The host counted 237,473–237,480 versus 221–222 UTF-8 bytes after timing. Final Wasm memory capacities were 70,713,344 and 66,387,968 bytes respectively. These are linear memory capacities. The timing starts just before the Wasm frame call and ends after DOM synchronization, excluding input, waiting for animation frames and display presentation.

The CPU trials checked Object ID entry, focus, selection at each move, the final board pixel `#f2ab70`, keyboard editing, palette opening, Escape and focus restoration. An additional 80-move Wasm WebGPU replay passed the same interaction checks without CPU fallback. Pixel readback in this phase used only CPU mode.

#### First move and cache memory

Run `cargo test --release -p rustx-lab --lib --locked scene_workspace -- --ignored --nocapture --test-threads=1`. The uninstrumented windowless probe measured 201.6 / 222.9 µs median / p95 on the first move and 114.1 / 152.5 µs on later moves. With retained AccessKit projection the figures were 229.3 / 245.3 and 128.6 / 150.5 µs.

The separate `scene_workspace_drag_profile` diagnostics run measured 50 first and 150 later moves after one warm-up. First / later medians in µs were 68.4 / 38.2 for pointer dispatch, 6.0 / 4.2 for reactive updates, 57.5 / 54.4 for layout and 73.7 / 16.1 for scene preparation. Diagnostics add overhead. The largest difference was in scene preparation, where the first edit builds the split layers.

A temporary release probe timed just `paint_canvas_drawing`. Building the split layers took 55.2 µs median versus 1.2 µs to reuse them. The canvas encoding buffers grew from 22,560 to 22,992 bytes. A separate control moved the pointer to the drag origin before pointer-down. This moved the hover transition outside the timed interval. First / later pointer dispatch fell from 62.2 / 36.1 µs to 34.6 / 35.2 µs, while canvas work stayed at 55.7 / 1.3 µs. A real user may already be hovering when the drag starts.

One mount cycled through the four positions for 3,600 moves. The retained UI and canvas caches held 53 entries. Counted capacity rose from 87,173 bytes before motion to 87,605 on move one and 87,618 at both 600 and 3,600 moves. Peak capacity was 87,618 bytes. This counts Vello encoding buffers and cached text capacity, excluding map overhead, shared assets, the destination scene, platform trees and GPU memory.

#### Windows desktop presentation

The [earlier Windows protocol](#v08-windows-scene-comparison) supplied the local input relay, JavaScript references and desktop observer. Five rounds rotated the starting path. Each trial warmed up once and measured 20 fresh mounts with four moves at 16.67 ms intervals. QueryPerformanceCounter timestamps precede relay delivery. The endpoint is the first matching DXGI desktop timestamp for the shape edges in an 84 × 66 board patch. Only matched positions contribute latency. The observer counts extra refreshes between adjacent matched positions. Native used Vulkan AutoVsync with requested maximum frame latency 1. Chrome WebGPU reported a non-fallback Intel gen-12lp adapter.

| Path | Median / pooled p95 (ms) | Trial p95 range (ms) | First / later p95 (ms) | Positions seen / sent | Skipped refreshes / adjacent intervals |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native Vulkan | 15.71 / 23.04 | 22.07–25.67 | 22.82 / 23.04 | 399/400 | 2/298 |
| JavaScript Canvas 2D | 13.36 / 22.53 | 19.66–36.86 | 22.53 / 22.73 | 380/400 | 7/278 |
| JavaScript WebGPU | 13.23 / 34.66 | 20.36–37.88 | 34.66 / 34.75 | 387/400 | 2/286 |

All 100 timed drags per path ended with the expected board pixel and passed the interaction checks. Two trials in round four lost the board signal for multiple mounts, one native and one JavaScript WebGPU. Both were repeated in full. Excluding drags with a sender spacing error over 1 ms or accumulated capture frames gave p95 values of 22.98, 22.53 and 34.66 ms in table order.

The native p95 exceeded the 16.90 ms latency target by 6.14 ms. Trial ranges overlap. The native elapsed time for handling and redraw through accessibility was 2.72 / 4.78 ms median / p95 on the first move and 1.62 / 2.81 ms on later moves. This first-move penalty did not appear at the desktop p95 endpoint. JavaScript measures a narrower event-handler interval and implements a subset of surrounding controls. Comparable total CPU accounting, full visual parity, physical input and panel latency remain open.

A separate five-trial Chrome Wasm WebGPU replay used the same Windows relay, input cadence, mount count and DXGI endpoint. It also checked object lookup, keyboard editing, zoom, palette filtering, reset and focus restoration. All 100 final pixels matched. The observer saw 386/400 moves with two skipped refreshes across 285 adjacent intervals. Median / pooled p95 was 15.18 / 36.52 ms, with trial p95 values from 22.74 to 38.32 ms. These trials ran after the three-way comparison, so the interleaved Wasm comparison remains open.

#### Sustained drag at 60 Hz

Five additional rounds rotated the same three paths. After a four-move warm-up on a separate mount, one continuous drag cycled through the four positions 150 times in ten seconds. The controller sent 600 moves per trial. DXGI counted transitions between distinct recognizable board positions, allowing the last update to settle. The native host logged 2,989 redraws with pending movement. Both JavaScript paths handled all 3,000 events. Every trial passed the final pixel and interaction checks.

| Path | Observed transitions by trial | Total / 3,000 | Observed transitions per second |
| --- | --- | ---: | ---: |
| Native Vulkan | 596, 598, 599, 600, 595 | 2,988 | 59.76 |
| JavaScript Canvas 2D | 596, 598, 596, 598, 595 | 2,983 | 59.66 |
| JavaScript WebGPU | 591, 598, 598, 595, 246 | 2,628 | 52.56 |

Repeated positions prevent unique per-input latency attribution in the sustained runs. Missing transitions can reflect coalescing, capture gaps or lost board visibility. The fifth JavaScript WebGPU run had only 246 observed transitions despite 600 handlers and a correct final pixel. Its cause is unresolved. A separate repeat showed 591 transitions. The table retains the original run. This fixed-load replay does not establish a maximum sustainable rate or a native throughput advantage.

### V08 Windows scene comparison

On 2026-12-15 the optimized Engine showed 398 of 400 scheduled drag positions. Pooled p95 latency improved by 9% over the previous native build. JavaScript WebGPU had the lowest pooled p95 and Canvas 2D the lowest median. Trial ranges overlap. The native latency target was 18.39 ms, 7.00 ms below the recorded 25.39 ms. Sustained throughput was not measured.

| Implementation | Median / pooled p95 to desktop (ms) | Trial p95 range (ms) | Positions seen / sent | Skipped refreshes / adjacent measured intervals |
| --- | ---: | ---: | ---: | ---: |
| Native Vulkan before input changes | 17.80 / 27.89 | 25.70–28.93 | 400/400 | 0/300 |
| Native Vulkan after input changes | 16.81 / 25.39 | 23.12–26.11 | 398/400 | 2/298 |
| JavaScript Canvas 2D | 14.49 / 35.44 | 22.39–37.39 | 381/400 | 7/277 |
| JavaScript WebGPU | 15.35 / 24.52 | 22.80–37.69 | 389/400 | 0/289 |

**Setup.** Windows 10 22H2 build 19045.6466, Balanced power, Core i7-12700K, Intel UHD 770, driver 101.7088, 1920 × 1080 at 60 Hz. Both Rust 1.90 release builds used Vulkan AutoVsync. Both came from the working tree based on `0ee6fec` with the renderer rewrite above. The second also included the event and accessibility changes below. Headed Chrome 158.0.8127.108 reported Intel gen-12lp and a non-fallback WebGPU adapter. Canvas 2D used default acceleration settings. Hardware rasterization of individual Canvas calls was not verified.

Five rounds rotated the starting implementation. Each trial used one warm-up and 20 fresh mounts with a 10,000-shape scene, 960 × 760 client area, scale 1, and an 856 × 320 board at (52, 440). Only the four moves of object 12 were timed. The apps checked lookup, drag, keyboard edit, pan, zoom, palette reset and focus restoration. The JavaScript references used positioned HTML controls with grid culling and either a reused rounded path or instanced WebGPU rectangles. They implement the timed interaction and a subset of the surrounding app. RustX ran the Engine route, Rust layout and text, and native accessibility projection. The harness and logs stayed outside the checkout.

**Clock and validation.** A controller timestamped each move with QueryPerformanceCounter before forwarding it through the same local pipe and WebSocket relay. Native used a winit event-loop wake and Rust pointer dispatch. Chrome dispatched a synthetic pointer event and drew directly in the handler. The endpoint was the first DXGI Desktop Duplication LastPresentTime with the matching shape edges in an 84 × 66 board patch. This includes relay and compositor time and excludes physical mouse and panel latency. The final pixel at (75, 60) was `#f2ab70` in all 400 timed drags. Separate validation found zero wrong colors in 5,664 interior samples per path across the initial and four moved positions in a complete replay. Edges, full-window pixels and other controls still need parity checks.

One WebGPU trial lost the board signal and one native trial lost the signal and failed the final selection check. Both were repeated in full. Unobserved positions are excluded from latency. Skips count extra refresh intervals between consecutive matched steps, rounded to the nearest refresh. Missing positions can reflect coalescing or observer gaps. Median sender spacing was 16.67 ms on all paths, with some scheduling stalls. Excluding drags with a spacing error above 1 ms or accumulated capture frames gave p95 values of 27.97, 25.39, 35.89 and 24.52 ms respectively in table order.

**Native work.** Dispatch now clones only the target's ancestry, resolves coordinates on demand and checks modal confinement against live mounts. The host submits graphics before projecting accessibility and shares the activation snapshot until a client requests a copy. Pointer handling p95 fell from 2.30 to 1.02 ms. Summed elapsed time for handling and redraw, including submission and accessibility, fell from 8.86 to 8.48 ms p95. The first move still cost 9.18 ms p95 versus 5.17 ms for later moves. Chrome handler p95 was 0.60 ms for Canvas 2D and 0.90 ms for WebGPU, excluding deferred work. These are different timing boundaries. Browser and native GPU execution, comparable total CPU work, human assistive-technology checks and a Windows Wasm replay remain open.

### V08 M3 scene comparison

**Result.** JavaScript led the measured browser work. RustX Metal had the fewest gaps between consecutive presentations, with two missed refreshes across 300 intervals. These runs do not establish an end-to-end native speed advantage.

The 2026-12-13 run used an Apple M3 MacBook Air, macOS 27.0.1 (26A434), the built-in 60 Hz display, battery power from 91% to 89%, and headed Chrome 158.0.8127.108. Chrome reported ANGLE Metal on the M3 with hardware Canvas 2D and WebGPU enabled. The harness checked the requested surface context at each mount. An untimed Canvas 2D trace showed GPU raster and Skia GPU output. The browser does not expose a per-operation hardware guarantee. No timed CPU fallback was identified. The release builds used Rust 1.90.0, checkout `a29bd1d` with the scene and lifecycle fixes, before the final queued-key and service resource checks. The Wasm bundle was `47d41d133088e148d377801892377c7d9da1fbba95fb33347067757d4fad768c`. Native instrumentation was confined to a temporary source copy.

All four paths used 960 × 760 logical pixels at scale 2 (1920 × 1520). Five rounds rotated the starting path. Each trial warmed up once, then mounted 20 fresh instances with local data and warm system caches. The four moves of object 12 were scheduled 16.67 ms apart using app-local AppKit events or Chrome DevTools input. Median delivered spacing was 16.68–16.70 ms. Only the drag was timed. JavaScript used HTML controls positioned for the visible Engine workspace and a board canvas with grid culling and either a reused rounded path or instanced WebGPU rectangles. RustX also maintained the full Engine route, Rust layout, text and semantic projections. The reference does less work outside the visible workspace.

| Path | CPU proxy median / pooled p95 (ms) | Trial p95 range (ms) | Presentation latency median / pooled p95 (ms) | Trial p95 range (ms) | Matched inputs | Missed refreshes / measured intervals |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Native Metal | 4.715 / 9.808 | 9.076–10.416 | 39.507 / 45.538 | 44.200–49.335 | 400/400 | 2/300 |
| RustX Wasm WebGPU | 6.577 / 7.190 | 7.088–7.237 | 48.095 / 49.063 | 48.998–49.286 | 396/400 | 100/297 |
| JavaScript Canvas 2D | 0.548 / 0.766 | 0.662–0.805 | 30.742 / 46.731 | 31.590–47.337 | 400/400 | 32/300 |
| JavaScript WebGPU | 0.587 / 0.804 | 0.743–0.883 | 30.857 / 32.712 | 31.700–46.228 | 398/400 | 9/298 |

- Native CPU time sums engine preparation including accessibility and Vello encoding through queue submission. The separate p95 values were 7.053 and 2.738 ms. Redraw wall time including acquisition and present reached 10.111 ms p95. The span between the earliest observed Metal command-buffer start and latest end was 5.579 ms median and 6.756 ms p95 (trial p95 6.304–7.034 ms). It can include gaps and overlaps CPU work.
- Browser CPU time sums the pointer handler and associated animation callback, including RustX semantic synchronization. These elapsed times omit deferred raster, GPU and compositor costs. JavaScript WebGPU had 399 matched callback samples, all other paths had 400. Browser GPU execution time was unavailable. Post-replay JS heap medians were 18.37 MB for Wasm, 16.02 MB for Canvas 2D and 13.04 MB for JS WebGPU. These exclude Wasm linear and GPU memory. Separate native runs peaked at 135–140 MB resident.
- Native latency starts at AppKit dispatch and ends at Metal drawable presentation. Browser latency spans Chromium's mouse-drag EventLatency through matching swap presentation feedback after the draw. Unmatched samples were excluded. These endpoints differ across hosts. Every matched latency exceeded one refresh. Misses count skipped 60 Hz intervals between successive matched updates in the same drag, rounding spacing to the nearest refresh and excluding idle time. Browser feedback shared a timestamp on 1, 4 and 5 adjacent pairs respectively. A shared timestamp cannot prove two distinct visible frames.
- Against the fastest JavaScript p95 per metric, the web CPU proxy exceeded the 0.866 ms budget by 6.324 ms and presentation exceeded 34.348 ms by 14.715 ms. The nominal native thresholds were 0.383 and 24.534 ms, about 9.425 and 21.004 ms below the recorded values. Native input handling is outside its CPU proxy. Full CPU accounting and a common latency start are required to score native acceptance. The JavaScript CPU ranges overlap, so the ordering of those two references is inconclusive.

**Validation and limits.** Untimed checks covered lookup, drag to (684, 16), keyboard edit, pan and zoom, palette reset and Escape. The native pre-blit pixel and all three browser outputs at board-local (75, 60) matched `#f2ab70` after the drag. At the four browser checkpoints, all 7,119,535 flat-interior comparisons at scale 2 and 509,052 at 390 × 780 scale 1 matched. The comparison excluded 16 logical pixels at the board perimeter and required each flat pixel to match its eight neighbors in each output. Up to 0.79% and 2.58% of all interior samples respectively differed. Full chrome, clipping and antialiasing parity remain open.

One incomplete Wasm trial timed out checking the drag and was repeated in full. An initial narrow keyboard reset timed out and passed with extra frame waits. Two native runs missed the palette focus check 65 ms after opening. Their verified drag measurements remain included. Three extra replays with 125 ms between keyboard checks passed. This leaves a focus timing risk. No physical input, screen reader, desktop scale 1, sustained throughput, Windows or Linux result is inferred.

**Scene update cost.** A separate release microbenchmark replayed 400 translations on the prebuilt 10,000-shape grid. Sharing unchanged pages and indexing by ID reduced median / p95 translation time from 780.875 / 796.584 µs to 1.042 / 1.125 µs. It excludes snapshot disposal, layout, rendering and presentation. Crossing a spatial cell boundary can still copy the bucket map.

**Browser profile.** A separate diagnostic replay on bundle `8180db1e494ecb6f87c4642257711aa21273aa92b6d8f2276a84a46e0a0151e4` recorded 40 updates after warm-up. The Wasm frame call took 2.3 / 2.6 ms median / p95. Within it, reactive work reached 0.2 ms p95, layout 1.7 ms and scene preparation 0.4 ms. Recorded text measurement within layout reached 0.2 ms p95. Layout currently clones snapshots when constructing boxes. The diagnostic timer includes that work without isolating its cost.

Browser synchronization took 4.2 / 4.4 ms median / p95. Inspection and JSON decoding took 1.9 / 2.0 ms, semantic export and decoding 1.0 / 1.2 ms, and DOM synchronization 1.2 / 1.4 ms. Percentiles are independent. This makes the complete per-frame inspection export a good first candidate for reducing work. Keep the Rust layout, logical tab order and accessibility tree authoritative.

**Recovery.** In separate replays, intentional device destruction after moving object 12 triggered CPU recovery on macOS and Chrome. Both retained the selection, board focus and expected fill pixel, and accepted the subsequent keyboard edit. Chrome also rejected a delayed WebGPU initialization after disposal without a page exception. This tests explicit device destruction. Driver-induced loss remains open.

### V08 interactive scene probe

The independent JavaScript reference draws the V00 10,000-shape board with software Canvas 2D, culls by the visible grid range, and keeps paint order when an object moves. Plain HTML controls implement lookup, keyboard edits, pan, zoom, and a focus-confined command palette. In headless Chrome 158.0.8127.89, both the reference and the source-built RustX Wasm CPU demo passed the workflow at 960 × 760 and 390 × 780, scale 1. Across lookup, drag, zoom, and reset, every one of the 1,088,778 flat-interior pixel comparisons matched. A flat pixel matches its eight neighbors in each output. Excluding the 16-pixel board perimeter, 1.18–2.22% of all compared samples differed at edges. The reference paints the drawing board and uses HTML for the controls. The complete Engine route has additional visible content and a different layout.

On the same Apple M3 and macOS 27.0.1 (26A434), a timing probe delivered the four drag updates roughly 350 ms apart at 960 × 760, scale 2. Headed Chrome traced each drag to its corresponding compositor presentation feedback. The native probe tagged AppKit dispatch and recorded each Metal drawable's `presentedTime`. Browser callback duration includes the work performed by that page's animation callback. For RustX that includes engine work, CPU rasterization, canvas upload, and semantics synchronization.

| Probe path | Browser animation callback (ms) | Input to presentation endpoint (ms) |
| --- | ---: | ---: |
| RustX Wasm CPU | 36.2–62.4 | 76.3–102.6 to Chromium feedback |
| JavaScript Canvas 2D board | 0.13–0.46 | 27.7–39.4 to Chromium feedback |
| Native RustX Metal |  | 47.1–48.4 from AppKit dispatch to Metal presentation |

These are ranges over four isolated updates per path. Browser feedback starts at Chromium's input timestamp and the native sample starts at AppKit dispatch. The later [M3 comparison](#v08-m3-scene-comparison) uses a matched board viewport and 60 Hz input. The trace also shows RustX's browser pointer handlers taking 1.8–6.0 ms in this probe. Split the animation callback into engine preparation, CPU rasterization, upload, and semantic projection before choosing an optimization. The source-built RustX Wasm bundle was `5954e5e4a5a960737f15a2b0ecc8038550a4f081e914cc09eef7a75769a31450`. The reference, reproduction commands, screenshots, and traces are in ignored `.rustx/validation/v08-interactive/`.

### V08 retained CPU scene rendering

The CPU renderer retains pixels from the opaque interior of an eligible canvas of axis-aligned rectangles. With the same camera and canvas geometry, it paints rows affected by changed shapes and repaints shapes along the clip boundary. Each renderer retains one canvas raster up to 8 MiB. Incompatible scenes use a full repaint. The regression compares complete buffers after an overlapping edit, an unchanged frame, an edit near the clip boundary, camera zoom, and a scale change.

On Apple M3 with macOS 27.0.1 (26A434), Rust 1.90.0, and Node 24.18.1 for Wasm, the windowless harness mounted the full Engine demo at 960 × 760 logical pixels, scale 2. Five interleaved before-and-after trials per path warmed up once and measured 20 four-move drags per trial. Each measured drag started from a fresh demo mount with the board drawn once. Timed work included pointer dispatch, Rust frame preparation, and the complete CPU framebuffer draw. Every post-drag framebuffer hash matched across all trials and builds. Browser upload, host presentation, and GPU execution are outside this timing.

| CPU path | Median before → after (ms) | p95 before → after (ms) | Rasterization p95 before → after (ms) |
| --- | ---: | ---: | ---: |
| Native RustX | 13.14 → 8.54 | 13.50 → 9.03 | 11.55 → 7.25 |
| RustX Wasm in Node | 29.73 → 15.79 | 30.50 → 18.50 | 27.60 → 15.69 |

In headless Chrome 158.0.8127.89 at 960 × 760, scale 2, the browser profile ran three alternating trials of five four-move drags per build. Each trial warmed up once and each measured drag reloaded the app. Pooled p95 from the page's pointer dispatch to completed Canvas 2D and DOM semantics updates fell from 39.0 to 26.7 ms. Within the host animation callback, the Rust/Wasm frame call fell from 28.5 to 16.7 ms at p95, and DOM inspection and semantics synchronization fell from 3.2 to 3.0 ms. This profile waited for each update to finish before sending the next move and ended before compositor presentation.

Headless Chrome 158.0.8127.89 replayed the source-built Wasm CPU demo at 960 × 760 and 390 × 780, scale 1, including the drag pixel checkpoint, keyboard edit, pan, zoom, and palette focus restoration. The build ID was `f8210d56c14288d328061f2ba26b8c5c4edc9f7138f421c439bdf0a3fe891bf7`. The app-local AppKit CPU replay passed at 960 × 760, scale 2, with the expected post-drag pixel read from the native presentation layer. The workspace passed 49 unit tests and one doc test, with the existing loopback check ignored. Commands, raw timings, and replay logs are in ignored `.rustx/validation/v08-editor-speed/`. The matched Canvas 2D workspace comparison and fixed-cadence presentation measurements remain open.

### Platform replays

The V00 Engine replay used the 10,000-shape demo from checkout `5adfba9` with the workspace replay changes. A four-step drag moved object 12 from `(660, 0)` to `(684, 16)`. Right Arrow moved it to `(694, 16)`. Pan and zoom reached `(552, 4)` at 1.25×; both palette reset and Escape restored board focus. The windowless lab replay also checked the adjacent object's unchanged transform and the input's stable ID. Headless Chrome 158.0.8127.89 exercised the Wasm CPU build `5954e5e4a5a960737f15a2b0ecc8038550a4f081e914cc09eef7a75769a31450` at 960 × 760 and 390 × 780, scale 1. On Apple Silicon macOS 27.0.1 (26A434), app-local AppKit pointer and keyboard events drove the CPU demo at 960 × 760, scale 2. NSAccessibility supplied focus and state readback. The browser canvas and native CPU presentation layer both showed `#f2ab70` at the post-drag checkpoint. `cargo test --workspace --locked --offline` passed 48 unit tests and one documentation test, with the existing loopback check ignored. Replays and logs are in ignored `.rustx/validation/v00-workloads/`. These runs verify the workflow. Matched performance and presentation timing remain open.

The first desktop-interaction slice from the GPUI comparison adds typed in-app drag-and-drop to the Engine demo. On Apple Silicon macOS 27.0.1 (26A434), app-local AppKit mouse and keyboard events pinned object 12 on release. The native CPU presentation layer contained the expected preview pixel during the gesture and cleared it on release. NSAccessibility readback confirmed Escape preserved the previous pin and Enter pinned object 13. Headless Chrome 158.0.8127.89 verified preview pixels, typed drop, click suppression when releasing back over the source, Escape, explicit DOM capture loss, and keyboard activation at 960 × 760 and 390 × 780. The existing scene-command replay also passed at 960 × 600 and 390 × 620. The Wasm CPU build was `9c62fd47b07ed8d6e5336657d2defea9ccb35a98bf2dac2b16ae2a25536c8593`. Workspace validation passed 48 unit tests and one documentation test, with the existing loopback check ignored. Rust and contributor formatting checks passed. The replays and logs are in ignored `.rustx/validation/gpui-drag/`. GPU preview, Windows and Linux drag, and physical touch remain open.

The GPUI comparison's application-testing gap is covered by `rustx_engine::testing::TestApp`. The windowless Engine test checks lookup, object movement, palette filtering, modal shortcuts, focus restoration, bounds, and semantic role and value. The Runtime Lab test checks that keyed reorder preserves an edited field's value and node ID. A fresh CLI scaffold also passed a test that clicks Increase and reads `Count: 1` through the public harness. On Apple Silicon macOS 27.0.1 (26A434), app-local AppKit key events and NSAccessibility readback verified moving object 12 from x 660 to x 670, palette reset, and Escape focus restoration in the native CPU demo. Headless Chrome 158.0.8127.89 replayed object movement and the palette at 960 × 600 and 390 × 620 on Wasm CPU build `d66baf45635d8b167189506325ca077b09ac357ee15d2e8a57f53cfc613472ca`. `cargo test --workspace --locked --offline` passed 46 unit tests and one documentation test, with the existing loopback check ignored. Replays and logs are in ignored `.rustx/validation/gpui-testing/`.

The RP-010 clipping change passed the source-built macOS Engine CPU smoke with `RUSTX_DEMO=engine RUSTX_RENDERER=cpu RUSTX_SMOKE_FRAMES=2`. Headless Chrome 158.0.8127.89 replayed object lookup, keyboard zoom, palette filtering, modal shortcut isolation, and focus restoration at 960 × 600 and 390 × 620 on Wasm CPU build `7348c6217a2037ca253ad2515f2e795d5087036bb9881b32472b2a5779af04a9`. `cargo test --workspace --locked --offline` passed 44 checks, with the existing loopback check ignored. Rust and contributor formatting checks passed. Demo logs are in ignored `.rustx/validation/rp010-clip/`.

On Apple Silicon macOS 27.0.1 (26A434), the source-built Engine demo passed its two-frame CPU smoke. An app-local AppKit keyboard replay selected object 12 by ID, zoomed through a shortcut, filtered the palette, ran Reset camera, and checked focus restoration after selection and Escape through in-process NSAccessibility. Headless Chrome 158.0.8127.89 on the same Mac passed the source-built Wasm CPU workflow at 960 × 600 and 390 × 620, including toolbar activation, modal shortcut isolation, and a stable object input ID. Workspace tests passed 43 checks with the existing loopback check ignored. Native Windows and Linux, real OS IME in the palette, and screen-reader interaction with the new workflow remain open.

On an Apple M3 MacBook Air running macOS 27.0.1 (26A434), the release Applications demo acquired 2300 × 1800 Metal drawables and reported nonzero presentation timestamps through `MTLDrawable` presentation callbacks. An app-local test returned no drawable once from `CAMetalLayer`. Before the fix, that timeout switched the app to CPU. The rebuilt host retried, and subsequent Metal drawables presented. A separate native fixture called `wgpu::Device::destroy` after editing its text field. RustX reported the renderer failure and presented on CPU. NSAccessibility confirmed the same focused field and edited value. The source-built release passed ordinary GPU and CPU startup and the new web bundle passed Chrome keyboard and dialog checks. All 39 workspace checks passed, with the existing loopback check ignored. Driver-induced device loss and comparative performance measurements remain open. The fixtures and logs are in ignored local validation output.

On Apple Silicon macOS 27.0.1, an app-local replay recorded the NSAccessibility announcement requests emitted by the CPU Applications demo. Before the fix, closing the review dialog reposted unchanged validation and service messages. After the fix, one request was posted for each new validation, submission, and reset message, and Escape posted no stale feedback. Workspace tests passed 39 checks, with the existing loopback check ignored. The release native CPU smoke and Chrome review-dialog replay passed. The replay records requests at the AppKit boundary. Spoken VoiceOver output remains open.

The Apple Silicon CPU Applications replay on macOS 27.0.1 found background form controls reachable through NSAccessibility during the review dialog. With the fix, the dialog and its controls formed the accessible window content. Escape restored the background form and focused **Review profile**. An engine regression also covers stacked dialogs, including Escape closing only the inner dialog and preserving its outer opener. It verifies that labels and help referenced outside the active dialog remain available as text. The release native CPU smoke and Chrome review-dialog replay passed. Workspace tests passed 37 checks, with the existing loopback check ignored. Spoken VoiceOver announcements remain open.

On macOS 27.0.1 (Apple Silicon), an app-local NSAccessibility replay of the source-built CPU Applications demo found that the bio and edited fields used their values as accessible names. Linked validation errors were absent from the fields' accessibility help. After the native projection fix, NSAccessibility reported **About you / درباره شما**, **Name / نام**, and **Email** as the field titles. An invalid submission exposed **Enter your name** and **Enter a valid email** as field help. Updating the values through NSAccessibility cleared the errors and preserved the titles. The review dialog focused **Confirm**, and Escape restored focus to **Review profile**. The release native CPU smoke and Chrome text-entry replay passed. Workspace tests passed 36 checks, with the existing loopback check ignored. Spoken VoiceOver announcements remain open.

In a hands-on replay of the Apple Silicon CPU Applications demo, the user selected Japanese – Romaji, typed `kanji` in **About you**, and pressed Space. They reported that the live candidate window appeared near the text caret. A separate native fixture used app-local keyboard events with the live Japanese – Romaji `NSTextInputContext` on macOS 27.0.1. Escape cleared the conversion and restored the original value. Return committed `漢字` once, and Command-Z restored the original value in one undo after keyboard control returned to the app. NSAccessibility supplied value readback. The fixture and logs are in ignored local validation output.

The macOS AppKit fixture reproduced the candidate anchor staying at the end of unchanged Japanese marked text. RustX now uses the UTF-8 selection from Winit while preserving the full marked range for replacement and cancellation. AppKit returned horizontal anchors of 290.0, 328.4, and 309.2 points for a caret at the start, a caret at the end, and the first two characters selected. NSAccessibility reported the corresponding UTF-16 ranges. The updated native demo passed its two-frame CPU smoke, the rebuilt Wasm demo passed Chrome CPU text entry and Tab traversal, and 35 workspace checks passed with the existing loopback check ignored.

On macOS 27.0.1 (26A434, Apple Silicon, Rust 1.90.0), a CPU textarea fixture reproduced empty preedit leaving a selected value erased and the editor in composition. The fixed app-local AppKit replay verified that clearing marked text and leaving the field restore the prior value. A Japanese marked-text commit replaced the selection and Command-Z restored it. The replay also covered Option-modified text, Arabic input, a combining accent, and Backspace deleting a joined emoji as one grapheme. NSAccessibility supplied value and focus readback. The Applications binary built with `rustx build --target native` and passed the two-frame CPU smoke. The rebuilt Wasm demo passed Chrome 158 CPU text entry and forward and reverse Tab. Workspace tests passed 34 checks, with the existing loopback check ignored.

On Apple Silicon with macOS 27.0.1 (26A434) and Rust 1.90.0, a source-built CPU form passed 17 steps posted to its AppKit event queue. In-process NSAccessibility confirmed each focused control's visible bounds, forward and reverse traversal, skipped disabled and hidden controls, focus confinement, and Escape restoration to both dialog openers. On forward Tab the inner and outer regions moved to 280 and 100, then the outer reached 300. Reverse Tab brought both back to 0 and 160. The replay uncovered missing native accessibility identifiers, so RustX now supplies the AccessKit author ID from the app control ID. The rerun confirmed the identifiers through NSAccessibility. The fixture and logs are in ignored local validation output. System-wide keyboard automation and external assistive-technology use remain open.

The source CLI built the Apple Silicon Applications binary with `rustx build --target native --out <validation-dir>`. The delivered executable exited successfully after two CPU frames with `RUSTX_DEMO=applications RUSTX_RENDERER=cpu RUSTX_SMOKE_FRAMES=2`. Playwright WebKit 27.2 on the same Mac passed the source-built CPU form and Applications demo keyboard scenarios at 960 × 600. Safari and Firefox remain open. The installed headless Firefox build exited before loading the demo with `Could not find profile folder`.

On macOS 27.0.1 (26A434, Apple Silicon, Rust 1.90.0), the disabled-group regression reproduced Tab landing on a nested field whose ancestor rejected input. With the fix, forward and reverse traversal, direct focus rejection, re-enabling, focus clearing, and the Rust AccessKit projection passed. `cargo test --workspace --locked --offline` passed 33 checks, with the existing loopback TCP check ignored. Rust and contributor formatting checks passed.

Headless Chrome 158.0.8127.38 on the same Mac passed the source-built Wasm CPU form replay with Playwright keyboard events at 960 × 600. Forward and reverse Tab skipped the disabled field. Enabling restored its tab stop, and toggling preserved its node ID and text. The Applications demo also passed text entry and forward and reverse Tab from source build `76727b735076f3ed576e622974bdfa38e35d12cfee0929e5bcb67e22f526438d`. The standalone replay is in ignored local validation output.

The earlier release demo passed Apple Silicon startup. `RUSTX_RENDERER=cpu RUSTX_SMOKE_FRAMES=2 target/release/rustx-lab` exited successfully after two CPU frames. The macOS session denied system-wide synthetic keyboard event posting and external accessibility readback.

The source-check run for `0e03559` built the demo and passed CPU startup on Windows 2025, macOS 15 Intel, and Ubuntu 24.04 X11. The source-built web job passed Rust formatting, workspace tests, container startup, and HTTP checks. [Successful source checks](https://github.com/ehsanrezaeee/rustx/actions/runs/45230148300)

The nested-scroll implementation adds engine checks for inner/outer/page offsets in one engine frame, reverse Tab, manual scrolling, clamped and non-scrollable clips, and dialog restoration to a scrolled-out opener. All 32 workspace checks passed, with the existing loopback TCP check ignored. Rust formatting and `npm run format:check` passed after `npm ci`. The compiled demo's Wasm CPU path passed a Node 24.19.0 replay at 960 × 600 and 390 × 620, covering forward/reverse Tab defaults, Enter selection, manual inner wheel scrolling, wheel chaining at the inner boundary, retained form edits, stable node IDs, and Rust-rendered PNG inspection. The source-built release Applications demo also completed its two-frame CPU smoke run on Windows build 28000 with exit code 0. These are engine, Wasm, and native startup results; keyboard and wheel events in the Wasm replay were supplied directly to the exported API.

Browser page reveal now uses the shared Rust engine rather than JavaScript geometry. An isolated headless Microsoft Edge 158.0.4370.33 replay on Windows passed the source-built CPU demo at 960 × 600 and 390 × 620. Playwright supplied forward/reverse Tab through Workspace 01–12, Enter selection, inner wheel scrolling and chaining to the outer region, dialog Escape restoration, and form text entry. DOM focus and the Rust inspection rectangles agreed, manual scrolling remained in place at idle, and node IDs stayed stable. Browser screenshots were inspected. The served build ID was `84a51b31e4506a1c5b673baa674502565c756156c0047b2816e6ccae2f312f61`. This is browser input evidence; it does not cover native keyboard input, physical touch, OS IME, or screen readers.

The nested native form also passed on Debian 12 x86_64 with Rust 1.90.0 and the CPU renderer under a 1280 × 1024 Xvfb display. `xdotool` sent X11 keyboard events to the focused window. Forward Tab revealed the inner last control at offsets inner=280, outer=100; the outer last control moved the outer offset to its maximum of 300. Reverse Tab returned through inner=280, outer=240 to inner=0, outer=160. Focus logs confirmed disabled and hidden controls were skipped and Escape restored the nested dialog opener. Build and replay used cached crate archives with container networking disabled. The fixture and records remain in ignored validation output. This verifies the X11 virtual-display path; physical Linux desktop, Wayland, native wheel input, and assistive-technology checks remain open.

The source-check run for `2503896` passed the Windows CPU, Linux X11 CPU, and source-built web HTTP jobs. Its macOS job never acquired a hosted runner. GitHub reported ARM64 capacity constraints. The workflow switched to `macos-15-intel`, which passed in the later run recorded above. [Failed run and job annotations](https://github.com/ehsanrezaeee/rustx/actions/runs/44587617785)

The Docker startup fix was verified on Windows with Docker Desktop 29.9.2. `docker compose up --build -d --wait` built successfully using the bundled BuildKit frontend, without fetching `docker/dockerfile:1`, and started a healthy Linux demo container while another service occupied host port 3000. Compose selected `127.0.0.1:32768`; HTTP checks found the demo canvas shell, a nonempty `/assets.json` build ID, and six `/api/users` records. Compose configuration checks preserved the fixed `RUSTX_PORT` and LAN `RUSTX_BIND` overrides. The web CI check now discovers the published port with `docker compose port demo 3000`. These are container startup and HTTP results; no new browser interaction or macOS execution is claimed.

The same fix passed `cargo fmt --all -- --check`, `cargo test --workspace --locked` (29 passed, the existing loopback TCP test ignored), and `npm run format:check` after `npm ci`, using Rust 1.90.0 and Node 22.18.0 on Windows. The later successful run for `0e03559` verifies the updated macOS runner selection.

The pre-cleanup Windows and macOS package run and Windows counter interaction are recorded in Actions. The cleanup retains the historical records in Git at `7c6edc1`. Reports and standalone replay files live outside the tracked source tree. [Previous native run](https://github.com/ehsanrezaeee/rustx/actions/runs/44459070847) · [Historical records](https://github.com/ehsanrezaeee/rustx/tree/7c6edc14d2066b4801184c03637d64a9c776b3c6/docs)

The cleanup replay passed 21 Rust unit checks, a separate native loopback stream and socket check, and formatting. The Windows source-built Applications demo presented two CPU frames. A fresh scaffold built for web and native, and Edge reloaded the running scaffold after a RustX edit. The production browser demo drew the CPU canvas at a narrow viewport, fetched updated configuration through a controlling service worker, reloaded offline, fetched the local sample over HTTP, and reached Applications by keyboard. Physical touch and native GPU, IME, and screen-reader tasks remain open.

The stability pass ran 28 workspace unit checks, 46 local regression checks, and the native loopback stream and socket check. The Windows release CLI built the current Applications demo, which exited after its two-frame CPU smoke run. A separate CPU form replay sent Tab, Enter, and Escape to a Windows window and verified focus through UI Automation. In Edge 157 on Windows, the source-built form passed text editing, forward and reverse keyboard navigation, application-controlled Tab, nested dialog focus restoration, and input-to-textarea updates. The current source-built demo also passed the narrow viewport, service worker, offline, fixture API, keyboard navigation, and line-mode wheel checks. The current CLI reloaded the running scaffold after a RustX edit, preserved the existing bundle on a busy dev port, and refused an unrelated output directory.

The Windows keyboard replay used a CPU window on Windows build 28000. The replay posted Tab, Enter, and Escape and used Windows `SendInput` for Shift+Tab while the form held foreground focus. Before the fix, reverse Tab wrapped correctly and left the final field below the window. The rebuilt form moved focused controls into the client viewport with Tab and Shift+Tab, skipped disabled and hidden controls, and passed reverse traversal and Escape restoration in stacked dialogs. UI Automation reported focus and control bounds, which were compared with the window's client bounds. The Windows Applications release demo passed its CPU smoke run, all 29 workspace checks passed, and the rebuilt Edge CPU demo rendered all seven example routes.

The Linux X11 smoke for `f87f994` passed on Debian 12 amd64. ArvanCloud supplied the pinned Rust 1.90.0 Bookworm builder with the same image digest seen previously on Docker Hub. Its Debian package mirror supplied `xvfb`, `xauth`, and `libxkbcommon-x11-0`. The minimal image also needed `libxcursor1` and `libxi6` to start Winit. The release Applications demo presented two CPU frames under Xvfb and exited successfully, including a repeat with container networking disabled. Linux desktop interaction, Wayland, and GPU verification remain open.

The Linux keyboard replay used a source-built CPU form on Debian 12 amd64 under Xvfb. `xdotool` delivered keyboard events to the focused X11 window. Rust focus and scroll events confirmed that Tab and Shift+Tab skipped disabled and hidden controls, wrapped to the off-screen control and back with page scrolling, confined focus within stacked dialogs, and restored both openers. Physical Linux desktop, Wayland, and assistive-technology checks remain open.
