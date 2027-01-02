// SPDX-License-Identifier: GPL-3.0-or-later
// `node ui-preview/pages.test.mjs <options.json>`: draws every page of the window with the engine's present
// options (the launcher's test `every_option_is_on_a_page_of_the_window` writes them and runs this) and checks
// that each option is reached, that nothing lacks its words, and that a choice asks for what it should.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { Element_, makeDocument } from './dom.mjs';

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const text = (path) => readFileSync(at(path), 'utf8');
const rows = JSON.parse(readFileSync(process.argv[2] || at('options.json'), 'utf8'));

/** A window with the scripts loaded and a home that answers as `query` says (mock.js). */
async function open(query) {
  const document = makeDocument();
  const context = vm.createContext({ document, console, URLSearchParams, structuredClone, setTimeout, clearTimeout, CSS: { escape: (s) => s }, navigator: { language: 'es' }, location: { search: query }, localStorage: { getItem: () => null, setItem() {} }, Image: class { decode() { return Promise.resolve(); } } });
  context.window = context;
  context.addEventListener = () => {};
  context.ScubaMotion = { capture() {}, mount() {} };
  context.PREVIEW_OPTIONS = rows;
  context.PREVIEW_MODS = JSON.parse(text('../src-tauri/modlist.json'));
  for (const id of ['nav', 'main', 'toasts', 'modal', 'vs-settings', 'tb-version', 'music-key', 'music-box', 'splash', 'splash-text', 'btn-min', 'btn-max', 'btn-close']) {
    const el = new Element_('div');
    el.id = id;
    document.body.append(el);
  }
  const run = (name, source = text(name)) => vm.runInContext(source, context, { filename: name });
  run('mock.js');
  for (const name of ['i18n.js', 'options.js', 'locales.js', 'settings.js', 'tools.js', 'scuba.js', 'discord.js', 'modlist.js', 'hyper.js']) run(`../ui/${name}`);
  // The window's own start needs its page; here each part is asked for by itself.
  run('../ui/app.js', `${text('../ui/app.js').split('\nstart().catch(')[0]}\nglobalThis.app = { S, hyperChoose, hyperMod, capsPanel, loadView, getDlssFiles, PAGES, ORDER, TOML_ONLY, TEXT, OPTION_TEXT, WORD_TEXT, REASON_TEXT, pageOf, pageThere, go, draw, reload, initMusic, applyLanguage, errorText, loadView, placeOf, offered };`);
  const missing = new Set();
  const words = context.TEXT;
  context.TEXT = new Proxy(words, { get: (o, k) => { if (!(k in o)) missing.add(String(k)); return o[k]; } });
  const { app } = context;
  app.S.musicInit = true;
  await app.reload();
  return { ...app, app, missing, document, words, locales: context.SCUBA_LOCALES, calls: context.PREVIEW_CALLS, main: document.getElementById('main'), use: (lang) => { context.PREVIEW_LANG = lang; app.applyLanguage(lang); } };
}
const drawn = (main) => main.querySelectorAll('[data-option]').map((el) => el.getAttribute('data-option'));

// ---- every option is reached ----

const later = await open('?later&menu&bad&updates');
assert.equal(later.S.boot.settings_file, 'scuba.toml');
later.S.raw = true;
const place = new Map();
for (const page of later.ORDER.filter(later.pageThere)) {
  await later.go(page);
  assert.equal(later.S.page, page);
  assert.ok(later.main.textContent.length > 40, `${page} is empty`);
  if (page === 'options') {
    assert.deepEqual([...drawn(later.main)].sort(), rows.filter(later.offered).map((r) => r.id).sort(), 'every option is in the search');
    continue;
  }
  for (const id of drawn(later.main)) {
    assert.ok(!place.has(id), `${id} is on ${place.get(id)} and on ${page}`);
    place.set(id, page);
  }
}
// The graphics presets are a list of their own, with what each one is.
const lost = rows.filter((r) => later.offered(r) && !place.has(r.id) && r.id !== 'meta.profile').map((r) => r.id);
assert.deepEqual(lost, [], 'options on no page');
for (const r of rows) assert.ok(later.pageThere(later.placeOf(r)[0]) && later.ORDER.includes(later.placeOf(r)[0]), `${r.id}: a page that is there`);
// One that this window does not know yet is on the page of its group.
assert.deepEqual([...later.placeOf({ id: 'graphics.something_new', group: 'graphics' })], ['graphics', 'more']);
assert.deepEqual([...later.placeOf({ id: 'other.thing', group: 'a new group' })], ['options', 'more']);

// ---- words ----

