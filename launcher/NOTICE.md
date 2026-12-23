# Scuba Private - launcher notices

The Scuba Private launcher is a modified version of the launcher of VIctory Suspect 2.0.1
(https://github.com/DKSus17/Suspect, commit 13e3708), licensed under GPL-3.0-or-later. It has been modified by the Scuba
Private project since 2026-12-22. The history of this repository shows every change. In short: its name, folders and
interface, a DLSS 5 color fix, saved games of other launchers, signed updates from this project's releases, and going back
to an earlier version.

Added by this project:

- MinHook by Tsuda Kageyu, in the DLSS 5 color fix (`addon/minhook`) - BSD-2-Clause.
- The Archivo typeface - SIL Open Font License (`ui/fonts/Archivo-OFL.txt`).

Two things differ from the original notice below. The engine's package comes from this project's releases. NVIDIA's
Streamline SDK files are downloaded, when the player's card uses them, from NVIDIA's own release page
(https://github.com/NVIDIA-RTX/Streamline) and checked against pinned SHA-256s. This project does not distribute them.

The original notice follows, as its authors wrote it.

---

# VIctory Suspect Launcher — third-party notices

VIctory Suspect, NVIDIA Edition, is developed by Suspect. This launcher is a version, modified by Suspect since
2026-12-16, of the launcher of VIctory Bogdy V2.5.0 (GPL-3.0-or-later). The credits that came with it are kept
below; some name parts this edition does not have.

The launcher is GPL-3.0-or-later. It is a single program: its own code, the Rust libraries compiled into it
(their licences come with each release) and VISE (below). The other files below come in the engine's package
or from the player, and stay under their own licences.

## In the engine's package

The launcher downloads the engine's package (`VIctory-Suspect-Engine-<version>.zip`) from VIctory Suspect's own
releases and checks its SHA-256, or the player adds it from a local ZIP. Its third-party runtimes were each
checked against a pinned SHA-256 when it was made (its `licenses\THIRD-PARTY.txt` lists them):

- Microsoft DirectX Agility SDK 1.620.2 (`D3D12Core.dll`), NuGet `Microsoft.Direct3D.D3D12` — Microsoft licence.
- AMD FidelityFX SDK 2.4.0 signed binaries (FSR) — AMD licence (redistribution in binary form with its notice).
- SDL 3.4.22 (`SDL3.dll`) — zlib licence.

## Not included

- NVIDIA Streamline 2.14.16 — MIT; NVIDIA DLSS, DLSS Ray Reconstruction, DLSS Frame Generation and Reflex
  libraries — NVIDIA RTX SDKs licence. The player gives the launcher NVIDIA's own files (the Streamline SDK
  ZIP from NVIDIA's page, or another installation); it checks them against pinned SHA-256s and downloads
  nothing of NVIDIA's.
- Microsoft Visual C++ Redistributable x64 — Microsoft licence. The launcher checks that it is installed and
  says how to install it from Microsoft.

## SUSPECT Menu (VISE, story mode only)

It is inside the launcher, which puts it in the folder of the engine that plays while it is on (it is, unless the
player turns it off), with the licence texts named here in that folder's `community`.

- VISE 0.9.5 by letilav0 (https://github.com/letilav0/VISE) — MIT (`VISE-0.9.5.txt`). Its menu is a build modified by
  VIctory Suspect, with this program's name and colours, and so is its keyboard and mouse plugin, with a shorter list
  of the programs it waits in (`vise/suspect.patch`); they are not letilav0's own builds.
- In the menu: Dear ImGui by Omar Cornut, Kerosene by ACDevkit, a port of bcpack-rs by Ahmet Dedeler and tables of
  Microsoft's silicon-rans — MIT (`VISE-menu-credits.txt`).
- ViceHook by Ethan Aldrich (https://github.com/0x000NULL/vicehook) — MIT (`vicehook.txt`).
- Luau by Roblox Corporation and Lua.org, PUC-Rio — MIT (`Luau.txt`).

## Images

The background and the emblem of the window were made with OpenAI's image model for VIctory Suspect.

## Ported code

- The engine of 2.0.0 is that of larp-more-better v0.8.1 (commit `ec5b73a`, its launcher `dae869d`), GPL-3.0-or-later,
  https://github.com/larp-more-better/larp-more-better; its authors and history are in `engine/docs/upstream/CREDITS.md`. From its launcher come,
  modified by VIctory Suspect in December 2026 (rewritten for this launcher's modules, its settings file, its texts and
  its checks): `src-tauri/src/tools/large_pages.rs` and `elevate.rs` (from its `large_pages.rs`), `pagefile.rs` (from
  `pagefile.rs` and `preflight.rs`), `notices.rs` (from `preflight.rs` and `discover.rs`), `achievements.rs` and
  `achievements/catalog.rs` (from `achievements.rs`), `mfg.rs` (from `mfg_unlocker.rs` and `mods/pe.rs`), the moving of
  `shader_cache.rs` (from `gui.rs`), and the command, variables and preparations of a start in
  `src-tauri/src/toml_start.rs` (from `frontier.rs`, `launch.rs` and `mods/vise.rs`). `snapshots.rs` follows the idea of its
  `store.rs`. The names, words and reasons of the options are those of its shared settings crate
  (`engine/crates/suspect-settings-core`), and some of their descriptions in `ui/options.js` are based on its texts.

## Ideas and prior work

- The Linux build (experimental, `launcher/src-tauri/src/{platform,linux,pcinfo_linux}.rs`, `launcher/linux/`) follows the
  Linux layer of the launcher of skuza-oss/vodka v0.7.3 (`launcher/src-tauri/src/platform/linux`, GPL-3.0): Linux
  folders by the XDG rules, a start through the package's own script under Proton, the hardware read from
  /sys, /proc and the system's tools, and the Proton choice. The code here is written again for this launcher.
  Linux run scripts: see the release's own NOTICE (Mhyster/vodka-linux-amd, XiRIseven, LarpCity, HadesX23).

- Fetching only the needed entries of NVIDIA's Streamline archive by HTTP ranges follows Androtim's
  MiniXS `get-dlss`.
- The engine of V2.2 and later is built on earlier open-source work credited in that release's own NOTICE.
