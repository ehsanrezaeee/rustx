# RustX agent instructions

**Implement Option B. GPUI is the planned primary renderer.** RustX remains the UI framework. Vello is transitional and scheduled for retirement after verified replacement coverage. Keep CPU for hardware compatibility and recovery. Preserve application components, event handlers and state across renderer changes.

## Start each task

1. Read the [roadmap](docs/ROADMAP.md), [Option B implementation contract](docs/FEATURES.md#option-b-implementation-contract) and [GPUI intake rules](NOTICE.md#gpui-intake).
2. Follow the user's task. For open-ended development, read [current status and next action](docs/ROADMAP.md#current-status-and-next-action) and take the indicated task. The roadmap owns live status. Update it when advancing a task or encountering a blocker.
3. Before adding GPUI dependencies or copying code, verify the exact standalone GPUI revision and its licenses. Record provenance in `NOTICE.md`. Keep Zed editor code and separately licensed assets out of the adapter unless independently reviewed.

## Implement the backend

**First prove the boundary.** In G1, use one RustX-authored card with clipping, shadow, image, path and mixed Persian and Latin text. Record its ordered paint commands and submit them through the smallest possible adapter. Try public scene submission on Windows and the web. If needed, test a single GPUI custom element that receives the RustX frame. Document any missing APIs per target. A standalone GPUI demo verifies the toolchain only.

**Follow the [five migration phases](docs/ROADMAP.md#migration-phases).** During development, GPUI is opt-in while G1 proves feasibility and G2 establishes baselines. During integration, make GPUI the primary development and test path through the G3 display list and G4 adapter. During validation, switch release defaults per platform only after G5.1 and G5.2 pass. At completion, remove Vello under G5.4. Long term, test GPUI and CPU recovery on every upgrade.

| Responsibility | Implementation rule |
| --- | --- |
| Application and runtime | Preserve `rustx!`, mount-once setup, fine-grained signals, keyed identity and scoped cleanup. Keep GPUI types out of the authoring API. |
| Frame preparation | RustX computes layout, text shaping, editing, hit regions, focus and paint order once. Keep the RustX scene authoritative. |
| Adapter | Translate paint commands to GPUI primitives. Own GPU resources, atlas mappings and device recovery here. Keep caches bounded and invalidate stale resources. |
| Hosts | Select one renderer and one event-loop owner per surface. Preserve browser semantics, native AccessKit and platform input. Report the backend that actually presented each test frame. |
| Recovery | On unsupported commands or device failure, replay the complete frame through a working backend. Keep focus, selection, scroll, camera and component state intact. |

Do not convert each RustX node to a GPUI widget, mount a second application tree or replace RustX signals with GPUI entities. If direct reuse would require those changes, record the blocker and evaluate the single-element route. A framework rewrite or independent renderer rewrite requires a separate architectural decision.

## Verify and hand off

- Keep the default builds and both demos runnable from source without experimental toolchains. Python stays outside the build and runtime. Keep standalone probes, traces and build output outside the repository.
- For Rust changes run `cargo fmt --all -- --check`, `cargo test --workspace --locked` and `npm run format:check`. Test GPUI and CPU recovery separately on every affected target. For documentation-only changes, check local links, anchors and `git diff --check`.
- Compare the same scene, interactions and output across backends using the [measurement protocol](docs/ROADMAP.md#measurement-protocol). Verify the selected backend before attributing a result to GPUI. Browser, Windows, GPU, IME and screen-reader claims require direct evidence.
- Update the [roadmap handoff](docs/ROADMAP.md#evidence-and-handoff) when advancing a milestone. Record the revision, command, target, observed result, remaining gap and next task. Leave unverified work unchecked.
- Keep the README's phase and next task in sync with the roadmap. Update the feature list when renderer availability or defaults change.
