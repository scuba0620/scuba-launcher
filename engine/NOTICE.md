# Scuba Engine - notices

The Scuba Engine is a modified version of the engine of VIctory Suspect 2.0.1 (https://github.com/DKSus17/Suspect,
commit 13e3708), licensed under GPL-3.0-or-later. It has been modified by the Scuba project since 2026-12-22. The
history of this repository shows every change. In short: its names, the in-game menu and monitor,
DLSS 5 and frame generation switched during play, and a change that lets mods run their commands.

Smooth frame pacing (`crates/scuba-gpu/src/frame/framepace.rs`) is the adaptive pacer of VODKA 0.9.0 by @MiB119 and
LarpedChimera (VODKA pull request 2566), GPL-3.0-or-later.

The real-time streaming order (`crates/scuba-hle/src/modules/dstorage/order.rs`, option `driving_detail`) follows ideas
of VODKA 0.9.0 and 0.9.1, GPL-3.0-or-later.

The nudge that makes the title take its saved HDR settings at the start
(`crates/scuba-hle/src/settings/hdr_fields.rs`) follows VODKA 0.9.0, GPL-3.0-or-later.

Hair colours read when their upload is recorded (`crates/scuba-gpu/src/hairtables.rs`) follow VODKA 0.9.2 (issue 4932,
pull request 1881, with credits there to @sanleesam, @pedrovl97-netizen, @fromthemoonx and @1tsethan), GPL-3.0-or-later.

The average of the nine samples in the two local shadow denoisers (`crates/scuba-shader/src/emit/by_hash/code.rs`, code
fingerprints b4e6f7a4f66fa67a and c06829c071375be2, and its test) is taken from larp-more-better 0.9.1, which adapted it
from VODKA (pull request 4057 by @Zedjones) and Tequila (46c20f77), all GPL-3.0-or-later.

The normal maps of concrete roads read without the upscaler's level bias (`crates/scuba-shader/src/emit/by_hash/code.rs`,
code fingerprint 394167a709426e5b, and its test; `SAMPLER_TWINS` in `crates/scuba-gpu/src/descriptor/host.rs`; `twin` in
`crates/scuba-gpu/src/sampler.rs`) are taken from Mandy (b24e78f7), which traced the cause with VODKA 0.9.1 (1951ae2 and
31f7b40, issues 4431 and 5267), all GPL-3.0-or-later. The option and its change during play were added here.

The clock of small water (`apps/scuba/src/water_clock.rs`) is taken from Mandy (762c88a6), with the comparison of the
title's calls from Tequila (89a0481f, after LarpSandwich Native), all GPL-3.0-or-later. The option was added here.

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

Where the source has code or findings of other projects, its comments point to the list at the end of this file.

## Libraries and runtime files

`packaging/licenses/THIRD-PARTY.txt` (in the package: `licenses\THIRD-PARTY.txt`) lists them with their licences.

## Code and findings of other projects, file by file

These credits stood in comments of the source. Each project named is GPL-3.0 or GPL-3.0-or-later. Pull requests and issues
called "larp" or "Vodka" are of the projects of those names.

