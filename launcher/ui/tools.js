// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's tools: what Windows has set, large pages and the page file, the achievements, the cache by
// parts, the MFG Unlocker's file and a start without mods. Each change is a press of the player's, and what
// needs administrator rights says so before Windows asks.
'use strict';

const PAGES_TOOLS = {};

/** Runs a tool's command and draws the page again; its answer, or undefined when it failed. */
async function tool(command, args, done) {
  const got = await attempt(command, args);
  if (got !== undefined && done) toast(typeof done === 'function' ? done(got) : done);
  await draw();
  return got;
}

// ---- this PC ----

function noticesPanel(notices) {
  return panel(say('pc_notices'), notices.length ? say('pc_notices_sub') : null,
    notices.length ? notices.map((n) => optionRow(say(`notice_${n.code}`), say(`notice_${n.code}_t`, n.value), n.open ? btn(say('open_windows'), () => attempt('open_windows_page', { which: n.open }), 'quiet') : h('span'))) : h('p', { class: 'good' }, say('pc_notices_none')));
}

function largePagesPanel(s) {
  if (!s) return null;
  const offer = s.status !== 'ready' && !s.granted;
  return panel(say('lp_title'), say('lp_sub'), h('p', { class: s.status === 'ready' ? 'good' : 'note', role: 'status' }, say(`lp_${s.status === 'missing' && s.granted ? 'granted' : s.status}`)),
    s.status === 'admin_start' && s.granted && h('p', { class: 'note', style: 'margin-top:6px' }, say('lp_granted')),
    offer && h('div', { style: 'margin-top:12px' }, btn(say('lp_do'), async () => {
      if (await ask(say('lp_q', s.right), { yes: say('lp_do') })) await tool('large_pages_allow', undefined, say('lp_done'));
    })));
}

function pageFilePanel(s) {
  if (!s) return null;
  const c = s.change;
  return panel(say('pf_title'), say('pf_file_sub', gb(s.wanted_mb)), h('p', { class: s.status === 'ok' ? 'good' : 'note', role: 'status' }, say(`pf_is_${s.status}`, gb(s.commit_mb), gb(s.wanted_mb))),
    s.status === 'low' && c && h('p', { class: 'note', style: 'margin-top:8px' }, say('pf_change', c.drive, gb(c.initial_mb), gb(c.max_mb))),
    s.full && h('p', { class: 'note warn-t', style: 'margin-top:8px' }, say('pf_full', s.full.drive, gb(s.full.free_mb), gb(s.full.needed_mb))),
    s.status === 'low' && h('div', { class: 'row-flex', style: 'margin-top:12px' }, c && btn(say('pf_do'), async () => {
      if (await ask(say('pf_q', c.drive, gb(c.initial_mb), gb(c.max_mb)), { yes: say('pf_do') })) await tool('pagefile_fix', { shown: c }, say('pf_done'));
    }, 'primary'), btn(say('open_windows'), () => attempt('open_windows_page', { which: 'page_file' }), 'quiet')));
}

/** The shader heap of NVIDIA's driver, for the engine's program alone. */
function driverPanel() {
  const profile = S.checks.find((c) => c.code === 'driver_profile')?.level;
  return panel(say('driver_profile'), say(toml() ? 'driver_heap_sub' : 'driver_profile_sub'),
    profile && h('p', { class: profile === 'ok' ? 'good' : '', style: profile === 'ok' ? null : 'margin-bottom:12px' }, say(profile === 'ok' ? 'driver_profile_is' : 'driver_profile_not')),
    profile !== 'ok' && btn(say('driver_profile_do'), async () => {
      if ((await attempt('driver_profile')) !== undefined) toast(say('driver_profile_done'));
      await refreshChecks();
      draw();
    }, profile ? 'primary' : '', { disabled: !S.boot.chosen }));
}

PAGES_TOOLS.pc = async () => {
  const [notices, large, file] = await Promise.all(['pc_notices', 'large_pages_state', 'pagefile_state'].map((c) => attempt(c)));
  return [head('pc'), h('div', { class: 'stack' }, noticesPanel(notices || []), pageFilePanel(file), driverPanel(), largePagesPanel(large), pcPanel())];
};

// ---- achievements ----

