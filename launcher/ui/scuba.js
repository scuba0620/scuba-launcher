// SPDX-License-Identifier: GPL-3.0-or-later
// Scuba's own parts of the window: the sidebar, the first page with the dive profile, the DLSS 5 color
// fix and bringing things over from Scuba Private 1. English only.
'use strict';

/** This program's own version; S.boot.version is that of the release it is made from. */
const SCUBA = '2.1.26';

const SIDE = [
  [null, ['play']],
  ['Tune', ['graphics', 'display', 'nvidia', 'performance', 'controls', 'mods']],
  ['Library', ['saves', 'achievements', 'storage', 'versions']],
  ['Tools', ['diag', 'bench', 'pc', 'news']],
];
/** The entry that is lit for pages reached from inside another one. */
const SIDE_OF = { overlay: 'settings', options: 'settings', presets: 'settings' };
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
      h('b', null, engine ? `Scuba Engine ${/^v?([\d.]+?)(?:\.0)?(?:-|$)/.exec(engine)?.[1] || engine}` : 'No engine yet'), h('span', null, `Scuba ${SCUBA}`)));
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

// ---- the three starts ----

const STARTS = { smooth: ['Smooth', 'The most FPS. A softer picture.'], balanced: ['Balanced', 'Good FPS and a good picture.'], best: ['Best picture', 'The sharpest picture and better light. Fewer FPS.'] };
/** Whole settings for this card (`vram.rs`). A choice waits for "Apply" like any other, and Play applies it first. */
function startPanel(first) {
  const starts = S.boot.suggestion.starts;
  if (!starts?.length || !S.view) return null;
  const known = (s) => s.settings.map(([id, word]) => [optionById(id), word]).filter(([row]) => row);
  const said = (s) => ['graphics.upscaler_mode', 'graphics.fg_multiplier', 'graphics.ray_reconstruction'].map((id) => {
    const [row, word] = known(s).find(([r]) => r.id === id) || [];
    if (!row || word === 'off') return null;
    return id === 'graphics.upscaler_mode' ? `${known(s).find(([r]) => r.id === 'graphics.upscaler')?.[1] === 'dlss' ? 'DLSS' : 'FSR'} ${wordOf(row, word)}` : id === 'graphics.fg_multiplier' ? `Frame gen ${word}` : 'Ray Reconstruction';
  }).filter(Boolean).join(' · ');
  const choose = async (s) => {
    for (const [row, word] of known(s)) {
      if (word === row.value) delete (S.pending ??= {})[row.id];
      else (S.pending ??= {})[row.id] = word;
    }
    await draw();
  };
  return panel(first ? 'How should it run?' : 'Settings for your card', S.boot.pc.card?.name, h('div', { class: 'cards starts' }, starts.map((s) => h('button', {
    type: 'button', class: 'card', 'data-focus': `start-${s.key}`, disabled: S.view.running, 'aria-pressed': String(known(s).every(([row, word]) => chosenOf(row) === word)), onclick: () => choose(s),
  }, h('b', null, STARTS[s.key][0]), h('span', null, STARTS[s.key][1]), h('small', null, said(s))))),
  h('p', { class: 'note', style: 'margin-top:14px' }, 'Worked out from your card and screen, not measured. Every option can still be changed.'));
}

/** On the first page until something was played. */
function firstStart(session) {
  const starts = !session && !S.scuba?.played && startPanel(true);
  return starts ? h('div', { class: 'first-start' }, starts) : null;
}

// ---- the first page ----