- `apps/scuba/src/bench_route.rs`: Verified GTA VI Series X 1.0.2.1 script native handlers (cross-checked against `natives-1794606036.json` and `larp-frontier/docs/title-interfaces.md`).
- `apps/scuba/src/first_person_fov.rs`: See also larpcity/larp#490 for the horizontal 16:9 convention.
- `apps/scuba/src/mods.rs`: Mods that compare the title's critical section with the console's code when they start, and stay off where it is another: Spotify Radio up to 2.0.1 (alexguale0508/LARP-SpotifyRadio, whose pull request 12 is about this).
- `apps/scuba/src/ultrawide.rs`: (VIctory Suspect 2.0.0 had its own patches of the title's picture; two sets of them would change the same code twice.)
- `apps/scuba/src/weather.rs`: One weather choice, `SCUBA_WEATHER=off|fix|varied` ([`choice`]): `off` is the game's own weather, which follows the story chapters, and nothing here or in `scuba_weather` is installed; `fix` is these fixes; `varied` is the ...
- `crates/scuba-gpu/src/barriers.rs`: (After larp-more-better's pull request 551: a long list of dispatches with no barrier can lose an NVIDIA card.)
- `crates/scuba-gpu/src/cardmem.rs`: Ported from larpcity (#6865), with livingprism's step past the budget.
- `crates/scuba-gpu/src/descriptor/host.rs`: Bytes a typed buffer view reaches past the last element the title gave it, within its host copy ([`elements_inside`] still bounds it there; owned copies are whole 64 KiB; larp #5522 — fixes stale fog/cloud tiles in open sky).
- `crates/scuba-gpu/src/dlss.rs`: Native 1.0x DLAA preserves exact output dimensions (e.g. `1920x1080` instead of truncating to `1920x1072`, Vodka `b419376`).
- `crates/scuba-gpu/src/dlssfg.rs`: Copy-slot pool for depth + motion vectors (`COPY_SLOTS = 12` matches Vodka headroom for record-ahead lists, submitted inputs, and Streamline/pacer holds).
- `crates/scuba-gpu/src/dlssfg.rs`: Deferred retirement and capture epochs (ported from Vodka #2918 / 0e53bc9). `PENDING` serializes queue changes and publication; `COPIES` never nests with `PENDING`.
- `crates/scuba-gpu/src/frame/framepace.rs`: Adaptive blocking-flip controller of VODKA 0.9.0 (`larp-gpu/src/frame/framepace.rs`, GPL-3.0-or-later), by @MiB119 and LarpedChimera (VODKA PR #2566).
- `crates/scuba-gpu/src/framewarp/pose.rs`: Pose conditioning adapted from tomk134/vodka-fw via vodka@0f331e0 (GPL-3.0-or-later).
- `crates/scuba-gpu/src/hairtables.rs`: Follows VODKA 0.9.2 (GPL-3.0-or-later, `crates/larp-gpu/src/hairtables.rs`; credits in the engine's NOTICE).
- `crates/scuba-gpu/src/list/thin/adapt.rs`: Why: testers' A/Bs of the deferral (larpcity/larp#2837) split by machine.
- `crates/scuba-gpu/src/nr/opennr.rs`: From VIctory Suspect 2.0.0 (GPL-3.0-or-later): the direct calls by @Git-Uzair and @morphberry, the session mark after @0xNic11, the unlocker rule by @HombaGay420.
- `crates/scuba-gpu/src/nr/opennr/caller.rs`: From VIctory Suspect 2.0.0 (GPL-3.0-or-later), adapted there from @Git-Uzair's and @morphberry's work.
- `crates/scuba-gpu/src/nr/opennr/digest.rs`: From VIctory Suspect 2.0.0 (GPL-3.0-or-later).
- `crates/scuba-gpu/src/nr/scale.hlsl`: The resolve and its limit are VIctory Suspect 2.0.0's (its `nr/shader.hlsl`; resolution scaling by Jx275), without that shader's display encoding: here the model runs on the upscaled picture before the title's tone mapping, as the engine has it.
- `crates/scuba-gpu/src/nr/scale.rs`: After VIctory Suspect 2.0.0's `dlss::nr` (GPL-3.0-or-later; resolution scaling by Jx275), which ran on the finished picture at the present.
- `crates/scuba-gpu/src/pipeline/samplers.rs`: Ported from VIctory Suspect 2.0.0.
- `crates/scuba-gpu/src/reflex.rs`: As VODKA 0.9.0's (GPL-3.0-or-later). [`present_begin`] does not mark it again.
- `crates/scuba-gpu/src/rrhit.rs`: Ported from rickestrickster/larp v1.3.0-rr-release (GPL-3.0-or-later, `crates/larp-gpu/src/dlssrr.rs` `snapshot_hit_distance`), its camera and specular motion vector parts left out.
- `crates/scuba-gpu/src/rrhit.rs`: (verified against Vodka `rr.rs:318-346`).
- `crates/scuba-gpu/src/rt/off.rs`: Ported from VIctory Suspect 1.2.0 (its `rt.rs`: `off`, `answer_off`, `make_empty`).
- `crates/scuba-gpu/src/sampler.rs`: VIctory Suspect 2.0.0's "crisp": favours far detail.
- `crates/scuba-gpu/src/sampler.rs`: VIctory Suspect 2.0.0's "crisp": the render scale's own level less up to one more as the scale falls under 1 (all of it from two thirds), to -2.5 at most.
- `crates/scuba-gpu/src/vramzones.rs`: Ported from VIctory Suspect 2.0.0 (GPL-3.0-or-later).
- `crates/scuba-gpu/src/xefg.rs`: Ported from MrEikka/jaxe (GPL-3.0, as larp), `crates/jaxe-gpu/src/xefg.rs`.
- `crates/scuba-hle/src/discord.rs`: Discord Rich Presence (ported from victory-beta22 `apps/victory/src/discord_presence.rs`, unchanged in what it does): an optional local helper, isolated from rendering and title memory.
- `crates/scuba-hle/src/modules/dstorage.rs`: Release the file handle before taking the scheduler lock and before `Lanes::finish` publishes status completion (larp #5461).
- `crates/scuba-hle/src/modules/dstorage.rs`: Our file object for a file-backed request (`None` for memory sources, unsupported options that never dereference `source`, or null; larp #5461).
- `crates/scuba-hle/src/modules/dstorage.rs`: A queued read request, holding a reference on its file source (if any) so releasing an `IDStorageFile` after enqueueing cannot free it while the request is still queued or running (larp #5461).
- `crates/scuba-hle/src/modules/dstorage/order.rs`: The idea of both is VODKA's (the polled barrier's rule and its limits from 0.9.0, the submission order from the notes of 0.9.1), GPL-3.0-or-later.
- `crates/scuba-hle/src/modules/gameinput/menu.rs`: (Both on one pad: after readmet3xt-lab/Beer-by-Foxhound 58ac30e, GPL-3.0-or-later.)
- `crates/scuba-hle/src/modules/gameinput/own/native.rs`: Ported from VIctory Suspect 1.2.0 (`native_actions.rs`).
- `crates/scuba-hle/src/modules/gameinput/own/padmap.rs`: Scuba's gamepad button remaps (`[scuba] pad_a` to `pad_right`; first in VIctory V2.1): what the title gets when a host pad's button is pressed.
- `crates/scuba-hle/src/modules/gameinput/own/play.rs`: Reads only; ported from VIctory Suspect 1.2.0 (`mouselook.rs`).
- `crates/scuba-hle/src/modules/xasync.rs`: A queued callback (either a task-queue callback or an async completion routine; larp #5490).
- `crates/scuba-hle/src/modules/xasync.rs`: Read and retain before publishing: once the status is set (or `OP_CLEANUP` runs), the title may free or reuse the block and close its queue handle (larp #5490).
- `crates/scuba-hle/src/settings/hdr_fields.rs`: What they do, measured on HDR10 captures of one scene for VIctory Suspect 2.0.0 (where this comes from): a peak of 400, 1000 and 2000 took the brightest pixel to about 450, 1050 and 1950 nits; a black level of 0, 50 and 100 the ...
- `crates/scuba-hle/src/settings/hdr_fields.rs`: The title sometimes misses its saved HDR settings at the start and shows a dim picture until one of them changes (the finding and the way out are VODKA's, GPL-3.0-or-later).
- `crates/scuba-hle/src/settings/own_fields.rs`: Ported from VIctory Suspect 1.2.0 (`apply_fps_mode`, `apply_rt_preset`, `apply_draw_scale`).
- `crates/scuba-settings-core/src/presets.rs`: The modes of VIctory Suspect 2.0.0, in the order of the `picture_mode` option's words after `custom`.
- `crates/scuba-settings-core/tests/beta_options.rs`: Every option of VIctory Suspect 2.0.0 (its F10 table, 173 keys, with their values) and where a player finds it now: in the engine's registry, among the title's raw fields, or among Scuba's own options.
- `crates/scuba-shader/src/emit/bitcode.rs`: Cone split adapted from Arkenoz's vodka PR #1141 (1dad346e).
- `crates/scuba-shader/src/emit/bitcode/opt/flm3.rs`: Vodka-aligned `normalize(v)` clamp (`v * rsqrt(dot(v, v))` -> `v * rsqrt(max(dot, FLT_MIN))`): when `Rsqrt(dot)` over a sum of finite squares is consumed only by `Mul(r, c)` where `c == 0` whenever all square terms are zero (plus ...
- `crates/scuba-shader/src/emit/bitcode/opt/flm3.rs`: Vodka-aligned shallow non-finite taint check (`may_be_non_finite`, depth 2..4): taints only direct non-finite producers (`SDiv` without nonzero denom, unbounded `Exp`/`Log`/`Rsqrt`, non-finite constants), propagating through ...
- `crates/scuba-shader/src/emit/bitcode/opt/guarded.rs`: Adapted from @frizzynero (nerofrizzy/Whiskey v0.1.1) and vodka-upstream.
- `crates/scuba-shader/src/emit/by_hash.rs`: Opaque RT reflection denoiser shaders (`SCUBA_RR_RT_BLEND`, rickestrickster/larp v1.3.0-rr-release).
- `crates/scuba-shader/src/emit/by_hash/code.rs`: Wide-tile coordinates adapted from jhonboy123 / vodka PR #303 and plt-ops PR #2534.
- `crates/scuba-shader/src/emit/lower.rs`: A program that exports a strict subset of its enabled rows keeps the direct mapping (larp #3260, #3259).
- `crates/scuba-shader/src/emit/lower.rs`: `SCUBA_COHERENT_VIEWS` (larp #1119): the UAVs of a compute program that hands data between its threads over group barriers are globally coherent.
- `crates/scuba-shader/src/emit/lower.rs`: The console's range check gives zero for bytes past the title's view; for programs in `by_hash::BOUNDED_SCALAR_READS` (mirror makeup decoration blur, larp #3261), a computed-offset read takes its entry as a slot alone so D3D12 enforces the view's bounds.
- `crates/scuba-shader/src/emit/mod.rs`: Default ON (`Full`) on non-AMD (NVIDIA/offline) and OFF on AMD, matching Vodka `mod.rs:315-328`.
- `crates/scuba-shader/src/emit/mod.rs`: Default ON on non-AMD (NVIDIA/offline) and OFF on AMD, matching Vodka `mod.rs:315-328`.
- `crates/scuba-shader/src/emit/mod.rs`: Whether Vodka-style depth-3 finite-taint legacy-mul pruning (`SCUBA_FLM3_FAST`) is active. `0`/`off` keeps strictly sound `FLM3` (`Log` positive-bound fix + 2048 budget); `1`/`on` enables depth-3 finite-taint while strictly ...
- `crates/scuba-shader/src/emit/mod.rs`: Master switch for Wave C Lane 4 (Vodka Bucket D) default-ON `opt.rs` passes (`SCUBA_WAVEC_OPT`).
- `crates/scuba-shader/src/emit/partial_wave_tests.rs`: Regression tests for masked binary16 wave sums on 64-lane hosts (vodka PR #1629) and AMD WGP globally coherent UAV lowering (`SCUBA_COHERENT_VIEWS`, larp #1119).
- `crates/scuba-shader/tests/wavec_bucket_d.rs`: Wave C Lane 4 (Vodka Bucket D) verification, 2,527-corpus `dxv` gate, and 16-target `sm_120` SASS dump harness.
- `crates/scuba-weather/src/lib.rs`: Ported from Beer 0.13.0 by Foxhound (`crates/beer-weather`, GPL-3.0-or-later), which vendored GPL-3.0-or-later source at its version 0.1.1 and modified it to run inside the host process: scuba passes the title's image base once ...

Also credited by the engine this one is based on, for its release 0.8.1: clank, reium, dabiin and pawl.
