// SPDX-License-Identifier: GPL-3.0-or-later
// Scuba Private's own parts of the window: the sidebar, the first page with the dive profile, the DLSS 5 color
// fix and bringing things over from Scuba Private 1. English only.
'use strict';

/** This program's own version; S.boot.version is that of the release it is made from. */
const SCUBA = '2.0.1';

const SIDE = [
  [null, ['play']],
  ['Tune', ['graphics', 'display', 'nvidia', 'performance', 'controls', 'mods']],
  ['Library', ['saves', 'achievements', 'storage', 'versions']],
  ['Tools', ['diag', 'bench', 'pc', 'news']],
];
/** The entry that is lit for pages reached from inside another one. */
const SIDE_OF = { overlay: 'settings', options: 'settings', presets: 'settings', discord: 'settings' };
const SIDE_NAME = { play: 'Home', display: 'Screen & HDR', nvidia: 'DLSS & NVIDIA', controls: 'Controls', bench: 'Benchmarks', diag: 'Sessions', news: "What's new" };
const TITLES = { ...SIDE_NAME };
const pageName = (p) => (lang === 'en' && TITLES[p]) || say(`nav_${p}`);

function sideBar(dots) {
  const entry = (p) => h('button', { type: 'button', 'data-view': p, 'aria-current': (SIDE_OF[S.page] || S.page) === p ? 'page' : null, onclick: () => go(p) },
    icon(p), h('span', null, pageName(p)), dots[p] && h('i', { class: 'dot', title: 'New' }));
  const engine = S.boot.chosen;
  $('nav').replaceChildren(
    ...SIDE.map(([title, pages]) => h('div', { class: 'side-group' }, title && h('p', { class: 'side-title' }, title), pages.filter(pageThere).map(entry))),
    h('div', { class: 'gap' }),
    h('div', { class: 'side-group' }, entry('settings')),
    h('button', { type: 'button', class: 'side-foot', onclick: () => go('versions') },
      h('b', null, engine ? `Scuba Engine ${/^v?([\d.]+?)(?:\.0)?(?:-|$)/.exec(engine)?.[1] || engine}` : 'No engine yet'), h('span', null, `Scuba Private ${SCUBA}`)));
  document.body.classList.toggle('on-home', S.page === 'play');
}

// ---- the dive profile ----

