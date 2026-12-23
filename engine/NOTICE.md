# Scuba Engine - notices

The Scuba Engine is a modified version of the engine of VIctory Suspect 2.0.1 (https://github.com/DKSus17/Suspect,
commit 13e3708), licensed under GPL-3.0-or-later. It has been modified by the Scuba project since 2026-12-22. The
history of this repository shows every change. In short: its names (`scripts/rename.py`), the in-game menu and monitor,
DLSS 5 and frame generation switched during play, and a change that lets the WorldSmith mod run its commands.

Smooth frame pacing (`crates/scuba-gpu/src/frame/framepace.rs`) is the adaptive pacer of VODKA 0.9.0 by @MiB119 and
LarpedChimera (VODKA pull request 2566), GPL-3.0-or-later.

The real-time streaming order (`crates/scuba-hle/src/modules/dstorage/order.rs`, option `driving_detail`) follows ideas
of VODKA 0.9.0 and 0.9.1, GPL-3.0-or-later.

The nudge that makes the title take its saved HDR settings at the start
(`crates/scuba-hle/src/settings/hdr_fields.rs`) follows VODKA 0.9.0, GPL-3.0-or-later.

Hair colours read when their upload is recorded (`crates/scuba-gpu/src/hairtables.rs`) follow VODKA 0.9.2 (issue 4932,
pull request 1881, with credits there to @sanleesam, @pedrovl97-netizen, @fromthemoonx and @1tsethan), GPL-3.0-or-later.

The original notice follows, as its authors wrote it.

---

# NOTICE

VIctory Suspect's engine is free software under the GNU General Public License, version 3 or later (`LICENSE`).

## What it is based on

This is a modified version of **larp-more-better v0.8.1** (commit 82a3657a, engine ec5b73a), GPL-3.0-or-later:
https://github.com/larp-more-better/larp-more-better. That program is based on **larp-frontier** by CuddlyBlanket
(commit 3355eda, GPL-3.0-or-later): https://git.gtahub.st/cuddlyblanket/larp-frontier.

Their own credits, with everyone who worked on each release, are kept word for word in
`docs/upstream/CREDITS.md` (in the package: `licenses\UPSTREAM-CREDITS.md`).

## What was changed

Modified by Suspect since 2026-12-22:

- The program, its crates, switches, settings file, folders and texts carry VIctory Suspect's names.
  `mantenimiento/importar_motor.py` in the source makes that change and lists it.
- The F9 monitor and the F10 menu are VIctory Suspect's, over the engine's own settings.
- Functions of VIctory Suspect 1.2.0 and 2.0.0 beta that this engine did not have were added, off or neutral until
  the player chooses them. Their options are the `[suspect]` section of `suspect.toml`.

The parts taken from VIctory Suspect's earlier engine descend from VIctory Bogdy V2.5.0 (GPL-3.0-or-later), modified by
Suspect since 2026-12-16, and, through it, from other GPL-3.0 programs. Their notice, with every author, is in
`docs/upstream/NOTICE-previous-engine.md` (in the package: `licenses\PREVIOUS-ENGINE-NOTICE.md`). The names of files in it
were brought up to this program's on 2026-12-22; it says there what else was changed.

DLSS 5 on RTX 20, 30 and 40 cards runs with the openNR build of clshortfuse (https://github.com/clshortfuse/openNR). The
engine's calls of it are after Git-Uzair and morphberry, the mark of a session that did not end well after 0xNic11, the
rule for frames of the MFG Unlocker after HombaGay420, and the smaller working size after Jx275.

Comments in the source that credit other projects or name their issues are left as their authors wrote them.

## Libraries and runtime files

`packaging/licenses/THIRD-PARTY.txt` (in the package: `licenses\THIRD-PARTY.txt`) lists them with their licences.