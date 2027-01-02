// SPDX-License-Identifier: GPL-3.0-or-later
// Scuba Hyperdrive in the window: its switch, what it changes for the player, and the choice between saved games that
// went on in both engines. English only, like Scuba's other panels.
'use strict';

const HYPER = 'Scuba Hyperdrive';
/** What a player should know before the first start with it; `hyper.rs` holds what is behind each line. */
const HYPER_DIFFERS = [
  'DLSS 5 is included and on. F6 turns it on and off while you play.',
  'The WorldSmith trainer is included: F8 opens its menu. Many mods from the Mods page work too, but most have not been tried with it yet. That page says which is which.',
  'It has its own graphics settings: press F11 in the game. F10 shows the FPS. Scuba’s own settings, F10 menu and Discord status are not used.',
  'You need a controller. Keyboard and mouse don’t work with it yet.',
  'It can crash, above all if you change the DLSS quality while you play. Change it, then start the game again.',
  'It uses about 2 GB, and up to 28 GB more for its cache while you play.',
];
const HYPER_SAVES = 'Your saved games carry over both ways by themselves, with a backup each time. You can switch back whenever you like.';
/** Pages whose settings are Scuba's own engine's. */
const HYPER_NOT_ON = ['graphics', 'display', 'nvidia', 'performance', 'controls', 'overlay', 'options', 'presets'];

const hyperOn = () => Boolean(S.boot?.config.hyperdrive);

const hyperAbout = () => [
  h('p', null, `This is the version of Scuba made for the highest FPS. It is experimental, and it runs on a different engine, so some things will be different:`),
  h('ul', { class: 'hyper-list' }, HYPER_DIFFERS.map((t) => h('li', null, t))),
  h('p', null, HYPER_SAVES)];

async function hyperSwitch(on) {
  if (gameBusy() || S.down) { toast(say('e_running'), true); return draw(); }
  // The files are fetched only after a yes. Once they are here, what stands beside the switch is enough.
  if (on && !S.boot.hyper.installed && !(await dialog(`Try ${HYPER}? (Experimental)`, { body: hyperAbout(), yes: `Download ${bytes(S.boot.hyper.size)} and turn it on`, no: 'Not now' }))) return draw();
  if (on && !S.boot.hyper.installed) S.down = { what: HYPER, done: 0, total: S.boot.hyper.size };
  draw();
  const done = on ? await attempt('hyper_on') : await attempt('hyper_off', { remove: false });
  S.down = null;
  await reload();
  await draw();
  if (done !== undefined) toast(on ? `${HYPER} is on. Press Play to start with it.` : `${HYPER} is off. Play starts the regular Scuba again.`);
}

async function hyperRemove() {
  if (!(await ask(`Delete the files of ${HYPER}? This frees about 2 GB and turns it off. Your saved games stay. To use it again, it is downloaded again.`, { yes: 'Delete', danger: true }))) return;
  const done = await attempt('hyper_off', { remove: true });
  await reload();
  await draw();
  if (done !== undefined) toast(`${HYPER} is deleted.`);
}

/** What is in it beside the engine, each with its switch. */
const hyperParts = () => [['hyper_dlss5', 'DLSS 5', 'Turn this off first if the game crashes.'], ['hyper_worldsmith', 'WorldSmith trainer', 'By worldsmithh. F8 opens its menu in the game.']].map(([key, name, hint]) =>
  optionRow(name, hint, h('input', { type: 'checkbox', class: 'switch', checked: cfg()[key], disabled: working(), onchange: (e) => save((c) => { c[key] = e.target.checked; }) })));

/** On the first page, in place of the quick settings of Scuba's own engine. */
const hyperHome = () => h('section', { class: 'panel' }, h('h2', null, HYPER), h('p', { class: 'sub' }, 'Its graphics settings are in the game: press F11.'), hyperParts());

/** In Settings; nothing while there is no package of it to get. */
function hyperPanel() {
  const { hyper } = S.boot;
  if (!hyper?.offered) return null;
  const on = hyperOn();
  return h('section', { class: 'panel', id: 'hyper' }, h('h2', null, HYPER, ' ', h('span', { class: 'tag' }, 'Experimental')),
    optionRow(`Play with ${HYPER}`, 'Made for the highest FPS. The same switch is beside the PLAY button.', h('input', { type: 'checkbox', class: 'switch', checked: on, disabled: working() || !!S.down, 'data-focus': 'hyper-on', onchange: (e) => hyperSwitch(e.target.checked) })),
    S.down?.what === HYPER && downPanel(),
    on && hyperParts(),
    hyperSkipped(),
    h('details', { open: on }, h('summary', null, 'What is different'), h('div', { class: 'hyper-about' }, hyperAbout())),
    hyper.installed && h('div', { class: 'row-flex', style: 'margin-top:14px' }, btn('Open its logs', () => attempt('open_folder', { which: 'hyper_logs' }), 'quiet'), btn('Delete its files', hyperRemove, 'quiet', { disabled: working() || !!S.down })));
}

