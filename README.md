# Scuba Private

A private build of the VIctory Suspect launcher (NVIDIA) with its own look, its own folder and a fix for DLSS 5's colors.
Made from **VIctory Suspect 2.0.1** (commit 13e3708, https://github.com/DKSus17/Suspect), GPL-3.0-or-later. It runs Suspect's
own engine or the one built from `engine/`, whichever is chosen under Versions.

## What is different

| Part | Where |
|---|---|
| Own folder `%LOCALAPPDATA%\ScubaPrivate`: engines, saves, settings, caches, logs | `launcher/src-tauri/src/home.rs` |
| DLSS 5 color fix, put in its `mods` folder before each start, F7 in the game | `addon/`, `launcher/src-tauri/src/scuba.rs` |
| Copying a VIctory Suspect install, which is only read | `launcher/src-tauri/src/scuba.rs` |
| WorldSmith works fully: the engine's hook on the function it needs is left out (`SUSPECT_NO_SPAWN_SPOT_HOOK`) | `launcher/src-tauri/src/scuba.rs`, `variables` |
| DLSS 5 and its sliders switch in the game; frame generation is ready even when it starts off (`SUSPECT_LIVE_SWITCHES`) | `engine/crates/suspect-gpu/src/nr.rs`, `slfg.rs`, `engine/crates/suspect-hle/src/settings/boot.rs`, `overlay.rs` |
| The F10 menu: look, first page, focus on categories or rows, changes at once | `engine/crates/suspect-hle/src/settings/menu/`, colours in `engine/crates/suspect-gpu/src/overlay/suspect/theme.rs` |
| Sidebar, first page, dive profile | `launcher/ui/scuba.js`, `launcher/ui/scuba.css` |
| Suspect's launcher updates are never offered (they would replace this program). Engine updates are | `launcher/src-tauri/src/lib.rs`, `update_check` |

Everything else is Suspect's, so its new versions can be merged in.

The engine looks for mods in `%LOCALAPPDATA%\VIctorySuspect\mods` as well as in ours; that is written into the engine.

## Changes

- 1.1: WorldSmith fix, DLSS 5 and frame generation switched in the game, new F10 menu, engine built from here.
- 1.0: own launcher on Suspect 2.0.1, DLSS 5 color fix.

## Build

- Engine, on Windows: `Build engine.bat` beside this folder (`scripts/scuba-engine.ps1`). It becomes a version of its own,
  the official one stays. `-Best` optimizes more. Suspect's own program is also trained with play (PGO); this one is not.

- Color fix: `addon/build.sh` (mingw-w64).
- Launcher, from `launcher/src-tauri`: `cargo build --release --features tauri/custom-protocol --target x86_64-pc-windows-gnu`
  with Rust 1.98.1. `WebView2Loader.dll` from the build goes beside the program.
- Tests: `cargo test --lib`, and `node launcher/ui-preview/pages.test.mjs` for the pages.
- See the window without building: `node launcher/ui-preview/serve.mjs`, then http://127.0.0.1:4173/?lang=en&later
