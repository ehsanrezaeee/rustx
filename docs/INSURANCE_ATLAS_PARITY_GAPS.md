# Insurance Atlas Parity Audit & RustX UI Feature Tracking

Side-by-side comparison of the HTML/CSS/JS reference (`اطلس هوشمند بیمه | مرکز فرماندهی تحلیلی`, `1440 × 900` dark theme) against the RustX port in [`examples/insurance-atlas`](../examples/insurance-atlas) rendered via RustX's engine.

Screenshots were inspected directly at `1440 × 900` on Windows (headless Chrome rendering `index.html` vs `http://127.0.0.1:3030`) before and after the fixes below.

---

## 1. Layout, Typography & Icon Parity

### 1.1 Button text & icons vertically centered — **Fixed**
- **Implemented in**: [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs) and [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs).
- **Fix**: Text-only `Kind::Button` controls and centered `Kind::Text` nodes now compute `(inner_height - shaped.height) * 0.5` for vertical centering on both GPU and CPU renderers.
- **Verified**: `1440 × 900` screenshot inspection confirmed centered labels in range pills (`۱۲ ماه`, `۶ ماه`, `۳ ماه`, `۱ ماه`), map lens pills, zoom buttons (`+`, `−`, `↺`), and dock buttons.

### 1.2 `Kind::Button` child composition (icons, badges, multi-part buttons) — **Fixed**
- **Implemented in**: [`crates/rustx-engine/src/layout.rs`](../crates/rustx-engine/src/layout.rs) (`has_element_children`), [`crates/rustx-core/src/lib.rs`](../crates/rustx-core/src/lib.rs) (`Node::interactive`), [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs), and [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs).
- **Fix**: `Kind::Button` now lays out child elements (such as vector `<Canvas>` icons or composed `[Ctrl K] | جستجوی سریع استان...` badges) when non-text, multi-child, or styled children are present, while preserving the flat-text fast path for simple buttons. Non-interactive `<Canvas>` icons (`on_canvas == None`) no longer intercept pointer hits from their parent `<Button>`.
- **Verified**: Unit test `renders_all_three_views_and_interactions` + `1440 × 900` screenshot verified `[Ctrl K]` keycap pill and clickable dock SVG buttons.

### 1.3 Vector icons (replacing blank/coarse Unicode fallbacks) — **Fixed**
- **Implemented in**: [`crates/rustx-core/src/drawing.rs`](../crates/rustx-core/src/drawing.rs) (`Primitive::StrokePath`), [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs), [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs), and [`examples/insurance-atlas/src/charts.rs`](../examples/insurance-atlas/src/charts.rs) (`DockIcon`).
- **Fix**: Added stroke-only paths with round caps/joins (`Primitive::StrokePath`) to both GPU and CPU renderers and replaced all Unicode dock glyphs (including the previously blank `⌕` search icon) with 24×24 vector SVG icons (`Layers`, `Overview`, `ShieldCheck`, `Recovery`, `Search`, `Download`, `Sun`, `Moon`).
- **Verified**: `1440 × 900` screenshot confirmed all 7 dock icons render crisply and centered.

### 1.4 RTL text alignment (`TextAlign::Left` / `TextAlign::Right`) — **Fixed**
- **Implemented in**: [`crates/rustx-core/src/style.rs`](../crates/rustx-core/src/style.rs) and [`crates/rustx-engine/src/text.rs`](../crates/rustx-engine/src/text.rs).
- **Fix**: Added physical `TextAlign::Left` and `TextAlign::Right` mapped to `cosmic_text::Align::Left` / `Right` so RTL Persian headings, KPI figures, and inspector cards align cleanly to the right edge.
- **Verified**: `1440 × 900` screenshot confirmed right-aligned Persian titles, KPI numbers (`۶۰۰`, `۴۵`, `۴۰۰M ریال`, `۴ ماه`, `۳M ریال`), and inspector sub-cards.

### 1.5 Fonts across `<Canvas>`, bold weights, and map labels — **Fixed**
- **Implemented in**: [`crates/rustx-engine/src/text.rs`](../crates/rustx-engine/src/text.rs), [`crates/rustx-core/src/drawing.rs`](../crates/rustx-core/src/drawing.rs) (`Primitive::StyledText`), [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs), [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs), [`examples/insurance-atlas/src/lib.rs`](../examples/insurance-atlas/src/lib.rs), and [`examples/insurance-atlas/src/svg_map.rs`](../examples/insurance-atlas/src/svg_map.rs).
- **Fix**:
  1. Added `TextEngine::set_default_sans_serif("Vazirmatn")` so the embedded Persian font applies globally including `<Canvas>` text.
  2. Added synthetic bold fallback (`GlyphRun::fake_bold`) when requested `weight >= 650` and only a regular face is loaded.
  3. Added `Primitive::StyledText` with explicit `family`, `weight`, `align` (centered horizontally & vertically around its anchor), rotation via `Transform`, and dark contrast `shadow` halos for all 31 Iran province labels and chart callouts.
