**Windows v2.0.1** · [Setup](v2.0.1/release/README.txt) · [Changes](v2.0.1/release/notes.md) · [Español](v2.0.1/release/notas.md)

## Build the 2.0.1 Windows release

Start at the repository root with a clean Windows checkout. Install the Rust toolchain specified in [rust-toolchain.toml](../engine/rust-toolchain.toml), MSVC with the C++ tools, the Windows SDK with DXC and WebView2.

Run [build-engine.ps1](../scripts/build-engine.ps1) and [build-launcher.ps1](../scripts/build-launcher.ps1) in PowerShell. Outputs go to build/engine and dist/launcher. These developer builds do not include the gameplay training step for the PGO release. See [engine credits](../engine/NOTICE.md), [launcher credits](../launcher/NOTICE.md) and [the VISE patch](../vise/suspect.patch).

Alternatively, download the [2.0.1 source archive](https://github.com/DKSus17/Suspect/releases/download/v2.0.1/VIctory-Suspect-v2.0.1-source.zip) and follow its root README. That tree includes the 2.0.1 engine, launcher, build scripts and VISE patch. The previous build instructions below apply to the 1.x tree.

Use Windows x64, PowerShell 7, Git, Visual Studio 2022 Build Tools with Desktop development with C++ and the Rust toolchain specified in the archive. Follow the source README to initialize the extracted tree before running the build scripts. The PGO steps are documented in the source archive under scripts/build-engine-pgo.ps1.

---

**1.x archive**


![VIctory Suspect · Development](media/dev.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Build from source on Windows

For a ready-to-play package, follow [Installation](INSTALLATION.md). These instructions cover the Windows x64 build scripts. To build the launcher on Linux, follow the [Linux launcher guide](../launcher/linux/README.md).

## Prerequisites

- Git and PowerShell 7. Windows PowerShell 5.1 is unsupported.
- Visual Studio 2022 or Build Tools with **Desktop development with C++**.
- Windows SDK 10.0.26100 for `rc.exe` and `dxc.exe`. The 10.0.19041 compiler is too old. Set `DXC` to an alternate compiler path if needed.
- Rust 1.98.1 via rustup with the `x86_64-pc-windows-msvc` target. The [engine toolchain](../legacy/1.x/engine/rust-toolchain.toml) pins this version.
- Internet access for the first dependency download.

## Build the engine and launcher

Use a clean checkout. The scripts use the Git commit for build metadata. If you extracted a source ZIP, initialize Git in a clean source-only folder and commit the source before building. Run these commands from the repository root in PowerShell 7.

```powershell
pwsh -File .\scripts\build-engine.ps1
$env:RUSTUP_TOOLCHAIN = '1.98.1'
pwsh -File .\scripts\build-launcher.ps1 -NoMenu
```

The engine goes under `build\engine`. The launcher goes under `dist\launcher`. Check the generated `build-info.json` for the source revision.

### Optional menu

The command above omits the menu. For a bundled build, [build the menu](../legacy/1.x/scripts/build-menu.ps1) first with its required `-Source` Git checkout and `-ViceHook` DLL path. Then run the launcher script without `-NoMenu`. The launcher build checks the menu archive against its recorded checksum.

### Packaging

[package-engine.ps1](../legacy/1.x/scripts/package-engine.ps1) takes the built engine directory as `-Artifact` and a matching unpacked runtime directory as `-RuntimeDlls`. It checks pinned runtime files. Keep the original ZIP intact if you also intend to install it through the launcher.

[package-release.ps1](../legacy/1.x/scripts/package-release.ps1) prepares a local release directory. Supply the engine, launcher, license files and a guide directory containing both `README.txt` and `LEEME.txt`. The [v1.0.1 guide directory](v1.0.1/release/) is a historical example. Use the current release guides when packaging v1.2.0. Review the [engine](../legacy/1.x/engine/NOTICE.md) and [launcher](../legacy/1.x/launcher/NOTICE.md) notices before distribution.

The [Windows installation guide](INSTALLATION.md#windows) and [Spanish guide](GUIA.md) describe the v1.2.0 player setup. For an equivalent release build, check the selected menu revision, the optional FSR provider and its license, and the public Discord application ID. Keep the optional provider separate from the official FSR files. Do not include game files, personal data or NVIDIA DLSS binaries.

## Preview the interface

With Node.js installed, run `node launcher/ui-preview/serve.mjs` from the root and open [the English preview](http://127.0.0.1:4173/?lang=en). It uses sample data. Stop the local server with Ctrl+C.

---

[← All guides](README.md) &nbsp; · &nbsp; [GitHub Actions →](AUTOMATION.md)
