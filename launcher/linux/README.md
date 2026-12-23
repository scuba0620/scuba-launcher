# Scuba Launcher for Linux

**Windows engine 2.0.1 on Proton** - [Optional NVIDIA profile, SDK import and HDR guide](PROTON.md). The native Linux client below remains experimental on 1.x.

The launcher runs the Windows engine through Proton with umu-launcher. Linux support is experimental. Releases are tested on Windows only.

The installer builds the [Linux client](../../launcher-linux/PLATFORM.md) from `launcher-linux/`. This client remains on version 1.1.0. The native Windows launcher has its own release cycle. Keep the full checkout so Cargo can read the shared source in legacy/1.x/engine. The Windows 2.0.1 release does not update this experimental client.

## Install

1. Install the dependencies:

   ```sh
   # Arch (umu-launcher is in multilib)
   sudo pacman -S --needed base-devel git rust webkit2gtk-4.1 cabextract vulkan-tools xorg-xrandr umu-launcher

   # Fedora 44
   sudo dnf install gcc git pkgconf-pkg-config rust cargo webkit2gtk4.1-devel cabextract vulkan-tools xrandr

   # Debian 13, Ubuntu 24.04 or newer (their own Rust is older than the 1.98 the build needs)
   sudo apt install build-essential git pkg-config libwebkit2gtk-4.1-dev cabextract vulkan-tools x11-xserver-utils rustup
   rustup default stable
   ```

   On Fedora, Debian and Ubuntu, install umu-launcher from [its releases](https://github.com/Open-Wine-Components/umu-launcher/releases).

   The launcher reads the primary monitor's resolution and refresh rate with `xrandr`, and without it falls back to the first connected monitor's preferred resolution, with no refresh rate.

2. Build and install the launcher:

   ```sh
   git clone https://github.com/scuba0620/scuba-launcher.git
   cd scuba-launcher
   bash launcher/linux/install.sh
   ```

3. Start **Scuba Launcher** from the applications menu. The first start downloads Microsoft's shader compiler and prepares the shaders, which takes several minutes. The menu entry's **Play** action starts the game without the launcher window.

## Update

```sh
cd scuba-launcher
git pull
bash launcher/linux/install.sh
```

Then restart the launcher.

## Remove

```sh
cd scuba-launcher
bash launcher/linux/install.sh --remove
```

Then delete the `Scuba` folder. Saved games, engine versions and the Proton prefix stay in `~/.local/share/ScubaPrivate2`. Deleting that folder removes them for good.

## Configuration

- Data folder: `~/.local/share/ScubaPrivate2` (follows `XDG_DATA_HOME`). Set `SCUBA_ENGINE_HOME` to use another one.
- Settings and logs: `launcher/config.json` and `logs/` in the data folder.
- Window: the launcher draws its window on the CPU, so the card's memory stays free for the game. To draw it on the card as before, set `WEBKIT_DISABLE_DMABUF_RENDERER=0` before you start the launcher.
- Proton: the launcher looks in Steam's folders. Tested with GE-Proton11-19. To use a Proton from elsewhere, choose its folder on the Proton page (kept as `linux_proton` in `config.json`) or set `PROTONPATH`.
- Descriptor heap: GE-Proton turns `VK_EXT_descriptor_heap` off on NVIDIA's driver, and without the extension the game can lose the graphics device. With GE-Proton on NVIDIA's driver, the launcher sets `PROTON_VKD3D_DESCRIPTOR_HEAP=1`, which keeps the extension on. To decide yourself, choose On or Off on the Proton page (kept as `linux_descriptor_heap` in `config.json`).
- Fault report: the switch on the Proton page (kept as `linux_fault_report` in `config.json`) adds `fault` to `VKD3D_CONFIG` and sets `VKD3D_DEBUG=err`, or keeps a level you set other than `none`. When the game then loses the graphics device, vkd3d-proton writes its fault report to the run's `logs/*-runtime.log.proton.log`. Turning it on prepares the shaders again on the next start, which takes minutes and several GB. With it on, the launcher also keeps the NVIDIA driver's Xid lines from the kernel log of the run, read with `journalctl -k` when the run ends, up to the process they name. The id and name of the process and the rest of the line are left out, because a process name can hold a comma and text that reads like the driver's own. The report on the Diagnostics page lists them.
- NVIDIA shader cache: the game keeps its own in `proton/shadercache/nvidiav1` in the data folder, where one set of the game's shaders takes about 1.2 GB and an engine update adds a new set. The driver cannot index a cache file past 4 GiB. When a file there reaches that size, the launcher empties the folder before the next start, and the driver compiles the shaders once more at that start. In the shared `~/.cache/nvidia/GLCache` it was often trimmed or lost, and the loading screen then waited while the driver compiled every shader again. After you update from a launcher that used `GLCache`, two of the first three starts compile them again (about 2.5 and 2 minutes on the test PC). **Storage → NVIDIA driver cache → Delete** empties both folders. To use another folder, set `__GL_SHADER_DISK_CACHE_PATH`. The launcher never empties that folder.
- Xalia: the launcher sets `PROTON_USE_XALIA=0`, because Proton's Xalia helper can take the game's shader cache file. To keep Xalia on, set `PROTON_USE_XALIA=1`.

## Limitations

- No self-update or NVIDIA driver profile.
- Under Proton, Streamline logs Reflex sync errors because the translation layer does not implement Reflex sync. Frame generation still presents.
- The mod menu is untested under Proton.
