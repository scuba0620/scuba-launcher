// SPDX-License-Identifier: GPL-3.0-or-later
// The mods with a switch: in sections, with a search, and with what did not work and why
// (`src-tauri/src/modlist.rs`). English only, but for the errors.
'use strict';

const MOD_SECTIONS = [
  ['gameplay', 'Gameplay', 'Gameplay, police and world', 'How people, the police and the world behave.'],
  ['weapons', 'Weapons', 'Weapons, combat and damage', 'Guns, fights, wounds and explosions.'],
  ['vehicles', 'Vehicles', 'Vehicles, driving and boats', 'How cars and boats drive, look and break.'],
  ['homes', 'Homes', 'Homes, interiors and marinas', 'Places to live in, walk into or keep your boats.'],
  ['characters', 'Characters', 'Characters, clothing and animation', 'Clothes, looks and who you play as.'],
  ['phone', 'Phone & map', 'Phone, map, screen and controls', 'Apps, map markers, the radio and the controller.'],
  ['graphics', 'Graphics & sound', 'Graphics, sound and camera', 'Light, water, sounds and the camera.'],
  ['loaders', 'Menus & loaders', 'Mod menus and loaders', 'Trainers, and what other mods run on. A mod that needs one turns it on by itself.'],
];
const MOD_FILTERS = [['auto', 'One click'], ['', 'All'], ['on', 'On'], ['bad', 'Problems']];
/** Small, clear in what they do, and with little to learn: good ones to begin with. */
const MOD_FIRST = ['x3gps', 'district-logos', 'cop-blips', 'immersive-lights'];
/** The order in a section: what a switch does alone comes first. */
const MOD_KINDS = [
  [(m) => m.kind === 'auto', ''],
  [(m) => m.kind === 'file' && (!m.rare || m.ready), 'You download these, the launcher sets them up', 'Their sites do not let the launcher download for you. Press Set it up and follow the three steps.'],
  [(m) => m.kind === 'builtin', 'Scuba already has these', 'There is nothing to install.'],
  [(m) => m.kind === 'own', 'These have an installer of their own', 'The launcher does not set them up or turn them off, and they have not been tried with Scuba. They are for people who have used mods before.'],
  [(m) => m.kind === 'file' && m.rare && !m.ready, 'No easy download yet', 'On the modlist, but there is no file that you could simply download and use. You can skip these.'],
];
const MOD_WHY = {
  win_126: 'A file that it needs is missing. Set it up again.', win_127: 'It does not fit this version of the game. Turn it off until there is an update.', win_193: 'Its file is damaged. Set it up again.',
  win_225: 'Your antivirus blocked it. Turn it off, unless you are sure that you trust it.', win_1114: 'It stopped while it was starting. Set it up again, and if that does not help, turn it off.', win: 'Windows could not load it. Set it up again, and if that does not help, turn it off.',
  script: 'It stopped with an error of its own. Turn it off, or keep it if the game runs well without it.', vise: 'VISE did not start, and this mod runs on it. Find VISE below and turn it off and on again.', log: 'It reported an error. Set it up again, and if that does not help, turn it off.',
};
/** Errors whose usual text speaks of the launcher's own updates. */
const MOD_ERRORS = { offline: 'Its download could not be reached. Try again later.', server: 'Its download page answered with an error.', download_wrong: 'The download is not the file that was checked for this list, so it was not used.' };
const mods = { view: null, text: '', filter: 'auto', busy: '', how: new Set(), steps: new Set() };