const HOME_OPTIONS = ['graphics.dlss_nr', 'scuba.neural_rendering_scale', 'graphics.fg_multiplier', 'graphics.upscaler_mode', 'graphics.hdr', 'display.hdr'];
/** One option in a single line; it waits for "Apply", as everywhere else. */
function homeLine(row) {
  const control = optionControl(row, chosenOf(row), (word) => setOption(row, word), true);
  inner(control).setAttribute('aria-label', optionName(row));
  inner(control).dataset.focus = row.id;
  return h('label', { class: `g-row ${chosenOf(row) !== row.value ? 'waits' : ''}` }, h('span', null, optionName(row)), control);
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
      h('div', { class: 'hint' }, 'Without this, the engine gives DLSS 5 a picture with no exposure and the colors come out wrong. In the game, F2 switches DLSS 5 off and on so you can compare.')), fixSwitch()),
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
  // After playing here, all of it would put older saves in place of newer ones: only the settings are offered.
  if (s.played) return s.settings ? h('section', { class: 'bring' }, h('h2', null, 'Use your 1.1 settings here'),
    h('p', { class: 'note' }, 'Copies your graphics, HDR and control settings from Scuba Private 1.1. Your saves and mods here are not touched.'),
    h('div', { class: 'row-flex' }, btn('Copy settings', async () => {
      if ((await attempt('scuba_bring_settings')) === undefined) return;
      await reload();
      await draw();
      toast('Your 1.1 settings are in. They apply from the next start.');
    }, 'primary', { disabled: gameBusy() }), gameBusy() && h('span', { class: 'note' }, 'Close the game first.'))) : null;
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
  if (S.waiting) notices = h('div', { id: 'vs-update' }, h('div', { class: 'vs-notice', role: 'status' }, h('span', null, `Scuba ${S.waiting} is ready to install`), btn('Update', updateAll, 'primary', { disabled: gameBusy() })));
  const [state, ...rest] = playText().split(/(?<=[.:])\s/);
  return [
    firstStart(session) || divePanel(session, curve),
    h('div', { class: 'home-cols' },
      h('section', { class: 'home-play' }, bring ? [
        h('h1', null, 'Set up Scuba'), bring,
        h('p', { class: 'note' }, 'Or start with nothing copied:'), h('div', { id: 'play-slot', class: 'second' }, playButton())]
        : [h('h1', { id: 'play-text' }, state.replace(/[.:]$/, '')), rest.length > 0 && h('p', { class: 'note' }, rest.join(' ')), h('div', { class: 'play-row' }, h('div', { id: 'play-slot' }, playButton()), hyperBeside())],
        notices,
        h('ul', { class: 'checks' }, bring ? null : wrong.length ? wrong.map(checkLine) : S.checks.length ? h('li', { class: 'ok-c' }, icon('ok'), h('span', null, 'PC, game and engine are ready')) : null),
        b.chosen && b.game_ok && !b.prepared && !working() && !hyperOn() && btn(say('prepare_now'), async () => {
          S.engine = { state: 'preparing', stage: '' };
          draw();
          if ((await attempt('prepare')) === undefined) S.engine = { state: 'idle' };
        }),
        b.chosen && onceButtons(),
        S.scuba?.played && bringPanel(),
        h('div', { class: 'quick-folders' }, folderButton('saves', 'Saves folder'), folderButton('mods', 'Mods folder'), folderButton('screenshots', 'Screenshots'))),
      hyperOn() ? hyperHome() : homeOptions()),
    h('details', { class: 'home-more' }, h('summary', null, 'This PC and all checks'), h('div', { class: 'cols' },
      panel(say('before_play'), null, h('ul', { class: 'checks' }, S.checks.map(checkLine))), pcPanel())),
  ];
}

// ---- where the engine comes from, and what is new ----

/** In place of downloads: this engine is built on this PC. */
function engineBuilt() {
  return [S.down && releases.installing && h('section', { class: 'panel' }, h('h2', null, 'Updating'), h('p', { class: 'sub' }, 'The app opens again by itself in a moment.')), h('section', { class: 'panel' }, h('h2', null, 'Build the engine again'),
    h('p', { class: 'sub' }, 'The Scuba Engine is built on this PC. Run “Build engine.bat” after its source changes. The new one is used from then on and the one before stays here to go back to.'))];
}