- **Verified**: `1440 × 900` screenshot confirmed bold `Vazirmatn` labels centered and rotated across the Iran map and centered `۴۰٪` / `۵۲` gauge numbers.

---

## 2. Interaction & Event Parity

### 2.1 Hover events, hover styles, and floating tooltips — **Fixed**
- **Implemented in**: [`crates/rustx-core/src/style.rs`](../crates/rustx-core/src/style.rs) (`HoverStyle`, `Style::hover`, `Style::with_hover`), [`crates/rustx-core/src/drawing.rs`](../crates/rustx-core/src/drawing.rs) (`CanvasEvent::Hover`, `CanvasEvent::Leave`), [`crates/rustx-engine/src/lib.rs`](../crates/rustx-engine/src/lib.rs), [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs), [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs), [`crates/rustx-engine/src/host.rs`](../crates/rustx-engine/src/host.rs), [`crates/rustx-web/src/lib.rs`](../crates/rustx-web/src/lib.rs), and [`web/semantics.js`](../web/semantics.js).
- **Fix**:
  - Declarative `HoverStyle` (background, border, color, shadow, opacity, translate) paints hovered nodes without triggering Taffy relayout.
  - `Engine::dispatch` tracks `hovered`, marks frames dirty on hover changes, and emits `CanvasEvent::Hover { x, y }` / `CanvasEvent::Leave` to interactive `<Canvas>` handlers.
  - Added hover feedback on dock icons (plus floating Persian tooltips), KPI chips, cards, pills, Iran map provinces (highlight + floating tooltip), wave chart months, and polar authority ring slices.
- **Verified**: `TestApp::hover_at` unit tests in `examples/insurance-atlas` verified hover state tracking, cursor updates, and `map-hover-tooltip` rendering on `PointerMove`.

### 2.2 Cursor styling (`pointer`, `grab`, `grabbing`, `text`) — **Fixed**
- **Implemented in**: [`crates/rustx-core/src/style.rs`](../crates/rustx-core/src/style.rs) (`Cursor`), [`crates/rustx-engine/src/lib.rs`](../crates/rustx-engine/src/lib.rs) (`current_cursor`), [`crates/rustx-engine/src/host.rs`](../crates/rustx-engine/src/host.rs) (`winit::window::CursorIcon`), [`crates/rustx-web/src/lib.rs`](../crates/rustx-web/src/lib.rs), and [`web/semantics.js`](../web/semantics.js).
- **Verified**: Native `winit` cursor updates wired on `CursorMoved`, browser semantic overlay sets CSS `cursor`, and `TestApp::cursor()` verified `Cursor::Pointer` on dock buttons.

### 2.3 Interactive range `<Slider>` — **Fixed**
- **Implemented in**: [`crates/rustx-engine/src/controls.rs`](../crates/rustx-engine/src/controls.rs) and [`examples/insurance-atlas/src/app.rustx`](../examples/insurance-atlas/src/app.rustx).
- **Fix**: Upgraded `Widget::Slider` to paint a modern rounded track + active fill + circular thumb honoring `TextDirection::RightToLeft` without raw numeric text overlay, and wired a live draggable `Widget::Slider` (`rec-sim-slider`, 20%–95%) into the Recovery War Room simulator alongside presets and step buttons.
- **Verified**: `renders_all_three_views_and_interactions` unit test verified `rec-sim-slider` presence and simulator updates.

### 2.4 Input placeholder text — **Fixed**
- **Implemented in**: [`crates/rustx-core/src/widgets.rs`](../crates/rustx-core/src/widgets.rs) (`Node::placeholder`), [`crates/rustx-engine/src/scene.rs`](../crates/rustx-engine/src/scene.rs), and [`crates/rustx-engine/src/cpu.rs`](../crates/rustx-engine/src/cpu.rs).
- **Fix**: Empty `Kind::Input` controls now paint their muted placeholder string (`جستجوی استان...`, `جستجوی سریع استان، بخش یا فرمان...`) until text is entered.

---

## 3. Visual, CSS & Layout Parity Matrix