/** The last session as a dive: the surface is an instant frame, and every slow frame goes deeper. */
function diveProfile(values) {
  const NS = 'http://www.w3.org/2000/svg', W = 1200, H = 260;
  const el = (tag, attrs) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
    return n;
  };
  // At most 400 columns, each as deep as its slowest frame: no hitch is averaged away.
  const step = Math.max(1, Math.ceil(values.length / 400));
  const deep = [];
  for (let i = 0; i < values.length; i += step) deep.push(Math.max(...values.slice(i, i + step)));
  const sorted = [...deep].sort((a, b) => a - b);
  const floor = Math.max(40, Math.min(sorted.at(-1), 2.2 * sorted[Math.floor(sorted.length * 0.9)]));
  const x = (i) => (W * i) / Math.max(1, deep.length - 1);
  const y = (ms) => (H * Math.min(ms, floor)) / floor;
  const line = deep.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('');
  const svg = el('svg', { viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', 'aria-hidden': 'true' });
  const defs = el('defs', {}), fade = el('linearGradient', { id: 'water', x1: 0, y1: 0, x2: 0, y2: 1 });
  fade.append(el('stop', { offset: 0, class: 'water-top' }), el('stop', { offset: 1, class: 'water-deep' }));
  defs.append(fade);
  svg.append(defs, el('path', { d: `${line}L${W} 0L0 0Z`, class: 'water' }));
  const marks = [[60, 1000 / 60], [30, 1000 / 30], [20, 50]].filter(([, ms]) => ms < floor * 0.96);
  for (const [, ms] of marks) svg.append(el('line', { x1: 0, x2: W, y1: y(ms), y2: y(ms), class: 'depth' }));
  svg.append(el('path', { d: line, class: 'track' }));
  const tip = h('div', { class: 'tip', hidden: true }), cross = h('i', { class: 'cross', hidden: true });
  const box = h('div', { class: 'profile', role: 'img', 'aria-label': 'Frame times of the last session. Dips are slow frames.' }, svg,
    marks.map(([fps, ms]) => h('span', { class: 'depth-mark', style: `top:${(100 * y(ms)) / H}%` }, `${fps} FPS`)), cross, tip);
  box.addEventListener('pointermove', (e) => {
    const r = box.getBoundingClientRect(), part = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    const ms = deep[Math.round(part * (deep.length - 1))];
    cross.hidden = tip.hidden = false;
    cross.style.left = `${100 * part}%`;
    tip.style.left = `${Math.min(92, Math.max(8, 100 * part))}%`;
    tip.textContent = `${num(ms, 1)} ms · ${num(1000 / (ms || 1))} FPS`;
  });
  box.addEventListener('pointerleave', () => { cross.hidden = tip.hidden = true; });
  return box;
}

function divePanel(session, curve) {
  if (!session) {
    return h('section', { class: 'dive empty' }, h('div', { class: 'dive-head' }, h('p', { class: 'dive-none' }, 'No sessions logged yet'), h('p', { class: 'note' }, 'After you play, your frame rate shows up here. The dips are stutters.')));
  }
  const fig = (value, unitText, name) => h('div', { class: 'fig' }, h('b', null, value, unitText && h('small', null, unitText)), h('span', null, name));
  const vram = session.summary.vram_peak_mb;
  return h('section', { class: 'dive' },
    h('div', { class: 'dive-head' },
      h('button', { type: 'button', class: 'dive-when', onclick: () => { S.open = session.id; go('diag'); } }, h('span', null, 'Last session'), whenShort(session.id), h('em', null, 'Details')),
      h('div', { class: 'figs' }, fig(num(realFps(session), 0), 'FPS', 'average'), fig(num(session.stats?.low1_fps, 0), 'FPS', 'slowest 1%'), vram ? fig(gb(vram), 'GB', 'most VRAM used') : null)),
    curve?.length > 1 ? diveProfile(curve) : h('p', { class: 'note' }, 'This session has no frame times. Sessions shorter than a minute may not record them.'));
}

// ---- the first page ----

const HOME_OPTIONS = ['graphics.dlss_nr', 'scuba.neural_rendering_scale', 'graphics.fg_multiplier', 'graphics.upscaler_mode', 'graphics.hdr', 'display.hdr'];
/** One option in a single line; it saves at once, as everywhere else. */
function homeLine(row) {
  const control = optionControl(row, row.value, (word) => setOption(row, word), true);
  inner(control).setAttribute('aria-label', optionName(row));
  inner(control).dataset.focus = row.id;
  return h('label', { class: 'g-row' }, h('span', null, optionName(row)), control);
}
function fixSwitch() {
  const s = S.scuba;
  return h('input', { type: 'checkbox', class: 'switch', checked: !!s?.fix, disabled: working() || !s, 'aria-label': 'DLSS 5 color fix', 'data-focus': 'scuba-fix', onchange: async (e) => {
    const on = e.target.checked;
    if ((await attempt('scuba_fix', { on })) === undefined) { draw(); return; }
    await reload();
    await draw();
    toast(on ? 'Color fix on from the next start' : 'Color fix off from the next start');
  } });
}
function homeOptions() {
  if (!S.view) return null;
  return h('section', { class: 'home-tune' }, h('div', { class: 'spread' }, h('h2', null, 'Quick settings'), btn('All DLSS settings', () => go('nvidia'), 'quiet')),
    h('fieldset', { class: 'o-rows', disabled: S.view.running }, HOME_OPTIONS.map(optionById).filter(Boolean).map(homeLine)),
    h('label', { class: 'g-row' }, h('span', null, 'DLSS 5 color fix'), fixSwitch()));
}

const FIX_SAID = {
  working: 'It worked in your last game.', failed: 'It hit a problem in your last game, so DLSS 5 was left off. The details are in mods\\scuba-dlss5.log.',
  waiting: 'DLSS 5 did not run in your last game, so the fix had nothing to do.', '': 'It has not run in a game yet.',
};
function fixPanel() {
  const s = S.scuba;
  if (!s) return null;
  return panel('DLSS 5 color fix', null,
    h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, 'Correct the brightness before DLSS 5'),
      h('div', { class: 'hint' }, 'Without this, the engine gives DLSS 5 a picture with no exposure and the colors come out wrong. In the game, F7 switches DLSS 5 off and on so you can compare.')), fixSwitch()),
    h('p', { class: `note ${s.fix_said === 'failed' ? 'warn-t' : ''}` }, FIX_SAID[s.fix_said]));
}

/** DLSS 5 and frame generation switched in the game: made ready at each start by the engine built from this project. */
function livePanel() {
  const s = S.scuba;
  if (!s) return null;
  const control = h('input', { type: 'checkbox', class: 'switch', checked: s.live, disabled: working(), 'aria-label': 'Switch DLSS 5 and frame generation in the game', 'data-focus': 'scuba-live', onchange: async (e) => {
    const on = e.target.checked;
    if ((await attempt('scuba_live', { on })) === undefined) { draw(); return; }
    await reload();
    await draw();
  } });
  return panel('Switch them in the game', null,
    h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, 'Turn DLSS 5 and frame generation on and off without a restart'),
      h('div', { class: 'hint' }, 'Both are made ready when the game starts, even while they are off. With frame generation off this can cost up to about 4% of your frame rate.')), control),
    s.live && !s.live_engine && h('p', { class: 'note warn-t' }, 'The engine you have chosen cannot do this. Run "Build engine.bat" once, then it is chosen for you.'));
}