const NEWS = [
  ['2.1.26', 'January 2027', ['New mod, Doctor Doom: a suit with lightning, flight, portals and Doombots. One switch downloads it and sets it up, with the character editor it needs', 'The switches on the Mods page now work with Scuba Hyperdrive too. Each mod says whether it is reported to work there, has not been tried yet or does not work']],
  ['2.1.25', 'January 2027', ['The switch for Scuba Hyperdrive is now beside the PLAY button, with a note that it is an experimental option']],
  ['2.1.24', 'January 2027', ['Scuba Hyperdrive, in Settings: an experimental version of Scuba made for the highest FPS, on a different engine, with DLSS 5 and WorldSmith included', 'Your saved games carry over between regular Scuba and Hyperdrive by themselves. If you played on in both, you choose which to keep, and the other stays as a backup']],
  ['2.1.23', 'January 2027', ['Mods: “Remove completely” also deletes a mod’s download, settings and leftover files. It asks first, and says what it cannot undo', 'Bigger Wallet says what to do before you turn it off, so that the game does not cut your cash', 'Phone apps from mods: the engine no longer keeps VISE from adding them to the phone in the game', 'phone-kit says that it adds no app by itself: Wallet and enRAGE VI do']],
  ['2.1.22', 'January 2027', ['Mods, in sections and with a search: turn one on, and it is downloaded from its author, checked and set up, with what it needs', 'After a game, Mods says which ones did not work and why, and which are new since the last good game if it crashed', 'The first time you play with a new mod, a card in the game shows how to start and its controls. F10 shows them again under Game',
    'Mods that cannot be downloaded for you have a link to their page and a button to add the file']],
  ['2.1.21', 'January 2027', ['Discord status, in Settings: your profile shows Grand Theft Auto VI while you play, one of eight jokes, or your own words and pictures, with a preview beside it', 'It works by itself now: PowerShell 7 is not needed any more']],
  ['2.1.20', 'January 2027', ['In the game menu (F10), percentages and other amounts are sliders: trigger strength, haptics and stick sensitivity, and also crowd and traffic density, motion blur, mouse sensitivity and the DLSS 5 amounts', 'Odin mode, in Settings: Odin the bernadoodle takes the place of Scuba the Aussie, here, on the desktop shortcut and in the game']],
  ['2.1.19', 'January 2027', ['Cleaner glass in this window: the sidebar, dialogs and the “Apply” bar bend what is behind their edge', 'Calmer panels, buttons, switches and lists, without the shine and the heavy edges', 'What is scrolled up fades out before it reaches the window buttons', 'Six color themes, in Settings: Lagoon is the look so far, and Deep sea, Kelp, Anemone, Sunset and Ink are new']],
  ['2.1.18', 'January 2027', ['Without HDR, the slider of the game’s own brightness screen works again while Gamma is at 15']],
  ['2.1.17', 'December 2026', ['Near-square screens, such as a Galaxy Z Fold7 that the PC is streamed to, are filled without black bars when the resolution is the same as the monitor']],
  ['2.1.16', 'December 2026', ['Headlights no longer make curved rings of light on concrete roads and bridges', 'Small waves at the shore and in pools keep their real speed above 30 FPS', 'Both are on, and can be switched off in the game menu under Image or in the launcher under Graphics']],
  ['2.1.15', 'December 2026', ['Shadows from headlights and street lamps on and around characters no longer fill with grainy specks']],
  ['2.1.14', 'December 2026', ['Smooth, Balanced or Best picture: whole settings worked out for your card, on the first page until you have played and on Graphics after that', 'RTX 20 and 30: the frame generation unlocker can be downloaded with one press', 'RTX 40: the launcher now says that 3x and more are built in']],
  ['2.1.13', 'December 2026', ['With DLSS 5 on, lamps and lit signs keep their brightness and color at night', 'F2 now switches DLSS 5 off and on in the game. F7 is only first person']],
  ['2.1.12', 'December 2026', ['Changes wait until you press Apply, in the game menu and in the launcher', 'Every option shows its other choices side by side', 'The FPS counter starts with the frames you see, after frame generation']],
  ['2.1.11', 'December 2026', ['The built-in mod menu is gone. Your own mods stay as they are']],
  ['2.1.10', 'December 2026', ['Fixed flickering grain, like static, in some interiors with Ray Reconstruction on']],
  ['2.1.9', 'December 2026', ['Changing the DLSS mode while you play no longer fills up the video memory, which could drop the game to 1 FPS until a restart', 'Hair no longer flashes grey or the wrong color at around 30 FPS']],
  ['2.1.8', 'December 2026', ['HDR can be set in the game’s own menu again: brightness, black level and peak', 'Raw reflections stay on when you change the DLSS mode while playing', 'New, off until you turn them on: “Steady water and glass” in Ray tracing and “Road detail in order” in Performance']],
  ['2.1.7', 'December 2026', ['The DLSS 5 warning only shows up when DLSS 5 is on and its file is really missing']],
  ['2.1.6', 'December 2026', ['New choice in Ray tracing quality: “Crisp, smooth light” keeps the crisp reflections and has less grain in dark places']],
  ['2.1.5', 'December 2026', ['Scuba Private is now called Scuba. Your saves, settings and mods stay where they are', 'New: smooth frame pacing, in Performance and in the F10 menu. It is off until you turn it on']],
  ['2.1.3', 'December 2026', ['The DLSS files download by themselves, from NVIDIA', 'The DLSS 5 model is found in other launchers on the PC', 'Go back to an earlier version in Versions, if an update gives you trouble']],
  ['2.1.2', 'December 2026', ['Updates come from GitHub', 'The F10 menu is a solid picture, lighter while it is open']],
  ['2.1.1', 'December 2026', ['Copy just your settings from 1.1, without touching your saves']],
  ['2.1', 'December 2026', ['Saved games: every launcher on this PC, the newest first, with the mission and the time', 'Copy a save from another launcher into this one', 'Buttons that open your saves and mods folders', 'Updates with one press']],
  ['2.0.1', 'December 2026', ['The button that brings your setup over from 1.1 shows up when the engine was built first']],
  ['2.0', 'December 2026', ['New look: black liquid glass in this window, the F10 menu and the F9 monitor', 'New logo: a Mini American Shepherd puppy with a dive mask',
    'Its own engine name, folders, settings and saves, apart from 1.1', 'Everything is called Scuba now']],
  ['1.1', 'December 2026', ['DLSS 5 and frame generation switch on and off in the game', 'Mods can run their commands', 'New F10 menu, made for a controller']],
  ['1.0', 'December 2026', ['First version, with the DLSS 5 color fix']],
];
const newsPage = () => [head('news'), h('div', { class: 'stack' }, NEWS.map(([version, date, lines]) =>
  panel(`Scuba ${version}`, date, h('ul', { class: 'checks' }, lines.map((line) => h('li', { class: 'ok-c' }, icon('ok'), h('span', null, line)))))))];

