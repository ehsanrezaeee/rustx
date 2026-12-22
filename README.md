# RustX

**AI agents and contributors** should read [AGENTS.md](AGENTS.md) first and use the [GPUI roadmap](docs/ROADMAP.md) for task order and evidence.

RustX is an experimental UI framework for building browser canvas and native desktop apps from the same Rust source. It uses TSX-like `rustx!` markup for typed components and has its own runtime and renderer. Rust owns state, layout, text shaping, editing, and the scene. In the browser, WebAssembly draws the UI and a small JavaScript host connects it to browser APIs.

## Where RustX is today

The source-built demo includes mount-once components, reactive state, typed layout, editable forms, dialogs, virtual lists, canvas drawing, routing, and network requests. The CLI can scaffold an app, build the web or native target, and reload the web demo after Rust source edits.

| Target | Verified so far |
| --- | --- |
| Browser Wasm | Edge on Windows passed CPU canvas rendering, keyboard and text editing checks, live reload, and offline reload. Headless Chrome and Playwright WebKit on macOS passed CPU form keyboard checks. Safari, Firefox, and physical mobile interaction remain open. |
| Windows native | The source-built Applications and Engine demos passed CPU and Direct3D 12 smoke runs. The Applications demo passed nested focus reveal, wheel chaining, dialog restoration, and form feedback checks through UI Automation. |
| macOS native | The source-built demo passed CPU startup on the macOS 15 Intel CI runner and on macOS 27.0.1 with Apple Silicon. An AppKit form replay on Apple Silicon passed keyboard traversal, nested focus reveal, and stacked dialog restoration with native accessibility readback. |
| Linux native | Debian 12 amd64 passed X11 CPU startup, keyboard form, nested-scroll focus, and dialog restoration replays under Xvfb. Physical desktop and Wayland checks remain open. |

## Option B — GPUI as the primary renderer

**Current phase — Development.** RustX runs on CPU and Vello today. The [next task, G1.1](docs/ROADMAP.md#current-status-and-next-action), is to verify and pin the upstream GPUI revision and review its licenses. GPUI has no working selection flag or verified results yet.

RustX will continue to run the application. An adapter will translate RustX drawing commands into [GPUI](https://github.com/zed-industries/gpui) primitives.

```text
RustX components and signals
    → RustX layout, shaping, editing and hit testing
    → RustX display list and frame changes
        ├── GPUI adapter   (planned primary renderer)
        ├── Vello adapter  (temporary migration and rollback path)
        └── CPU adapter    (long-term compatibility and recovery)
```

For example, dragging the Atlas map should change a layer transform while the province geometry, labels and surrounding dashboard stay reusable. RustX still decides which province a click selects. Switching backends must preserve the camera and selection.

The [five migration phases](docs/ROADMAP.md#migration-phases) take GPUI from an opt-in development experiment to the primary integration-test path, then the release default on verified platforms. Once every supported target has replacement coverage, RustX will retire Vello and maintain GPUI with CPU fallback. See the [implementation contract](docs/FEATURES.md#option-b-implementation-contract) for the interface and first test.

## Try the demo

Clone this repository and run Docker Compose on a Windows, macOS, or Linux computer.

```sh
git clone https://github.com/ehsanrezaeee/rustx.git
cd rustx
docker compose up --build -d --wait
docker compose port demo 3000
```

The last command prints the demo address, for example `127.0.0.1:49152`. Open `http://127.0.0.1:49152/#/capabilities` using the printed port. Docker selects an available host port so the demo can run alongside other apps. The guide links to Applications, People Explorer, the rendering engine, and the runtime lab. Docker builds the current checkout with its pinned Rust and Wasm tools. On Windows use Docker Desktop's Linux container mode.

To refresh the demo after the branch changes, run `git pull --ff-only` and `docker compose up --build -d --wait`, then check `docker compose port demo 3000` and reload the page. The bundle ID at `/assets.json` identifies the build currently served. Stop the demo with `docker compose down`.

For a fixed host port, set `RUSTX_PORT` before starting Compose (`$env:RUSTX_PORT = '3001'` in PowerShell, or `RUSTX_PORT=3001 docker compose up --build -d --wait` in Bash). If Docker reports that the port is already in use, choose another port or clear `RUSTX_PORT` to restore automatic selection. The container always serves on port 3000 internally.

### Open it on a phone or tablet

Connect the device and host computer to the same trusted local network. Replace `192.168.1.20` with the host computer's LAN address.

**Windows PowerShell**

```powershell
$env:RUSTX_BIND = '192.168.1.20'
docker compose up --build -d --wait
docker compose port demo 3000
```

**macOS or Linux**

```sh
RUSTX_BIND=192.168.1.20 docker compose up --build -d --wait
RUSTX_BIND=192.168.1.20 docker compose port demo 3000
```

Allow the printed TCP port on the host's private network if required. On the other device open `http://192.168.1.20:<printed-port>/?renderer=cpu#/capabilities`. Set `RUSTX_PORT` as described above if a fixed port is needed for the firewall. Plain HTTP on a LAN address may limit browser features such as WebGPU, offline caching, and clipboard access. Use the browser's CPU mode for this setup. Physical mobile support remains under verification.

## Develop from source

Install Rust through rustup. Use the version pinned in `rust-toolchain.toml`. Windows needs the MSVC toolchain and Visual Studio C++ Build Tools. macOS needs Xcode Command Line Tools. The web build scripts install the Wasm target and the matching wasm-bindgen CLI when needed.

**Windows PowerShell**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-web.ps1
cargo run -p rustx-cli --locked -- serve dist 3000
```

**macOS or Linux**

```sh
bash scripts/build-web.sh
cargo run -p rustx-cli --locked -- serve dist 3000
```

For Rust source watching and browser reload use `cargo run -p rustx-cli --locked -- dev --target web`. Restart this command after editing the browser host embedded in the CLI. For a browser build with developer features disabled, use `cargo run -p rustx-cli --locked -- build --target web --release`. Serve that build with `serve dist 3000 --host <host-LAN-IP>` to reach it from another device.

### Run the native demo

```sh
cargo run -p rustx-lab --bin rustx-lab --locked
```

On Linux, use an X11 session. The Debian 12 validation used `libx11-6`, `libx11-xcb1`, `libxcursor1`, `libxi6`, and `libxkbcommon-x11-0`. Headless startup checks also use `xvfb` and `xauth`.

Build a local executable with `cargo run -p rustx-cli --locked -- build --target native --out dist-native`. On Windows and macOS the optional `rustx package --target native` command produces a local application directory with a dependency and license inventory. On Windows, run that command in a Visual Studio developer shell with `dumpbin` available. The app delivery uses the checkout and the current demo build.

### Start your own project

```sh
cargo install --path crates/rustx-cli --bin rustx --locked
rustx new my-app
cd my-app
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
rustx dev --target web
```

Use `rustx dev --target native` on a supported desktop host. The built-in demo runs without Node or Python. Node is used for contributor formatting, dependency audits, and optional editor packaging.

## Licensing

Original RustX code uses the [MIT license](LICENSE). See [attribution and redistribution](NOTICE.md) for third-party terms and the GPUI intake process.