for (const r of rows) {
  const words = later.OPTION_TEXT[r.id];
  assert.ok(words?.[0] && words[2] && (words[1] || r.about), `${r.id} lacks its name or words in ui/options.js`);
  for (const w of r.choices) {
    const plain = /^[-+]?[\d./]+(x\d*|%)?$/.test(w) || /^\d+x\d+$/.test(w) || /^([A-Z\d]|[LR]B|F\d+)$/.test(w);
    assert.ok(plain || later.WORD_TEXT[w] || later.WORD_TEXT[`${r.id}=${w}`], `${r.id}: the word "${w}" lacks its text in ui/options.js`);
  }
}
for (const [id] of Object.entries(later.OPTION_TEXT)) assert.ok(rows.some((r) => r.id === id), `${id} is no option any more`);
const resolver = text('../../engine/crates/scuba-settings-core/src/pipeline.rs').split('#[cfg(test)]')[0];
const reasons = [...resolver.matchAll(/^\s*(?:Some\(|\(?.*, Some\(|return FeatureTruth::blocked\(requested, )?"([A-Z][^"]{20,})"/gm)].map((m) => m[1]);
assert.ok(reasons.length > 20, 'the reasons of the resolver were not found');
for (const r of reasons) assert.ok(later.REASON_TEXT[r], `the reason "${r}" lacks its text in ui/options.js`);
for (const [k, pair] of Object.entries(later.words)) assert.ok(Array.isArray(pair) && pair.length === 2 && pair.every((t) => typeof t === 'string' && t), `${k}: English and Spanish`);
// The other languages have the same texts each, none that the window does not know, with the same places to fill.
const translated = Object.keys(later.locales.fr).sort();
const fills = (t) => [...new Set(t.match(/\{\d\}/g))].sort().join();
for (const [lang, texts] of Object.entries(later.locales)) {
  assert.deepEqual(Object.keys(texts).sort(), translated, lang);
  for (const [k, t] of Object.entries(texts)) assert.ok(t && later.words[k] && fills(t) === fills(later.words[k][0]), `${lang} ${k}`);
}

// The codes the program answers a failure with.
const rust = '../src-tauri/src/';
const sources = ['hyper.rs', 'mods.rs', 'modlist.rs', 'settings.rs', 'toml_start.rs', 'unlocker.rs', ...readdirSync(at(`${rust}tools`)).filter((f) => f.endsWith('.rs')).map((f) => `tools/${f}`)];
const inside = new Set(['no folder', 'encoding', 'no name']);
for (const file of sources) {
  const code = text(rust + file).split('#[cfg(test)]')[0];
  for (const m of code.matchAll(/(?:Err|ok_or|map_err\(\|\w*\|)\s*\(?\s*(?:format!\()?"([a-z][a-z_ ]+?)(?::\{?[^"]*)?"/g)) {
    if (!inside.has(m[1])) assert.ok(`e_${m[1]}` in later.words, `${file}: the error "${m[1]}" has no text`);
  }
}

// ---- languages, and the engines of before ----

for (const query of ['?later&mods', '?later&menu&rich&updates&stable', '?later&files&card=50&nr&dlc&mfg', '?later&running', '?menu&bad&stable', '?new', '?new&updates', '?mfggone&uw&nohags', '?later&hyper&bad']) {
  const w = await open(query);
  for (const lang of ['en', 'es', 'ar']) {
    w.use(lang);
    for (const page of w.ORDER.filter(w.pageThere)) {
      await w.go(page);
      assert.equal(w.S.page, page, `${query} ${lang}`);
      const said = w.main.textContent;
      assert.ok(!/undefined|\[object|NaN|\{\d\}/.test(said), `${query} ${lang} ${page}: ${said.match(/.{0,60}(undefined|\[object|NaN|\{\d\}).{0,60}/)?.[0]}`);
    }
  }
  assert.deepEqual([...w.missing].filter((k) => k !== 'undefined'), [], `${query}: keys without a text`);
  if (!query.includes('later')) {
    for (const page of w.TOML_ONLY) assert.ok(!w.pageThere(page), `${page} is of the later engines`);
    await w.go('graphics');
    assert.equal(drawn(w.main).length, 0);
    const old = w.main.textContent.includes(w.words.o_heat_haze[1]) || w.main.textContent.includes(w.words.o_heat_haze[0]) || w.main.querySelectorAll('.g-row').length > 0;
    assert.equal(old, !query.includes('new'), `${query}: the rows of the earlier engines only with one of them`);
  }
}
{
  // No row of the earlier engines beside the later ones' options.
  await later.go('performance');
  assert.ok(!later.main.textContent.includes(later.words.exp[1]) && !later.main.textContent.includes(later.words.vram_guard[1]));
}

// ---- what a press asks for ----

const asked = (name) => later.calls.filter((c) => c[0] === name).map((c) => JSON.parse(JSON.stringify(c[1])));
const button = (label) => later.main.querySelectorAll('button').find((b) => b.textContent === label);
{
  later.use('en');
  await later.go('graphics');
  const line = later.main.querySelector('[data-option=graphics.vignette]');
  const box = line.querySelector('input');
  // Nothing is written until "Apply", and what waits stays from page to page.
  const bar = () => later.document.getElementById('apply-bar');
  const press = async (label) => { await bar().querySelectorAll('button').find((b) => b.textContent === label).fire('click'); };
  const apply = () => press(later.words.pro_apply[0]);
  const written = asked('settings_change').length;
  box.checked = false;
  await box.fire('change');
  assert.equal(asked('settings_change').length, written, 'only chosen');
  await later.go('display');
  assert.ok(bar().textContent.includes('1') && bar().className === 'shown');
  await later.go('graphics');
  assert.ok(later.main.querySelector('[data-option=graphics.vignette]').textContent.includes('was '), 'the value in force is said');
  await press(later.words.pro_discard[0]);
  assert.equal(bar().className, '');
  const anew = later.main.querySelector('[data-option=graphics.vignette]').querySelector('input');
  assert.ok(anew.checked, 'discarded');
  anew.checked = false;
  await anew.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'graphics.vignette', value: 'off' }] });
  // Its default is no choice: the key leaves the file.
  const again = later.main.querySelector('[data-option=graphics.vignette]').querySelector('input');
  again.checked = true;
  await again.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'graphics.vignette', value: null }] });
  // But an add-on's off is said: without its key one that is in the game folder comes back on.
  await later.go('settings');
  const addon = later.main.querySelector('[data-option=addons.ultimate_edition]').querySelector('input');
  addon.checked = true;
  await addon.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'addons.ultimate_edition', value: 'on' }] });
  const off = later.main.querySelector('[data-option=addons.ultimate_edition]').querySelector('input');
  off.checked = false;
  await off.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'addons.ultimate_edition', value: 'off' }] });
  const more = later.main.querySelector('[data-option=addons.extra_ids]').querySelector('input');
  more.value = '123';
  await more.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'addons.extra_ids', value: '123' }] });
  const less = later.main.querySelector('[data-option=addons.extra_ids]').querySelector('input');
  less.value = '';
  await less.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'addons.extra_ids', value: null }] });
  await later.go('graphics');

  // Home has the DLSS 5 switch and the color fix, the fix saved as it is changed.
  await later.go('play');
  const nr = later.main.querySelectorAll('input').find((i) => i.getAttribute('data-focus') === 'graphics.dlss_nr' || i.dataset?.focus === 'graphics.dlss_nr');
  nr.checked = true;
  await nr.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'graphics.dlss_nr', value: 'on' }] });
  const fix = later.main.querySelectorAll('input').find((i) => i.getAttribute('data-focus') === 'scuba-fix');
  fix.checked = false;
  await fix.fire('change');
  assert.deepEqual(asked('scuba_fix').at(-1), { on: false });

  // The search leaves what it finds.
  later.S.raw = false;
  await later.go('options');
  const find = later.main.querySelector('#o-find');
  find.value = 'motion blur';
  await find.fire('input');
  const left = later.main.querySelectorAll('.o-line').filter((l) => !l.hidden).map((l) => l.getAttribute('data-option'));
  assert.deepEqual(left.sort(), ['graphics.motion_blur', 'graphics.motion_blur_limit', 'graphics.motion_blur_scale']);
  assert.ok(!drawn(later.main).some((id) => id.startsWith('raw_block.')), 'the raw fields wait for their switch');
  later.use('es');
  await later.go('options');
  const spanish = later.main.querySelector('#o-find');
  spanish.value = 'nivel de NEGRO hdr';
  await spanish.fire('input');
  assert.deepEqual(later.main.querySelectorAll('.o-line').filter((l) => !l.hidden).map((l) => l.getAttribute('data-option')), ['scuba.hdr_game_menu', 'scuba.game_hdr_black_level']);
  spanish.value = 'videos';
  await spanish.fire('input');
  assert.ok(later.main.querySelectorAll('.o-line').filter((l) => !l.hidden).some((l) => l.getAttribute('data-option') === 'graphics.movies'), 'with or without accents');
  later.use('en');

  // A number stays within its range.
  await later.go('display');
  const limit = later.main.querySelector('[data-option=display.frame_rate]').querySelector('input');
  limit.value = '5000';
  await limit.fire('change');
  await apply();
  assert.deepEqual(asked('settings_change').at(-1), { changes: [{ id: 'display.frame_rate', value: '1000' }] });

  // The settings the engine played well with can be put back: from Diagnostics, and beside the notice of a crash.
  const kept = await open('?later&bad&stable');
  kept.use('en');
  for (const page of ['diag', 'play']) {
    await kept.go(page);
    const press = kept.main.querySelectorAll('button').find((b) => b.textContent === kept.words.stable_go[0]);
    assert.ok(press && press.getAttribute('disabled') == null, `${page}: the way back to the stable settings`);
    const answered = press.fire('click');
    const modal = kept.document.getElementById('modal');
    assert.ok(modal.textContent.includes(kept.words.stable_q_later[0].split('{0}')[1]), `${page}: it says where the present ones stay`);
    await modal.querySelectorAll('button').at(-1).fire('click');
    await answered;
  }
  assert.equal(kept.calls.filter(([name]) => name === 'stable_restore').length, 2);

  await later.go('pc');
  assert.equal(asked('large_pages_allow').length + asked('pagefile_fix').length + asked('driver_profile').length, 0, 'looking at a page changes nothing of Windows');
}
// ---- a color theme: kept, and on the window at once ----

