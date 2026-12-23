# Building from source

The launcher and the engine are separate programs and build independently.

## Prerequisites

- 64-bit Windows 10 or 11
- [Rust](https://rustup.rs) 1.98.1 with the `x86_64-pc-windows-msvc` target
- Visual Studio 2022 or its Build Tools, with **Desktop development with C++**
- Windows SDK 10.0.26100 or newer, which includes the `dxc` shader compiler
- [Node.js](https://nodejs.org), only for the interface preview and its tests

## Launcher

```powershell
cd launcher/src-tauri
cargo build --release --locked --features tauri/custom-protocol
```

The program is `target/release/scuba-launcher.exe`.

## Engine

```powershell
cd engine
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --release --locked -p scuba
```

The program is `engine/target/x86_64-pc-windows-msvc/release/scuba-engine.exe`, or `engine/target/release/scuba-engine.exe`, depending on your Cargo configuration.

To play with your own build, `scripts/scuba-engine.ps1` builds the engine and adds it to an existing installation as a separate version. Point it at the installation's data folder, which **Settings > Folders > Everything** opens:

```powershell
$env:SCUBA_PRIVATE_HOME = 'C:\path\to\the\data\folder'
./scripts/scuba-engine.ps1
```

The launcher selects the new engine the next time it opens. Earlier ones stay available under **Versions**.

## Tests

```powershell
cd launcher/src-tauri; cargo test --lib
cd engine; cargo test -p scuba-hle --lib
node launcher/ui-preview/pages.test.mjs
```

The page tests need the list of engine options, which this command writes once:

```powershell
cd launcher/src-tauri; cargo test --lib the_options_for_the_preview -- --ignored
```

Some engine tests need a Direct3D 12 graphics card.

## Previewing the interface

The launcher's pages can be opened in a browser with sample data, without building anything:

```powershell
node launcher/ui-preview/serve.mjs
```

Then open <http://127.0.0.1:4173/?lang=en&later>. The options at the top of `serve.mjs` show other states, such as a first start or missing files.

## Repository layout

| Path | Contents |
|---|---|
| `launcher/src-tauri` | The launcher's program, in Rust with Tauri |
| `launcher/ui` | Its interface, in plain HTML, CSS and JavaScript |
| `engine/apps`, `engine/crates` | The engine |
| `engine/shaders` | Shaders compiled into the engine |
| `addon` | The DLSS 5 color fix |
| `shared/payload`, `vise` | The built-in mod menu and the changes made to it |
| `scripts` | Build, packaging and measurement tools |

Releases are described in [RELEASING.md](RELEASING.md).