// ---- color themes ----

/** Their colors are in glass.css, under the same names; '' is the first look. `home.rs` keeps the one chosen. */
const THEMES = [['', 'Lagoon'], ['deep', 'Deep sea'], ['kelp', 'Kelp'], ['anemone', 'Anemone'], ['sunset', 'Sunset'], ['ink', 'Ink']];
const applyTheme = (key) => document.documentElement.setAttribute('data-theme', key || 'lagoon');
function themePanel() {
  const now = cfg().theme || '';
  const choose = async (key) => {
    if (key === (cfg().theme || '')) return;
    await save((c) => { c.theme = key; });
    const change = () => { applyTheme(cfg().theme); return draw(); };
    if (document.startViewTransition && !matchMedia('(prefers-reduced-motion: reduce)').matches) document.startViewTransition(change);
    else await change();
  };
  return panel('Color theme', 'For this window only. Play stays red in all of them.', h('div', { class: 'themes', role: 'group', 'aria-label': 'Color theme' }, THEMES.map(([key, name]) =>
    h('button', { type: 'button', class: 'card', 'data-focus': `theme-${key}`, 'aria-pressed': String(key === now), onclick: () => choose(key) }, h('i', { class: 'theme-drop', 'data-theme': key || 'lagoon', 'aria-hidden': 'true' }), h('b', null, name)))));
}

// ---- Odin mode ----

/** Odin the bernadoodle in place of Scuba the Aussie, wherever this window shows the mark. */
function applyOdin(on) {
  for (const img of document.querySelectorAll('#splash img, .vs-mark img')) img.setAttribute('src', on ? 'odin.svg' : 'mark.svg');
}
const odinRow = () => optionRow(say('s_odin'), say('s_odin_sub'), h('input', { type: 'checkbox', class: 'switch', 'data-focus': 'odin', checked: cfg().odin, onchange: async (e) => {
  const on = e.target.checked;
  await save((c) => { c.odin = on; });
  applyOdin(cfg().odin);
} }));

// ---- folders anyone can find ----

const folderButton = (which, name, style = '') => btn([icon('folder'), name], () => attempt('open_folder', { which }), style);
const FOLDERS = [
  ['saves', 'Saved games', 'The saves you are playing now'], ['save_copies', 'Save backups', 'Copies made before every change to your saves'],
  ['mods', 'Mods', 'Put mod files (.dll, .asi) here, then restart the game'], ['screenshots', 'Screenshots', 'Pictures from the photo mode'],
  ['logs', 'Logs', 'What the engine wrote during each game'], ['reports', 'Reports', 'ZIP files made for asking for help'], ['home', 'Everything', 'The folder that holds all of the above'],
];
const folderList = () => panel('Folders', S.boot.home, h('div', null, FOLDERS.map(([which, name, about]) =>
  h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, name), h('div', { class: 'hint' }, about)), btn('Open', () => attempt('open_folder', { which }), '', { 'aria-label': `Open ${name}` })))));

