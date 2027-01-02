# Scuba Hyperdrive - what is in this package

Each part was made by its own author and is here unchanged, under its author's own terms. None of them is part of Scuba's
source, and none of their authors endorses Scuba.

| Part | Files | Terms |
|---|---|---|
| The engine, by another developer, with the libraries it came with | everything not named below | closed source; its libraries' licences are in `bin/licenses` |
| worldsmith by worldsmithh and the worldsmith contributors, art by Cavs (<https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI>, 2026.12.30) | `bin/mods/worldsmith.dll` | GPL-3.0-or-later, `licenses/worldsmith` |
| The engine's mod loader, 0.3.6 | `bin/avrt.dll` | GPL-3.0, `licenses/mod-loader` |
| ReShade 6.8.0 with add-on support, by Patrick Mours (<https://reshade.me>) | `bin/dxgi.dll` | BSD-3-Clause, `licenses/reshade` |
| RenoDX DLSS 5 add-on 10.8.0 (<https://github.com/RankFTW/rhi-repo>) | `bin/renodx-dlss5.addon64` | closed source, no licence published |
| NVIDIA DLSS 5 model, 310.8.SF-v2 as published at <https://github.com/RankFTW/rhi-repo> | `bin/nvngx_dlssnr.dll` | NVIDIA Corporation |

`bin/ReShade.ini` holds the settings ReShade and the add-on start with.

The source of the parts under the GPL is `hyperdrive-1-source.zip`, on the same release page as this package.
