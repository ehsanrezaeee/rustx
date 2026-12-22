# RustX features

RustX is an experimental Rust UI framework with TSX-like markup for typed components. One retained Rust application can render into a browser canvas through WebAssembly or open a native desktop window. The RustX runtime owns state, layout, text shaping, editing, and hit testing in Rust.

## Author an application

Compose typed components with the `rustx!` macro in `.rs` or `.rustx` modules. Component setup runs once per mount. Signals update the parts of the view that read them. Keyed children preserve identity when reordered, and removal disposes their scopes. Use context for scoped dependencies and external stores for coherent snapshots on the UI thread.

```rust
use rustx::prelude::*;

pub fn app(cx: Scope) -> View {
    let count = cx.signal(0);
    let shown = count.clone();
    rustx! {
        <Column>
            <Text>{ move || format!("Count: {}", shown.get()) }</Text>
            <Button on_click={move |_| { let _ = count.update(|n| *n += 1); }}>
                "Increase"
            </Button>
        </Column>
    }
}
```

## Layout and rendering

- Typed flex and grid styles, gaps, dimensions, responsive styles, absolute placement, themes, and reusable components.
- Shared text layout with fallbacks, multiline editing, selection, and grapheme-aware operations.
- `CanvasScene::translate_shape` returns an independent snapshot. Unchanged shape pages and spatial index entries share storage. Moving a shape preserves its ID, paint order, and hit-test order.
- Canvas drawing, images, viewport transforms, hit testing, and virtual lists. The browser uses WebGPU when available and can use the Rust CPU renderer. Native desktop rendering uses the same scene with platform-specific presentation.
- The native host retries a GPU surface timeout. If the GPU renderer fails, the host can resume on CPU with the same application state.

## Option B implementation contract