const modRow = (id) => mods.view?.mods.find((m) => m.id === id);
/** What is on and gets in its way, as [the other, why]. */
const modAgainst = (m) => m.clashes.map((c) => [modRow(c.id), c]).filter(([o]) => o?.on);
/** Both are on. */
const modClashing = (m) => m.on && modAgainst(m).length > 0;
const modFailed = (m) => !!m.error || m.said?.state === 'failed';
/** Code and detail of an error apart: here the detail is a file or a mod, not an option. */
function modError(text) {
  const [, code, detail = ''] = /^([a-z_0-9]+)(?::([\s\S]*))?$/.exec(text) || [null, '', text];
  if (MOD_ERRORS[code]) return MOD_ERRORS[code];
  return has(`e_${code}`) ? say(`e_${code}`, detail) : say('e_', text);
}
const modWhy = (m) => (m.error ? modError(m.error) : m.said?.state === 'failed' ? MOD_WHY[m.said.why.split(':')[0]] || MOD_WHY.log : '');
const modNames = (list) => (list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} and ${list.at(-1)}`);

async function loadMods() {
  const view = await attempt('mods_list');
  if (view) mods.view = view;
}

/** Runs one change of the switches, and shows it. */
async function modDo(name, id, args) {
  if (mods.busy) return;
  const before = mods.view.mods.filter((m) => m.on).map((m) => m.id);
  mods.busy = id;
  S.down = null;
  drawMods();
  try {
    mods.view = await call(name, args);
    if (args.forget) toast(`${modRow(id).name} is removed.`);
    if (name === 'mod_on') {
      const gone = before.map(modRow).filter((m) => !m.on).map((m) => m.name);
      if (modRow(id).on) toast(`${modRow(id).name} is on. ${hyperLeaves(modRow(id)) ? 'It does not play with Hyperdrive, only with regular Scuba.' : hyperOn() ? 'Press How to use it for its controls.' : 'The game shows you how to use it the next time you play.'}`);
      if (gone.length) toast(`${modNames(gone)} ${gone.length > 1 ? 'were' : 'was'} turned off, because ${gone.length > 1 ? 'they do' : 'it does'} not work together with ${modRow(id).name}.`, true);
      const both = modRow(id).on ? modAgainst(modRow(id)) : [];
      if (both.length) toast(`${modNames([modRow(id).name, ...both.map(([o]) => o.name)])} can get in each other's way. Mods says how.`, true);
    }
  } catch (e) {
    const text = String(e?.message ?? e);
    if (text !== 'cancelled') toast(`${modRow(id)?.name || id}: ${modError(text)}`, true);
    await loadMods();
  }
  mods.busy = '';
  S.down = null;
  await reload();
  if (S.page === 'mods') await draw();
}

const modNeededBy = (m) => m.needed_by.length > 0 && `${modNames(m.needed_by)} ${m.needed_by.length > 1 ? 'need' : 'needs'} ${m.name} and will be turned off too.`;
/** What to do in the game first, for it and for what goes off with it. */
const modBeforeOff = (m) => mods.view.mods.filter((o) => o.on && o.before_off && (o === m || m.needed_by.includes(o.name))).map((o) => o.before_off);

async function modSwitch(m, on) {
  if (on) {
    if (m.replaces.length > 1 && !(await ask(`${m.name} cannot be on together with ${m.replaces[0]}. ${modNames(m.replaces)} will be turned off.`, { yes: 'Turn on' }))) return drawMods();
    if (m.nsfw && !(await ask(`${m.name} has sexual content. Turn it on?`, { yes: 'Turn on' }))) return drawMods();
    return modDo('mod_on', m.id, { id: m.id });
  }
  const text = [modNeededBy(m), ...modBeforeOff(m)].filter(Boolean);
  if (text.length && !(await ask(text.join('\n'), { yes: 'Turn off' }))) return drawMods();
  return modDo('mod_off', m.id, { id: m.id, forget: false });
}

async function modRemove(m) {
  const text = [
    `Remove ${m.name} completely? This deletes its download, its settings and the files it left behind.`,
    m.loses,
    modNeededBy(m),
    ...modBeforeOff(m),
    `This cannot be undone. Anything it already changed in your saved game stays that way.${m.kind === 'file' ? ' To use it again, you need to add its file again.' : ''}`,
    m.stays,
    m.on && 'If you only want to stop using it, turn its switch off instead. That keeps your settings.',
  ].filter(Boolean).join('\n');
  if (await ask(text, { yes: 'Remove completely', danger: true })) await modDo('mod_off', m.id, { id: m.id, forget: true });
}

async function modAdd(m) {
  const path = await T.dialog.open({ filters: [{ name: 'Mod', extensions: ['zip', 'asi', 'dll', 'luau'] }] });
  if (!path) return;
  await modDo('mod_add', m.id, { id: m.id, path });
  if (modRow(m.id)?.ready && !modRow(m.id).on) await modSwitch(modRow(m.id), true);
}

function modState(m) {
  if (modFailed(m)) return h('span', { class: 'tag bad' }, m.on ? 'Failed' : 'Not set up');
  if (!m.on) return null;
  if (hyperLeaves(m)) return h('span', { class: 'tag' }, 'Waits for regular Scuba');
  if (m.said?.state === 'works') return h('span', { class: 'tag on' }, 'Loaded');
  if (m.said) return h('span', { class: 'tag' }, 'Not confirmed');
  return h('span', { class: 'tag' }, 'Ready for your next game');
}