/** Everything of the player's in Scuba Private 1, copied: offered once, on the first page until a game was played here, and in Settings after that. */
function bringPanel() {
  const s = S.scuba;
  if (!s?.can_bring || S.down) return null;
  const shaders = h('input', { type: 'checkbox', class: 'switch', checked: true, 'aria-label': 'Copy the shader cache too' });
  return h('section', { class: 'bring' }, h('h2', null, 'Bring your setup over from 1.1'),
    h('p', { class: 'note' }, `Copies your saves, settings and mods (${bytes(s.bring_bytes)}). Scuba Private 1.1 stays exactly as it is, and the two are separate from then on.${s.played ? ' Your 2.0 saves and settings are put aside in Data\\launcher\\before-bring.' : ''}`),
    s.bring_shaders > 0 && h('label', { class: 'g-row' }, h('span', null, `Shader cache too, ${bytes(s.bring_shaders)}: skips the long first start`), shaders),
    h('div', { class: 'row-flex' }, btn('Copy everything', async () => {
      S.copying = true;
      S.down = { what: 'Scuba Private 1.1', done: 0, total: s.bring_bytes };
      draw();
      const done = await attempt('scuba_bring', { shaders: shaders.checked && s.bring_shaders > 0 });
      S.down = null;
      S.copying = false;
      await reload();
      await refreshChecks();
      await draw();
      if (done !== undefined) toast('Copied. Everything here is now separate from 1.1.');
    }, 'primary')));
}
function homePage(b, session, curve, notices) {
  const wrong = S.checks.filter((c) => c.level === 'block' || c.level === 'warn');
  const bring = !S.scuba?.played && bringPanel();
  const [state, ...rest] = playText().split(/(?<=[.:])\s/);
  return [
    divePanel(session, curve),
    h('div', { class: 'home-cols' },
      h('section', { class: 'home-play' }, bring ? [
        h('h1', null, 'Set up Scuba Private'), bring,
        h('p', { class: 'note' }, 'Or start with nothing copied:'), h('div', { id: 'play-slot', class: 'second' }, playButton())]
        : [h('h1', { id: 'play-text' }, state.replace(/[.:]$/, '')), rest.length > 0 && h('p', { class: 'note' }, rest.join(' ')), h('div', { id: 'play-slot' }, playButton())],
        notices,
        h('ul', { class: 'checks' }, bring ? null : wrong.length ? wrong.map(checkLine) : S.checks.length ? h('li', { class: 'ok-c' }, icon('ok'), h('span', null, 'PC, game and engine are ready')) : null),
        b.chosen && b.game_ok && !b.prepared && !working() && btn(say('prepare_now'), async () => {
          S.engine = { state: 'preparing', stage: '' };
          draw();
          if ((await attempt('prepare')) === undefined) S.engine = { state: 'idle' };
        }),
        b.chosen && onceButtons()),
      homeOptions()),
    h('details', { class: 'home-more' }, h('summary', null, 'This PC and all checks'), h('div', { class: 'cols' },
      panel(say('before_play'), null, h('ul', { class: 'checks' }, S.checks.map(checkLine))), pcPanel())),
  ];
}

// ---- where the engine comes from, and what is new ----

/** In place of downloads: this engine is built on this PC. */
function engineBuilt() {
  return h('section', { class: 'panel' }, h('h2', null, 'Build the engine again'),
    h('p', { class: 'sub' }, 'The Scuba Engine is built on this PC. Run “Build engine.bat”, beside the Scuba Private folder, after its source changes. The new one is used from then on and the one before stays here to go back to.'));
}

const NEWS = [
  ['2.0.1', 'December 2026', ['The button that brings your setup over from 1.1 shows up when the engine was built first']],
  ['2.0', 'December 2026', ['New look: black liquid glass in this window, the F10 menu and the F9 monitor', 'New logo: a Mini American Shepherd puppy with a dive mask',
    'Its own engine name, folders, settings and saves, apart from 1.1', 'Everything is called Scuba now']],
  ['1.1', 'December 2026', ['DLSS 5 and frame generation switch on and off in the game', 'WorldSmith works fully', 'New F10 menu, made for a controller']],
  ['1.0', 'December 2026', ['First version, with the DLSS 5 color fix']],
];
const newsPage = () => [head('news'), h('div', { class: 'stack' }, NEWS.map(([version, date, lines]) =>
  panel(`Scuba Private ${version}`, date, h('ul', { class: 'checks' }, lines.map((line) => h('li', { class: 'ok-c' }, icon('ok'), h('span', null, line)))))))];