// ---- saved games of every launcher ----

/** "Today, 11:30 PM", "Yesterday, 9:05 AM", "Sat, Dec 20, 6:53 PM". */
function dayAndTime(s, now = new Date()) {
  if (!s) return 'Unknown time';
  const d = new Date(s * 1000), day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(now) - day(d)) / 864e5);
  const time = d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  const date = days === 0 ? 'Today' : days === 1 ? 'Yesterday' : d.toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric', ...(d.getFullYear() !== now.getFullYear() && { year: 'numeric' }) });
  return `${date}, ${time}`;
}
function ago(s, now = Date.now()) {
  const m = Math.floor((now / 1000 - s) / 60);
  if (!s || m < 0) return '';
  if (m < 1) return 'just now';
  const [n, unit] = m < 60 ? [m, 'minute'] : m < 1440 ? [Math.floor(m / 60), 'hour'] : [Math.floor(m / 1440), 'day'];
  return `${n} ${unit}${n === 1 ? '' : 's'} ago`;
}
const slotName = (g) => (g.autosave ? 'Autosave' : `Slot ${g.slot}`);
const missionName = (g) => g.mission || 'Unnamed save';

function saveRow(g, all) {
  const busy = gameBusy();
  const take = async () => {
    const mine = all.find((x) => x.ours && x.slot === g.slot);
    const over = mine ? `This replaces your ${slotName(mine)}, “${missionName(mine)}” from ${dayAndTime(mine.saved)}. A backup of all your saves is made first.` : 'It goes in its own slot. A backup of your saves is made first.';
    if (!(await ask(`Copy “${missionName(g)}” from ${g.launchers[0]}? ${over}`, { yes: 'Copy' }))) return;
    if ((await attempt('saves_do', { what: 'take', id: g.path })) !== undefined) toast(`Copied. Load ${slotName(g)} in the game.`);
    draw();
  };
  return h('div', { class: `save-row${g.ours ? ' ours' : ''}` },
    h('div', { class: 'save-what' }, h('b', null, missionName(g)),
      h('div', { class: 'save-tags' }, h('span', { class: 'tag' }, slotName(g)), g.launchers.map((l, i) => h('span', { class: `tag${g.ours && i === 0 ? ' on' : ''}` }, g.ours && i === 0 ? 'Playable here' : l)))),
    h('div', { class: 'save-when' }, h('b', { class: 'num' }, dayAndTime(g.saved)), h('span', { class: 'note' }, ago(g.saved))),
    h('div', { class: 'save-do' }, g.ours ? btn(say('yes_delete'), () => savesDo('delete_slot', g.id, say('saves_q_slot', missionName(g)), true), 'quiet danger', { disabled: busy })
      : btn('Copy to play here', take, '', { disabled: busy })));
}

async function savesPage() {
  const [found, kept] = await Promise.all([attempt('saves_found'), attempt('saves_list')]);
  const games = found?.games || [], copies = kept?.copies || [], others = (found?.launchers || []).filter((l) => l !== 'Scuba');
  const bring = async (options) => {
    const path = await T.dialog.open(options);
    if (path) await savesDo('import', path);
  };
  const about = games.length ? `Newest first. ${others.length ? `Also found saves in ${others.join(', ')}.` : 'No other launcher on this PC has saves.'}` : 'No saves were found on this PC yet.';
  return [head('saves', folderButton('saves', 'Open saves folder'), btn('Search again', () => draw(true), 'quiet')), h('div', { class: 'stack' },
    gameBusy() && h('div', { class: 'callout' }, 'The game is running. Close it to copy or delete saves.'),
    panel('All saves on this PC', about, h('div', { class: 'save-list' }, games.map((g) => saveRow(g, games)))),
    panel('Backups', 'Made before every change to your saves. “Use” puts all the saves of one back.', h('div', { class: 'row-flex', style: 'margin-bottom:12px' },
      btn('Back up now', async () => {
        const name = await dialog(say('saves_copy_name'), { input: '' });
        if (name != null) await savesDo('keep', name);
      }, 'primary', { disabled: !games.some((g) => g.ours) }), folderButton('save_copies', 'Open backups folder'),
      btn(say('saves_import_zip'), () => bring({ filters: [{ name: 'ZIP', extensions: ['zip'] }] }), 'quiet'), btn(say('saves_import'), () => bring({ directory: true }), 'quiet')),
      copies.length ? h('div', { class: 'tw' }, h('table', null, copies.map((c) => h('tr', null, h('td', null, h('bdi', null, c.name), ' ', c.automatic && h('span', { class: 'tag' }, say('saves_auto'))),
        h('td', { class: 'note' }, c.slots === 1 ? '1 save' : `${c.slots} saves`), h('td', { class: 'num' }, dayAndTime(c.created)),
        h('td', { class: 'r' }, btn(say('v_use'), () => savesDo('restore', c.id, say('saves_q_use', c.name))), btn(say('yes_delete'), () => savesDo('delete_copy', c.id, say('saves_q_copy', c.name), true), 'quiet danger')))))) : h('p', { class: 'note' }, say('saves_no_copies'))),
    games.some((g) => g.ours) && panel('Start over', 'Begin the story from the start. Your saves are backed up first.', btn(say('saves_start_over'), () => savesDo('start_over', '', say('saves_q_start')))))];
}