{
  const w = await open('?later');
  w.use('en');
  await w.go('settings');
  const themes = w.main.querySelectorAll('button').filter((b) => b.getAttribute('data-focus')?.startsWith('theme-'));
  assert.equal(themes.length, 6);
  assert.equal(themes[0].getAttribute('aria-pressed'), 'true', 'the first look until another is chosen');
  await themes[2].fire('click');
  assert.equal(w.calls.filter(([name]) => name === 'save_config').at(-1)[1].config.theme, 'kelp');
  assert.equal(w.document.documentElement.getAttribute('data-theme'), 'kelp');
}

// ---- Odin mode: off at first, and kept (the test page has no index.html, so its marks are not here) ----

{
  const w = await open('?later');
  w.use('en');
  await w.go('settings');
  const odin = w.main.querySelectorAll('input').find((i) => i.getAttribute('data-focus') === 'odin');
  assert.ok(!odin.checked);
  for (const on of [true, false]) {
    odin.checked = on;
    await odin.fire('change');
    assert.equal(w.calls.filter(([name]) => name === 'save_config').at(-1)[1].config.odin, on);
  }
}

// ---- the Discord status: each choice is kept with the card that is shown, and a picture only goes out after a yes ----

{
  const w = await open('?later');
  w.use('en');
  await w.go('settings');
  const by = (focus) => w.main.querySelectorAll(focus.startsWith('discord-mode') ? 'button' : 'select,input,button').find((el) => el.getAttribute('data-focus') === focus);
  const kept = () => w.calls.filter(([name]) => name === 'save_config').at(-1)[1].config.discord;
  const preview = () => w.main.querySelector('#discord-preview').textContent;
  assert.ok(w.main.querySelector('[data-option=scuba.discord_presence]'), 'the switch is in the panel');
  assert.ok(preview().includes('Grand Theft Auto VI'));
  await by('discord-mode-joke').fire('click');
  assert.equal(kept().mode, 'joke');
  assert.equal(kept().joke_card.name, 'Spreadsheet Simulator VI');
  assert.ok(preview().includes('Weapon: VLOOKUP'), preview());
  const jokes = by('discord-joke');
  jokes.value = 'odin';
  await jokes.fire('change');
  assert.equal(kept().joke_card.image, 'https://raw.githubusercontent.com/scuba0620/scuba-launcher/main/launcher/ui/joke-odin.png');
  await by('discord-mode-own').fire('click');
  const title = by('discord-name');
  title.value = 'My own game';
  await title.fire('input');
  assert.ok(preview().includes('My own game'), 'while it is written');
  await title.fire('change');
  assert.equal(kept().own.name, 'My own game');
  assert.equal(kept().joke, 'odin', 'the joke is still the one chosen');
  const drop = by('discord-image');
  const dropped = Promise.all(drop.listeners.drop.map((f) => f({ currentTarget: drop, preventDefault() {}, dataTransfer: { files: [{ type: 'image/png' }] } })));
  const modal = w.document.getElementById('modal');
  for (let i = 0; i < 20 && !modal.textContent; i++) await new Promise((r) => setTimeout(r, 1));
  assert.ok(/Anyone with its link/.test(modal.textContent) && /cannot delete/.test(modal.textContent));
  await modal.querySelectorAll('button').find((b) => b.textContent === w.words.cancel[0]).fire('click');
  await dropped;
  assert.ok(!w.calls.some(([name]) => name === 'discord_upload'), 'no means no upload');
  assert.ok(!kept().told);
}