**Target architecture.** GPUI will be the primary renderer. RustX will retain CPU for compatibility and recovery and retire Vello after verified replacement on all supported platforms. See [current status and next action](ROADMAP.md#current-status-and-next-action) for the active task.

Today the GPU path builds a Vello scene in `Engine::prepare_frame`. The CPU path updates hit regions there and paints layout boxes through `CpuRenderer::draw_with_state`. Option B moves shared paint decisions into RustX. The [migration phases](ROADMAP.md#migration-phases) distinguish the temporary opt-in experiment, primary development path, per-platform release rollout, Vello removal and long-term maintenance.

### Proposed interface

This sketch defines the intended boundary. The types are illustrative and have no public API commitment.

```rust,ignore
pub enum DrawCommand {
    Quad(Quad),
    Shadow(Shadow),
    GlyphRun(GlyphRun),
    Image(ImageId, Rect),
    Path(Path),
    PushClip(Clip),
    PushTransform(Transform),
    PushOpacity(f32),
    Pop,
    RetainedLayer(LayerId),
}

pub trait Renderer {
    fn resize(&mut self, size: SurfaceSize) -> Result<(), RenderError>;
    fn render(
        &mut self,
        list: &DisplayList,
        resources: &FrameResources,
        changes: &FrameDelta,
    ) -> Result<(), RenderError>;
}
```

RustX defines the command and resource types. Keep the list in painter order and balance every push with a pop. Express geometry in logical pixels and apply device scale once. Keep the complete frame replayable even when only one node changes. Use the existing `FrameDelta` as an invalidation hint. A new backend or a lost device needs a full replay.

### Implementation sequence

| Step | Where | Change and verification |
| --- | --- | --- |
| 1. Prove one surface | Proposed `rustx-gpui` adapter | Feed a minimal recorded RustX card to GPUI. Try direct scene submission first, then a single custom element if necessary. Compare clipping, shadow, image, path and mixed-direction text against CPU output. |
| 2. Extract common painting | `crates/rustx-engine/src/lib.rs` and `scene.rs` | After layout, produce hit regions and an ordered display list from the same frame. Include overlays, focus, selection, caret and drag previews. Test ordering and stack balance with a recording renderer. |
| 3. Migrate existing paths | `crates/rustx-engine/src/cpu.rs`, `scene.rs` and `gpu.rs` | Replay the same list through CPU and Vello. Verify output at multiple scales and compare cached frames to cold redraws. Keep Vello selectable during migration for comparison and rollback. |
| 4. Translate to GPUI | Proposed `rustx-gpui` adapter | Map RustX resources by stable ID and revision. Resolve glyphs against the exact shaped font face, preserve positions and invalidate atlas entries on font changes or device loss. Keep backend types private. |
| 5. Present and recover | `crates/rustx-engine/src/host.rs`, `crates/rustx-web/src/lib.rs`, `export.rs` and `web/` | Default to GPUI on validated targets. If acceleration is unavailable or fails, discard any incomplete frame and replay the whole list on CPU without remounting. Report the fallback reason. |

### Application acceptance tests

- **Map pan** — Reuse province paths and glyphs. Update the camera transform and confirm hit testing follows the displayed map, including after resize.
- **Recovery slider** — Update the gauge, thumb and dependent amounts. Count layout and paint work on unrelated panels and verify the final value after switching views.
- **Backend recovery** — Force an unsupported command and a lost surface separately. Check the full frame, focus, selection, scrolling, camera and mount counts after fallback.
- **Host parity** — Run unchanged lab and Atlas sources on Windows and in the browser. Confirm accessibility and editing still use the RustX model. Record evidence against the [roadmap](ROADMAP.md#measurement-protocol).

## Interaction and services

- Pointer, keyboard, wheel, and touch event paths. Widgets include buttons, text fields, choices, sliders, dialogs, and lists.
- Use `drag_source` to prepare a `DragItem` with a Rust payload and a colored `DragPreview`. A primary mouse drag shows the preview after five logical pixels of movement. On release the nearest compatible `on_drop` on the hit path receives the payload by reference. Escape cancels the gesture. Use an ordinary action for keyboard access to the same operation.
- Use `Command` to share an operation between a button, a palette, and a `Shortcut`. Attach commands to a node with `commands` in markup or on the node builder. Keyboard dispatch looks for the nearest matching command on the focused path within the active dialog. Text inputs keep their editing keys.
- Focus reveal uses Rust layout to scroll nested regions from the inside out, then reveal the focused control on the top-level page. Scroll state clamps each request, and later manual scrolling stays in place.
- Disabling a group removes its descendants from keyboard traversal and projects their disabled state to the browser and native accessibility trees.
- The runtime rejects host edits to hidden or disabled subtrees and fields outside the active modal before changing text or selection.
- Forms support validation, error state, reset, and controlled values. The browser projects semantics into the DOM and uses a text input bridge. Native hosts project semantics through AccessKit.
- Native controls use their linked labels for accessible names and expose linked help and errors as accessible descriptions.
- While a native modal dialog is open, accessibility navigation stays inside it. Closing the dialog restores the previous accessibility tree and focus.
- On macOS and Windows, restoring a dialog's background keeps unchanged status messages quiet. New feedback still posts an accessibility announcement.
- Native text fields track the caret and selection reported inside marked text. Canceling composition restores the original value and selection. A committed composition is a single undoable edit.
- Use `ServiceClient::call` for one-shot requests and `subscribe` for location watches, streams, and sockets. A mismatched operation returns `ServiceError::Invalid`, including a stream read on a socket or a socket command on another resource. Disposing a scope wakes outstanding HTTP and sleep futures with cancellation.
- Navigation, scoped HTTP requests, streaming, sockets, clipboard, storage, files, asset loading, and printing are available where the host supports them. Local fixture routes provide reproducible demos.

## Test an application

Use [`rustx_engine::testing::TestApp`](../crates/rustx-engine/src/testing.rs) in an ordinary Rust test. Mount a root view with `TestApp::new` or pass a configured engine to `TestApp::from_engine`. The harness sends logical keys, committed text, pointer clicks and drags, and wheel events through the engine and runs frames between input steps. Query nodes by their RustX IDs to check focus, layout bounds, values, canvas state, and shared semantics.

The [lab scenarios](../examples/lab/src/lib.rs) exercise object lookup and editing, the Scene commands palette, and keyed component reorder. Run them with `cargo test -p rustx-lab --lib --locked`. The harness runs without a window or browser. Use platform replays for OS input, rendering, and assistive-technology behavior.

## Built-in demo

| Route | What you can try |
| --- | --- |
| `#/capabilities` | Guided tour and links to the examples |
| `#/applications` | Forms, editing, interaction, and nested Workspace shortcuts |
| `#/people` | Local sample, remote API, and request states |
| `#/engine` | Drawing board, object lookup by ID, scene command palette, layout, text, and virtual lists |
| `#/data` | 10,000-record virtual table with team filtering, ID lookup, and inline name editing |
| `#/telemetry` | Four live channels, bounded sample history, and keyboard-accessible chart and feed controls |
| `#/lab` | Keyed identity and reactive scopes |
| `#/store` | External-store snapshots |
| `#/playground` | RustX source examples and optional local compilation |

`cargo install --path crates/rustx-cli --bin rustx --locked` installs the CLI from a checkout. `rustx new my-app` generates an independent counter project. Use `rustx check`, `rustx fmt`, `rustx dev`, and `rustx build` in that project.

On the Engine drawing board, focus the canvas or a board button and press **J** or **L** to pan, **Z** to zoom, **R** to reset the camera, or **K** to open Scene commands. Type to filter the palette, then use Tab and Enter to run a command. Escape closes the palette and returns focus to its opener.

Enter an **Object ID** and press Enter to select it. Drag **Pin selected object** to **Drop selected object here**, or activate **Pin selected object** with Enter.

In the data workspace, filter by `Team 03` and enter `5004` in **Go to record ID** to scroll to that row. Focus its name field and press **F2** to reverse the ID order while keeping the draft and selection. Press Enter to apply the edit or Escape to restore the last applied name. Wait for the storage status to confirm the save. Edits then survive a restart in the same browser profile and origin or the same native storage directory. If a save fails, the changes stay in the app and **Retry saving edits** writes the latest version. With storage unavailable at startup, edits last until you close the app.

Live telemetry starts a 60-second local feed when you open the route. Drag the chart or use **Show earlier samples** to pan. Use **Query controls** to change the dataset. Pause freezes the latest values, and Resume jumps to the current sample. The four channel readouts expose the latest values as text.

The isolated compiler runs locally on supported hosts. The ordinary demo can run without it. For editor support, install rust-analyzer and run `npm run package:editor` to build the optional VS Code extension. Native IME, human screen-reader use, and physical mobile coverage still require verification. See the [GPUI roadmap](ROADMAP.md) for comparison workloads and adoption criteria.