const modPageButton = (m, text) => btn(m.listed ? 'See it on the modlist (Reddit)' : text, () => attempt('mod_page', { id: m.id }), 'quiet');

/** What to do first and what to press, for someone new to mods. The game shows the same the first time. */
function modHow(m) {
  if (!['auto', 'file'].includes(m.kind)) return null;
  const cell = (keys) => h('td', null, keys ? h('kbd', null, keys) : '–');
  return h('details', { class: 'mod-how', open: mods.how.has(m.id), ontoggle: (e) => mods.how[e.target.open ? 'add' : 'delete'](m.id) }, h('summary', null, 'How to use it'),
    h('p', null, m.how || 'The launcher does not know its controls. Look for them on its mod page.'),
    m.keys.length > 0 && h('table', null, h('thead', null, h('tr', null, ['Controls', 'Keyboard', 'Controller'].map((t) => h('th', null, t)))),
      h('tbody', null, m.keys.map((k) => h('tr', null, h('td', null, k.does), cell(k.key), cell(k.pad))))));
}

/** The way from a mod's page to its switch, for a mod that the launcher may not download. */
function modSteps(m) {
  if (m.kind !== 'file' || m.ready || m.rare || !mods.steps.has(m.id)) return null;
  return h('ol', { class: 'mod-steps' },
    h('li', null, h('div', null, 'Open its page in your browser.'), btn('Open its page', () => attempt('mod_page', { id: m.id }))),
    h('li', null, h('div', null, 'Press the download button there. Take the newest file, usually a .zip, and leave it as it is. Ignore ads and anything that asks you to install something else.')),
    h('li', null, h('div', null, 'Choose the file that you downloaded. It is probably in your Downloads folder. The launcher puts it in the right place and turns the mod on.'), btn('Choose the file', () => modAdd(m), 'primary', { disabled: !!mods.busy })));
}

function modControl(m) {
  if (m.kind === 'builtin') return h('span', { class: 'tag on' }, 'Scuba has this');
  if (m.kind === 'own') return h('span', { class: 'tag' }, 'Own installer');
  const off = !!mods.busy;
  if (m.kind === 'file' && !m.ready && m.rare) return btn('I have its file', () => modAdd(m), 'quiet', { disabled: off });
  if (m.kind === 'file' && !m.ready) return btn(mods.steps.has(m.id) ? 'Close' : 'Set it up', () => { if (!mods.steps.delete(m.id)) mods.steps.add(m.id); drawMods(); }, '', { disabled: off, 'aria-expanded': String(mods.steps.has(m.id)) });
  return h('input', { type: 'checkbox', class: 'switch', role: 'switch', checked: m.on, disabled: off, 'aria-label': m.name, 'data-focus': `mod-${m.id}`, onchange: (e) => modSwitch(m, e.target.checked) });
}

function modLine(m) {
  const more = [m.by && `By ${m.by}`, m.kind === 'auto' && !m.ready && bytes(m.size), m.from && `From ${m.from}`, !m.on && m.brings.length > 0 && `Also turns on ${modNames(m.brings)}, which it needs`, m.on && m.needed_by.length > 0 && `Used by ${modNames(m.needed_by)}`].filter(Boolean);
  return h('div', { class: `opt mod ${modFailed(m) ? 'failed' : ''}`, 'data-mod': m.id },
    h('div', null,
      h('div', { class: 'name' }, m.name, m.nsfw && h('span', { class: 'tag nsfw' }, 'NSFW'), modState(m), hyperMod(m), modClashing(m) && h('span', { class: 'tag clash' }, '⚠ Conflict')),
      h('div', { class: 'hint' }, m.about),
      m.note && h('div', { class: 'hint note' }, m.note),
      hyperModWhy(m),
      modSteps(m),
      modHow(m),
      modFailed(m) && h('div', { class: 'badt' }, modWhy(m)),
      modAgainst(m).map(([o, c]) => h('div', { class: 'warn-t' }, `⚠ ${c.off && !m.on ? `Turns off ${o.name}` : `With ${o.name}`}: ${c.why}`)),
      h('div', { class: 'mod-more' }, more.length > 0 && h('span', null, more.join(' · ')), modPageButton(m, 'Mod page'),
        m.id === 'custom-radio' && m.on && btn('Open its music folder', () => attempt('open_folder', { which: 'radio_music' }), 'quiet'),
        m.ready && btn('Remove completely', () => modRemove(m), 'quiet', { disabled: !!mods.busy, 'aria-label': `Remove ${m.name} completely` })),
      mods.busy === m.id && (S.down ? downPanel() : h('div', { id: 'down', class: 'note', role: 'status' }, 'Setting it up…'))),
    h('div', { class: 'mod-do' }, modControl(m)));
}