// ---- DLSS 5's model: a warning only to who has DLSS 5 on ----

for (const [query, on, busy, warns, words] of [['?later', false, false, false, 'cap_nr_off'], ['?later', true, false, true, 'cap_nr_model'], ['?later', true, true, false, 'cap_nr_looking'], ['?later&nr', true, false, false, 'cap_yes']]) {
  const w = await open(query);
  w.S.boot.pc.features.neural_rendering = 'native';
  w.S.boot.pc.features.dlss = true;
  await w.app.loadView();
  w.S.view.rows.find((r) => r.id === 'graphics.dlss_nr').value = on ? 'on' : 'off';
  w.S.gettingFiles = busy;
  const line = w.app.capsPanel().querySelectorAll('.cap').at(-1);
  assert.equal(line.className.includes('part'), warns, `${query} on=${on} busy=${busy}: ${line.className}`);
  assert.ok(line.textContent.includes(w.words[words][0]) || line.textContent.includes(w.words[words][1]), `${words}: ${line.textContent}`);
}

// ---- Scuba Hyperdrive ----

{
  const w = await open('?later');
  w.use('en');
  const modal = () => w.document.getElementById('modal');
  const press = (root, label) => root.querySelectorAll('button').find((b) => b.textContent === label).fire('click');
  const last = (name) => JSON.parse(JSON.stringify(w.calls.filter((c) => c[0] === name).at(-1)?.[1] ?? null));
  const flip = async (to) => { const box = w.main.querySelector('#hyper').querySelector('input'); box.checked = to; return box.fire('change'); };
  await w.go('settings');
  // It is turned on only after its message, and "Not now" turns nothing on.
  let done = flip(true);
  await null;
  assert.ok(modal().textContent.includes('experimental') && modal().textContent.includes('a different engine') && modal().textContent.includes('controller'));
  await press(modal(), 'Not now');
  await done;
  assert.ok(!w.calls.some((c) => c[0] === 'hyper_on'));
  done = flip(true);
  await null;
  await modal().querySelectorAll('button').at(-1).fire('click');
  await done;
  assert.ok(w.calls.some((c) => c[0] === 'hyper_on') && w.S.boot.config.hyperdrive);
  // Beside PLAY too, where turning it on again asks nothing: its files are here.
  await w.go('play');
  const beside = () => w.main.querySelector('.hyper-beside');
  assert.ok(beside().textContent.includes('Experimental') && beside().querySelector('input').checked);
  const flipBeside = async (to) => { const box = beside().querySelector('input'); box.checked = to; return box.fire('change'); };
  await flipBeside(false);
  assert.ok(!w.S.boot.config.hyperdrive && !beside().querySelector('input').checked);
  await flipBeside(true);
  assert.ok(w.S.boot.config.hyperdrive && modal().hidden);
  await w.go('mods');
  const line = (id) => w.main.querySelector(`[data-mod=${id}]`).textContent;
  assert.ok(line('vironman').includes('Reported to work with Hyperdrive') && line('x3gps').includes('Not tried') && line('kerosene').includes('Not tried'));
  assert.ok(w.app.hyperMod({ kind: 'file', hyper: 'no' }).textContent.includes('Not with Hyperdrive'));
  for (const page of ['graphics', 'mods']) {
    await w.go(page);
    assert.ok(w.main.textContent.includes('Scuba Hyperdrive is on'), page);
  }
  // Saves that went on in both: the start waits for the choice and then takes it along.
  w.S.started = [false, false, true];
  done = w.app.hyperChoose();
  await new Promise((r) => setTimeout(r));
  assert.ok(modal().textContent.includes('The End of the Road') && modal().textContent.includes('Autosave'));
  await press(modal(), 'Use Hyperdrive’s');
  await done;
  assert.deepEqual(last('play'), { safe: false, clean: true, keep: 'hyper' });
  const none = await open('?later&nohyper');
  await none.go('play');
  assert.ok(!none.main.querySelector('.hyper-beside'));
  await none.go('settings');
  assert.ok(!none.main.querySelector('#hyper'), 'nothing to turn on while there is no package');
  // It goes by its own name in the window.
  for (const file of readdirSync(at('../ui')).filter((f) => /\.(js|html)$/.test(f))) assert.ok(!/\bcnf\b/i.test(text(`../ui/${file}`)), file);
}

console.log(`${rows.length} options on ${new Set(place.values()).size} pages`);