// ---- updates with one press ----

/** Downloads what is newer and puts it in; the window opens again by itself when it was one of them. */
async function updateAll() {
  if (releaseBusy()) return;
  if (gameBusy()) { toast('Close the game first, then update.', true); return; }
  releases.installing = true;
  releases.lastError = '';
  S.down = { what: 'the update', done: 0, total: 0 };
  await go('versions');
  try {
    if (S.waiting) await call('update_from_folder');
    else await call('update_all');
    resetReleases();
    await reload();
    toast('Updated.');
  } catch (e) {
    releases.lastError = String(e?.message ?? e);
    toast(errorText(e), true);
  } finally {
    S.down = null;
    releases.installing = false;
    draw();
  }
  getDlssFiles();
}
/** A new version put beside this one, in the Update folder. */
async function updateWaiting() {
  S.waiting = (await attempt('update_waiting')) || '';
  if (S.waiting) draw();
}
function updatePanel() {
  const all = newer(), text = [all.launcher && `Scuba ${all.launcher.replace(/^v/, '')}`, all.engine && `Scuba Engine ${all.engine.replace(/^v/, '')}`].filter(Boolean).join(' and ');
  return h('section', { class: 'panel' }, h('h2', null, 'Updates'),
    h('p', { class: 'sub' }, releases.installing ? 'Installing. The app opens again by itself.' : text ? `${text} ${all.launcher && all.engine ? 'are' : 'is'} ready to install. Your saves and settings stay.` : cfg().skipped_launcher ? `You went back from ${cfg().skipped_launcher}, so it is not offered again. The next version will be.` : S.update ? 'You have the newest version.' : releases.pending ? 'Nothing is published yet.' : 'Looks for new versions on GitHub.'),
    releases.lastError && h('p', { class: 'badt' }, errorText(releases.lastError)), S.updateError && h('p', { class: 'badt' }, errorText(S.updateError)),
    downPanel() || h('div', { class: 'row-flex', style: 'margin-top:12px' }, text && btn('Update', updateAll, 'primary', { disabled: releaseBusy() || gameBusy() }), btn(releases.checking ? 'Checking' : 'Check for updates', () => checkUpdates(), text ? 'quiet' : '', { disabled: releaseBusy() }),
      !text && cfg().skipped_launcher && btn(`Offer ${cfg().skipped_launcher} again`, async () => { if ((await attempt('update_unskip')) === undefined) return; await reload(); await checkUpdates(); draw(); }, 'quiet', { disabled: releaseBusy() })));
}

// ---- going back ----