const hyperSlot = (slot) => (slot === 'SARC0015' ? 'Autosave' : `Slot ${Number(slot.slice(4))}`);

/** Saved games that could not be read the last time they were carried over. */
function hyperSkipped() {
  const some = S.boot.hyper?.skipped || [];
  return some.length > 0 && h('p', { class: 'note warn-t' }, `Not carried over, because they could not be read: ${some.map((s) => (s === 'Player' ? 'your player profile' : hyperSlot(s))).join(', ')}. They were left as they are.`);
}

/** Beside PLAY: the switch, and that it is experimental. Nothing while there is no package of it or no game to play. */
function hyperBeside() {
  const { hyper, chosen, game_ok } = S.boot;
  if (!hyper?.offered || !chosen || !game_ok) return null;
  return h('div', { class: 'hyper-beside' },
    h('label', null, h('input', { type: 'checkbox', class: 'switch', checked: hyperOn() || S.down?.what === HYPER, disabled: working() || !!S.down, 'data-focus': 'hyper-beside', onchange: (e) => hyperSwitch(e.target.checked) }), h('b', null, HYPER)),
    h('p', { class: 'note' }, h('b', null, 'Experimental option.'), ' Made for the highest FPS, but it can crash. ', btn('What’s different', () => dialog(HYPER, { body: hyperAbout(), no: 'Close', answers: [] }), 'quiet')),
    hyperOn() && hyperSkipped());
}

/** On the pages whose settings it does not read. */
function hyperNotHere(page) {
  if (!hyperOn()) return null;
  if (page === 'mods') return h('div', { class: 'callout hyper-not' }, h('span', null, `${HYPER} is on. The switches here work with it too, and each mod says whether it fits. Mods keep their settings apart from regular Scuba’s, and files you put in the mods folder yourself are not used. WorldSmith has its switch on Home.`));
  return HYPER_NOT_ON.includes(page) && h('div', { class: 'callout hyper-not' }, h('span', null, `The settings on this page don’t apply while ${HYPER} is on. Press F11 in the game for its own.`), btn('Change', () => go('settings')));
}

/** The same save went on in both engines: which one to go on with. Then the start that waited for it. */
async function hyperChoose() {
  const both = await attempt('hyper_both');
  if (!both) return;
  // Settled in the meantime.
  if (!both.length) return doPlay(...S.started);
  const cell = (t, other) => h('td', null, h('b', null, t.mission || 'Unknown mission'), h('span', { class: 'note' }, `${when(t.saved)}${t.saved > other.saved ? ' · newer' : ''}`));
  const keep = await dialog('Which saves do you want to play on with?', {
    body: [h('p', null, `You played on in both regular Scuba and ${HYPER}, so ${both.length > 1 ? 'these saves are' : 'this save is'} different in each. The one you don’t choose is kept in Saved games, where you can go back to it.`),
      h('table', { class: 'hyper-both' }, h('tr', null, h('th', null), h('th', null, 'Regular Scuba'), h('th', null, 'Hyperdrive')),
        both.map((b) => h('tr', null, h('th', null, hyperSlot(b.slot)), cell(b.scuba, b.hyper), cell(b.hyper, b.scuba))))],
    answers: [['Use regular Scuba’s', 'scuba'], ['Use Hyperdrive’s', 'hyper']],
  });
  if (keep) return doPlay(...S.started, keep);
}

/** What a mod on the Mods page is worth while Hyperdrive is on. */
const HYPER_MOD = { works: ['on', 'Reported to work with Hyperdrive'], untested: ['', 'Not tried with Hyperdrive yet'], no: ['clash', 'Not with Hyperdrive'] };
function hyperMod(m) {
  if (!hyperOn() || !['auto', 'file'].includes(m.kind) || !HYPER_MOD[m.hyper]) return null;
  return h('span', { class: `tag ${HYPER_MOD[m.hyper][0]}` }, HYPER_MOD[m.hyper][1]);
}
const hyperModWhy = (m) => hyperOn() && m.hyper_why && h('div', { class: 'hint note' }, `With Hyperdrive: ${m.hyper_why}`);
/** On, but left out while Hyperdrive plays. */
const hyperLeaves = (m) => hyperOn() && m.hyper === 'no';
