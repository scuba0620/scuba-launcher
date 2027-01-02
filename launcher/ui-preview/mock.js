// SPDX-License-Identifier: GPL-3.0-or-later
// For looking at the window in a browser, without the launcher's backend (`serve.mjs`). Never shipped.
// The numbers are made up, to fill the page; they are not measurements. The options of an engine with
// scuba.toml (?later) are the engine's own tables: PREVIEW_OPTIONS, written by the launcher's test
// `the_options_for_the_preview`.
'use strict';
{
  const q = new URLSearchParams(location.search);
  const now = Math.floor(Date.now() / 1000);
  const row = (page, group, key, ...values) => ({ page, group, key, values });
  const engine = (tag, source = 'local') => ({ tag, version: tag.slice(1), source, exe_sha256: '0', installed: now - 86400, missing: [] });
  const stats = (f) => ({ avg_fps: f, low1_fps: f * 0.7, low01_fps: f * 0.5, mean_ms: 1000 / f, median_ms: 980 / f, p95_ms: 1300 / f, p99_ms: 1600 / f, seconds: 900, frames: 30000, over_50: 40 });
  const session = (id, f, outcome = 'clean', more = {}) => ({ id, engine: 'v1.0.0', exe_sha256: '0', gpu: 'RTX 3070', driver: '621.47', label: '', log: 'x', outcome, exit_code: 0, settings: { upscaler: 'dlss' }, stats: stats(f), advice: [], vram_state: 'ok',
    summary: { real_fps: f, world_fps: f * 0.95, minutes: 15.2, prep_ms: 7.8, gpu_ms: 27.1, gpu_wait_ms: 0.2, draws: 3473, hitches_100: 12, vram_peak_mb: 6210, vram_budget_mb: 7250, shared_peak_mb: 300, device_error: '' }, ...more });
  const sessions = [session(now - 3600, 33.6), session(now - 90000, 31.2, 'gpu', { vram_state: 'over', advice: ['textures', 'close_programs', 'dred'] }), session(now - 200000, 30.1)];
  sessions[1].summary = { ...sessions[1].summary, vram_peak_mb: 7600, device_error: 'DXGI_ERROR_DEVICE_REMOVED' };
  // ?later: an engine with scuba.toml (?running: with the game open; ?rich: presets, copies, changes made in F10 and
  // what came from the earlier engine).
  const later = q.has('later');
  const config = { fsr4xyz_enabled: false, lang: q.get('lang') || 'es', theme: q.get('theme') || '', odin: q.has('odin'), game_dir: q.has('new') ? '' : 'D:\\Games\\Example', selected: '', channel: 'stable', picture: 'series-s', options: { upscaler: 'dlss', upscaler_mode: 'quality' }, vram: { profile: q.get('vram') || 'auto', guard: true, target_pct: 0, kept_mips_mb: 0, stream_budget_mb: 0, card_budget_mb: 0, inflate_cache_mb: 0 }, experiments: {}, skip_intro: true, measure: true, dred: false, backups_dir: '', check_updates: true, close_to_game: true, hyperdrive: q.has('hyper'), hyper_dlss5: true, hyper_worldsmith: true, news_seen: '' };
  const MADE_UP = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="#7a4cd0" d="M0 0h8v8H0z"/><circle cx="4" cy="4" r="2.4" fill="#ffd447"/></svg>')}`;
  if (q.has('discord')) config.discord = { mode: q.get('discord'), joke: q.get('joke') || '', own: { kind: 0, name: 'Vice City Uber', details: 'Five stars, none of them good', state: 'Passenger screaming', image: 'https://example.com/a.png', image_text: '', badge: 'https://example.com/b.png', badge_text: '', no_time: false }, told: false };
  const onoff = ['off', 'on'];
  // ?card=20|30|40|50 (?rtx50 too; 30 by default); ?uw: a 21:9 screen; ?dlc: an add-on package found; ?nr: the DLSS 5 model there;
  // ?mfg: an MFG Unlocker chosen (?mfggone: chosen, then moved away); ?nohags: GPU scheduling off; ?nofsr: no FidelityFX runtime;
  // ?files: all of NVIDIA's files there (?somefiles: three still missing; else none).
  const series = q.has('rtx50') ? 50 : Number(q.get('card')) || 30;
  const rtx50 = series === 50;
  const uw = q.has('uw');
  const hags = !q.has('nohags');
  const unlocker = q.has('mfg') || q.has('mfggone') ? { path: 'D:\\Downloads\\MFGUnlocker.dll', there: !q.has('mfggone'), why: q.has('mfggone') ? 'mfg_missing' : '', sha256: q.has('mfggone') ? '' : '9f2c'.repeat(16), signed: false, signer: '' } : null;
  const native = !hags && series >= 40 ? 1 : { 50: 6, 40: 2 }[series] || 1;
  const features = { verdict: 'ok', dlss: true, dlaa: true, ray_reconstruction: true, reflex: true, frame_generation: native, frame_generation_why: native >= 2 ? '' : series >= 40 ? 'hags' : 'card', ray_tracing: true, neural_rendering: rtx50 ? 'native' : 'driver' };
  // `options::generation` of the backend, for the preview.
  const generation = (v) => {
    const n = parseInt(v, 10);
    if (!n || native >= n) return '';
    if (unlocker?.there && features.frame_generation_why !== 'hags') return 'unlocker';
    return n === 2 ? 'fsr' : 'stays_2x';
  };
  const fgValues = ['off', '2x', '3x', '4x', '6x'];
  const fgRow = { ...row('nvidia', 'fg', 'frame_generation', ...fgValues), notes: Object.fromEntries(fgValues.map((v) => [v, generation(v)]).filter(([, n]) => n)) };
  const screen = { width: uw ? 3440 : 1920, height: uw ? 1440 : 1080, aspect: uw ? '21:9' : '16:9', wide: uw, will: { auto: uw ? 'wide' : 'off', on: 'wide', off: 'off' }, size: '1920x1080', picked: false,
    sizes: { '1280x720': '16:9', '1920x1080': '16:9', '2560x1080': '21:9', '2560x1440': '16:9', '3440x1440': '21:9', '3840x2160': '16:9', '5120x1440': '32:9' } };
  const inGame = { values: { resolution: '1920x1080', ultrawide: 'auto', picture_mode: 'series-s', upscaler: 'default', upscaler_mode: 'quality', ray_tracing: 'full', motion_blur: 'on', reflex: 'on', ray_reconstruction: 'off', neural_rendering: 'off' }, profile: [] };
  // `nvfiles::FILES` by their place in a version; no `nvidia_files` without an engine, as the backend.
  const nvNames = ['dlss/nvngx_dlss.dll', 'streamline/nvngx_dlssg.dll', 'streamline/sl.interposer.dll', 'streamline/sl.common.dll', 'streamline/sl.dlss.dll', 'streamline/sl.dlss_g.dll', 'streamline/sl.reflex.dll', 'streamline/sl.pcl.dll', 'dlss/nvngx_dlss.license.txt', 'streamline/license.txt', 'streamline/reflex.license.txt', 'dlss/nvngx_dlssd.dll'];
  const nvMissing = q.has('files') ? [] : q.has('somefiles') ? [nvNames[1], nvNames[5], nvNames[11]] : nvNames;
  const nvidiaFiles = q.has('new') ? null : { present: nvNames.length - nvMissing.length, total: nvNames.length, missing: nvMissing, model: q.has('nr') };
  // ?own: a mod of the player's.
  const addons = [{ key: 'ultimate', state: q.has('dlc') ? 'installed' : 'not_found', folder: q.has('dlc') ? 'Game\\DLC\\Ultimate' : '' }, { key: 'vice_city', state: 'unknown_id', folder: '' }];
  // ?mods: some are on, and some of them failed. The list itself is the program's (serve.mjs).
  const modsOn = new Set(q.has('mods') ? ['vise', 'vicehook', 'x3gps', 'honest-races', 'focusloot', 'real-guns-names', 'golden-hour', 'phone-kit'] : []);
  const modsHad = new Set();
  const modsView = () => {
    const list = window.PREVIEW_MODS || [], bad = { focusloot: ['win_126', '[21:04:11.208] plugin FocusLoot.asi did not load (Windows error 126)'], 'golden-hour': ['script', '[ERROR] scripts/golden_hour_director.luau:212: attempt to index nil with \'x\''] };
    const name = (id) => list.find((m) => m.id === id)?.name;
    const said = (m) => (!modsOn.has(m.id) || !q.has('mods') || m.id === 'phone-kit' ? null : bad[m.id] ? { state: 'failed', why: bad[m.id][0], line: bad[m.id][1] } : { state: 'works', why: '', line: '' });
    return { last: q.has('mods') ? { at: now, outcome: 'crash', said: {}, suspects: ['golden-hour'] } : null, mods: list.map((m) => ({ version: '', into: '', needs: [], clashes: [], nsfw: false, note: '', also: '', how: '', keys: [], listed: false, rare: false, ...m, hyper: m.hyper || (['builtin', 'own'].includes(m.kind) ? 'no' : 'untested'), hyper_why: m.hyper_why || '', files: undefined, size: (m.files || []).reduce((n, f) => n + f.size, 0), on: modsOn.has(m.id), asked: true, ready: modsOn.has(m.id) || modsHad.has(m.id), from: '', needed_by: list.filter((o) => modsOn.has(o.id) && o.needs?.includes(m.id)).map((o) => o.name), replaces: modsOn.has(m.id) ? [] : (m.clashes || []).filter((c) => c.off && modsOn.has(c.id)).map((c) => name(c.id)), brings: (m.needs || []).filter((n) => !modsOn.has(n)).map(name), error: q.has('mods') && m.id === 'rip-advisor' ? 'offline' : '', said: said(m) })) };
  };
  const boot = () => ({
    settings_file: q.has('new') ? '' : later ? 'scuba.toml' : 'settings.ini',
    version: '2.0.0', label: 'v2.0.0', home: 'C:\\Users\\You\\AppData\\Local\\ScubaPrivate2', windows_lang: 'es', config, tier: 8, effective_tier: 8, game_ok: !!config.game_dir, busy: false, running: '',
    pc: { card: { name: { 20: 'NVIDIA GeForce RTX 2070', 30: 'NVIDIA GeForce RTX 3070', 40: 'NVIDIA GeForce RTX 4070', 50: 'NVIDIA GeForce RTX 5080' }[series], vram_mb: rtx50 ? 16303 : 8018, budget_mb: rtx50 ? 15200 : 7250, driver: '621.47', arch_name: { 20: 'Turing', 30: 'Ampere', 40: 'Ada Lovelace', 50: 'Blackwell' }[series] }, hybrid: false, width: screen.width, height: screen.height, refresh: 144, cpu: 'AMD Ryzen 5 5600X 6-Core Processor', cores: 6, threads: 12, ram_mb: 16309, free_ram_mb: 6709,
      hags, features },
    neural_model: q.has('nr'), fsr4xyz_available: !q.has('new') && !q.has('v100') && !q.has('nofsr') && !q.has('noint8'), fsr_runtime: !q.has('nofsr'), mfg_unlocker: unlocker, screen, in_game: inGame, addons,
    suggestion: { tier: 8, picture: 'series-s', options: [['upscaler', 'dlss'], ['upscaler_mode', 'balanced'], ['texture_detail', '1 level down'], ['ray_tracing', 'off'], ['draw_scale', '60%'], ['fps_mode', 'on'], ['reflex', 'on']], settings: [['graphics.upscaler_mode', 'balanced'], ['graphics.texture_detail', '1 level down'], ['scuba.fps_mode', 'on'], ['meta.console', 'series-s']],
      starts: [['smooth', 'perf', 'off'], ['balanced', 'balanced', 'off'], ['best', 'quality', 'on']].map(([key, mode, rr]) => ({ key, settings: [['graphics.upscaler', 'dlss'], ['graphics.upscaler_mode', mode], ['graphics.ray_reconstruction', rr], ['graphics.fg_multiplier', series >= 40 ? '2x' : 'off'], ['meta.console', 'series-x']] })) },
    options: [row('graphics', 'picture', 'resolution', '1280x720', '1920x1080', '2560x1080', '2560x1440', '3440x1440', '3840x2160', '5120x1440'), row('graphics', 'picture', 'ultrawide', 'auto', 'on', 'off'), row('graphics', 'picture', 'display_mode', 'borderless', 'windowed'), row('graphics', 'picture', 'hdr', 'auto', 'off', 'on'), row('graphics', 'detail', 'texture_detail', 'full', '1 level down', '2 levels down'), row('graphics', 'detail', 'anisotropy', '2x', '4x', '8x', '16x'), row('graphics', 'rt', 'ray_tracing', 'off', 'lite', 'full'), row('graphics', 'effects', 'motion_blur', ...onoff),
      row('nvidia', 'upscaling', 'upscaler', 'off', 'dlss'), row('nvidia', 'upscaling', 'upscaler_mode', 'native', 'ultra quality', 'quality', 'balanced', 'performance', 'ultra performance'), row('nvidia', 'upscaling', 'ray_reconstruction', ...onoff), row('nvidia', 'neural', 'neural_rendering', ...onoff), row('nvidia', 'neural', 'neural_rendering_scale', '100%', '75%', '50%'), row('nvidia', 'latency', 'reflex', 'off', 'on', 'boost'), fgRow,
      row('performance', 'limits', 'frame_rate', '20', '30', '40', '60', '120', 'unlimited'), row('performance', 'limits', 'vsync', ...onoff), row('performance', 'world', 'fps_mode', 'off', 'on', 'max'), row('performance', 'world', 'crowd_density', '25%', '50%', '75%', '100%', '125%'), row('settings', 'game', 'first_person', ...onoff), row('settings', 'game', 'discord_presence', 'off', 'on'), row('settings', 'game', 'monitor_corner', 'top left', 'top centre', 'top right', 'bottom left', 'bottom right'), row('settings', 'controller', 'ds_triggers', 'on', 'off', 'auto')],
    pictures: ['series-s', 'series-s-upscaled', '1080p-to-1440p', '1080p-upscaled', 'native-1440p', 'series-x'],
    experiments: [['SCUBA_NV_SKIP_EMPTY_DRAWS', ['1'], 'fps'], ['SCUBA_NV_CORE_THREADS', ['main', 'busiest'], 'fps'], ['SCUBA_DSTORAGE_WORKERS', ['4', '6'], 'stutter'], ['SCUBA_NV_DSTORAGE_PRIORITY', ['above', 'normal', 'below'], 'stutter'], ['SCUBA_HEAP_KIND_LOCKS', ['1'], 'stutter'], ['SCUBA_VSYNC_HOLD', ['1'], 'stutter'], ['SCUBA_NV_RESIDENCY_PRIORITY', ['1'], 'vram'], ['SCUBA_DLSS_KEEP_SR', ['auto'], 'vram'], ['SCUBA_ASYNC_COMPUTE', ['0'], 'stability'], ...['SCUBA_SHADER_PACK_101', 'SCUBA_STREAM_BUDGET_FIFTHS', 'SCUBA_COMPACT_TIGHT', 'SCUBA_KEPT_MIPS_TIGHT', 'SCUBA_UPLOAD_SPARES_TWO', 'SCUBA_DSTORAGE_FEW_WORKERS', 'SCUBA_DSTORAGE_IO_HINT'].map((k, i) => [k, ['1'], i ? 'vram' : 'fps', '1.0.1'])].map(([key, values, aim, since = '']) => ({ key, values, aim, since })),
    profiles: [['current', []], ['shader_pack', ['SCUBA_SHADER_PACK_101']], ['vram8', ['SCUBA_STREAM_BUDGET_FIFTHS', 'SCUBA_COMPACT_TIGHT', 'SCUBA_KEPT_MIPS_TIGHT', 'SCUBA_UPLOAD_SPARES_TWO', 'SCUBA_DSTORAGE_FEW_WORKERS', 'SCUBA_DSTORAGE_IO_HINT']], ['max', ['SCUBA_SHADER_PACK_101', 'SCUBA_STREAM_BUDGET_FIFTHS', 'SCUBA_COMPACT_TIGHT', 'SCUBA_KEPT_MIPS_TIGHT', 'SCUBA_UPLOAD_SPARES_TWO', 'SCUBA_DSTORAGE_FEW_WORKERS', 'SCUBA_DSTORAGE_IO_HINT']]].map(([key, keys]) => ({ key, set: Object.fromEntries(keys.map((k) => [k, '1'])) })),
    engine_online: q.has('new') ? { tag: 'v1.0.0', size: 51981190 } : null, engines: q.has('new') ? [] : q.has('v100') ? [engine('v1.0.0')] : [...(later ? [engine('v2.0.0', 'signed')] : []), engine('v1.2.0'), engine('v1.0.0')], chosen: q.has('new') ? '' : later ? 'v2.0.0' : q.has('v100') ? 'v1.0.0' : 'v1.2.0', prepared: true, nvidia_files: nvidiaFiles, mods: { own: q.has('own') ? ['trainer.asi'] : [], problem: config.mod_menu === q.has('menu') ? q.get('menuproblem') || '' : '' }, last_bad: q.has('bad') ? sessions[1] : null, stable: q.has('stable') ? 1765900000 : null, updates_configured: q.has('updates'), update_failed: null, cache: 'C:\\Users\\You\\AppData\\Local\\ScubaPrivate2\\scuba-cache' + (later ? '-2' : ''), backups: 'C:\\Users\\You\\Documents\\Scuba Backups',
    hyper: { offered: !q.has('nohyper'), installed: q.has('hyper') || config.hyper_here === true, size: 671465911, skipped: q.has('hyper') && q.has('bad') ? ['SARC0002'] : [] },
    quick_command: '"C:\\Users\\You\\Games\\Scuba-Private-Launcher.exe" --play',
  });
  // ---- scuba.toml ----
  const rows = structuredClone(window.PREVIEW_OPTIONS || []);
  const set = (id, word) => {
    const row = rows.find((r) => r.id === id);
    if (!row) throw `settings_unknown:${id}`;
    [row.value, row.set] = word == null ? [row.default, false] : [word, true];
  };
  if (later && q.has('rich')) for (const [id, word] of [['graphics.upscaler_mode', 'balanced'], ['scuba.monitor', 'compact'], ['raw_block.tree_quality', 'high'], ['display.hdr_peak_nits', '900']]) if (rows.length) set(id, word);
  const own = q.has('rich') ? [{ name: 'Night drive', kind: 'own', options: 9 }] : [];
  let undo = q.has('rich') ? ['change', ['graphics.upscaler_mode', 'scuba.monitor']] : null;
  const variables = q.has('rich') ? [['SCUBA_REFLEX', ''], ['SCUBA_UPSCALER', 'fsr']] : [];
  const view = () => {
    const word = (id) => rows.find((r) => r.id === id)?.value;
    if (rows.length && q.has('rich')) {
      rows.find((r) => r.id === 'graphics.upscaler').overridden_by = 'SCUBA_UPSCALER';
      rows.find((r) => r.id === 'display.gamma').refused = 'banana';
    }
    for (const r of rows) if (r.id === 'graphics.rr_mode') r.idle = word('graphics.ray_reconstruction') === 'off' ? ['graphics.ray_reconstruction', 'off'] : null;
    return {
      path: 'C:\\Users\\You\\AppData\\Local\\ScubaPrivate2\\data\\scuba.toml', running: q.has('running'), rows, variables, preset: 'custom',
      presets: [...['ps5_pro', 'series_x', 'series_s', 'low_spec_8gb', 'high_end_pc'].map((name) => ({ name, kind: 'builtin', options: 20 })), ...own],
      outside: q.has('rich') ? [{ id: 'scuba.monitor', label: 'Performance monitor', before: 'off', after: 'compact' }, { id: 'controls.bindings.Jump', label: 'Jump', before: '', after: 'Space' }] : [], undo,
      pipeline: [['upscaler', 'dlss', 'dlss', 'on', ''], ['ray_reconstruction', 'off', 'off', 'off', ''], ['frame_generation', '4x', 'fsr 2x', 'adjusted', 'This backend supports up to 2x'], ['mfg_unlocker', 'auto', 'off', 'off', ''], ['dlss_nr', 'on', 'off', 'blocked', 'Install the model in bin/dlssnr/fp8 or bin/dlssnr/fp16'], ['latency', 'reflex', 'reflex', 'on', ''], ['frame_warp', 'off', 'off', 'off', ''], ['hdr', 'off', 'off', 'override', 'SCUBA_HDR']].map(([key, asked, gives, state, why]) => ({ key, asked, gives, state, why })),
      brought: q.has('rich') ? { at: now - 3600, brought: [{ old: 'reflex', value: 'boost', id: 'graphics.latency_mode', word: 'reflex_boost' }], left: [{ old: 'SCUBA_NV_FEED_QUEUES', value: '1', why: 'none' }, { old: 'bindings.ini', value: '', why: 'keys' }], copies: 'C:\\...\\before-scuba-toml' } : null,
      monitors: [{ device: '\\\\.\\DISPLAY1', width: screen.width, height: screen.height, primary: true }, { device: '\\\\.\\DISPLAY2', width: 1920, height: 1080, primary: false }],
    };
  };
  const trophy = (id, title, tier, percent, more = {}) => ({ id, title, description: 'What it asks for.', gamerscore: 15, tier, hidden: false, percent, count: Math.round(percent / 10), max: 10, unlocked: percent === 100, unlocked_at: percent === 100 ? now - 9000 : null, imported: false, ...more });
  const mfg = unlocker ? { name: 'MFGUnlocker.dll', why: unlocker.why, sha256: unlocker.sha256, release: '1.7.3', signed: false, signer: '' } : null;
  const side = (median) => ({ runs: 2, median, least: median - 0.4, most: median + 0.4 });
  const answers = {
    settings_view: view, settings_change: ({ changes }) => { for (const c of changes) set(c.id, c.value); undo = ['change', changes.map((c) => c.id)]; return view(); }, settings_reset: ({ ids, every }) => { for (const r of rows) if (every || ids.includes(r.id)) set(r.id, null); undo = ['reset', ids]; return view(); },
    settings_undo: () => { undo = null; return view(); }, settings_seen: view, settings_variable: ({ name, value }) => { const at = variables.findIndex(([k]) => k === name); if (at >= 0) variables.splice(at, 1); if (value != null) variables.push([name, value]); return view(); },
    preset_apply: view, preset_forget: view, preset_save: ({ name }) => { own.push({ name, kind: 'own', options: 12 }); return { name, options: 12, left: [] }; }, preset_import: () => ({ name: 'Imported', options: 4, left: ['controls.kbm_enabled'] }), preset_export: () => null,
    snapshots_list: () => (q.has('rich') ? [{ id: '2-0', made: now - 600, kind: 'settings', note: '', sha256: '', differs: [{ key: 'graphics.upscaler_mode', now: 'balanced', then: '' }, { key: 'display.vsync', now: 'false', then: 'true' }] }, { id: '1-0', made: now - 90000, kind: 'own', note: 'Before the trip', sha256: '', differs: [] }] : []), snapshot_make: () => ({}), snapshot_restore: () => null, snapshot_remove: () => null, settings_file_show: () => null,
    pc_notices: () => (q.has('bad') || q.has('rich') ? [{ code: 'power_saver', level: 'warn', value: '', open: 'power' }, { code: 'hags', level: 'warn', value: '', open: 'graphics' }, { code: 'developer_mode', level: 'info', value: '', open: 'developer' }, { code: 'ram_speed', level: 'info', value: '2133', open: '' }, { code: 'driver_old', level: 'warn', value: '572.42', open: '' }] : []), open_windows_page: () => null,
    large_pages_state: () => ({ status: q.has('bad') ? 'admin_start' : q.has('rich') ? 'missing' : 'ready', granted: false, right: 'SeLockMemoryPrivilege' }), large_pages_allow: () => ({ status: 'missing', granted: true, right: 'SeLockMemoryPrivilege' }),
    pagefile_state: () => (q.has('rich') ? { status: 'low', ram_mb: 16309, commit_mb: 18432, wanted_mb: 24576, now: ['?:\\pagefile.sys'], change: { drive: 'C', initial_mb: 16384, max_mb: 32768 }, full: null } : q.has('bad') ? { status: 'low', ram_mb: 8192, commit_mb: 12288, wanted_mb: 24576, now: [], change: null, full: { drive: 'C', free_mb: 20480, needed_mb: 40960 } } : { status: 'ok', ram_mb: 32768, commit_mb: 40960, wanted_mb: 24576, now: [], change: null, full: null }), pagefile_fix: () => null,
    achievements_list: () => ({ items: [trophy(1, 'First steps', 'bronze', 100), trophy(2, 'Halfway', 'silver', 50), trophy(3, 'The ending', 'gold', 0, { hidden: true, max: 1, count: 0 }), trophy(4, 'Everything', 'mythic', 100, { imported: true, unlocked_at: null })], unlocked: 2, total: 58, gamerscore: 30, max_gamerscore: 1000, all_done: false, hide_secrets: true, own_catalog: q.has('rich'), notifier: q.has('rich') ? 'ViceTrack.dll' : null, broken: q.has('bad') }), achievements_import: () => ({ added: 2, raised: 1, read: 9, from: [] }), achievements_reset: () => ({ copy: '', cleared: true }),
    shader_cache_state: () => ({ path: boot().cache, chosen: q.has('rich'), bytes: 9.1e9, files: 40, parts: [{ name: 'shaders', bytes: 5.2e9 }, { name: 'game_data', bytes: 3.9e9 }], free_gb: 212, left: q.has('rich') ? 2.1e9 : null, beside: 'C:\\Users\\You\\Games' }), shader_cache_clear: () => 5.2e9, shader_cache_move: () => 9.1e9,
    mfg_state: () => ({ installed: mfg, other: !mfg && q.has('rich') ? 'C:\\...\\versions\\v2.0.0\\mfg\\winmm.dll' : null, use_here: { 20: 'needed', 30: 'needed', 40: 'extra' }[series] || 'no' }), mfg_download: () => ({ file: 'MFGUnlocker.dll', settings: [], settings_failed: '' }), mfg_install: () => ({ file: 'MFGUnlocker.dll', settings: [], settings_failed: '' }), mfg_remove: () => ({ file: 'MFGUnlocker.dll', settings: [['graphics.fg_backend', 'auto']], settings_failed: '' }),
    boot, save_config: ({ config: c }) => Object.assign(config, c), session_list: () => (q.has('new') ? [] : sessions), report_text: () => '## Version / Versión\n- Scuba (NVIDIA Edition) preview\n',
    get_checks: () => (q.has('new') ? [{ code: 'gpu', level: 'ok', value: 'NVIDIA GeForce RTX 3070' }, { code: 'folder', level: 'block', value: '' }, { code: 'no_engine', level: 'block', value: '' }] : [['gpu', 'ok', 'NVIDIA GeForce RTX 3070'], ['folder', 'ok', ''], ...(later ? [] : [['prepared', 'ok', '']]), ['nvidia_files', 'info', '12'], ['driver_profile', q.has('noprofile') ? 'warn' : 'ok', ''], ...(config.mod_menu ? [['menu', 'info', '']] : []), ['disk', 'ok', '212'], ['ram', 'warn', '5']].map(([code, level, value]) => ({ code, level, value }))),
    mods_list: () => modsView(), mod_on: ({ id }) => { for (const c of modsView().mods.find((m) => m.id === id).clashes) if (c.off) modsOn.delete(c.id); modsOn.add(id); return modsView(); }, mod_off: ({ id, forget }) => { modsOn.delete(id); if (forget) modsHad.delete(id); else modsHad.add(id); return modsView(); }, mod_add: () => modsView(), mod_page: () => null,
    scuba_live: () => null, nvidia_files_get: () => null, scuba_state: () => ({ fix: true, live: true, live_engine: !q.has('official'), fix_said: q.has('new') ? '' : 'working', can_bring: q.has('new') || q.has('bring'), played: q.has('bring'), settings: true, bring_bytes: 6.4e8, bring_shaders: 5.1e9 }), scuba_fix: () => null, scuba_bring: () => null, scuba_bring_settings: () => null,
    session_curve: () => Array.from({ length: 600 }, (_, i) => 29 + 4 * Math.sin(i / 30) + ((i * 7919) % 13) / 4 + (i % 151 === 0 ? 120 : 0)),
    session_compare: () => ({ lines: [{ key: 'real_fps', a: 31.2, b: 33.6, change_pct: 7.7, higher_is_better: true }, { key: 'p95_ms', a: 41, b: 39.5, change_pct: -3.7, higher_is_better: false }], different: [['upscaler', 'fsr', 'dlss'], ['graphics.upscaler_mode', 'quality', 'balanced']], same_engine: true, same_driver: true }),
    bench_list: () => [{ plan: { id: 1, name: 'Preview', route: '', variants: [{ name: 'A', set: { SCUBA_SHADER_PACK_101: '', SCUBA_COMPACT_TIGHT: '' }, engine: 'v1.0.1', tag: 'v1.0.1-local-283ec7ed', exe_sha256: '283ec7ed' + 'a'.repeat(56) }, { name: 'B', set: { SCUBA_SHADER_PACK_101: '1', SCUBA_COMPACT_TIGHT: '1' }, engine: 'v1.0.1', tag: 'v1.0.1-local-283ec7ed', exe_sha256: '283ec7ed' + 'a'.repeat(56) }], order: 'abba', cache: 'warm', skip_s: 60, length_s: 180, driver: '621.47', settings: {}, runs: [0, 1, 1, 0].map((s, i) => ({ side: s, session: i < 3 ? i + 1 : null, stats: i < 3 ? stats(31 + s) : null, excluded: i === 2 ? 'short' : i === 1 ? 'engine' : '', engine: i < 3 ? (i === 1 ? 'v1.0.1-local-0f1e2d3c' : 'v1.0.1-local-283ec7ed') : '', exe_sha256: i < 3 ? (i === 1 ? '0f1e2d3c' : '283ec7ed') + 'a'.repeat(56) : '' })) }, next: 3, results: [{ key: 'real_fps', a: side(31), b: side(32), change_pct: 3.2, verdict: 'few' }, { key: 'p95_ms', a: side(42), b: side(41), change_pct: -2.4, verdict: 'unclear' }] }],
    hyper_on: () => { config.hyperdrive = config.hyper_here = true; return null; }, hyper_off: () => { config.hyperdrive = false; return null; },
    hyper_both: () => [{ slot: 'SARC0015', scuba: { mission: 'The End of the Road', saved: now - 1600 }, hyper: { mission: 'A Night Out', saved: now - 9000 } }, { slot: 'SARC0001', scuba: { mission: 'A Night Out', saved: now - 90000 }, hyper: { mission: 'The End of the Road', saved: now - 8000 } }],
    saves_found: () => ({ launchers: ['Scuba', 'Scuba Private 1', 'Another launcher'], games: [
      { path: 'a', mission: 'The End of the Road', autosave: false, slot: 1, saved: now - 1600, bytes: 640000, launchers: ['Scuba', 'Scuba Private 1'], ours: true, id: 'a' },
      { path: 'b', mission: 'The End of the Road', autosave: true, slot: 15, saved: now - 1656, bytes: 640000, launchers: ['Scuba', 'Scuba Private 1'], ours: true, id: 'b' },
      { path: 'c', mission: 'A Night Out', autosave: true, slot: 15, saved: now - 90000, bytes: 640000, launchers: ['Another launcher'], ours: false, id: '' },
      { path: 'd', mission: '', autosave: false, slot: 0, saved: now - 400000, bytes: 360000, launchers: ['Another launcher'], ours: false, id: '' }] }), update_unskip: () => null, launcher_go: () => null, launcher_earlier: () => [{ version: '2.1.2', engine: 'v2.0.0', at: now - 90000, size: 4e7, sha256: '', engine_here: true }, { version: '2.1.1', engine: 'v1.9.0', at: now - 200000, size: 4e7, sha256: '', engine_here: false }], update_waiting: () => (q.has('waiting') ? '2.2.0' : ''), update_all: () => null, update_from_folder: () => null, // keep-name
    saves_list: () => ({ slots: [{ name: 'Example game', id: 'a', bytes: 5400000, modified: now - 5000 }], copies: [{ id: 'c', name: 'Before update', automatic: true, created: now - 90000, slots: 1 }] }),
    storage_state: () => ({ caches: [{ id: 'engine', path: '', exists: true, bytes: 9.1e9, files: 1, modified: now, parts: [['shaders', 5.2e9], ['images', 3.9e9]] }], saves: { path: 'C:\\...\\saves', exists: true, bytes: 5e6, parts: [] }, settings: { path: 'C:\\...\\settings.ini', exists: true, bytes: 9000, parts: [] }, settings_toml: { path: 'C:\\...\\scuba.toml', exists: true, bytes: 2000, parts: [] }, backups: 'C:\\Users\\You\\Documents\\Scuba Backups' }),
    // ?discord=joke|own: the Discord status chosen. The game's icon is Discord's, so here it is missing.
    discord_picture: ({ url }) => (/^https:\/\//.test(url) ? MADE_UP : null), discord_upload: () => 'https://files.catbox.moe/example.png',
    // ?song: a song of the player's is there: ten seconds of a low note.
    music_song: () => (q.has('song') ? { name: 'My song with a rather long name, longer than the box is wide', kind: 'audio/wav', from: Number(q.get('from')) || 0, fixed: q.has('fixed') } : null),
    music_remove: () => null, music_from: () => null, game_on: () => q.has('ongame') && performance.now() > 9000,
    music_bytes: () => {
      const n = 80000, view = new DataView(new ArrayBuffer(44 + n));
      [['RIFF', 0], ['WAVEfmt ', 8], ['data', 36]].forEach(([text, at]) => [...text].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0))));
      [[4, 36 + n], [16, 16], [24, 8000], [28, 8000], [40, n]].forEach(([at, v]) => view.setUint32(at, v, true));
      [[20, 1], [22, 1], [32, 1], [34, 8]].forEach(([at, v]) => view.setUint16(at, v, true));
      for (let i = 0; i < n; i++) view.setUint8(44 + i, 128 + 12 * Math.sin(i / 12));
      return view.buffer;
    },
    log_problems: () => ({ name: 'example-runtime.log', lines: [] }),
    // ?updates=kept|again: newer programs, and what the engine does to the player's shaders.
    update_check: () => ({
      manifest: { channel: config.channel, launcher: { version: '9.0.1', tag: 'v9.0.1', size: 45913600 }, engines: [{ version: '9.0.1', tag: 'v9.0.1', size: 153064047, notes: {} }], news: [], links: {} },
      launcher_newer: true, engine_newer: true, engine_tag: 'v9.0.1', shaders: q.get('updates') ? { 'v9.0.1': q.get('updates') === 'kept' } : {},
    }),
    // ?shortcut: the desktop shortcut is there; ?quick=prepare_first|no_game: the window opened by a start without it.
    shortcut_look: () => (q.has('shortcut') ? 'Scuba' : null), shortcut_make: () => ({ state: 'created', name: 'Scuba' }), shortcut_remove: () => ({ state: 'removed', name: 'Scuba' }), quick_reason: () => q.get('quick'),
  };
  // What the window asked for, for the test of its pages.
  window.PREVIEW_CALLS = [];
  window.__TAURI__ = {
    core: {
      invoke: async (name, args) => {
        window.PREVIEW_CALLS.push([name, args]);
        if (window.PREVIEW_LANG != null) config.lang = window.PREVIEW_LANG;
        return structuredClone((answers[name] || (() => null))(args || {}));
      },
    },
    event: { listen: async (name, f) => { (window.say_ ??= {})[name] = (payload) => f({ payload }); } },
    window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) },
    dialog: { open: async () => null, save: async () => null },
  };
}