function modShown(m) {
  if (mods.filter === 'on' && !m.on) return false;
  if (mods.filter === 'bad' && !modFailed(m) && !modClashing(m)) return false;
  // A search looks through all of them, and one that is on is never hidden.
  if (mods.filter === 'auto' && m.kind !== 'auto' && !m.on && !mods.text) return false;
  const text = [m.name, m.about, m.by, m.also, m.note, m.how, ...m.keys.map((k) => `${k.key} ${k.does}`), MOD_SECTIONS.find(([k]) => k === m.section)?.[2]].join(' ').toLowerCase();
  return mods.text.toLowerCase().split(/\s+/).every((word) => text.includes(word));
}

/** What did not work, over everything else: which mod, why, and what to do. */
function modProblems() {
  const bad = mods.view.mods.filter(modFailed);
  const last = mods.view.last;
  const suspects = (last?.suspects || []).map(modRow).filter((m) => m?.on);
  if (!bad.length && !suspects.length) return null;
  return h('section', { class: 'panel mod-problems' },
    bad.length > 0 && [h('h2', null, bad.length === 1 ? '1 mod did not work' : `${bad.length} mods did not work`),
      h('p', { class: 'sub' }, 'Your other mods still work. You can keep playing with these turned off.'),
      bad.map((m) => h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, m.name), h('div', { class: 'badt' }, modWhy(m)),
        !m.error && m.said?.line && h('details', null, h('summary', null, 'Technical details'), h('pre', null, m.said.line))),
      h('div', { class: 'mod-do' }, modPageButton(m, 'Mod page'), m.error ? btn('Try again', () => modDo('mod_on', m.id, { id: m.id }), '', { disabled: !!mods.busy }) : m.kind === 'auto' && btn('Set up again', () => modDo('mod_on', m.id, { id: m.id, again: true }), '', { disabled: !!mods.busy }),
        m.on && btn('Turn off', () => modSwitch(m, false), '', { disabled: !!mods.busy }))))],
    suspects.length > 0 && [h('h2', null, 'Your last game crashed'),
      h('p', { class: 'sub' }, `You turned on ${modNames(suspects.map((m) => m.name))} since the last game that ended well. That does not prove that ${suspects.length > 1 ? 'one of them is' : 'it is'} the cause: turn ${suspects.length > 1 ? 'them' : 'it'} off and try again.`),
      h('div', { class: 'row-flex' }, suspects.map((m) => btn(`Turn off ${m.name}`, () => modSwitch(m, false), '', { disabled: !!mods.busy })))]);
}

/** On the first page after a game: that a mod failed, and the way there. */
function modsCallout() {
  const bad = mods.view?.mods.filter((m) => m.on && modFailed(m)) || [];
  return bad.length > 0 && h('div', { class: 'callout bad' }, h('span', null, `${modNames(bad.slice(0, 3).map((m) => m.name))}${bad.length > 3 ? ` and ${bad.length - 3} more mods` : ''} did not work.`), btn('See why', () => go('mods')));
}

/** For a first visit, until a mod is on: how it goes, and where to begin. */
function modStart() {
  if (mods.text || mods.view.mods.some((m) => m.on)) return null;
  return h('section', { class: 'panel mod-start' }, h('h2', null, 'New to mods? Start here'),
    h('ol', { class: 'mod-steps' },
      h('li', null, h('div', null, 'Copy your saves first: open Saved games and press Back up now. A few mods change your save, and turning them off does not change it back.'), btn('Go to Saved games', () => go('saves'))),
      h('li', null, h('div', null, 'Turn on one or two mods below. The launcher downloads them and puts everything in place.')),
      h('li', null, h('div', null, hyperOn() ? 'Press Play. How to use it, under each mod, has its controls.' : 'Press Play. Once you are in the game, a card shows how each new mod works.'))),
    h('p', { class: 'sub' }, 'Good ones to begin with:'),
    MOD_FIRST.map(modRow).filter(Boolean).map((m) => h('div', { class: 'opt' }, h('div', null, h('div', { class: 'name' }, m.name), h('div', { class: 'hint' }, m.about)),
      h('div', { class: 'mod-do' }, btn('Turn on', () => modSwitch(m, true), '', { disabled: !!mods.busy })))),
    h('p', { class: 'note' }, 'If something goes wrong, turn the mod off here, or use Play once without mods at the bottom of this page.'));
}

