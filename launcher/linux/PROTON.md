# NVIDIA on Linux with Proton · 2.0.1

This optional profile targets the **Windows engine running under Proton**. The native Linux launcher remains on 1.x. A community member reported the settings below. We tested the helper with synthetic inputs. We have not verified rendering, HDR or frame generation on Linux.

Use [proton.py](proton.py) from this tag with Python 3.9 or later. Run as your own user. Keep your existing game command, Wine prefix, data and cache paths. The helper does not download drivers, clear caches, edit your registry or change system defaults.

## Start with the small profile

Preview the per-process environment without starting the game.

```sh
python3 launcher/linux/proton.py --preview
```

Prefix your working command with the helper. For instance, in Steam launch options use the absolute path and leave the command placeholder intact.

```text
python3 "/full/path/to/Suspect/launcher/linux/proton.py" -- %command%
```

This sets `PROTON_ENABLE_NVAPI=1` and requests `DXVK_NVAPI_DRS_SETTINGS=0x001ABC0F=0x80000000`. The latter reports a 2 GiB shader heap setting through [DXVK-NVAPI](https://github.com/jp7677/dxvk-nvapi#configuration) instead of the 512 MiB value reported on the affected setup. It does not reserve 2 GiB or guarantee that the host driver changes its allocation. Other DRS overrides are retained.

## NVIDIA libraries

Download the official [Streamline 2.14.16 SDK](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16) separately and review NVIDIA's terms. Close the game and use the extracted engine folder containing victory-suspect.exe.

```sh
python3 launcher/linux/proton.py --sdk "$HOME/Downloads/streamline-2.14.16.zip" --engine "/path/to/engine"
```

The importer verifies sizes and SHA-256 against the Windows launcher's pins before writing the nine DLLs and three notices. It refuses to overwrite different files. The dlss folder receives nvngx_dlss.dll and nvngx_dlssd.dll. The streamline folder receives nvngx_dlssg.dll, sl.common.dll, sl.dlss.dll, sl.dlss_g.dll, sl.interposer.dll, sl.pcl.dll and sl.reflex.dll. The separate Neural Rendering model is outside this SDK. Do not mix DLLs from different builds.

## Black lighting or shadows

Back up the game's prefix first. In a Wine setup, use the same Wine build and an explicit, existing prefix. For Steam, use Protontricks with the correct app ID instead. Do not install into the default prefix by accident.

```sh
WINEPREFIX="/absolute/path/to/the/game/pfx" winetricks -q d3dcompiler_47
```

Then add `--native-compiler` before the helper's `--` separator. This sets `WINEDLLOVERRIDES="d3dcompiler_47=n"` while preserving unrelated overrides. Remove the flag if the library cannot load. Restore the prefix backup to undo installation.

## HDR and trees

- On compatible [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom) versions try `--wayland` first. Use an HDR-capable monitor and compositor. Current builds can detect HDR automatically.
- For older setups the reported `--legacy-hdr` profile sets `PROTON_ENABLE_WAYLAND=1`, `PROTON_ENABLE_HDR=1` and `DXVK_HDR=1`. Remove it if whites clip or the screen looks faded.
- To test trees, choose Tree tessellation in F10 and add `--trees` to allow it with `SUSPECT_ALLOW_TREE_TESSELLATION=1`. In suspect.toml the current option is `tree_tessellation = true` under `[graphics]`. Older settings called it `tree_tessellation_enabled = on`. Restart after changing it. It can cause foliage flicker and increase GPU load. Keep it off when diagnosing shadows.

## Frame generation and Wine

One tester used a DWORD named `HwSchMode` with value `2` in the Wine prefix under `HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\GraphicsDrivers`. This changes the answer to a compatibility check. It cannot activate Windows hardware scheduling on Linux or ensure frame generation works. The helper leaves this setting alone. If reproducing the report, use only a disposable copy of the game's prefix and its own Wine registry editor. Return to the original prefix to undo the experiment. Leave frame generation off if it remains unsupported.

To remove the process settings, remove the helper from your launch command. For support include the Proton build, GPU and driver, desktop session, chosen flags and the last startup message. Keep private paths and account information out of public reports.