PAGES_TOOLS.achievements = async () => {
  const a = await attempt('achievements_list');
  if (!a) return [head('achievements')];
  await loadView();
  const only = S.trophies || '';
  const secret = (i) => i.hidden && a.hide_secrets && !i.unlocked;
  const items = a.items.filter((i) => only === '' || (only === 'done') === i.unlocked);
  const row = (i) => h('div', { class: `opt trophy ${i.unlocked ? 'done' : ''}` }, h('div', null, h('div', { class: 'name' }, secret(i) ? say('ach_secret') : i.title, ' ', h('span', { class: `tag tier-${i.tier}` }, say(`ach_${i.tier}`)), i.imported && [' ', h('span', { class: 'tag' }, say('ach_imported'))]),
    h('div', { class: 'hint' }, secret(i) ? say('ach_secret_t') : i.description),
    !i.unlocked && i.percent > 0 && h('div', { class: 'meter', style: 'margin-top:8px', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': i.percent, 'aria-label': i.title }, h('i', { style: `width:${i.percent}%` }))),
    h('div', { class: 'num note trophy-side' }, h('b', null, `${i.gamerscore} G`), i.unlocked ? (i.unlocked_at ? when(i.unlocked_at) : say('ach_done')) : i.max > 1 ? `${num(i.count)} / ${num(i.max)}` : i.percent ? percent(i.percent) : ''));
  const bring = (path) => tool('achievements_import', { path }, (r) => (r.added || r.raised ? say('ach_brought', r.added, r.raised) : say('ach_brought_none')));
  const seg = h('div', { class: 'seg', role: 'group' }, [['', 'ach_all'], ['done', 'ach_unlocked'], ['left', 'ach_left']].map(([k, text]) => h('button', { type: 'button', 'aria-pressed': String(only === k), onclick: () => { S.trophies = k; draw(); } }, say(text))));
  const options = S.view ? optionPanelsOf('achievements') : null;
  return [head('achievements'), h('div', { class: 'stack' },
    a.broken && h('div', { class: 'callout bad' }, say('e_achievements_broken')),
    h('section', { class: 'panel' }, h('div', { class: 'stats' }, stat(say('ach_unlocked'), `${a.unlocked} / ${a.total}`), stat(say('ach_points'), `${num(a.gamerscore)} / ${num(a.max_gamerscore)} G`)),
      h('div', { class: 'meter', style: 'margin:14px 0' }, h('i', { style: `width:${a.total ? (100 * a.unlocked) / a.total : 0}%` })),
      a.notifier && h('p', { class: 'note' }, say('ach_notifier', a.notifier)), a.own_catalog && h('p', { class: 'note' }, say('ach_own')), seg),
    h('section', { class: 'panel' }, items.length ? items.map(row) : h('p', { class: 'note' }, say('ach_none'))),
    options,
    panel(say('ach_import'), say('ach_import_sub'), h('div', { class: 'row-flex' }, btn(say('ach_find'), () => bring(''), 'primary'),
      btn(say('ach_file'), async () => { const path = await T.dialog.open({}); if (path) await bring(path); }), btn(say('choose_folder'), async () => { const path = await T.dialog.open({ directory: true }); if (path) await bring(path); }),
      btn(say('ach_reset'), async () => { if (await ask(say('ach_reset_q'), { yes: say('ach_reset'), danger: true })) await tool('achievements_reset', undefined, say('done')); }, 'quiet danger'))))];
};

// ---- the cache ----

/** The cache by what is in it. Measuring many files takes a while: the page is drawn first and filled in after. */
function cachePanel() {
  const c = S.cache;
  if (!c && !S.measuring) {
    S.measuring = true;
    call('shader_cache_state').then((state) => { S.cache = state; }, (e) => { S.cache = { error: e }; }).finally(() => { S.measuring = false; if (S.page === 'storage') draw(); });
  }
  if (!c || c.error) return panel(say('st_cache'), say('st_cache_sub'), h('p', { class: 'path', style: 'margin:0 0 12px' }, S.boot.cache), h('p', { class: 'note', role: 'status' }, c ? errorText(c.error) : say('st_measuring')));
  const busy = working();
  const act = async (command, args, question) => {
    if (question && !(await ask(question, { yes: say('yes_delete'), danger: true }))) return;
    const freed = await attempt(command, args);
    if (freed !== undefined) toast(freed ? say(command === 'shader_cache_move' ? 'st_moved' : 'st_freed', bytes(freed)) : say('done'));
    S.cache = null;
    await reload();
    await draw();
  };
  const clear = (what, question) => btn(say('st_delete'), () => act('shader_cache_clear', { what }, question), 'quiet danger', { disabled: busy });
  const move = (folder) => act('shader_cache_move', { folder });
  return panel(say('st_cache'), say('st_cache_sub'), h('p', { class: 'path', style: 'margin:0 0 12px' }, c.path),
    c.parts.map((p) => optionRow(say(`st_${p.name}`), say(`st_${p.name}_t`), h('div', { class: 'row-flex' }, h('b', { class: 'num' }, bytes(p.bytes)), clear(p.name, say(`st_q_${p.name}`))))),
    c.left != null && optionRow(say('st_left'), say('st_left_t'), h('div', { class: 'row-flex' }, h('b', { class: 'num' }, bytes(c.left)), clear('left', say('st_q_left')))),
    h('div', { class: 'spread', style: 'margin:12px 0' }, h('p', { class: 'note num' }, [say('st_total', bytes(c.bytes + (c.left || 0))), c.free_gb != null && say('st_free', num(c.free_gb))].filter(Boolean).join(' · ')),
      btn(say('st_delete_all'), () => act('shader_cache_clear', { what: 'all' }, say('st_q_cache')), 'quiet danger', { disabled: busy })),
    h('div', { class: 'row-flex' }, btn(say('st_move'), async () => { const p = await T.dialog.open({ directory: true }); if (p) await move(p); }, '', { disabled: busy }),
      c.beside && btn(say('st_beside'), () => move(c.beside), 'quiet', { disabled: busy, title: c.beside }), c.chosen && btn(say('st_default'), () => move(''), 'quiet', { disabled: busy }),
      btn(say('open_folder'), () => attempt('open_folder', { which: 'cache' }), 'quiet')),
    h('p', { class: 'note', style: 'margin-top:10px' }, say('st_move_sub')));
}

// ---- the MFG Unlocker ----

/** The player's own MFG Unlocker: a file they downloaded; the launcher neither has it nor downloads it. */
function unlockerRow(state) {
  if (!state) return null;
  const u = state.installed;
  const later = toml();
  const install = async (path) => {
    if (later && !(await ask(say('mfg_q'), { yes: say('mfg_use') }))) return;
    const done = await attempt('mfg_install', { path });
    if (!done) return;
    toast(done.settings_failed ? say('mfg_settings_failed', errorText(done.settings_failed)) : say('mfg_done', done.file), !!done.settings_failed);
    await reload();
    await draw();
  };
  const remove = async () => {
    const done = await attempt('mfg_remove');
    if (!done) return;
    toast(done.settings.length ? say('mfg_removed_auto') : say('done'));
    await reload();
    await draw();
  };
  const choose = async () => {
    const path = await T.dialog.open({ filters: [{ name: 'DLL, ZIP', extensions: ['dll', 'zip'] }] });
    if (path) await install(path);
  };
  const get = async () => {
    if (!(await ask(say('mfg_get_q'), { yes: say('mfg_get') }))) return;
    toast(spanish() ? 'Descargando…' : 'Downloading…');
    const done = await attempt('mfg_download');
    if (!done) return;
    toast(done.settings_failed ? say('mfg_settings_failed', errorText(done.settings_failed)) : say('mfg_done', done.file), !!done.settings_failed);
    await reload();
    await draw();
  };
  const off = working();
  const control = h('div', { class: 'row-flex' }, !u && later && state.use_here === 'needed' && btn(say('mfg_get'), get, 'primary', { disabled: off }), state.other && btn(say('mfg_take'), () => install(state.other), 'primary', { disabled: off, title: state.other }), btn(say(u ? 'mfg_change' : 'mfg_choose'), choose, '', { disabled: off }), u && btn(say('mfg_remove'), remove, 'quiet', { disabled: off }));
  const row = optionRow(say('o_mfg_unlocker'), `${say(later ? 'h_mfg_file' : 'h_mfg_unlocker')} ${say(`mfg_here_${state.use_here}`)}`, control, !!u && !u.why);
  row.classList.add('o-file');
  if (u) {
    row.querySelector('.name').append(' ', h('span', { class: `tag ${u.why ? 'warn' : 'on'}` }, say(u.why ? 'mfg_gone' : 'mfg_on')));
    row.firstChild.append(...[h('p', { class: 'path', style: 'margin-top:6px' }, [u.name, u.release && `MFG Unlocker ${u.release}`].filter(Boolean).join(' · ')), !u.why && h('p', { class: 'path' }, `SHA-256 ${u.sha256}`),
      h('div', { class: 'hint' }, u.why ? errorText(u.why) : u.signed ? say('mfg_signed', u.signer || '-') : say('mfg_unsigned'))].filter(Boolean));
  }
  return row;
}

// ---- a start without mods ----

const cleanStart = () => btn(say('clean_do'), async () => { await go('play'); await doPlay(false, false, true); }, '', { disabled: working() || !S.boot.game_ok || !S.boot.chosen });
const cleanPanel = () => panel(say('clean_title'), say('clean_sub'), cleanStart());