/** The launchers used before this one, kept at each update. */
async function earlierPanel() {
  const all = (await attempt('launcher_earlier')) || [];
  if (!all.length) return panel('Go back to an earlier version', 'Each time the app updates, the version before stays here. If an update gives you trouble, you can go back with one click. There is none yet.');
  const old = h('input', { type: 'checkbox', class: 'switch', checked: false, 'aria-label': 'Bring back the settings from then too' });
  const name = (tag) => tag.replace(/^v/, '').split('-')[0];
  const goTo = async (e) => {
    const engine = e.engine_here ? ` and Scuba Engine ${name(e.engine)}` : '';
    if (!(await ask(`Switch to Scuba ${e.version}${engine}? The app closes and opens again. Your saves are not touched, and ${old.checked ? 'your settings go back to how they were then' : 'your settings stay as they are'}.`, { yes: 'Switch' }))) return;
    releases.installing = true;
    draw();
    const done = await attempt('launcher_go', { version: e.version, settings: old.checked });
    if (done === undefined) { releases.installing = false; await reload(); draw(); }
  };
  return panel('Go back to an earlier version', 'If an update gives you trouble, switch to the version before. Your saves are never touched, and you can switch forward again the same way.',
    h('label', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, 'Bring back the settings from then too'), h('div', { class: 'hint' }, 'Only needed when the new version changed your settings.')), old),
    all.map((e) => h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, `Scuba ${e.version}`), h('div', { class: 'hint' }, `Used until ${dayAndTime(e.at)}${e.engine ? ` with Scuba Engine ${name(e.engine)}${e.engine_here ? '' : ', which is not installed any more'}` : ''}`)),
      btn('Switch', () => goTo(e), '', { disabled: releaseBusy() || gameBusy(), 'aria-label': `Switch to Scuba ${e.version}` }))));
}

// ---- NVIDIA's files, from NVIDIA ----

const filesMissing = () => S.boot.nvidia_files?.missing.length > 0;
/** Whether DLSS 5 is on, in the engine's settings file or, for an engine without one, in the launcher's. */
const neuralOn = () => (toml() ? optionById('graphics.dlss_nr')?.value : cfg().options.neural_rendering || S.boot.in_game?.values.neural_rendering) === 'on';
/** NVIDIA's files, or for a player with DLSS 5 on its model, which is only looked for on this PC. */
const wantsFiles = () => S.boot.chosen && S.boot.pc.features.dlss && (filesMissing() || (neuralOn() && !S.boot.neural_model));
/** Gets them from NVIDIA's page. By itself once each time the app opens; stopped by hand, it waits for the button. */
async function getDlssFiles(asked = false) {
  if (!asked && !S.filesTried && S.boot.chosen && toml()) await loadView();
  if (!S.boot.chosen || releaseBusy() || gameBusy() || (!asked && (!wantsFiles() || S.filesTried))) return;
  const had = !filesMissing();
  S.filesTried = S.gettingFiles = true;
  releases.installing = true;
  S.down = { what: 'DLSS files', done: 0, total: 0 };
  draw();
  let now;
  try {
    now = await call('nvidia_files_get');
  } catch (e) {
    if (String(e?.message ?? e) !== 'cancelled') toast(errorText(e), true);
  } finally {
    S.down = null;
    S.gettingFiles = releases.installing = false;
  }
  await reload();
  await refreshChecks();
  await draw();
  // Looking for the model by itself says nothing: its line on the page does.
  if (now && (asked || !had)) toast(now.missing.length ? say('files_state', now.present, now.total) : 'The DLSS files are ready.', now.missing.length > 0);
}
function nvidiaFilesPanel() {
  const b = S.boot, n = b.nvidia_files;
  if (!b.pc.features.dlss) return null;
  const all = n && !n.missing.length, by = { disabled: !b.chosen || releaseBusy() || gameBusy() };
  return panel('DLSS files', !b.chosen ? 'Install an engine first, then the DLSS files download by themselves.' : all ? 'DLSS, frame generation and Reflex are ready.' : 'DLSS, frame generation and Reflex need files from NVIDIA. They download from NVIDIA’s own page (263 MB) and each one is checked.',
    b.chosen && !b.neural_model && neuralOn() && h('p', { class: 'note', style: 'margin-top:6px' }, 'DLSS 5 also needs NVIDIA’s model, nvngx_dlssnr.dll. NVIDIA does not offer it for download, so the app looks for it in the other launchers on this PC. You can also add it yourself with Choose folder.'),
    S.gettingFiles ? downPanel() : h('div', { class: 'row-flex', style: 'margin-top:12px' }, !all && btn('Download DLSS files', () => getDlssFiles(true), 'primary', by),
      all && !b.neural_model && neuralOn() && btn('Look for the DLSS 5 model', () => getDlssFiles(true), '', by), !(all && b.neural_model) && btn(say('files_zip'), () => addFiles(false), 'quiet', by),
      !(all && b.neural_model) && btn(say('files_folder'), () => addFiles(true), 'quiet', by), btn('NVIDIA’s page and licence', () => attempt('open_link', { which: 'streamline' }), 'quiet')));
}
