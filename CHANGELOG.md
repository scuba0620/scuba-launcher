# Changelog

Notable changes in each version. The launcher and the engine have their own version numbers, because an update to one often leaves the other as it is.

## 2.1.7 - 2026-12-23

The engine is still 2.0.3.

### Changed
- With DLSS 5 on and its model missing, the launcher looks for the model on the PC by itself.

### Fixed
- After an engine update, the launcher said that the DLSS 5 model was missing until the game was started once.
- The warning about the model is shown only when DLSS 5 is on.

## 2.1.6 - 2026-12-23

Includes engine 2.0.3.

### Added
- Ray tracing quality has a new choice, "Crisp, smooth light". It has the reflections of Crisp and the indirect light of the game, which is less grainy in dark places. Crisp is unchanged.

## 2.1.5 - 2026-12-23

Scuba Private is now called **Scuba**. Includes engine 2.0.2.

### Added
- Smooth frame pacing, off by default. It evens out short and long frames when the game cannot reach the frame rate limit, and can be switched during play in the F10 menu under Performance. It rests while frame generation is on.

### Changed
- The new name in the launcher, the in-game menu, the performance monitor and Discord.
- The program to download is now `Scuba-Launcher.exe`. Existing installations update as before and keep their folders, saves, settings, mods, backups and shortcuts.

## 2.1.4 - 2026-12-23

Withdrawn. Its engine was published without a version number, so it could not be installed. Everything in it is part of 2.1.5.

## 2.1.3 - 2026-12-23

### Added
- Go back to an earlier version of the launcher, together with the engine it was used with. The last three are kept.
- The DLSS, frame generation and Reflex files are downloaded from NVIDIA's release page and checked.
- The DLSS 5 model is found in other launchers on the same PC.

### Changed
- A version you went back from is not offered again. The next one is.

## 2.1.2 - 2026-12-23

First public release. Includes engine 2.0.1.

### Added
- Signed updates from GitHub, installed in one click.

### Changed
- The in-game settings menu is drawn as a solid panel, so it costs less while it is open.

## 2.1.1 - 2026-12-23

### Added
- Settings can be brought over from an earlier installation without changing saves.

## 2.1.0 - 2026-12-23

### Added
- Saved games from every compatible launcher on the PC, with mission name and time.
- Copying a save from another launcher.
- Buttons that open the saves, mods and screenshots folders.

## 2.0.0 - 2026-12-22

### Added
- New design for the launcher, the settings menu and the performance monitor.
- Separate folders for each installation, so versions can be used side by side.

## 1.1.0 - 2026-12-22

### Added
- DLSS 5 and frame generation can be switched while playing.
- A new settings menu, made for controllers.

### Fixed
- Commands of the WorldSmith mod that did not run.

## 1.0.0 - 2026-12-22

- First version, with the DLSS 5 color fix.