/** What the first filter leaves out, and the way to it. */
function modRest() {
  const rest = mods.view.mods.filter((m) => m.kind !== 'auto' && !m.on).length;
  return mods.filter === 'auto' && !mods.text && h('section', { class: 'panel' }, h('p', { class: 'sub' }, `These are the mods that the launcher sets up with one click. ${rest} more need a few steps of your own or are in Scuba already.`), btn('Show all', () => modFilter('')));
}

function modFilter(to) {
  mods.filter = to;
  [...document.querySelectorAll('.mod-find .seg button')].forEach((b, i) => b.setAttribute('aria-pressed', String(MOD_FILTERS[i][0] === to)));
  drawMods();
}

/** All of the list, in its order. */
const modList = () => [!mods.text && modProblems(), modStart(), ...modSections(), modRest()].filter(Boolean);

function modSections() {
  const all = mods.view.mods.filter(modShown);
  if (!all.length) return [h('section', { class: 'panel' }, h('p', { class: 'note' }, mods.filter === 'bad' ? 'No mod has a problem.' : mods.filter === 'on' && !mods.text ? 'No mod is on.' : 'No mod fits that.'))];
  return MOD_SECTIONS.map(([key, , title, sub]) => {
    const rows = all.filter((m) => m.section === key);
    const on = rows.filter((m) => m.on).length;
    return rows.length > 0 && h('section', { class: 'panel', id: `mods-${key}` }, h('div', { class: 'spread' }, h('h2', null, title), h('span', { class: 'note' }, on ? `${on} of ${rows.length} on` : `${rows.length}`)), h('p', { class: 'sub' }, sub),
      MOD_KINDS.map(([kinds, name, about]) => {
        const some = rows.filter(kinds);
        return some.length > 0 && [name && h('h3', { class: 'mod-kind' }, name), about && h('p', { class: 'sub' }, about), ...some.map(modLine)];
      }));
  }).filter(Boolean);
}

function drawMods() {
  const list = $('mod-list');
  if (S.page === 'mods' && list) list.replaceChildren(...modList());
}

function modTools() {
  const field = h('input', { type: 'text', value: mods.text, placeholder: 'Search mods', 'aria-label': 'Search mods', 'data-focus': 'mod-search', oninput: (e) => { mods.text = e.target.value.trim(); drawMods(); } });
  const seg = h('div', { class: 'seg', role: 'group', 'aria-label': 'Show' });
  seg.append(...MOD_FILTERS.map(([v, text]) => h('button', { type: 'button', 'aria-pressed': String(v === mods.filter), onclick: () => modFilter(v) }, text)));
  const jump = MOD_SECTIONS.map(([key, title]) => btn(title, () => {
    mods.text = field.value = '';
    modFilter(['', 'auto'].includes(mods.filter) ? mods.filter : 'auto');
    $(`mods-${key}`)?.scrollIntoView({ block: 'start' });
  }));
  return h('section', { class: 'panel mod-tools' }, h('div', { class: 'mod-find' }, field, seg), h('div', { class: 'mod-jump' }, jump));
}

const modsPage = async () => {
  if (!mods.view) await loadMods();
  const { own } = S.boot.mods;
  return [head('mods', folderButton('mods', 'Open mods folder')), h('div', { class: 'stack' },
    mods.view && [modTools(), h('div', { class: 'stack', id: 'mod-list' }, modList())],
    panel(say('mo_title'), say('mo_sub'), own.length > 0 && h('p', { class: 'note', style: 'margin-bottom:12px' }, own.join(', ')), btn(say('mo_open'), () => attempt('open_folder', { which: 'mods' }))),
    cleanPanel())];
};

/** After a game: what its mods did. */
async function modsAfterRun() {
  await loadMods();
  const bad = mods.view?.mods.filter((m) => m.on && m.said?.state === 'failed') || [];
  if (bad.length) toast(bad.length === 1 ? `${bad[0].name} did not work. Mods says why.` : `${bad.length} mods did not work. Mods says which and why.`, true);
  if (['mods', 'play'].includes(S.page)) draw();
}