| Area | Status | Notes / Remaining Work |
| --- | --- | --- |
| **Alpha colors (RGBA)** | **Fixed** | Added backwards-compatible `rgba(rgb, alpha)` / `color_parts` / `TRANSPARENT` across `Style`, `Shadow`, `DrawShape`, GPU (`scene.rs`), and CPU (`cpu.rs`). Glass cards, borders, dimmed pills, shadows, and glows match the reference palette. |
| **Directional & multi-stop gradients + Canvas gradients** | **Fixed** | Added `Style::gradient_linear(angle_deg, stops)` and `Primitive::GradientPath` on both GPU and CPU renderers (used for the 5-stop heat bar, horizontal progress bars, Caspian Sea / Persian Gulf fills, and wave chart vertical area fade). |
| **Stroke-only Canvas paths** | **Fixed** | Added `Primitive::StrokePath` (`width`, `color`, `round_cap`, `dash`) used for SVG icons, rounded-cap ring gauges/donuts, radar beacons, wave polyline, and dashed average line. |
| **Viewport clear color & full-height dark canvas** | **Fixed** | Synced native (`host.rs`, `gpu.rs`) and web (`rustx-web`) viewport clear color from `Engine::root_background()`, eliminating the mismatched lighter bottom strip. |
| **Map centering & active dock indicator** | **Fixed** | Centered and scaled the 31-province Iran map cleanly inside the map stage with seamless card background, and added the right-edge cyan active pill bar on the dock rail. |
| **Backdrop blur (`backdrop-filter`)** | **Open** | Optional glass blur pass behind translucent surfaces is not yet implemented in GPU/CPU renderers. |
| **Radial & text-clipped gradients** | **Open** | Aurora radial page glows and gradient-filled text spans are not yet implemented. |
| **Declarative transitions & keyframe animations** | **Open** | Continuous pulsing radar beacon rings (`@keyframes radarPing`) and smooth CSS-style property transitions remain open. |
| **Native RTL Flex/Grid auto-reversal** | **Open** | Taffy layout does not yet auto-reverse flex rows for `TextDirection::RightToLeft` (currently ordered explicitly in app views). |
| **Sticky table headers & `max_height` auto-scroll** | **Open** | `ScrollView` uses explicit height without sticky `<thead>` pinning. |
| **Container-aware SVG `viewBox` auto-fit** | **Open** | Map camera currently uses desktop-calibrated defaults rather than automatic resize-reactive `viewBox` fitting. |

---

## 4. Memory / RAM Root-Cause Findings (Fixed)

Before optimization, both native Windows (`insurance-atlas.exe` and `rustx-lab.exe`) and localhost (`http://127.0.0.1:3030`) consumed **~470–530 MB RAM** on Windows:

1. **Vello 0.5.1 hardcoded `paris-30k` GPU buffers (~157 MB floor)**: `vello_encoding-0.5.1/src/config.rs` (`BufferSizes::new`) unconditionally allocates 157 MB of GPU buffers on every render regardless of scene size.
2. **`wgpu` `MemoryHints::Performance` slabs (~200+ MB)**: `vello::util::RenderContext::new_device` requested `MemoryHints::Performance`.
3. **18-thread parallel shader compilation spike**: `vello::RendererOptions::default()` left `num_init_threads: None`, spawning 18 compiler threads at startup.
4. **Windows Vulkan default overhead (+117 MB vs DX12)**: `wgpu::Backends::PRIMARY` picked Vulkan over DX12 on Windows.
5. **Oversized engine cache budgets**: `TextEngine` (8 MB), `SceneEngine` (16 MB), and `CpuRenderer` (`glyphs` 4 MB + `canvas_clips` 8 MB).

### Verified RAM Results (Re-verified After Parity Fixes)
- **Windows native `insurance-atlas.exe` (default CPU renderer)**: **`63.5 MB WS / 49.9 MB PM`** (down from `472.0 MB WS / 432.4 MB PM`; both CPU and DX12 GPU `RUSTX_SMOKE_FRAMES=2` smoke runs exit 0).
- **Windows native `insurance-atlas.exe` (opt-in DX12 GPU, `RUSTX_RENDERER=gpu`)**: **`188.1 MB WS / 182.5 MB PM`** (down from `531.9 MB WS / 519.7 MB PM`; remaining ~157 MB is Vello's hardcoded `BufferSizes`).
- **Chrome `1440 × 900` isolated profile (`http://127.0.0.1:3030`)**: **`702.2 MB total (139.7 MB GPU)`** (down from `967.1 MB total / 382.2 MB GPU` under WebGPU, and lower than plain `index.html` at `734.4 MB total / 209.9 MB GPU`).
- **Remaining GPU memory work**: Replace or dynamically size Vello's hardcoded 157 MB `BufferSizes` before re-enabling GPU as the default for small/medium UI apps.
