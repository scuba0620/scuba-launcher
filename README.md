<div align="center">

<img src="docs/media/logo.png" width="150" alt="Scuba, a black tricolor puppy wearing a dive mask">

# Scuba

**A launcher and engine for playing your own copy of the game on Windows, with DLSS, frame generation, mods and save management built in.**

[![Latest release](https://img.shields.io/github/v/release/scuba0620/scuba-launcher?label=release&color=3cb6b4)](https://github.com/scuba0620/scuba-launcher/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/scuba0620/scuba-launcher/total?label=downloads&color=3cb6b4)](https://github.com/scuba0620/scuba-launcher/releases)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-3cb6b4)](LICENSE)

[**Download**](https://github.com/scuba0620/scuba-launcher/releases/latest) · [Changelog](CHANGELOG.md) · [Report a problem](https://github.com/scuba0620/scuba-launcher/issues/new/choose) · [Build from source](docs/BUILDING.md)

<br>

<img src="docs/media/home.webp" width="860" alt="The launcher's home page, with the last session's frame rate, the Play button and quick settings">

</div>

> [!IMPORTANT]
> No game files are included or linked. You need your own legally obtained copy of the game.

## Features

**Performance and image quality**
- DLSS, DLSS Ray Reconstruction, frame generation and Reflex, with FSR and XeSS as alternatives
- DLSS 5 and frame generation can be switched on and off while you play
- Raw reflections for Ray Reconstruction, for sharper reflections on water and glass
- Smooth frame pacing, which evens out short and long frames
- A color fix for DLSS 5, with a key to compare before and after
- HDR, ultrawide and ray tracing options, with presets for different cards
- An in-game settings menu (F10) and performance monitor (F9), both usable with a controller

**Scuba Hyperdrive (experimental)**
- A version made for the highest FPS, on a different engine. Its switch is beside the PLAY button, and the Mods page says which mods fit it
- DLSS 5 and the WorldSmith trainer (worldsmith by worldsmithh) are included
- Saved games carry over in both directions by themselves, with a backup before every change

**Saved games**
- Finds saves from other compatible launchers on your PC and lists them newest first
- Shows the mission name and the exact time of each save
- Copies a save from another launcher in one click, and never changes the original
- Backs up your saves before every change

**Mods**
- Switches for 53 mods that are downloaded from their authors and set up for you, and a place to add the files of 44 more
- A card in the game for each new mod, with how to start and its controls, and keys that do not get in each other's way
- After a game, which mods did not work and why
- A mods folder you can open from the home page
- One-time starts without mods, for tracking down a problem

**Updates**
- Updates install in one click, are cryptographically signed, and are checked before they run
- If a new version does not start, the previous one is restored automatically
- Go back to an earlier version at any time without losing saves or settings

<div align="center">
<br>
<img src="docs/media/saves.webp" width="860" alt="The saved games page, listing saves from several launchers with mission names and times">
<br><sub>Screenshots show sample data.</sub>
</div>

## Requirements

| | |
|---|---|
| **System** | 64-bit Windows 10 or 11 |
| **Graphics card** | NVIDIA GTX 16, RTX 20 or newer. DLSS needs an RTX card. AMD and Intel cards are not supported |
| **Storage** | At least 10 GB free for the shader cache, besides the game |
| **Runtime** | Microsoft Visual C++ Redistributable (x64). The launcher tells you if it is missing |
| **Game** | Your own copy, already on your PC |

## Installation

1. Download **`Scuba-Launcher.exe`** from the [latest release](https://github.com/scuba0620/scuba-launcher/releases/latest) and put it in a folder of its own.
2. Open it and choose your game folder.
3. Press **Download engine**. On RTX cards, the DLSS files then download from NVIDIA's own release page.
4. Press **Play**. The first start takes longer while the engine prepares its shaders.

Windows may show a "Windows protected your PC" message, because the program does not carry a paid code-signing certificate. Choose **More info**, then **Run anyway**. You can compare the file with the SHA-256 that GitHub lists beside each download.

## Controls

| Key | Action |
|---|---|
| **F10** | Settings menu |
| **F9** | Performance monitor: each press shows the next size |
| **F2** | DLSS 5 on or off, for comparing |
| **Insert** | Mod menu, when it is turned on |

## Questions

<details>
<summary><b>Where are my saves?</b></summary>

Press **Saves folder** on the home page. Every folder the launcher uses is listed under **Settings**, with a button that opens it.
</details>

<details>
<summary><b>An update caused a problem. What can I do?</b></summary>

Open **Versions**, find **Go back to an earlier version** and press **Switch**. Your saves are not touched. Please [report the problem](https://github.com/scuba0620/scuba-launcher/issues/new/choose) too, so it can be fixed.
</details>

<details>
<summary><b>Why is DLSS 5 unavailable?</b></summary>

DLSS 5 needs a model file from NVIDIA, `nvngx_dlssnr.dll`, that NVIDIA's public SDK does not include. The launcher uses the copy of another launcher on your PC if there is one. You can also add the file yourself on the **DLSS & NVIDIA** page.
</details>

<details>
<summary><b>The first start is slow, or the game stutters at first.</b></summary>

Shaders are prepared for your card and driver the first time they are needed, then kept. It gets smoother as you play, and starts again after a driver update.
</details>

<details>
<summary><b>What does the launcher send?</b></summary>

Update checks and downloads go to GitHub. The launcher does not upload your settings, saves or logs. Reports for troubleshooting are saved on your PC, and you decide whether to share them.
</details>

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) to get started and [docs/BUILDING.md](docs/BUILDING.md) to build the project.

## Credits

Scuba is a modified version of earlier free software and would not exist without the work of its authors. Who they are, what was changed and every license are in the notices for the [launcher](launcher/NOTICE.md) and the [engine](engine/NOTICE.md).

## License

Scuba is free software under the [GNU General Public License, version 3 or later](LICENSE). Third-party components keep their own licenses, listed in the notices above.

This is an independent, unofficial project. It is not affiliated with or endorsed by any game publisher or developer, Microsoft, NVIDIA, AMD or Intel. All trademarks belong to their owners.
