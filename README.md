# Scuba Private

A private launcher and engine for playing on NVIDIA cards, with its own look, folders and fixes. Made from
**VIctory Suspect 2.0.1** (commit 13e3708, https://github.com/DKSus17/Suspect), GPL-3.0-or-later; the authors' names and
licences stay in the sources and in `LICENSE`.

## What is ours

| Part | Where |
|---|---|
| Own names everywhere: `scuba-engine.exe`, `scuba.toml`, `SCUBA_...` | `scripts/rename.py`, run again over a later release to bring it in |
| Own folder: `Data` beside the program (`home.txt` says where), else `%LOCALAPPDATA%\ScubaPrivate2` | `launcher/src-tauri/src/home.rs` |
| Copying a Scuba Private 1 setup, which is only read | `launcher/src-tauri/src/scuba.rs` |
| DLSS 5 color fix, F7 in the game | `addon/`, `launcher/src-tauri/src/scuba.rs` |
| WorldSmith works fully (`SCUBA_NO_SPAWN_SPOT_HOOK`) | `launcher/src-tauri/src/scuba.rs`, `variables` |
| DLSS 5 and frame generation switch in the game (`SCUBA_LIVE_SWITCHES`) | `engine/crates/scuba-gpu/src/nr.rs`, `slfg.rs`, `engine/crates/scuba-hle/src/settings/boot.rs` |
| F10 menu and F9 monitor, black liquid glass | `engine/crates/scuba-hle/src/settings/menu/`, `engine/crates/scuba-gpu/src/overlay/scuba/`, the lens in `overlay.rs`, `shade_glass` |
| The window, black liquid glass | `launcher/ui/scuba.js`, `scuba.css`, `glass.css`, `liquid.js` |
| The puppy | `launcher/branding/make-logo.py`, `scripts/engine-mark.py` |

Downloads of official engines and launchers are off: they would not fit the names here.

## Changes

- 2.1.3: going back to an earlier launcher under Versions (`launcher/src-tauri/src/goback.rs`). NVIDIA's DLSS files are downloaded from NVIDIA's own release page.
- 2.1.2: updates come from https://github.com/scuba0620/scuba-launcher.
- Engine 2.0.1: the F10 menu is a solid picture with the same look; nothing is softened behind it while it is open.
- 2.1.1: only the settings of 1.1 can be copied, once there was a game here.
- 2.1: saved games of every launcher with mission and time, copying one in, buttons for the folders, updates with one press.
- 2.0.1: the copy from 1.1 is offered also when the engine was built before the first start.
- 2.0: own names, folders and engine beside 1.1; black liquid glass; the puppy.
- 1.1: WorldSmith fix, DLSS 5 and frame generation switched in the game, new F10 menu, engine built from here.
- 1.0: own launcher, DLSS 5 color fix.

## Publishing an update

Updates are off until `launcher/src-tauri/update-repo.txt` names a GitHub repository. Once:

1. Make a public repository and push this one to it.
2. Run `scripts/Set up updates.ps1 -Repo owner/name`. It makes the signing key, writes the public half here and says where
   the private half goes: the repository's secret `UPDATE_KEY`. Whoever has it can send players a program: keep it private.
3. Commit, and give that build to people. Only builds made after this look for updates.

For each update: raise `version` in `launcher/src-tauri/Cargo.toml`, `Cargo.lock` and `tauri.conf.json`, and `engine/SCUBA_VERSION` if the
engine changed (players download it again only then). Commit and push to `main`, then on GitHub: Actions > Release > Run workflow.
`.github/workflows/release.yml` builds, signs, tags and publishes it, and the app shows Update.

`scripts/release.ps1` is what it runs. On this PC, `-ToFolder "<where the app is>/Update"` hands the launcher over without GitHub.

## Build

- Engine, on Windows: `Build engine.bat` beside this folder (`scripts/scuba-engine.ps1`). It becomes a version of its own,
  the ones before stay. `-Best` optimizes more. The original's program is also trained with play (PGO); this one is not.

- Color fix: `addon/build.sh` (mingw-w64).
- Launcher, from `launcher/src-tauri`: `cargo build --release --features tauri/custom-protocol --target x86_64-pc-windows-gnu`
  with Rust 1.98.1. `WebView2Loader.dll` from the build goes beside the program.
- Tests: `cargo test --lib`, and `node launcher/ui-preview/pages.test.mjs` for the pages.
- See the window without building: `node launcher/ui-preview/serve.mjs`, then http://127.0.0.1:4173/?lang=en&later
