// SPDX-License-Identifier: GPL-3.0-or-later
// The window. Plain DOM: text always goes in as text, never as markup.
'use strict';
const T = window.__TAURI__;
const win = T.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);

// ---- words ----

// Windows' language until the settings are read.
const languageNames = {
  en: 'English', es: 'Español', fr: 'Français', pt: 'Português (Brasil)', ru: 'Русский',
  de: 'Deutsch', ro: 'Română', ar: 'العربية', it: 'Italiano', tr: 'Türkçe',
  pl: 'Polski', zh: '简体中文', ja: '日本語',
};
let lang;
function applyLanguage(locale) {
  const code = String(locale || '').toLowerCase().split(/[-_]/)[0];
  lang = Object.hasOwn(languageNames, code) ? code : 'en';
  document.documentElement.lang = lang === 'zh' ? 'zh-Hans' : lang === 'pt' ? 'pt-BR' : lang;
  document.documentElement.dir = lang === 'ar' ? 'rtl' : 'ltr';
}
applyLanguage(navigator.language);
const S = { page: 'play', boot: null, checks: [], engine: { state: 'idle' }, down: null, update: null, updateError: '', picked: new Set() };

function say(key, ...args) {
  const pair = TEXT[key];
  if (!pair) return key;
  // A number and its unit stay in one line.
  return (window.SUSPECT_LOCALES?.[lang]?.[key] || pair[lang === 'es' ? 1 : 0]).replace(/\{(\d)\}/g, (_, i) => args[i] ?? '').replace(/(\d) (?=(?:[KMG]B|FPS|ms|Hz)\b)/g, '$1\u00a0');
}
const has = (key) => key in TEXT;
const locale = () => (lang === 'en' ? 'en-GB' : document.documentElement.lang);
const num = (v, digits = 0) => (v == null ? '-' : Number(v).toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits }));
/** Hundredths as the language writes them: "85%", "85 %". */
const percent = (v, digits = 0) => (v == null ? '-' : (Number(v) / 100).toLocaleString(locale(), { style: 'percent', minimumFractionDigits: digits, maximumFractionDigits: digits }));
const gb = (mb) => num(mb / 1024, mb % 1024 && mb < 102400 ? 1 : 0);
const bytes = (n) => (n == null ? '-' : n >= 1 << 30 ? `${num(n / 2 ** 30, 1)} GB` : n >= 1 << 20 ? `${num(n / 2 ** 20)} MB` : `${num(n / 1024)} KB`);
const when = (s) => (s ? new Date(s * 1000).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' }) : '-');
/** The same in less room: the year only when it is another. */
function whenShort(s) {
  if (!s) return '-';
  const day = new Date(s * 1000);
  return day.toLocaleString(locale(), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', ...(day.getFullYear() !== new Date().getFullYear() && { year: 'numeric' }) });
}
const words = (o) => (o && (o[lang] || o.en)) || '';
const value = (v) => (has(`v_${v}`) ? say(`v_${v}`) : v);

function errorText(e) {
  const text = String(e?.message ?? e);
  const at = text.indexOf(':');
  const code = at > 0 ? text.slice(0, at) : text;
  // An option is said by its name, not by its key.
  return has(`e_${code}`) && code ? say(`e_${code}`, at > 0 ? nameOf(text.slice(at + 1)) : '') : say('e_', text);
}

// ---- DOM ----

const AMOUNT = /\d[\d.,]*[ \u00a0]?(?:(?:[KMG]B(?:\/s)?|MT\/s|FPS|ms|Hz|G)(?![A-Za-z])|%)/g;
/** Arabic is read from right to left: in it, what is in our alphabet, an amount with its unit and each of the parts
 * between dots keep their own direction. */
function own(text) {
  if (document.documentElement.dir !== 'rtl') return text;
  if (!/[\u0600-\u06ff]/.test(text)) return /[A-Za-z0-9]/.test(text) ? `\u2066${text}\u2069` : text;
  const parts = text.replace(' \u2192 ', ' \u2190 ').replace(AMOUNT, '\u2066$&\u2069').split(' \u00b7 ');
  return parts.length > 1 ? parts.map((p) => `\u2068${p}\u2069`).join(' \u00b7 ') : parts[0];
}

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'value' || k === 'checked' || k === 'disabled') el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...children.flat(3).filter((c) => c != null && c !== false).map((c) => (typeof c === 'string' && tag !== 'pre' ? own(c) : c)));
  return el;
}

const ICONS = {
  play: 'M7 4.5v15l12-7.5z', graphics: 'M3 5h18v11H3zM9 20h6M12 16v4', nvidia: 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4',
  performance: 'M4 17a8 8 0 1 1 16 0M12 17l4-6', mods: 'M4 4h7v7H4zM4 13h7v7H4zM13 13h7v7h-7zM16.5 4v7M13 7.5h7', bench: 'M5 20V10M12 20V4M19 20v-7', saves: 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6',
  storage: 'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3', versions: 'M12 3l9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5',
  diag: 'M3 12h4l3-8 4 16 3-8h4', news: 'M4 5h13v14H6a2 2 0 0 1-2-2zM17 9h3v8a2 2 0 0 1-2 2M7 9h7M7 13h7M7 16h4', settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
  discord: 'M4 5h16v11H11l-5 4v-4H4zM9 10.5h.01M12 10.5h.01M15 10.5h.01',
  display: 'M3 4h18v12H3zM8 20h8M12 16v4M7 8h4M7 11h7', controls: 'M7 8h10a5 5 0 0 1 5 5c0 3-1 5-3 5s-2.5-3-4-3H9c-1.500 0-2 3-4 3s-3-2-3-5a5 5 0 0 1 5-5zM7 11v3M5.500 12.500h3M16 11.500h.01M18 13.500h.01', overlay: 'M3 5h18v14H3zM6 8h6v4H6zM15 16v-3M17.500 16v-6M12.500 16v-1',
  options: 'M4 6h16M4 12h16M4 18h16M8 4v4M15 10v4M10 16v4', presets: 'M6 3h12v18l-6-4-6 4zM9 8h6M9 11h6', achievements: 'M8 4h8v5a4 4 0 0 1-8 0zM8 5H4v2a4 4 0 0 0 4 4M16 5h4v2a4 4 0 0 1-4 4M12 13v4M8 20h8M9 20l1-3h4l1 3', pc: 'M4 4h10v16H4zM7 8h4M7 11h4M9 16.500h.01M17 8h4v9h-4M17 20h4', ok: 'M4 12.5l5 5L20 6.5', info: 'M12 11v6M12 7h.01M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0', warn: 'M12 4l9 16H3zM12 10v5M12 17.5h.01', block: 'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M8 8l8 8M16 8l-8 8', no: 'M6 12h12',
};
function icon(name) {
  const NS = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(NS, 'path');
  path.setAttribute('d', ICONS[name]);
  svg.append(path);
  return svg;
}

const btn = (text, onclick, cls = '', more = {}) => h('button', { type: 'button', class: `btn ${cls}`, onclick, ...more }, text);
const panel = (title, sub, ...rest) => h('section', { class: 'panel' }, title && h('h2', null, title), sub && h('p', { class: 'sub' }, sub), rest);
const head = (key, ...actions) => h('div', { class: 'head' }, h('div', null, h('h1', null, say(`nav_${key}`)), has(`${key}_sub`) && h('p', null, say(`${key}_sub`))), actions.length ? h('div', { class: 'row-flex' }, actions) : null);

function toast(text, bad) {
  const el = h('div', { class: `toast ${bad ? 'bad' : ''}` }, text);
  $('toasts').append(el);
  setTimeout(() => el.remove(), bad ? 9000 : 3200);
}

/** A question in the window's own dialog. Resolves to true/false, or with `input` to the text/null. */
function dialog(text, { input, yes = say('ok'), no = say('cancel'), danger } = {}) {
  return new Promise((resolve) => {
    const before = document.activeElement;
    const field = input != null ? h('input', { type: 'text', value: input, maxlength: 48, 'aria-label': text }) : null;
    const end = (answer) => {
      $('modal').hidden = true;
      $('modal').replaceChildren();
      document.removeEventListener('keydown', keys);
      before?.focus?.();
      resolve(answer);
    };
    const go = () => end(field ? field.value.trim() : true);
    const stop = () => end(field ? null : false);
    const keys = (e) => {
      if (e.key === 'Escape') stop();
      if (e.key === 'Enter' && field) go();
    };
    const first = btn(no, stop);
    $('modal').replaceChildren(h('div', { class: 'dialog', role: 'dialog', 'aria-modal': 'true', 'aria-label': text }, h('p', null, text), field, h('div', { class: 'row-flex' }, first, btn(yes, go, danger ? 'danger' : 'primary'))));
    $('modal').hidden = false;
    document.addEventListener('keydown', keys);
    (field || first).focus();
  });
}
async function ask(text, options) {
  return dialog(text, options);
}

const call = (name, args) => T.core.invoke(name, args);
/** Runs a command; its error is shown. Undefined when it failed. */
async function attempt(name, args) {
  try {
    return (await call(name, args)) ?? null;
  } catch (e) {
    toast(errorText(e), true);
    return undefined;
  }
}

// ---- state ----

const cfg = () => S.boot.config;
async function reload(again = false) {
  const b = await attempt('boot', { again });
  if (b) S.boot = b;
  S.view = null;
  applyLanguage(b?.config.lang || S.boot?.windows_lang || 'en');
  return b;
}
async function refreshChecks() {
  S.checks = (await attempt('get_checks')) || [];
}
async function save(change) {
  change(cfg());
  const kept = await attempt('save_config', { config: cfg() });
  if (kept) S.boot.config = kept;
}
/** Saves and draws again what depends on it. */
async function saveAndReload(change) {
  await save(change);
  await reload();
  draw();
}

// ---- the options ----

/** `withDefault` null: no "as in the game" entry. */
function choice(current, values, label, onpick, withDefault = say('as_game')) {
  const all = [...(withDefault === null ? [] : [['', withDefault]]), ...values.map((v) => [v, label(v)])];
  if (all.length <= 5) {
    const seg = h('div', { class: 'seg', role: 'group' });
    seg.append(...all.map(([v, text]) => h('button', {
      type: 'button', class: v === '' ? 'def' : '', 'aria-pressed': String(v === (current || '')),
      onclick: (e) => {
        for (const b of seg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
        onpick(v);
      },
    }, text)));
    return seg;
  }
  return h('select', { onchange: (e) => onpick(e.target.value) }, all.map(([v, text]) => h('option', { value: v, selected: v === (current || '') }, text)));
}

function optionRow(name, hint, control, isSet) {
  const label = h('div', null, h('div', { class: 'name' }, name), hint && h('div', { class: 'hint' }, hint));
  control.setAttribute('aria-label', name);
  return h('div', { class: `opt ${isSet ? 'set' : ''}` }, label, control);
}

/** What a frame generation count gives on this card ('': what it says), as `options::generation` puts it. */
function generatorChoice() {
  return cfg().options.frame_generator || S.boot.in_game.values.frame_generator || 'auto';
}
function betaValues(key, values, runtime) {
  if (key === 'upscaler_mode' && !supportsPro()) return values.filter(v=>v!=='70%');
  if (key === 'upscaler' || key === 'frame_generator') {
    const intel = key === 'upscaler' ? runtime.xess_sr : runtime.xess_fg;
    return values.filter(v => (v !== 'xess' || intel) && (v !== 'fsr' || runtime.fsr_runtime));
  }
  return values;
}
const fgNote = (v) => ['xess', 'fsr'].includes(generatorChoice()) ?
  (['off', '2x'].includes(v) ? '' : 'stays_2x') : S.boot.options.find((o) => o.key === 'frame_generation')?.notes?.[v] || '';

/** A value as shown; an output size with its shape ("3440x1440 · 21:9"), a frame generation count with what it gives. */
function optionValue(key) {
  return (v) => {
    if (key === 'frame_generator' && v === 'dlss') return 'DLSS Streamline';
    if (key === 'frame_generator' && v === 'fsr') return 'AMD FSR';
    if (v === 'default') return say('v_default');
    if (key === 'resolution' && S.boot.screen.sizes[v]) return `${v} · ${S.boot.screen.sizes[v]}`;
    if (key === 'frame_generation' && fgNote(v)) return `${value(v)} · ${say(`fgn_${fgNote(v)}`)}`;
    return value(v);
  };
}

/** What generates the frames on this card, and up to what count. */
function fgHint() {
  if (generatorChoice() === 'xess') return say('fg_xess');
  if (generatorChoice() === 'fsr') return say('fg_fsr_selected');
  const b = S.boot;
  const f = b.pc.features;
  if (f.frame_generation >= 6) return say('fg_rtx50');
  if (f.frame_generation_why === 'hags') return say('fg_hags');
  if (b.mfg_unlocker?.there) return [f.frame_generation >= 2 && say('fg_rtx40_own'), say('fg_unlocked')].filter(Boolean).join(' ');
  return say(f.frame_generation >= 2 ? 'fg_rtx40' : 'fg_fsr');
}

/** What a row's words say of this card in particular. */
function cardHint(key) {
  if (key === 'frame_generation') return fgHint();
  if (key === 'neural_rendering' && S.boot.pc.features.neural_rendering === 'driver') return say('nr_driver');
  return '';
}

/** What the game's own file holds for a row left "as in the game": what the next start uses. */
function inGame(key) {
  const g = S.boot.in_game;
  const v = g.values[key];
  return v == null ? '' : say(g.profile.includes(key) ? 'in_game_profile' : 'in_game_now', optionValue(key)(v));
}

/** Why a row cannot do its work with what is set now, by the engine's own rules (null: it can). */
function blocked(key) {
  const b = S.boot;
  const upscaler = cfg().options.upscaler || b.in_game.values.upscaler || 'default';
  const missing = b.nvidia_files?.missing || [];
  if (key === 'rr_raw' && (cfg().options.ray_reconstruction || b.in_game.values.ray_reconstruction) !== 'on') return 'why_raw_rr';
  if (key === 'ray_reconstruction' || key === 'rr_raw') {
    if (!['dlss', 'default'].includes(upscaler)) return 'why_rr_upscaler';
    if (['dlss/nvngx_dlss.dll', 'dlss/nvngx_dlssd.dll'].some((f) => missing.includes(f))) return 'why_rr_files';
  }
  if (key === 'neural_rendering' || key === 'neural_rendering_scale') {
    if (upscaler === 'off') return 'why_nr_upscaler';
    if (!b.neural_model) return 'why_nr_model';
  }
  if (key === 'frame_generation') {
    if (upscaler === 'off') return 'why_fg_upscaler';
    // Where FSR generates (no NVIDIA generation here), its runtime comes with the engine.
    if (fgNote('2x') === 'fsr' && b.chosen && !b.fsr_runtime) return 'why_fg_fsr_files';
  }
  return null;
}

/** The Ultrawide row's words: the screen, and what the choice `pick` does at the next start. */
function ultrawideHint(pick) {
  const s = S.boot.screen;
  const parts = [s.aspect ? say('uw_screen', `${s.width} × ${s.height}`, s.aspect) : say('uw_no_screen'), say('uw_supported')];
  const will = s.will[pick];
  if (will === 'shape') parts.push(say('uw_shape', optionValue('resolution')(s.size)));
  else if (will === 'wide') parts.push(say('uw_will_on'));
  else if (pick === 'auto' && s.aspect) parts.push(say(s.wide ? 'uw_auto_picked' : 'uw_auto_flat'));
  else parts.push(say('uw_will_off'));
  return parts.join(' ');
}

/** Rows whose choice changes what other rows of the window say. */
const REDRAWS = ['resolution', 'upscaler', 'neural_rendering', 'frame_generator', 'ray_reconstruction'];

/** A row that is on but will not do all it says is marked; its words say why. */
function markBlocked(row, key) {
  row.querySelector('.name .tag')?.remove();
  const of = key === 'neural_rendering_scale' ? 'neural_rendering' : key;
  const now = cfg().options[of] || S.boot.in_game.values[of];
  const on = key === 'frame_generation' ? !!now && !['off', 'default'].includes(now) : now === 'on';
  if (!on) return;
  let tag = blocked(key) ? 'why_tag' : '';
  if (!tag && key === 'frame_generation' && fgNote(now) === 'stays_2x') tag = 'fg_tag_2x';
  if (!tag && of === 'neural_rendering' && S.boot.pc.features.neural_rendering === 'driver') tag = 'nr_tag_driver';
  if (tag) row.querySelector('.name').append(' ', h('span', { class: 'tag warn' }, say(tag)));
}

function gameOption(o) {
  const set = o.key in cfg().options;
  const wide = o.key === 'ultrawide';
  // The ultrawide row always shows a value: the game's when nothing is chosen here.
  const current = wide ? cfg().options[o.key] || S.boot.in_game.values[o.key] : cfg().options[o.key];
  const hintText = () => {
    if (current && !betaValues(o.key, o.values, S.boot).includes(current) && ['xess', 'fsr'].includes(current)) {
      return say('why_runtime_missing', value(current));
    }
    const why = blocked(o.key);
    const words = [wide ? ultrawideHint(cfg().options[o.key] || S.boot.in_game.values[o.key]) : has(`h_${o.key}`) && say(`h_${o.key}`), cardHint(o.key), !wide && !(o.key in cfg().options) && inGame(o.key), why && say(why)];
    return words.filter(Boolean).join(' ');
  };
  const row = optionRow(say(`o_${o.key}`), hintText() || null, choice(current, betaValues(o.key, o.values, S.boot), optionValue(o.key), async (v) => {
    row.classList.toggle('set', v !== '');
    await save((c) => {
      if (v) c.options[o.key] = v;
      else delete c.options[o.key];
    });
    if (REDRAWS.includes(o.key)) {
      await reload();
      draw();
      return;
    }
    const text = hintText();
    let hint = row.querySelector('.hint');
    if (!hint && text) row.firstChild.append(hint = h('div', { class: 'hint' }));
    if (hint) hint.textContent = text;
    markBlocked(row, o.key);
  }, wide ? null : say('as_game')), set);
  markBlocked(row, o.key);
  return row;
}

/** `more`: rows of the launcher's own put after a group's game menu rows ({group: () => rows}). */
function optionPanels(page, more = {}) {
  const groups = new Map();
  for (const o of S.boot.options.filter((o) => o.page === page)) {
    if (!groups.has(o.group)) groups.set(o.group, []);
    groups.get(o.group).push(o);
  }
  return [...groups].map(([g, rows]) => panel(say(`g_${g}`), null, rows.map(gameOption), more[g]?.()));
}

function resetButton(page) {
  return btn(say('reset_page'), () => saveAndReload((c) => {
    for (const o of S.boot.options.filter((o) => o.page === page)) delete c.options[o.key];
    if (page === 'graphics') {
      c.picture = '';
      if (S.boot.fsr4xyz_available) c.fsr4xyz_enabled = false;
    }
  }), 'quiet');
}

const toggle = (key, name, sub) => optionRow(say(name), sub && say(sub), h('input', { type: 'checkbox', class: 'switch', checked: cfg()[key], onchange: (e) => save((c) => { c[key] = e.target.checked; }) }));

// ---- pages ----

const PAGES = {};

const working = () => ['preparing', 'running'].includes(S.engine.state) || S.boot.running === 'suspect';
/** The game itself is open. Before that its shaders are made, and the launcher's song may go on. */
const gameOpen = () => S.engine.state === 'running' || (S.engine.state !== 'preparing' && S.boot.running === 'suspect');

function eta(s) {
  if (s == null) return '';
  return say('eta', s >= 90 ? say('minutes', Math.round(s / 60)) : say('seconds', s));
}

/** Without the driver's profile an NVIDIA card may be lost in the middle of a game: offered before the
 * first start of this run, and the game starts whatever the answer is. */
async function offerProfile() {
  if (S.profileOffered || S.checks.find((c) => c.code === 'driver_profile')?.level !== 'warn') return;
  S.profileOffered = true;
  if (!(await ask(say('driver_profile_q'), { yes: say('driver_profile_do'), no: say('driver_profile_skip') }))) return;
  if ((await attempt('driver_profile')) !== undefined) toast(say('driver_profile_done'));
  await refreshChecks();
}

async function doPlay(safe, quick = false, clean = false) {
  if (!quick) S.quick = null;
  await offerProfile();
  S.engine = { state: 'preparing', stage: '' };
  draw();
  if ((await attempt('play', { safe, clean })) === undefined) {
    S.engine = { state: 'idle' };
    draw();
  }
}

/** The last settings the engine played well with; the former ones are kept beside them. */
async function backToStable() {
  if (!(await ask(say(toml() ? 'stable_q_later' : 'stable_q', when(S.boot.stable)), { yes: say('stable_go') }))) return;
  if ((await attempt('stable_restore')) === undefined) return;
  await reload();
  toast(say('stable_done'));
  draw();
}

async function chooseGame() {
  const path = await T.dialog.open({ directory: true });
  if (path && (await attempt('set_game', { path })) !== undefined) {
    await reload();
    await refreshChecks();
    draw();
  }
}

function playButton() {
  const b = S.boot;
  const e = S.engine;
  const blocked = S.checks.some((c) => c.level === 'block');
  if (e.state === 'preparing') {
    const pct = e.total ? (100 * e.done) / e.total : 0;
    return [h('button', { class: 'play', disabled: true }, h('i', { class: 'fill', style: `width:${pct}%` }), h('span', null, say('preparing'))),
      h('div', { class: 'progress' },
        h('div', { class: 'spread note num' }, h('span', null, `${say(`stage_${e.stage || ''}`)}${e.total ? `: ${num(e.done)} / ${num(e.total)}` : e.done ? `: ${num(e.done)}` : ''}`), h('span', null, eta(e.eta_s))),
        h('div', { class: 'spread' }, h('div', { class: 'meter', style: 'flex:1' }, h('i', { style: `width:${pct}%` })), btn(say('cancel'), () => attempt('cancel_prepare'), 'quiet')))];
  }
  if (working()) return [h('button', { class: 'play', disabled: true }, h('span', null, say('playing')))];
  if (S.down) return [h('button', {class:'play',disabled:true},h('span',null,say('v_getting'))),downPanel()];
  if (!b.chosen && (b.updates_configured || b.engine_online)) {
    const retry = S.updateError || releases.pending || (S.update && !recommended()) || !compatibleRelease(recommended());
    const redirect = retry && !b.engine_online;
    return [h('button',{class:'play',disabled:releaseBusy(), 'data-vs-get':'true',
      onclick:redirect ? ()=>go('versions') : getEngine},h('span',null,
        say(releases.checking ? 'v_checking' : redirect ? 'go_versions' : 'v_get')))];
  }
  if (!b.game_ok) return [h('button', { class: 'play', onclick: chooseGame }, h('span', null, say('choose_game')))];
  if (!b.chosen) return [h('button', { class: 'play', onclick: () => go('versions') }, h('span', null, say('go_versions')))];
  return [h('button', { class: 'play', disabled: blocked, onclick: () => doPlay(false) }, icon('play'), h('span', null, say('play')))];
}

function playText() {
  const b = S.boot;
  if (S.engine.state === 'preparing') return say(toml() ? 'play_build' : 'play_first');
  if (working()) return say('play_running');
  if (S.down) return say('downloading', S.down.what);
  if (!b.chosen && (b.updates_configured || b.engine_online)) {
    const release = recommended() || b.engine_online;
    return release ? say('play_get_engine', releaseSizeText(release)) : say('play_no_engine');
  }
  if (!b.game_ok) return say('play_no_game');
  if (!b.chosen) return b.engine_online ? say('play_get_engine', bytes(b.engine_online.size)) : say('play_no_engine');
  if (S.checks.some((c) => c.level === 'block')) return say('play_blocked');
  return b.prepared ? say('play_ready') : say('play_first');
}

/** Two starts out of the ordinary, for that run alone. */
function onceButtons() {
  const disabled = working() || !S.boot.chosen || !S.boot.game_ok || S.checks.some((c) => c.level === 'block');
  return h('div', { class: 'row-flex', style: 'margin-top:16px' }, btn(say('clean_do'), () => doPlay(false, false, true), 'quiet', { disabled, title: say('clean_sub') }), btn(say('play_safe'), () => doPlay(true), 'quiet', { disabled, title: say('play_safe_t') }));
}

function checkLine(c) {
  let key = `c_${c.code}`;
  if (c.level === 'ok' && has(`${key}_ok`)) key += '_ok';
  if (c.level === 'warn' && has(`${key}_low`)) key += '_low';
  return h('li', { class: `${c.level}-c` }, icon(c.level), h('span', null, say(key, c.value)));
}

function fact(list, name, text) {
  if (text) list.push(h('dt', null, name), h('dd', null, text));
}

function pcPanel() {
  const { pc } = S.boot;
  const c = pc.card;
  const rows = [];
  if (c) {
    fact(rows, say('pc_arch'), c.arch_name);
    fact(rows, say('pc_class'), `${S.boot.effective_tier}${S.boot.effective_tier === 24 ? '+' : ''} GB`);
    fact(rows, say('pc_driver'), c.driver);
  }
  fact(rows, say('pc_screen'), pc.width ? `${pc.width} × ${pc.height}, ${pc.refresh} Hz` : '');
  fact(rows, say('pc_cpu'), [pc.cpu?.replace(/\s+\d+-Core Processor\s*$/i, ''), pc.cores && say('pc_cores', pc.cores, pc.threads)].filter(Boolean).join(' · '));
  fact(rows, say('pc_ram'), pc.ram_mb ? say('pc_free', gb(pc.ram_mb), gb(pc.free_ram_mb)) : '');
  return panel(c ? c.name.replace('NVIDIA ', '') : say('your_pc'), null,
    c && h('div', { style: 'margin:10px 0 16px' },
      h('div', { class: 'meter', role: 'img', 'aria-label': say('pc_budget', gb(c.budget_mb), gb(c.vram_mb)) }, h('i', { style: `width:${Math.min(100, (100 * c.budget_mb) / (c.vram_mb || 1))}%` })),
      h('p', { class: 'note num', style: 'margin-top:6px' }, say('pc_budget', gb(c.budget_mb), gb(c.vram_mb)))),
    h('dl', { class: 'facts' }, rows), pc.hybrid && h('p', { class: 'note', style: 'margin-top:12px' }, say('pc_hybrid')));
}

const stat = (name, text) => h('div', { class: 'stat' }, h('b', null, text), h('span', null, name));
const realFps = (s) => s.stats?.avg_fps ?? s.summary.real_fps;

function lastPanel(s) {
  if (!s) return panel(say('last_session'), say('no_session_yet'));
  const p = panel(say('last_session'), `${when(s.id)} · ${say(`end_${s.outcome}`)}`, h('div', { class: 'stats' },
    stat(say('m_real_fps'), num(realFps(s), 1)), stat(say('m_low1'), num(s.stats?.low1_fps, 1)), stat(say('m_p95_ms'), s.stats ? `${num(s.stats.p95_ms, 1)} ms` : '-'),
    stat(say('m_vram'), s.summary.vram_peak_mb ? `${gb(s.summary.vram_peak_mb)} GB` : '-')));
  p.append(h('div', { style: 'margin-top:14px' }, btn(say('nav_diag'), () => { S.open = s.id; go('diag'); })));
  return p;
}

PAGES.play = async () => {
  const b = S.boot;
  if (!b.chosen) await runtimeBytes(recommended() || b.engine_online);
  const sessions = (await attempt('session_list')) || [];
  S.latestSession = sessions[0];
  const bad = b.last_bad && !working() && b.game_ok && b.chosen;
  return [
    vsHome(b,sessions[0]),
    h('div',{class:'vs-warnings'},
    h('div',{id:'vs-update'},updateNotice()),
    S.quick && h('div', { class: `callout ${S.quick === 'prepare_first' ? '' : 'bad'}`, style: 'margin-top:16px' }, h('span', null, S.quick === 'prepare_first' ? say('quick_prepare') : say('quick_failed', errorText(S.quick)))),
    bad && h('div', { class: 'callout bad', style: 'margin-top:16px' }, h('span', null, say('play_safe_why', say(`end_${b.last_bad.outcome}`).toLowerCase())), h('div', { class: 'row-flex', style: 'flex-shrink:0' }, b.stable && btn(say('stable_go'), backToStable, 'quiet'), btn(say('play_safe'), () => doPlay(true))))),
    h('div',{id:'vs-info',hidden:true},h('div',{class:'vs-info-inner'},
      h('button',{type:'button',class:'vs-back','aria-label':say('close'),onclick:()=>vsToggleInfo(false)},'×'),
      h('div', { class: 'cols dashboard' },
      h('section', { class: 'panel' }, h('h2', null, say('before_play')), h('ul', { class: 'checks' }, S.checks.map(checkLine)),
        b.chosen && b.game_ok && !b.prepared && !working() && h('div', { style: 'margin-top:16px' }, btn(say('prepare_now'), async () => {
          S.engine = { state: 'preparing', stage: '' };
          draw();
          if ((await attempt('prepare')) === undefined) S.engine = { state: 'idle' };
        })), onceButtons()),
      pcPanel(), lastPanel(sessions[0]))))
,
  ];
};

function fsrProviderPanel() {
  const available = S.boot.fsr4xyz_available === true;
  const active = available && cfg().fsr4xyz_enabled === true;
  const heading = 'vf-heading', help = 'vf-help', missing = 'vf-missing';
  const select = async (enabled) => {
    if (!available || active === enabled) return;
    const buttons = Array.from(group.children);
    buttons.forEach(button => { button.disabled = true; });
    try {
      await saveAndReload(c => { c.fsr4xyz_enabled = enabled; });
      if (S.page === 'graphics' && document.activeElement === document.body) {
        $('vf-options')?.querySelector('[aria-pressed="true"]')?.focus({ preventScroll: true });
      }
    } finally {
      buttons.forEach(button => { button.disabled = false; });
    }
  };
  const group = h('div', {
    class: 'seg', id: 'vf-options', role: 'group', 'aria-labelledby': heading,
    'aria-describedby': available ? help : help + ' ' + missing
  },
    h('button', { type: 'button', id: 'vf-official', 'aria-pressed': String(!active), onclick: () => select(false) },
      say('vf_official')),
    h('button', { type: 'button', id: 'vf-int8', 'aria-pressed': String(active), disabled: !available,
      onclick: () => select(true) }, h('bdi', { dir: 'ltr' }, 'FSR 4 INT8'), ' \u00b7 ', say('vf_experimental')));
  return h('section', { class: 'panel vf-provider', 'aria-labelledby': heading },
    h('div', { class: 'opt' },
      h('div', null, h('h2', { id: heading }, say('vf_provider')),
        h('p', { class: 'hint', id: help }, say('vf_help')),
        !available && h('p', { class: 'note warn-c', id: missing }, say('vf_missing'))),
      group));
}

function optiScalerPanel() {
  const state = S.boot.optiscaler;
  if (!state) return null;
  const labels = { auto: say('v_auto'), dlss: 'DLSS', xess: 'XeSS', ffx: 'FidelityFX', fsr21: 'FSR 2.1', fsr22: 'FSR 2.2' };
  const select = choice(state.current, Object.keys(labels), v => labels[v], async next => {
    if (next !== state.current && !working() && await ask(say('opti_confirm', labels[next]), { yes: say('apply') })) {
      await attempt('set_optiscaler', { tag: state.tag, current: state.current, next });
      await reload();
    }
    draw();
  }, null);
  select.disabled = working() || !!S.boot.busy || !!S.boot.running;
  return panel('OptiScaler · DX12', say('opti_help'), optionRow(say('opti_choice'), 'OptiScaler.ini', select));
}

PAGES.graphics = async () => {
  const b = S.boot;
  const s = b.suggestion;
  const cards = ['', ...b.pictures].filter(p=>p!=='ps5-pro'||canPro()).map((p) => h('button', {
    type: 'button', class: 'card', 'aria-pressed': String(p === cfg().picture),
    onclick: async (e) => {
      for (const c of e.currentTarget.parentNode.children) c.setAttribute('aria-pressed', String(c === e.currentTarget));
      // The rows a profile sets say so: drawn again with it.
      await saveAndReload((c) => { setPicture(c,p); });
    },
  }, h('b', null, say(`p_${p}`)), h('span', null, say(`pd_${p}`))));
  const filePicture = b.in_game.values.picture_mode;
  const list = [say(`p_${s.picture}`), ...s.options.map(([k, v]) => `${say(`o_${k}`)}: ${value(v)}`)].join(', ');
  return [head('graphics', resetButton('graphics')), h('div', { class: 'stack' },
    b.pc.card && h('section', { class: 'panel spread' }, h('div', null, h('h2', null, say('suggested', s.tier)), h('p', { class: 'sub' }, list), h('p', { class: 'note', style: 'margin-top:4px' }, say('suggested_sub'))),
      btn(say('apply'), async () => {
        await saveAndReload((c) => {
          c.picture = s.picture;
          for (const [k, v] of s.options) c.options[k] = v;
        });
        toast(say('applied'));
      }, 'primary')),
    fsrProviderPanel(),
    optiScalerPanel(),
    panel(say('profile'), say('profile_sub'), h('div', { class: 'cards' }, cards),
      !cfg().picture && filePicture && h('p', { class: 'note', style: 'margin-top:10px' }, say('in_game_now', say(`p_${filePicture}`)))), optionPanels('graphics'))];
};

async function addFiles(directory) {
  const path = await T.dialog.open(directory ? { directory: true } : { filters: [{ name: 'ZIP', extensions: ['zip'] }] });
  const now = path && (await attempt('nvidia_files_add', { path }));
  if (now) {
    toast(now.missing.length ? say('files_state', now.present, now.total) : say('done'), now.missing.length > 0);
    await reload();
    draw();
  }
}

/** What the card can do, and what it still lacks for it. */
function capsPanel() {
  const b = S.boot;
  const f = b.pc.features;
  const n = b.nvidia_files;
  const files = n && n.present === n.total;
  // `ready`: the files it needs are there; `need` says which when they are not.
  const cap = (key, works, why, ready = files, need = 'cap_files') => h('div', { class: `cap ${works ? (ready ? 'yes' : 'part') : ''}` }, icon(works ? (ready ? 'ok' : 'warn') : 'no'), h('div', null, h('b', null, say(`cap_${key}`)), h('span', null, works ? say(ready ? 'cap_yes' : need) : why)));
  // NVIDIA's own generation, else FSR's at 2x (every RTX card); more than NVIDIA's limits only through the player's MFG Unlocker.
  const native = f.frame_generation >= 2;
  const hags = f.frame_generation_why === 'hags';
  const unlocked = b.mfg_unlocker?.there && f.dlss && !hags;
  return panel(say('caps'), b.pc.card?.name, h('div', { class: 'caps' },
    cap('dlss', f.dlss, say('cap_no')), cap('dlaa', f.dlaa, say('cap_no')), cap('ray_reconstruction', f.ray_reconstruction, say('cap_no')), cap('reflex', f.reflex, say('cap_no')),
    cap('fg', f.dlss, say('cap_no'), native && files, native ? 'cap_files' : hags ? 'cap_fg_hags' : 'cap_fg_fsr'),
    cap('mfg', f.frame_generation >= 3 || unlocked, hags ? say('cap_hags') : say('cap_mfg_why'), f.frame_generation >= 3 && files, f.frame_generation >= 3 ? 'cap_files' : 'cap_mfg_unlocker'),
    cap('dlss5', !!f.neural_rendering, say('cap_no'), b.neural_model && f.neural_rendering === 'native', b.neural_model ? 'cap_nr_driver' : 'cap_nr_model')));
}

/** NVIDIA's files, which the player brings. */
function filesPanel() {
  const b = S.boot;
  const n = b.nvidia_files;
  const files = n && n.present === n.total;
  // Named only when some are there: with none, the steps of `files_sub` say what to do.
  const partial = n && n.present > 0 && n.missing.length > 0;
  return b.pc.features.dlss && panel(say('files'), say('files_sub'), n && h('p', { class: files ? 'good' : '', style: 'margin-bottom:12px' }, say('files_state', n.present, n.total)),
    partial && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('files_missing', n.missing.map((m) => m.split('/').pop()).join(', '))),
    !files && !b.chosen && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('files_need_engine')),
    // NVIDIA's release page opens in the player's browser; the launcher downloads nothing (`link`).
    !files && h('div', { class: 'row-flex' }, !b.chosen && btn(say('go_versions'), () => go('versions'), 'primary'), btn(say('files_sdk_page'), () => attempt('open_link', { which: 'streamline' })),
      btn(say('files_zip'), () => addFiles(false), b.chosen ? 'primary' : '', { disabled: !b.chosen }), btn(say('files_folder'), () => addFiles(true), '', { disabled: !b.chosen })));
}

/** Where Intel's files go: the launcher sets no SUSPECT_XESS_PATH, so the engine looks in `xess\` beside its program. */
function xessPanel() {
  const b = S.boot;
  return panel(say('v_xess'), say('xess_note'), b.chosen && h('p', { class: 'path', style: 'margin-bottom:12px' }, `${b.home}\\versions\\${b.chosen}\\xess`),
    b.chosen && btn(say('open_folder'), () => attempt('open_folder', { which: 'versions' }), 'quiet'));
}

PAGES.nvidia = async () => {
  const unlocker = await attempt('mfg_state');
  return [head('nvidia', resetButton('nvidia')), h('div', { class: 'stack' }, capsPanel(), filesPanel(), optionPanels('nvidia', { fg: () => unlockerRow(unlocker) }), driverPanel(), xessPanel())];
};

function vramPanel() {
  const v = cfg().vram;
  const set = (change) => save((c) => change(c.vram));
  const number = (key) => optionRow(say(`vram_${key}`), null, h('input', { type: 'number', min: 0, step: 1, value: v[key], onchange: (e) => set((x) => { x[key] = Math.max(0, Math.round(Number(e.target.value) || 0)); }) }));
  const seg = h('div', { class: 'seg', style: 'margin-bottom:12px' }, ['auto', 'engine', 'custom'].map((p) => h('button', { type: 'button', 'aria-pressed': String(v.profile === p), onclick: () => saveAndReload((c) => { c.vram.profile = p; }) }, say(`vram_${p}`))));
  return panel(say('vram'), say('vram_sub'), seg, h('p', null, say(`vram_${v.profile}_d`)), h('p', { class: 'note', style: 'margin-top:6px' }, say('vram_effective', S.boot.effective_tier)),
    v.profile === 'custom' && h('div', { style: 'margin-top:10px' }, optionRow(say('vram_guard'), null, h('input', { type: 'checkbox', class: 'switch', checked: v.guard, onchange: (e) => set((x) => { x.guard = e.target.checked; }) })),
      ['target_pct', 'kept_mips_mb', 'stream_budget_mb', 'card_budget_mb', 'inflate_cache_mb'].map(number)));
}

PAGES.performance = async () => {
  const aim = { fps: 'on', stutter: '', vram: '', startup: '', stability: 'warn' };
  return [head('performance', resetButton('performance')), h('div', { class: 'stack' }, optionPanels('performance'), vramPanel(), profilePanel(),
    panel(say('exp'), say('exp_sub'), S.boot.experiments.map((x) => {
      const control = choice(cfg().experiments[x.key], x.values, (v) => (has(`ev_${v}`) ? say(`ev_${v}`) : `${v} ms`), async (v) => {
        row.classList.toggle('set', v !== '');
        await save((c) => {
          if (v) c.experiments[x.key] = v;
          else delete c.experiments[x.key];
        });
      }, say('exp_off'));
      const row = optionRow(say(`x_${x.key}`), say(`xd_${x.key}`), control, x.key in cfg().experiments);
      row.querySelector('.name').append(' ', h('span', { class: `tag ${aim[x.aim]}` }, say(`aim_${x.aim}`)));
      if (x.since) row.querySelector('.name').append(' ', h('span', { class: 'tag' }, say('exp_since', x.since)));
      return row;
    })))];
};

// ---- benchmarks ----

// Whether engine version `v` (1.0.1, 1.0.0-beta.2) is `since` or later; a pre-release comes before its release.
function versionAtLeast(v, since) {
  if (v === since) return true;
  const [core, pre] = String(v || '').split('-');
  const a = core.split('.').map((n) => Number(n) || 0), b = since.split('.').map((n) => Number(n) || 0);
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  return !pre;
}

// ---- the performance profiles (`engine::PROFILES`) ----

// Every switch any profile sets.
const profileKeys = () => [...new Set(S.boot.profiles.flatMap((p) => Object.keys(p.set)))];
// The profile the player's experiments make ("current" with none of them); null for another mix.
function profileNow() {
  const ex = cfg().experiments, keys = profileKeys();
  return S.boot.profiles.find((p) => keys.every((k) => (ex[k] || '') === (p.set[k] || '')))?.key ?? null;
}
// The first engine version that reads all of a profile's switches ('' for every one).
const profileSince = (p) => Object.keys(p.set).map((k) => S.boot.experiments.find((e) => e.key === k)?.since || '').reduce((m, s) => (s && (!m || versionAtLeast(s, m)) ? s : m), '');
const chosenVersion = () => S.boot.engines.find((e) => e.tag === S.boot.chosen)?.version;
// A benchmark side: its profile's switches, and the others empty, so that one the player chose is not in that run.
const profileSide = (p) => Object.fromEntries(profileKeys().map((k) => [k, p.set[k] || '']));
const translates = (p) => 'SUSPECT_SHADER_PACK_101' in p.set;

function profilePanel() {
  const now = profileNow();
  const p = S.boot.profiles.find((x) => x.key === now);
  const since = p ? profileSince(p) : '';
  const pick = (key) => saveAndReload((c) => {
    for (const k of profileKeys()) delete c.experiments[k];
    Object.assign(c.experiments, S.boot.profiles.find((x) => x.key === key).set);
  });
  const seg = h('div', { class: 'seg', style: 'margin-bottom:12px' }, S.boot.profiles.map((x) => h('button', { type: 'button', class: x.key === 'current' ? 'def' : '', 'aria-pressed': String(now === x.key), onclick: () => pick(x.key) }, say(`pf_${x.key}`))));
  return panel(say('pf'), say('pf_sub'), seg, h('p', null, now ? say(`pfd_${now}`) : say('pf_custom')),
    p && Object.keys(p.set).length > 0 && h('p', { class: 'note', style: 'margin-top:6px' }, Object.entries(p.set).map(([k, v]) => `${k}=${v}`).join(' ')),
    p && translates(p) && h('p', { class: 'note', style: 'margin-top:6px' }, say('pf_prep')),
    since && !versionAtLeast(chosenVersion(), since) && h('p', { class: 'note', style: 'margin-top:6px;color:var(--warn)' }, say('pf_old', since)));
}

/** The comparison of an engine with suspect.toml: one of VIctory Suspect's own options by its variable, which takes
 * the option's own words, two engines, or any other variable of the engine. */
function benchFormToml() {
  // What F9 shows and the controllers do not change the measure.
  const rows = S.view.rows.filter((r) => r.variable && !['monitor', 'controller'].includes(r.group));
  const tags = S.boot.engines.map((e) => e.tag);
  const f = S.form?.later ? S.form : (S.form = { later: true, what: 'option', o: rows[0]?.id, a: '', b: '', name: '', x: '', xa: '', xb: '', ea: tags[0], eb: tags[1] || tags[0], order: 'abba', cache: 'warm', rounds: 1, skip_s: 60, length_s: 180, route: '' });
  const row = rows.find((r) => r.id === f.o);
  const again = (change) => { change(); draw(); };
  const seg = (key, values) => h('div', { class: 'seg' }, values.map(([v, text]) => h('button', { type: 'button', 'aria-pressed': String(f[key] === v), onclick: () => again(() => { f[key] = v; }) }, text)));
  const field = (label, control, wide) => h(control.className === 'seg' ? 'div' : 'label', { class: `field ${wide ? 'wide' : ''}` }, label, control);
  const text = (key, label, ph, wide) => h('label', { class: wide ? 'wide' : '' }, label, h('input', { type: 'text', value: f[key], maxlength: 120, placeholder: ph || '', oninput: (e) => { f[key] = e.target.value; } }));
  const number = (key, label, min, max) => field(say(label), h('input', { type: 'number', min, max, value: f[key], onchange: (e) => { f[key] = Math.min(max, Math.max(min, Number(e.target.value) || min)); } }));
  const pick = (key, label, values, redraw, wide) => field(label, h('select', { onchange: (e) => { f[key] = e.target.value; if (redraw) again(redraw); } }, values.map(([v, t]) => h('option', { value: v, selected: v === f[key] }, t))), wide);
  const words = row ? row.choices.map((w) => [w, wordOf(row, w)]) : [];
  if (row && !words.some(([w]) => w === f.a)) [f.a, f.b] = [row.default, row.choices.find((w) => w !== row.default)];
  const create = async () => {
    const A = { name: 'A', set: {}, engine: '' };
    const B = { name: 'B', set: {}, engine: '' };
    let title = '';
    if (f.what === 'option' && row) { A.set[row.variable] = f.a; B.set[row.variable] = f.b; title = `${optionName(row)}: ${wordOf(row, f.a)} / ${wordOf(row, f.b)}`; }
    if (f.what === 'engine') { A.engine = f.ea; B.engine = f.eb; title = `${f.ea} / ${f.eb}`; }
    if (f.what === 'variable') { const x = f.x.trim().toUpperCase(); A.set[x] = f.xa.trim(); B.set[x] = f.xb.trim(); title = x; }
    const plan = { name: f.name.trim() || title, route: f.route.trim(), variants: [A, B], order: f.order, cache: f.cache, skip_s: f.skip_s, length_s: f.length_s };
    if ((await attempt('bench_new', { plan, rounds: f.rounds })) !== undefined) { S.form = null; draw(); }
  };
  return panel(say('bench_new'), null, h('div', { class: 'form' }, field(say('bench_what'), seg('what', [['option', say('bench_w_option')], ['engine', say('bench_w_engine')], ['variable', say('bench_w_variable')]]), true),
    f.what === 'option' && [pick('o', say('bench_option'), rows.map((r) => [r.id, optionName(r)]), () => { f.a = ''; }, true), pick('a', 'A', words), pick('b', 'B', words)],
    f.what === 'engine' && [pick('ea', `${say('engine')} A`, tags.map((v) => [v, v])), pick('eb', `${say('engine')} B`, tags.map((v) => [v, v]))],
    f.what === 'variable' && [text('x', say('var_name'), 'SUSPECT_…', true), text('xa', 'A', say('bench_without')), text('xb', 'B', say('bench_without'))],
    field(say('bench_order'), seg('order', [['abba', 'ABBA'], ['ab', 'AB']])), field(say('bench_cache'), seg('cache', [['warm', say('bench_warm')], ['cold', say('bench_cold')]])),
    number('skip_s', 'bench_skip', 0, 600), number('length_s', 'bench_length', 30, 1800), number('rounds', 'bench_rounds', 1, 6), text('name', say('bench_name')), text('route', say('bench_route'), say('bench_route_ph'), true)),
  f.cache === 'cold' && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('bench_cold_note')), btn(say('bench_create'), create, 'primary'));
}

function benchForm() {
  const b = S.boot;
  const f = S.form && !S.form.later ? S.form : (S.form = { what: 'switch', x: b.experiments[0].key, v: b.experiments[0].values[0], pa: 'current', pb: 'shader_pack', order: 'abba', cache: 'warm', rounds: 1, skip_s: 60, length_s: 180, name: '', route: '' });
  const pa = b.profiles.find((p) => p.key === f.pa), pb = b.profiles.find((p) => p.key === f.pb);
  // The switches of a profile reach only an engine that reads them (the launcher leaves them out of an older one).
  const since = [pa, pb].filter(Boolean).map(profileSince).reduce((m, s) => (s && (!m || versionAtLeast(s, m)) ? s : m), '');
  const profileOld = f.what === 'profile' && since && !versionAtLeast(chosenVersion(), since);
  const profileSame = f.what === 'profile' && (!pa || !pb || pa === pb);
  const again = (change) => { change(f); draw(); };
  const seg = (key, values) => h('div', { class: 'seg' }, values.map(([v, text]) => h('button', { type: 'button', 'aria-pressed': String(f[key] === v), onclick: () => again(() => { f[key] = v; }) }, text)));
  const field = (label, control) => h(control.className === 'seg' ? 'div' : 'label', { class: 'field' }, say(label), control);
  const text = (key, ph, wide) => h('label', { class: wide ? 'wide' : '' }, say(`bench_${key}`), h('input', { type: 'text', value: f[key], maxlength: 120, placeholder: ph || '', oninput: (e) => { f[key] = e.target.value; } }));
  const number = (key, label, min, max) => field(label, h('input', { type: 'number', min, max, value: f[key], onchange: (e) => { f[key] = Math.min(max, Math.max(min, Number(e.target.value) || min)); } }));
  const select = (key, label, values) => field(label, h('select', { onchange: (e) => again(() => { f[key] = e.target.value; if (key === 'x') f.v = b.experiments.find((x) => x.key === f.x).values[0]; }) }, values.map(([v, t]) => h('option', { value: v, selected: v === f[key] }, t))));
  const x = b.experiments.find((e) => e.key === f.x);
  const tags = b.engines.map((e) => [e.tag, e.tag]);
  const create = async () => {
    const A = { name: 'A', set: {}, engine: '' };
    const B = { name: 'B', set: {}, engine: '' };
    let title = '';
    if (f.what === 'switch') { B.set[f.x] = f.v; title = say(`x_${f.x}`); }
    if (f.what === 'guard') { A.set.SUSPECT_NV_VRAM_GUARD = '0'; B.set.SUSPECT_NV_VRAM_GUARD = '1'; title = 'VRAM Guard'; }
    if (f.what === 'profile' && pa && pb) { A.set = profileSide(pa); B.set = profileSide(pb); title = `${say(`pf_${pa.key}`)} / ${say(`pf_${pb.key}`)}`; }
    if (f.what === 'engine') { A.engine = f.ea || tags[0]?.[0] || ''; B.engine = f.eb || tags[1]?.[0] || ''; title = `${A.engine} / ${B.engine}`; }
    const plan = { name: f.name.trim() || title, route: f.route.trim(), variants: [A, B], order: f.order, cache: f.cache, skip_s: f.skip_s, length_s: f.length_s };
    if ((await attempt('bench_new', { plan, rounds: f.rounds })) !== undefined) { S.form = null; draw(); }
  };
  return panel(say('bench_new'), null, h('div', { class: 'form' }, text('name'), field('bench_what', seg('what', [['switch', say('bench_w_switch')], ['profile', say('bench_w_profiles')], ['guard', say('bench_w_guard')], ['engine', say('bench_w_engine')]])),
    f.what === 'switch' && select('x', 'bench_w_switch', b.experiments.map((e) => [e.key, say(`x_${e.key}`)])), f.what === 'switch' && x.values.length > 1 && select('v', 'm_change', x.values.map((v) => [v, has(`ev_${v}`) ? say(`ev_${v}`) : `${v} ms`])),
    f.what === 'profile' && [['pa', 'A'], ['pb', 'B']].map(([k, l]) => h('label', null, `${say('bench_w_profile')} ${l}`, h('select', { onchange: (e) => again(() => { f[k] = e.target.value; }) }, b.profiles.map((p) => h('option', { value: p.key, selected: f[k] === p.key }, say(`pf_${p.key}`)))))),
    f.what === 'engine' && [['ea', 'A'], ['eb', 'B']].map(([k, l], i) => h('label', null, `${say('engine')} ${l}`, h('select', { onchange: (e) => { f[k] = e.target.value; } }, tags.map(([v, t], at) => h('option', { value: v, selected: f[k] ? f[k] === v : at === i }, t))))),
    field('bench_order', seg('order', [['abba', 'ABBA'], ['ab', 'AB']])), field('bench_cache', seg('cache', [['warm', say('bench_warm')], ['cold', say('bench_cold')]])),
    number('rounds', 'bench_rounds', 1, 6), number('skip_s', 'bench_skip', 0, 600), number('length_s', 'bench_length', 30, 1800), text('route', say('bench_route_ph'), true)),
  f.what === 'profile' && !profileSame && [['A', pa], ['B', pb]].map(([l, p]) => h('p', { class: 'note', style: 'margin-bottom:6px' }, `${l}: ${say(`pfd_${p.key}`)}`)),
  f.what === 'profile' && !profileSame && (translates(pa) || translates(pb)) && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('pf_prep')),
  profileSame && h('p', { class: 'note', style: 'margin-bottom:12px;color:var(--warn)' }, say('pf_same')),
  profileOld && h('p', { class: 'note', style: 'margin-bottom:12px;color:var(--warn)' }, say('pf_old', since)),
  f.cache === 'cold' && h('p', { class: 'note', style: 'margin-bottom:12px' }, say('bench_cold_note')), btn(say('bench_create'), create, 'primary', { disabled: !!(profileOld || profileSame) }));
}

function benchPanel({ plan, next, results }) {
  const ready = results.some((r) => r.a.runs && r.b.runs);
  // A switch given empty is left out of that side's runs (a profile it is not given): not shown.
  // Each side's build is fixed when the plan is made: its tag and the start of its SHA-256.
  const build = (v) => (v.tag ? `${v.tag} (${(v.exe_sha256 || '').slice(0, 8)})` : v.engine);
  const what = plan.variants.map((v, i) => `${'AB'[i]}: ${[build(v), ...Object.entries(v.set).filter(([, x]) => x !== '').map(([k, x]) => `${k}=${x}`)].filter(Boolean).join(' ') || say('exp_off')}`).join('\n');
  const cell = (s, key) => (s.runs ? num(s.median, key === 'over_50' ? 0 : 1) : '-');
  const cls = { better: 'on', worse: 'bad', unclear: '', few: 'warn' };
  return panel(plan.name, plan.route, h('p', { class: 'path', style: 'margin-bottom:12px;white-space:pre-line;word-break:normal;overflow-wrap:anywhere' }, what), h('p', { class: 'note', style: 'margin-bottom:12px' }, `${plan.order.toUpperCase()} · ${say(`bench_${plan.cache}`)} · ${plan.length_s} s${plan.driver ? ` · ${say('pc_driver')} ${plan.driver}` : ''}`),
    h('div', { class: 'tw' }, h('table', null, h('tr', null, h('th', null, say('bench_run_col')), h('th', { class: 'r' }, say('m_real_fps')), h('th', { class: 'r' }, say('m_low1')), h('th', { class: 'r' }, say('m_p95_ms')), h('th', null, ''), h('th', null, '')),
      plan.runs.map((r, i) => h('tr', null, h('td', { title: r.exe_sha256 ? `${r.engine} · SHA-256 ${r.exe_sha256}` : '' }, `${i + 1} ${'AB'[r.side]}`), h('td', { class: 'r' }, num(r.stats?.avg_fps, 1)), h('td', { class: 'r' }, num(r.stats?.low1_fps, 1)), h('td', { class: 'r' }, r.stats ? `${num(r.stats.p95_ms, 1)} ms` : '-'),
        h('td', { class: 'note' }, r.excluded ? say(`ex_${r.excluded}`) : r.session ? '' : say('pending')), h('td', { class: 'r' }, r.session && btn(say('bench_again'), async () => { await attempt('bench_again', { id: plan.id, run: i }); draw(); }, 'quiet')))))),
    ready && h('div', { class: 'tw', style: 'margin-top:3.7vh' }, h('table', null, h('tr', null, h('th', null, say('m_metric')), h('th', { class: 'r' }, 'A'), h('th', { class: 'r' }, 'B'), h('th', { class: 'r' }, say('m_change')), h('th', null, say('m_result'))),
      results.map((r) => h('tr', null, h('td', null, say(`m_${r.key}`)), h('td', { class: 'r' }, cell(r.a, r.key)), h('td', { class: 'r' }, cell(r.b, r.key)), h('td', { class: 'r' }, r.a.runs && r.b.runs ? `${r.change_pct > 0 ? '+' : ''}${percent(r.change_pct, 1)}` : '-'), h('td', null, h('span', { class: `tag ${cls[r.verdict]}` }, say(`vd_${r.verdict}`))))))),
    h('div', { class: 'row-flex', style: 'margin-top:16px' }, next != null ? btn(say('bench_run', next + 1, plan.runs.length), async () => {
      if ((await attempt('bench_run', { id: plan.id })) !== undefined) { S.engine = { state: 'preparing', stage: '' }; go('play'); }
    }, 'primary', { disabled: working() || !S.boot.game_ok || !S.boot.chosen }) : h('span', { class: 'tag on' }, say('bench_complete')),
    btn(say('yes_delete'), async () => {
      if (await ask(say('bench_remove_q'), { yes: say('yes_delete'), danger: true })) { await attempt('bench_remove', { id: plan.id }); draw(); }
    }, 'quiet danger')));
}

PAGES.bench = async () => {
  const list = (await attempt('bench_list')) || [];
  const form = toml() ? (await loadView()) && benchFormToml() : S.boot.chosen && benchForm();
  return [head('bench'), h('div', { class: 'stack' }, form || null, list.length ? list.map(benchPanel) : h('p', { class: 'note' }, say('bench_empty')))];
};

// ---- saved games and storage ----

async function savesDo(what, id, question, danger) {
  if (question && !(await ask(question, { danger, yes: say(danger ? 'yes_delete' : what === 'start_over' ? 'saves_start_over' : 'v_use') }))) return;
  if ((await attempt('saves_do', { what, id: id || '' })) !== undefined) toast(say('done'));
  draw();
}

PAGES.saves = async () => {
  const s = (await attempt('saves_list')) || { slots: [], copies: [] };
  const bring = async (options) => {
    const path = await T.dialog.open(options);
    if (path) await savesDo('import', path);
  };
  return [head('saves', btn(say('saves_keep'), async () => {
    const name = await dialog(say('saves_copy_name'), { input: '' });
    if (name != null) await savesDo('keep', name);
  }, 'primary', { disabled: !s.slots.length }), btn(say('saves_import_zip'), () => bring({ filters: [{ name: 'ZIP', extensions: ['zip'] }] })), btn(say('saves_import'), () => bring({ directory: true }))), h('div', { class: 'stack' },
    panel(say('saves_now'), null, s.slots.length ? h('div', { class: 'tw' }, h('table', null, s.slots.map((x) => h('tr', null, h('td', null, x.name), h('td', { class: 'note' }, when(x.modified)), h('td', { class: 'r note' }, bytes(x.bytes)), h('td', { class: 'r' }, btn(say('yes_delete'), () => savesDo('delete_slot', x.id, say('saves_q_slot', x.name), true), 'quiet danger')))))) : h('p', { class: 'note' }, say('saves_none')),
      s.slots.length > 0 && h('div', { style: 'margin-top:12px' }, btn(say('saves_start_over'), () => savesDo('start_over', '', say('saves_q_start'))))),
    panel(say('saves_copies'), null, s.copies.length ? h('div', { class: 'tw' }, h('table', null, s.copies.map((c) => h('tr', null, h('td', null, h('bdi', null, c.name), c.automatic && h('span', { class: 'tag' }, say('saves_auto'))), h('td', { class: 'note' }, when(c.created)), h('td', { class: 'r note' }, say(c.slots === 1 ? 'saves_slots_1' : 'saves_slots', c.slots)),
      h('td', { class: 'r' }, btn(say('v_use'), () => savesDo('restore', c.id, say('saves_q_use', c.name)), '', { title: say('saves_use') }), btn(say('yes_delete'), () => savesDo('delete_copy', c.id, say('saves_q_copy', c.name), true), 'quiet danger')))))) : h('p', { class: 'note' }, say('saves_no_copies'))))];
};

PAGES.storage = async () => {
  const s = await attempt('storage_state', { measure: !!S.measured });
  if (!s) return [head('storage')];
  const act = async (what, path = '', question, danger) => {
    if (question && !(await ask(question, { danger, yes: say(danger ? 'yes_delete' : 'st_restore') }))) return;
    const r = await attempt('storage_do', { what, path });
    if (r !== undefined) toast(/^\d+$/.test(r || '') ? say('st_freed', bytes(Number(r))) : say('done'));
    await reload();
    draw();
  };
  const size = (p) => h('b', { class: 'num' }, !p.exists ? say('st_empty') : p.bytes == null ? '' : bytes(p.bytes));
  const settings = toml() ? s.settings_toml : s.settings;
  return [head('storage', btn(say('st_measure'), () => { S.measured = true; S.cache = null; draw(); })), h('div', { class: 'stack' },
    cachePanel(),
    h('div', { class: 'cols' },
      h('section', { class: 'panel' }, h('div', { class: 'spread' }, h('h2', null, say('st_saves')), size(s.saves)), h('p', { class: 'path', style: 'margin-top:6px' }, s.saves.path)),
      h('section', { class: 'panel' }, h('div', { class: 'spread' }, h('h2', null, say('st_settings')), size(settings)), h('p', { class: 'path', style: 'margin-top:6px' }, settings.path))),
    panel(say('st_backups'), say('st_backups_sub'), h('p', { class: 'path', style: 'margin-bottom:12px' }, s.backups), h('div', { class: 'row-flex' }, btn(say('st_backup'), () => act('backup'), 'primary'), btn(say('st_restore'), async () => { const p = await T.dialog.open({ defaultPath: s.backups, filters: [{ name: 'ZIP', extensions: ['zip'] }] }); if (p) await act('restore', p, say('st_q_restore')); }),
      btn(say('st_move'), async () => { const p = await T.dialog.open({ directory: true }); if (p) await saveAndReload((c) => { c.backups_dir = p; }); }, 'quiet'), btn(say('open_folder'), () => attempt('open_folder', { which: 'backups' }), 'quiet'))),
    panel(say('st_driver'), say('st_driver_sub'), btn(say('st_delete'), () => act('purge_driver', '', say('st_q_driver'), true), 'danger', { disabled: working() })))];
};

// ---- versions ----

// A check never installs software. The selected engine and launcher have
// different install paths even if their recommended versions share a tag.
const releases = { checking: false, changing: false, pending: false, lastError: '', installing: false };
const releaseBusy = () => releases.checking || releases.changing || releases.installing || Boolean(S.down);
const gameBusy = () => working() || !!S.boot.busy || !!S.boot.running;
const recommended = () => S.update?.manifest?.engines?.find(e => e.tag === S.update?.engine_tag);
// Cache only against the specific release object. Boot, channel and installation
// changes invalidate the quote. The backend checks the local DLLs, never the UI.
let runtimeQuotes = new WeakMap();
const engineInstalled = release => S.boot.engines.some(e => e.tag === release.tag);
async function runtimeBytes(release) {
  if (!release?.runtime || engineInstalled(release)) return 0;
  let quote = runtimeQuotes.get(release);
  if (!quote) {
    quote = { extra:null };
    runtimeQuotes.set(release,quote);
    quote.done = call('runtime_bytes',{tag:release.tag}).then(n => {
      if (Number.isSafeInteger(n) && n >= 0) quote.extra = n;
    }).catch(() => { /* Keep the possible download visible even if inspection failed. */ });
  }
  await quote.done;
  return quote.extra;
}
const packageSize = n => n >= 2**20 && n < 2**30 ? num(n / 2**20, n < 100 * 2**20 ? 1 : 0)+' MB' : bytes(n);
function releaseSizeText(release) {
  const engine = packageSize(release.size);
  if (!release.runtime) return engine;
  if (engineInstalled(release)) return '';
  const extra = runtimeQuotes.get(release)?.extra;
  if (extra == null) return say('v_libs_maybe', engine, packageSize(release.runtime.size));
  if (extra === 0) return say('v_libs_ready', engine);
  return packageSize(release.size+extra)+' · '+say('v_libs_split', engine, packageSize(extra));
}
function resetReleases() {
  runtimeQuotes = new WeakMap();
  S.update = null;
  S.updateError = '';
  releases.pending = false;
  releases.lastError = '';
}
function syncReleases() {
  if (['versions', 'news'].includes(S.page) || (S.page === 'play' && !S.boot.chosen)) draw();
  else {
    $('vs-update')?.replaceChildren(...updateNotice());
    nav();
  }
}
/** The launcher and the engine newer than those here, by tag; '' for none. An engine that is installed but not chosen is no news. */
function newer() {
  const launcher = S.update?.launcher_newer && S.update.manifest.launcher;
  const engine = recommended() || S.boot.engine_online;
  return { launcher: launcher ? launcher.tag || launcher.version : '', engine: engine && !engineInstalled(engine) ? engine.tag : '' };
}
/** One quiet line on the first page for what is newer. Closed, it stays away until there is another version. */
function updateNotice() {
  if (gameBusy() || S.down || releases.installing) return [];
  const all = newer(), closed = cfg().update_closed || {};
  // Nor one older than the one closed: without the list, the launcher's own engine is the newest it knows.
  const plain = (tag) => String(tag || '').replace(/^v/, '');
  const unseen = (tag, shut) => (tag === shut || (shut && versionAtLeast(plain(shut), plain(tag).split('-')[0])) ? '' : tag);
  const launcher = unseen(all.launcher, closed.launcher);
  // Without an engine the big button gets it.
  const engine = S.boot.chosen ? unseen(all.engine, closed.engine) : '';
  if (!launcher && !engine) return [];
  const text = launcher && engine ? say('v_news_both', launcher, engine) : launcher ? say('v_news_launcher', launcher) : say('v_news_engine', engine);
  return [h('div', { class: 'vs-notice', role: 'status' }, h('span', { dir: 'auto' }, text),
    btn(say('v_news_see'), async () => { await go('versions'); document.querySelector('.vu-card')?.scrollIntoView({ block: 'center' }); }),
    h('button', { type: 'button', class: 'vs-notice-x', 'aria-label': say('close'), title: say('close'), onclick: async () => {
      $('vs-update')?.replaceChildren();
      await save((c) => { c.update_closed = { launcher: launcher || closed.launcher || '', engine: engine || closed.engine || '' }; });
    } }, '×'))];
}
async function checkUpdates(quiet = false) {
  if (!S.boot.updates_configured || releaseBusy()) return;
  const channel = cfg().channel;
  releases.checking = true;
  resetReleases();
  syncReleases();
  try {
    const next = await call('update_check');
    if (!Array.isArray(next?.manifest?.engines)) throw 'manifest_wrong';
    if (cfg().channel !== channel || next.manifest.channel !== channel) throw 'manifest_changed';
    S.update = next;
    await runtimeBytes(recommended());
  } catch (e) {
    const error = String(e?.message ?? e);
    if (error.split(':')[0] === 'channel_unpublished') releases.pending = true;
    else {
      S.updateError = error;
      if (!quiet) toast(errorText(e), true);
    }
  } finally {
    releases.checking = false;
    syncReleases();
  }
}
function downPanel() {
  if (!S.down) return null;
  const { what, done, total } = S.down;
  const pct = total > 0 ? Math.min(100, Math.max(0, done * 100 / total)) : 0;
  return h('div', { id: 'down', class:'vu-progress' },
    h('div', { class:'spread note num' }, h('span', null, say('downloading', what)), h('span', null, total > 0 ? bytes(done)+' / '+bytes(total) : bytes(done))),
    h('div', { class:'spread' },
      h('div', { class:'meter', style:'flex:1', role:'progressbar', 'aria-label':say('downloading', what),
        'aria-valuemin':'0', 'aria-valuemax':'100','aria-valuenow':total ? Math.round(pct) : null },
        h('i', { style:'width:'+pct+'%' })),
      btn(say('cancel'), () => attempt('cancel_download'), 'quiet', { disabled:total>0 && done>=total })));
}
/** What an engine update does to the shaders the player has; '' when it is not known. */
function shadersText(release) {
  const kept = S.update?.shaders?.[release?.tag];
  return kept == null ? '' : say(kept ? 'v_shaders_kept' : 'v_shaders_again');
}
function compatibleRelease(release) {
  return !release?.min_launcher || versionAtLeast(S.boot.version, release.min_launcher.replace(/^v/, ''));
}
async function installRelease(method, release) {
  if (!release || releaseBusy()) return;
  if (gameBusy()) { toast(say('e_running'), true); return; }
  const launcher = method === 'launcher_update';
  const pinned = method === 'engine_download';
  if (!launcher && !pinned && !compatibleRelease(release)) { toast(say('e_launcher_old'), true); return; }
  const args = launcher || pinned ? {} : { tag:release.tag };
  releases.installing = true;
  releases.lastError = '';
  const extra = launcher ? 0 : await runtimeBytes(release);
  const total = extra == null || (!launcher && engineInstalled(release)) ? 0 : release.size + extra;
  S.down = {what:(launcher ? say('v_launcher') : say('engine'))+' '+(release.tag || release.version), done:0, total};
  draw();
  try {
    await call(method, args);
    resetReleases();
    await reload();
    await refreshChecks();
    toast(say('done'));
  } catch (e) {
    const error = String(e?.message ?? e);
    if (['manifest_changed','manifest_expired','no_release'].includes(error.split(':')[0])) resetReleases();
    releases.lastError = error;
    toast(errorText(e), true);
  } finally {
    S.down = null;
    releases.installing = false;
    draw();
  }
}
async function getEngine() {
  if (releaseBusy() || S.boot.chosen) return;
  if (!S.update && S.boot.updates_configured && !S.boot.engine_online) await checkUpdates(true);
  if (releaseBusy() || S.boot.chosen) return;
  const candidate = recommended();
  if (candidate && compatibleRelease(candidate)) return installRelease('engine_install', candidate);
  if (S.boot.engine_online && !candidate) return installRelease('engine_download', S.boot.engine_online);
  go('versions');
}
async function switchChannel(channel) {
  if (releaseBusy() || cfg().channel === channel) return;
  releases.changing = true;
  resetReleases();
  draw();
  try {
    await save(c => { c.channel = channel; });
    await reload();
  } finally {
    releases.changing = false;
  }
  if (cfg().channel === channel) await checkUpdates();
  else draw();
}
function updateCard(launcher) {
  const b=S.boot, m=S.update?.manifest;
  const main=launcher ? m?.launcher : recommended();
  const fallback= !launcher && !main && b.engine_online;
  const release=main || fallback;
  const current=launcher ? (b.label || b.version) : b.chosen;
  const available=!!release && (launcher ? S.update.launcher_newer : (!current || !!fallback || S.update.engine_newer));
  const incompatible=available && !launcher && !fallback && !compatibleRelease(release);
  const restart=launcher || (available && !fallback && !!current);
  const action=launcher ? 'launcher_update' : fallback ? 'engine_download' : restart ? 'engine_update' : 'engine_install';
  const title=say(launcher?'v_launcher':'engine');
  const label=say(restart ? 'v_restart' : 'v_get');
  const tag=release?.tag || release?.version;
  return h('section',{class:'panel vu-card'+(available ? ' vu-available' : ''), 'data-component':launcher?'launcher':'engine'},
    h('div',{class:'spread'},h('h2',null,title),h('bdi',{class:'tag'},current || say('v_not_installed'))),
    h('p',{class:'sub'},say(launcher?'v_launcher_only':'v_engine_only')),
    available && h('div',{class:'vu-target'},h('bdi',null,tag),release.size>0 && (launcher || !engineInstalled(release)) &&
      h('span',{class:'note num vu-size'},launcher ? packageSize(release.size) : releaseSizeText(release))),
    incompatible && h('p',{class:'note'},say('e_launcher_old')),
    available && !launcher && shadersText(release) && h('p',{class:'note vu-shaders'},shadersText(release)),
    available && btn(label,()=>installRelease(action,release), 'primary',
      {disabled:releaseBusy() || gameBusy() || incompatible,'data-action':action,'aria-label':title+' · '+label}),
    !available && m && h('p',{class:'note vu-outcome'},say(current && (launcher ? !!m.launcher :
      m.engines.length>0 && S.update.engine_newer===false) ? 'v_up_to_date' : 'v_no_package')));
}
function updateControls() {
  const b=S.boot;
  return h('section',{class:'panel vu-hub'},
    h('div',{class:'spread'},
      h('div',null,h('h2',null,say('v_updates')),h('bdi',{class:'note'},'GitHub · DKSus17/Suspect')),
      b.updates_configured && btn(say(releases.checking ? 'v_checking' : 'v_github'),()=>checkUpdates(), 'primary',
        {id:'vu-check',disabled:releaseBusy()})),
    b.updates_configured && optionRow(say('v_channel'),null,h('div',{class:'seg'},
      ['stable','experimental'].map(c=>h('button',{type:'button','aria-pressed':String(cfg().channel===c),
        disabled:releaseBusy(),onclick:()=>switchChannel(c)},say('v_'+c))))),
    b.preview_mode && h('p',{class:'note'},say('v_demo_updates')),
    h('div',{'aria-live':'polite',class:'vu-result'},
      !b.updates_configured && h('p',{class:'note'},say('v_not_configured')),
      releases.pending && h('p',{class:'note',id:'vu-pending'},say('v_unpublished')),
      S.updateError && h('p',{class:'badt'},errorText(S.updateError)),
      releases.lastError && h('p',{class:'badt'},errorText(releases.lastError)),
      gameBusy() && h('p',{class:'note'},say('e_running'))),
    downPanel());
}
async function localChange(command,args) {
  if (releaseBusy() || gameBusy()) return;
  releases.changing = true;
  draw();
  try {
    const done = await attempt(command,args);
    if (done !== undefined) {
      resetReleases();
      await reload();
      await refreshChecks();
      if (command === 'engine_add_local') toast(say('done'));
    }
  } finally { releases.changing = false; draw(); }
}
PAGES.versions = async () => {
  const b=S.boot;
  const disabled = releaseBusy() || gameBusy();
  const add=async options=>{
    if (disabled) return;
    const path = await T.dialog.open(options);
    if (path) await localChange('engine_add_local',{path});
  };
  const extras=(S.update?.manifest?.engines || []).filter(e=>e.tag!==S.update.engine_tag && !b.engines.some(i=>i.tag===e.tag));
  const engineRelease=recommended();
  // A package bundled with the launcher can be offered even without a signed channel.
  const bundled=b.engine_online;
  if (bundled && engineRelease && bundled.tag!==engineRelease.tag && !extras.some(e=>e.tag===bundled.tag)
    && !b.engines.some(e=>e.tag===bundled.tag)) extras.push(bundled);
  for (const release of [engineRelease || bundled, ...extras]) await runtimeBytes(release);
  const localPanel=panel(say('v_installed'),null,
    b.engines.length ? h('div',{class:'tw'},h('table',null,b.engines.map(e=>h('tr',null,
      h('td',null,h('bdi',null,e.tag),e.tag===b.chosen && h('span',{class:'tag'},say('v_in_use'))),
      h('td',null,h('span',{class:'tag'},say('v_'+(['signed','official'].includes(e.source)?e.source:'local'))),
        e.tag.includes('-') && h('span',{class:'tag warn'},say('v_prerelease'))),
      h('td',{class:'note'},when(e.installed)),
      h('td',{class:'r'},
        e.tag!==b.chosen && btn(say('v_use'),()=>localChange('engine_select',{tag:e.tag}),'',{disabled}),
        btn(say('v_remove'),async()=>{
          if(await ask(say('v_q_remove',e.tag),{yes:say('yes_delete'),danger:true})) await localChange('engine_remove',{tag:e.tag});
        },'quiet danger',{disabled})))))) :
      h('p',{class:'note'},say('v_not_installed')),
    h('div',{class:'row flex vu-local'},
      btn(say('v_add_folder'),()=>add({directory:true}),'quiet',{disabled}),
      btn(say('v_add_zip'),()=>add({filters:[{name:'ZIP',extensions:['zip']}]}),'',{disabled})));
  return [head('versions'),h('div',{class:'stack vu-updates'},
    b.update_failed && h('div',{class:'callout'},say('v_failed',b.update_failed)),
    localPanel,
    updateControls(),
    h('div',{class:'vu-grid'},updateCard(false),updateCard(true)),
    extras.length>0 && panel(say('v_other_versions'),null,extras.map(e=>optionRow(
      e.tag,!compatibleRelease(e)?say('e_launcher_old'):[releaseSizeText(e),shadersText(e),words(e.notes)].filter(Boolean).join(' · '),
      btn(say('v_install'),()=>installRelease(e===bundled?'engine_download':'engine_install',e),'',
        {disabled:disabled||!compatibleRelease(e),'data-engine':e.tag})))),
    )];
};

// ---- diagnostics ----

function chart(values) {
  const W = 1000, H = 174, L = 50, B = 168;
  const sorted = [...values].sort((a, b) => a - b);
  const max = sorted[sorted.length - 1] || 1;
  const top = Math.min(max, Math.max(50, 2 * sorted[Math.floor(sorted.length * 0.97)]));
  const x = (i) => L + ((W - L) * i) / Math.max(1, values.length - 1);
  const y = (v) => B - ((B - 8) * Math.min(v, top)) / top;
  const NS = 'http://www.w3.org/2000/svg';
  const el = (tag, attrs, text) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
    if (text) n.textContent = own(text);
    return n;
  };
  const svg = el('svg', { viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', role: 'img', 'aria-label': say('d_curve') });
  const marks = [0, 16.7, 33.3, top].filter((v, i, a) => v <= top && (i === 3 || v < top * 0.9) && a.indexOf(v) === i);
  for (const v of marks) svg.append(el('line', { x1: L, x2: W, y1: y(v), y2: y(v), stroke: '#263322', 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke' }));
  svg.append(el('path', { d: values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(''), stroke: '#bcf72e', 'stroke-width': 2, 'vector-effect': 'non-scaling-stroke' }));
  values.forEach((v, i) => { if (v > top) svg.append(el('path', { d: `M${x(i) - 9} 8h18l-9-8z`, fill: '#F2B53C', stroke: 'none' })); });
  const cross = el('line', { y1: 0, y2: B, stroke: '#A6B0A3', 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke', visibility: 'hidden' });
  svg.append(cross);
  const tip = h('div', { class: 'tip', hidden: true });
  const labels = marks.map((v) => h('span', { class: 'note num', style: `position:absolute;left:0;top:${y(v)}px;transform:translateY(-55%);font-size:clamp(11px,.83vw,15px)` }, num(v)));
  const box = h('div', { class: 'chart' }, labels, svg, tip);
  box.addEventListener('pointermove', (e) => {
    const r = svg.getBoundingClientRect();
    const i = Math.min(values.length - 1, Math.max(0, Math.round((((e.clientX - r.left) / r.width) * W - L) / ((W - L) / Math.max(1, values.length - 1)))));
    cross.setAttribute('x1', x(i));
    cross.setAttribute('x2', x(i));
    cross.setAttribute('visibility', 'visible');
    tip.hidden = false;
    tip.textContent = `${num(values[i], 1)} ms · ${num(1000 / (values[i] || 1))} FPS`;
    tip.style.left = `${Math.min(92, Math.max(8, (100 * x(i)) / W))}%`;
  });
  box.addEventListener('pointerleave', () => { tip.hidden = true; cross.setAttribute('visibility', 'hidden'); });
  return box;
}

const unit = (key) => (key.endsWith('_ms') ? ' ms' : ['vram', 'shared'].includes(key) ? ' MB' : '');
const digits = (key) => (['vram', 'shared', 'draws'].includes(key) ? 0 : 1);

async function sessionPanel(s) {
  const m = s.summary;
  const rows = [];
  const add = (key, v) => { if (v != null && v !== 0) fact(rows, say(`m_${key}`), `${num(v, digits(key))}${unit(key)}`); };
  add('real_fps', realFps(s)); add('world_fps', m.world_fps); add('presented_fps', m.presented_fps); add('low1', s.stats?.low1_fps); add('low01', s.stats?.low01_fps); add('mean_ms', s.stats?.mean_ms); add('p95_ms', s.stats?.p95_ms); add('p99_ms', s.stats?.p99_ms);
  add('prep_ms', m.prep_ms); add('gpu_ms', m.gpu_ms); add('gpu_wait_ms', m.gpu_wait_ms); add('draws', m.draws); add('shared', m.shared_peak_mb);
  fact(rows, say('m_hitches'), num(m.hitches_100));
  let curve = null;
  try { curve = await call('session_curve', { id: s.id }); } catch { /* said below */ }
  const pct = m.vram_budget_mb ? Math.round((100 * m.vram_peak_mb) / m.vram_budget_mb) : 0;
  const report = (await attempt('report_text', { id: s.id })) || '';
  return h('div', { class: 'stack' },
    panel(`${when(s.id)} · ${s.engine}`, `${say(`end_${s.outcome}`)}${m.device_error ? ` · ${m.device_error}` : ''}`,
      m.vram_budget_mb > 0 && h('div', { style: 'margin-bottom:16px' }, h('div', { class: 'spread note num', style: 'margin-bottom:5px' }, h('span', null, say('d_memory', num(m.vram_peak_mb), num(m.vram_budget_mb), pct)), h('span', null, say(`mem_${s.vram_state}`))), h('div', { class: `meter ${s.vram_state}` }, h('i', { style: `width:${Math.min(100, pct)}%` }))),
      s.advice.length > 0 && h('ul', { class: 'checks', style: 'margin-bottom:16px' }, s.advice.map((a) => h('li', { class: 'warn-c' }, icon('info'), say(toml() && has(`ad_${a}_later`) ? `ad_${a}_later` : `ad_${a}`)))),
      h('dl', { class: 'facts', style: 'max-width:520px' }, rows)),
    panel(say('d_curve'), curve?.length ? say('d_curve_note') : say('d_no_curve'), curve?.length > 1 && chart(curve)),
    panel(say('d_share'), say('d_share_sub'), h('div', { class: 'row-flex' }, copyButton(report), btn(say('d_zip'), () => makeZip(false)), btn(say('d_zip_dump'), async () => { if (await ask(say('d_q_dump'), { yes: say('d_zip') })) await makeZip(true); }, 'quiet')), h('pre', null, report)));
}

function copyButton(text) {
  return btn(say('d_copy_report'), async () => {
    await navigator.clipboard.writeText(text);
    toast(say('copied'));
  }, 'primary');
}
async function makeZip(dump) {
  if (await attempt('report_make', { dump })) {
    toast(say('d_zip_made'));
    attempt('open_folder', { which: 'reports' });
  }
}

/** A setting of a session: an option of suspect.toml by its id, or a row of the earlier engines. */
const settingWord = (key, word) => (OPTION_TEXT[key] ? wordOf(optionById(key) || { id: key }, word) : value(word));

function comparePanel(c, two) {
  const mark = (l) => (l.change_pct == null || l.higher_is_better == null || Math.abs(l.change_pct) < 1 ? '' : (l.change_pct > 0) === l.higher_is_better ? 'good' : 'badt');
  const show = (l, v) => (v == null ? '-' : `${num(v, digits(l.key))}${unit(l.key)}`);
  return panel(say('d_compare'), `A: ${when(two[0])} · B: ${when(two[1])}`, h('div', { class: 'tw' }, h('table', null, h('tr', null, h('th', null, say('m_metric')), h('th', { class: 'r' }, 'A'), h('th', { class: 'r' }, 'B'), h('th', { class: 'r' }, say('m_change'))),
    c.lines.map((l) => h('tr', null, h('td', null, say(`m_${l.key}`)), h('td', { class: 'r' }, show(l, l.a)), h('td', { class: 'r' }, show(l, l.b)), h('td', { class: `r ${mark(l)}` }, l.change_pct == null ? '-' : `${l.change_pct > 0 ? '+' : ''}${percent(l.change_pct, 1)}`))),
    c.different.map(([k, a, b]) => h('tr', null, h('td', { class: 'note' }, has(`o_${k}`) ? say(`o_${k}`) : has(`x_${k}`) ? say(`x_${k}`) : nameOf(k)), h('td', { class: 'r note' }, a ? settingWord(k, a) : '-'), h('td', { class: 'r note' }, b ? settingWord(k, b) : '-'), h('td'))))));
}

PAGES.diag = async () => {
  const all = (await attempt('session_list')) || [];
  const open = all.find((s) => s.id === S.open) || all[0];
  S.picked = new Set([...S.picked].filter((id) => all.some((s) => s.id === id)));
  const two = [...S.picked].sort((a, b) => a - b);
  const compared = two.length === 2 ? await attempt('session_compare', { a: two[0], b: two[1] }) : null;
  const log = S.log;
  return [head('diag'), h('div', { class: 'stack' },
    panel(say('d_sessions'), all.length > 1 ? say('d_compare_hint') : null, all.length ? [h('div', { class: 'tw', style: 'max-height:300px;overflow-y:auto' }, h('table', null, h('tr', null, h('th'), h('th', null, say('d_when')), h('th', null, say('d_engine')), h('th', { class: 'r' }, say('m_real_fps')), h('th', { class: 'r' }, say('m_low1')), h('th', { class: 'r' }, say('d_minutes')), h('th', null, say('d_end'))),
      all.map((s) => h('tr', { class: `pick ${s === open ? 'sel' : ''}`, onclick: () => { S.open = s.id; draw(); } }, h('td', null, h('input', { type: 'checkbox', checked: S.picked.has(s.id), 'aria-label': say('d_compare'), onclick: (e) => { e.stopPropagation(); if (S.picked.has(s.id)) S.picked.delete(s.id); else { if (S.picked.size === 2) S.picked.delete([...S.picked][0]); S.picked.add(s.id); } draw(); } })),
        h('td', null, whenShort(s.id), s.label && h('span', { class: 'note' }, ` ${s.label}`)), h('td', null, s.engine), h('td', { class: 'r' }, num(realFps(s), 1)), h('td', { class: 'r' }, num(s.stats?.low1_fps, 1)), h('td', { class: 'r' }, num(s.summary.minutes, 1)), h('td', null, h('span', { class: `tag ${['crash', 'gpu', 'error'].includes(s.outcome) ? 'bad' : ''}` }, say(`end_${s.outcome}`))))))),
    S.picked.size > 0 && h('div', { style: 'margin-top:12px' }, btn(say('d_forget'), async () => {
      if (!(await ask(say('d_forget_q'), { yes: say('d_forget'), danger: true }))) return;
      await attempt('session_forget', { ids: [...S.picked] });
      S.picked.clear();
      draw();
    }, 'quiet danger'))] : h('p', { class: 'note' }, say('d_none'))),
    compared && comparePanel(compared, two), open && (await sessionPanel(open)),
    !open && panel(say('d_share'), say('d_share_sub'), btn(say('d_zip'), () => makeZip(false), 'primary')),
    h('section', { class: 'panel' }, toggle('measure', 'd_measure', 'd_measure_sub'), toggle('dred', 'd_dred', 'd_dred_sub'),
      optionRow(say('stable'), S.boot.stable ? say('stable_sub', when(S.boot.stable)) : say('stable_none'), S.boot.stable ? btn(say('stable_go'), backToStable, '', { disabled: working() }) : h('span'))),
    panel(say('d_log'), log?.name, h('div', { class: 'row-flex' }, btn(say('d_log_read'), async () => { S.log = await attempt('log_problems') || { lines: [] }; draw(); }), btn(say('open_folder'), () => attempt('open_folder', { which: 'logs' }), 'quiet')), log && (log.lines.length ? h('pre', null, log.lines.join('\n')) : h('p', { class: 'note', style: 'margin-top:10px' }, say('d_log_none')))))];
};

// ---- mods ----

const modsLocked = (tag, status) => !tag || !status || S.boot.busy || !!S.boot.running || !!S.down;
async function refreshMods() {
  await reload();
  if (S.page === 'mods') await draw(false);
}

/** The menu in the game, which is VISE's: a start puts it in the engine chosen while the switch is on, and goes on
 * without it when it cannot (`mods.rs`). */
function menuPanel(tag, status) {
  const on = cfg().mod_menu;
  const { problem } = S.boot.mods;
  // An earlier menu that is still in the mods folder: this one stays as it is until that is out.
  const earlier = problem.startsWith('mods:');
  const line = () => {
    if (!status) return null;
    if (earlier) return ['warn', errorText(problem)];
    if (on) return status.shared ? ['ok', say('mm_ready')] : problem ? ['warn', errorText(problem)] : ['info', say('mm_next')];
    if (!status.vise_on) return null;
    if (status.radio.enabled || status.emotes.enabled || status.vehicles) return ['info', say('mm_needed')];
    return problem ? ['warn', say('mm_stuck')] : null;
  };
  const [level, text] = line() || [];
  return panel('SUSPECT Menu', say('mm_about'),
    optionRow(say('mm_switch'), say('mm_switch_sub'), h('input', { type: 'checkbox', class: 'switch', checked: on, onchange: async (e) => {
      const want = e.target.checked;
      await save((c) => { c.mod_menu = want; });
      await refreshMods();
    } })),
    text && h('div', { role: 'status', style: 'margin-top:14px' }, h('ul', { class: 'checks' }, h('li', { class: `${level}-c` }, icon(level), h('span', null, text)))),
    on && status && !status.shared && !earlier && h('div', { style: 'margin-top:12px' }, btn(say('mm_put'), async () => {
      if ((await attempt('community_bundle', { tag, action: 'shared' })) !== undefined) toast(say('mm_ready'));
      await refreshMods();
    }, 'primary', { disabled: modsLocked(tag, status) })),
    h('p', { class: 'note', style: 'margin-top:14px' }, say('mm_story')));
}

/** Spotify Radio and VI Emotes, which VISE loads. */
function communityPanel(tag, status) {
  const locked = modsLocked(tag, status);
  const refresh = refreshMods;
  const setup = async () => {
    if (!await ask(say('cm_confirm'), {yes:say('cm_run')})) return;
    await attempt('community_bundle', {tag, action:'radio'});
    await refresh();
  };
  const install = async which => {
    if (locked || releaseBusy()) return;
    const radio = which === 'radio';
    if (!await ask(say(radio ? 'cm_radio_info' : 'cm_get_info'), {yes:say('cm_get')}) || releaseBusy()) return;
    S.down = {what:radio ? 'Spotify Radio' : 'VI Emotes',done:0,total:0};
    try {
      if (S.page === 'mods') await draw(false);
      const result = await attempt('community_install', {tag, which});
      if (result !== undefined) toast(say(radio ? 'cm_imported' : 'cm_installed'));
    } finally { S.down = null; await refresh(); }
  };
  const entry = (key, title) => {
    const mod = status?.[key];
    if (mod?.state === 'missing') {
      const radio = key === 'radio';
      const there = radio && status.setup;
      return optionRow(title, say(there ? 'cm_imported' : radio ? 'cm_small' : 'cm_size'),
        btn(say(there ? 'cm_run' : 'cm_get'),
          () => there ? setup() : install(key), 'quiet', {disabled:locked || !status.shared}), false);
    }
    const state = mod?.state === 'ready' ? (mod.enabled ? 'on' : 'off') : (mod?.state || 'missing');
    const control = h('input', { type: 'checkbox', class: 'switch', checked: !!mod?.enabled,
      disabled: locked || !mod?.can_toggle, onchange: async (e) => {
        const input = e.currentTarget;
        const enable = input.checked;
        input.checked = !!mod.enabled;
        input.disabled = true;
        const result = await attempt('community_set', { tag, which: key, loader: mod.loader, enable });
        if (result !== undefined) toast(say(enable ? 'cm_enabled' : 'cm_disabled', title));
        await refresh();
      } });
    return optionRow(title, say('cm_' + state), control);
  };
  const link = (name, which) => btn(name, () => attempt('open_link', { which }), 'quiet');
  return panel(say('cm_title'), tag ? say('cm_intro', tag) : say('cm_choose'),
    status?.vehicles && cfg().mod_menu && h('p',{class:'note',style:'margin-bottom:12px'},say('cm_vehicles')),
    entry('radio', 'Spotify Radio'), entry('emotes', 'VI Emotes'),
    status && !status.shared && [status.radio, status.emotes].some(m => m.state === 'missing') &&
      h('p',{class:'note', style:'margin-top:12px'},say('e_vise_first')),
    S.down && downPanel(),
    status?.setup && status.radio.state !== 'missing' &&
      btn(say('cm_manage'), setup, 'quiet', {disabled:locked || !status.radio.enabled}),
    tag && locked && !S.down && h('p', { class: 'note', role:'status' }, say(status ? 'cm_close' : 'cm_error')),
    h('div', { class: 'row-flex', style: 'margin-top:14px' },
      tag ? btn(say('cm_folder'), () => attempt('community_folder', { tag }), 'quiet') :
        btn(say('go_versions'), () => go('versions'), 'primary'),
      btn(say('refresh'), refresh, 'quiet')),
    h('details', { style: 'margin-top:14px' },
      h('summary', {style:'cursor:pointer'}, say('cm_setup')),
      h('p', { class: 'sub', style: 'margin:10px 0' }, say('cm_install')),
      h('p', { class: 'sub', style: 'margin:10px 0' }, say('cm_audio')),
      h('p', { class: 'note', style: 'margin:10px 0' }, say('cm_warning')),
      h('div', { class:'row-flex' }, link('VISE', 'vise'), link('VI Emotes', 'emotes'), link(say('cm_source'), 'radio'))));
}

PAGES.mods = async () => {
  const tag = S.boot.chosen;
  const status = tag ? await attempt('community_state', {tag}) : null;
  const { own } = S.boot.mods;
  return [head('mods'), h('div', { class: 'stack' },
    menuPanel(tag, status),
    communityPanel(tag, status),
    cleanPanel(),
    panel(say('mo_title'), say('mo_sub'), own.length > 0 && h('p', { class: 'note', style: 'margin-bottom:12px' }, own.join(', ')), btn(say('mo_open'), () => attempt('open_folder', { which: 'mods' }))),
    // Their texts are in the engine's folder once the menu is.
    panel(say('mm_credits'), say('mm_credits_text'), status?.licences && btn(say('mm_licences'), () => attempt('open_folder', { which: 'menu_licences' }), 'quiet')))];
};

// ---- news, settings, discord ----

PAGES.news = async () => {
  const m = S.update?.manifest;
  const news = m?.news || [];
  if (news[0] && cfg().news_seen !== news[0].id) { await save((c) => { c.news_seen = news[0].id; }); nav(); }
  return [head('news'), h('div', { class: 'stack' }, news.map((n) => panel(words(n.title), n.date, h('p', { style: 'white-space:pre-line;max-width:72ch' }, words(n.body)))),
    panel(say('news_local'), null, h('ul', { class: 'checks' }, ['news_l1', 'news_l2', 'news_l3', 'news_l4', 'news_l5', 'news_l6'].map((k) => h('li', { class: k === 'news_l6' ? 'info-c' : 'ok-c' }, icon(k === 'news_l6' ? 'info' : 'ok'), h('span', null, say(k)))))))];
};

/** The add-ons as the player's own game files show them; nothing here checks a licence. */
function addonsPanel() {
  const b = S.boot;
  const why = (a) => (a.state === 'installed' ? say('dlc_found_in', a.folder) : !b.game_ok && a.state === 'not_found' ? say('dlc_why_no_game') : say(`dlc_why_${a.state}`));
  const tag = (a) => h('span', { class: `tag ${a.state === 'installed' ? 'on' : ''}`, style: 'justify-self:end' }, say(a.state === 'installed' ? 'dlc_installed' : 'dlc_not_detected'));
  return panel(say('dlc_title'), say('dlc_sub'), b.addons.map((a) => optionRow(say(`dlc_${a.key}`), why(a), tag(a))),
    h('p', { class: 'note', style: 'margin-top:12px' }, say('dlc_licence')));
}

/** Start without the launcher: a desktop shortcut with `--play` (as VODKA's launcher makes) and the same `--play` for Steam. */
async function quickPanel() {
  const there = await attempt('shortcut_look');
  const change = async (name) => {
    const done = await attempt(name);
    if (done) toast(say(`sc_${done.state}`, done.name));
    draw();
  };
  return panel(say('sc_title'), say('sc_sub'),
    optionRow(say('sc_desktop'), there ? say('sc_on_desktop', there) : say('sc_desktop_sub'), there ? btn(say('sc_remove'), () => change('shortcut_remove')) : btn(say('sc_make'), () => change('shortcut_make'))),
    optionRow(say('sc_steam'), say('sc_steam_sub'), btn(say('copy'), async () => {
      await navigator.clipboard.writeText('--play');
      toast(say('copied'));
    })),
    h('p', { class: 'note', style: 'margin-top:12px' }, say('sc_prepare_note')));
}

/** The launcher's language: in Settings and, always in sight, in the side menu under Settings. */
const languageSelect = (attrs) => h('select', { ...attrs, onchange: async (event) => {
  const code = event.target.value;
  await saveAndReload((c) => { c.lang = code; });
  titleBar();
} }, [['', say('s_lang_auto')], ...Object.entries(languageNames)].map(([code, name]) =>
  h('option', { value: code, selected: code === (cfg().lang || ''), dir: 'auto', lang: code || lang }, name)));

const launcherPanel = () => panel(say('s_launcher'), null, optionRow(say('s_language'), null, languageSelect({ id: 'launcher-language' })),
  optionRow(say('s_game'), cfg().game_dir || say('s_game_none'), btn(say('choose'), chooseGame)), !toml() && toggle('skip_intro', 's_skip'), toggle('close_to_game', 's_min'), S.boot.updates_configured && toggle('check_updates', 's_updates'));

const foldersPanel = () => panel(say('s_folders'), null, h('p', { class: 'path', style: 'margin-bottom:12px' }, S.boot.home), h('div', { class: 'row-flex' }, ['home', 'logs', 'reports', 'screenshots'].map((w) => btn(say(`f_${w}`), () => attempt('open_folder', { which: w })))));

function aboutPanel() {
  const b = S.boot;
  return panel(say('s_about'), null, ['about_1', 'about_2', 'about_3'].map((k) => h('p', { class: 'sub', style: 'margin-top:8px' }, say(k))), h('p', { class: 'note num', style: 'margin-top:10px' }, `${say('v_launcher')} ${b.label || b.version}${b.chosen ? ` · ${say('engine')} ${b.chosen}` : ''}`));
}

PAGES.settings = async () => [head('settings'), h('div', { class: 'stack' }, launcherPanel(), await quickPanel(), addonsPanel(), S.boot.chosen && optionPanels('settings'), foldersPanel(), aboutPanel())];

/** A button to one of our communities, with the mark that it has at the top of the window. */
const community = (which, name) => btn([$(`btn-${which}`)?.querySelector('svg')?.cloneNode(true), name], () => attempt('open_link', { which }), 'marked');

PAGES.discord = async () => {
  const text = (await attempt('report_text', { id: null })) || '';
  return [head('discord'), h('div', { class: 'stack' }, panel(say('dc_join'), say('discord_sub'), h('div', { class: 'row-flex' }, community('discord', 'Discord'), community('fluxer', 'Fluxer'))),
    panel(say('d_share'), say('d_share_sub'), copyButton(text), h('p', { class: 'note', style: 'margin-top:12px' }, say('dc_preview')), h('pre', null, text)))];
};

// ---- frame ----

const ORDER = ['play', 'graphics', 'display', 'nvidia', 'performance', 'mods', 'bench', 'pc', 'saves', 'achievements', 'storage', 'versions', 'diag', 'news', 'settings', 'controls', 'overlay', 'options', 'presets', 'discord'];
/** Pages of what only the engines with suspect.toml have. */
const TOML_ONLY = ['display', 'achievements', 'controls', 'overlay', 'options', 'presets'];
/** Pages that are the options of an engine: without one there is nothing to choose. */
const NEEDS_ENGINE = ['graphics', 'nvidia', 'performance'];
const pageThere = (page) => !TOML_ONLY.includes(page) || toml();
/** The page as the engine chosen has it. */
function pageOf(page) {
  if (NEEDS_ENGINE.includes(page) && !S.boot.chosen) return () => [head(page), h('div', { class: 'stack' }, panel(null, null, h('p', { class: 'note', style: 'margin-bottom:12px' }, say('opt_no_engine')), btn(say('go_versions'), () => go('versions'), 'primary')))];
  return PAGES_TOOLS[page] || (toml() && PAGES_TOML[page]) || PAGES[page];
}

// Main destinations stay in the header. Each secondary destination keeps its
// original click action, translated label and update marker.
const vsCopy = {
 en:['Library','Tools','Launch options'],es:['Biblioteca','Herramientas','Opciones de inicio'],
 fr:['Bibliothèque','Outils','Options de lancement'],pt:['Biblioteca','Ferramentas','Opções de inicialização'],
 de:['Bibliothek','Tools','Startoptionen'],it:['Libreria','Strumenti','Opzioni di avvio'],
 ru:['Библиотека','Инструменты','Параметры запуска'],ro:['Bibliotecă','Unelte','Opțiuni de pornire'],
 ar:['المكتبة','الأدوات','خيارات التشغيل'],tr:['Kitaplık','Araçlar','Başlatma seçenekleri'],
 pl:['Biblioteka','Narzędzia','Opcje uruchamiania'],zh:['库','工具','启动选项'],ja:['ライブラリ','ツール','起動オプション']
};
const vsLabel=i=>(vsCopy[lang]||vsCopy.en)[i];
function vsCloseMenus(except=null) {
  for(const a of document.querySelectorAll('.vs-menu[aria-expanded=true]')) {
    if(a===except) continue;
    a.setAttribute('aria-expanded','false');
    $(a.getAttribute('aria-controls')).hidden=true;
  }
}
function vsToggleInfo(open){
  const box=$('vs-info');
  if(!box) return;
  box.hidden=!open;
  $('vs-status').setAttribute('aria-expanded',String(open));
  if(open) { vsCloseMenus(); box.querySelector('.vs-back').focus({preventScroll:true}); }
  else $('vs-status').focus({preventScroll:true});
}
document.addEventListener('pointerdown',e=>{
  if(!e.target.closest('.vs-flyout')) vsCloseMenus();
  if(e.target.id==='vs-info') vsToggleInfo(false);
});
document.addEventListener('focusin',e=>{if(!e.target.closest('.vs-flyout'))vsCloseMenus()});
window.addEventListener('blur',()=>vsCloseMenus());
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'){
    const a=document.querySelector('.vs-menu[aria-expanded=true]');
    if(a) { vsCloseMenus();a.focus();return; }
    if($('modal').hidden&&$('vs-info')&&!$('vs-info').hidden) vsToggleInfo(false);
    return;
  }
  const drop=e.target.closest?.('.vs-flyout');
  if(!drop||!['ArrowDown','ArrowUp','Home','End'].includes(e.key))return;
  e.preventDefault();
  const a=drop.querySelector('.vs-menu');
  if(a.getAttribute('aria-expanded')!=='true') a.click();
  const list=[...drop.querySelectorAll('[data-view]')], n=list.indexOf(e.target);
  const index=e.key==='Home'?0:e.key==='End'?list.length-1:e.key==='ArrowDown'?(n+1)%list.length:n<=0?list.length-1:n-1;
  list[index].focus();
});
function vsArrangeNav(open){
 const root=$('nav');
 const byKey=Object.fromEntries([...root.querySelectorAll('[data-view]')].map(b=>[b.dataset.view,b]));
 const section=(id,label,pages)=>{
   const panel=h('div',{class:'vs-pop'+(open===id?' vs-kept':''),id,hidden:open!==id},pages.map(p=>byKey[p]));
   const selected=pages.includes(S.page);
   const show=yes=>{
     vsCloseMenus(button);
     panel.hidden=!yes;
     button.setAttribute('aria-expanded',String(yes));
   };
   // With one list open, passing over the other word opens that one, as in any menu bar.
   const button=h('button',{class:'vs-menu',type:'button','data-text':label,'aria-controls':id,'aria-expanded':String(open===id),
     'data-active':String(selected),onclick:()=>show(panel.hidden),
     onpointerenter:e=>{if(e.pointerType==='mouse'&&panel.hidden&&root.querySelector('.vs-menu[aria-expanded=true]'))show(true)}
     },h('span',null,label),h('i',{class:'vs-chevron','aria-hidden':'true'}),panel.querySelector('.dot')&&h('i',{class:'dot'}));
   return h('div',{class:'vs-flyout'},button,panel);
 };
 const direct=['play','graphics','performance','mods'].map(k=>byKey[k]);
 root.replaceChildren(...direct,section('vs-library',vsLabel(0),['saves','achievements','storage','versions'].filter(pageThere)),
   section('vs-tools',vsLabel(1),['diag','pc','news','discord']));
 const gear=byKey.settings.querySelector('svg');
 gear.querySelector('path').setAttribute('d','M9.3 2.7 10 1h4l.7 2.3 2.1.9 2.2-1.1 2.8 2.8-1 2.2.9 2.1 2.1.6v3.7l-2.2.7-.9 2 1 2.2-2.8 2.8-2.2-1.1-2.1.9-.6 2h-4l-.7-2.1-2.1-.9-2.2 1-2.8-2.8 1.1-2.2-.9-2.1-2.2-.7v-3.7l2.2-.7.9-2-1-2.2L5 3l2.1 1.1zM15.8 12.4a3.8 3.8 0 1 1-7.6 0 3.8 3.8 0 1 1 7.6 0');
 gear.setAttribute('viewBox','-1 -1 26 27');
 $('vs-settings').replaceChildren(byKey.settings);
 for(const b of direct) b.classList.add('vs-top');
 if(['nvidia','display'].includes(S.page)) byKey.graphics.setAttribute('aria-current','page');
 if(S.page==='bench') byKey.performance.setAttribute('aria-current','page');
 if(garageGroups.settings.includes(S.page)) byKey.settings.setAttribute('aria-current','page');
 document.body.classList.toggle('vs-play',S.page==='play');
 document.documentElement.dataset.vsPage=S.page;
 vsFit();
}
function vsFit(){
 const host=$('nav');
 if(!host||!host.childElementCount)return;
 host.style.removeProperty('--vs-scale');
 const space=host.clientWidth;
 const required=host.scrollWidth;
 if(required>space+1) host.style.setProperty('--vs-scale',String(Math.max(.61,(space-8)/required)));
}
window.addEventListener('resize',vsFit);
document.fonts.ready.then(vsFit);
function vsIcon(path,cls){
 const svg=icon('play');svg.setAttribute('class',cls);svg.querySelector('path').setAttribute('d',path);return svg;
}
function vsHome(b,session){
 const card=b.pc?.card;
 const gpuName=card?.name?.replace(/^NVIDIA\s+(?=GeForce)/i,'')||say('no_card');
 const fps=session?.stats?.avg_fps??session?.summary?.real_fps;
 const hasFPS=Number.isFinite(fps)&&fps>0;
 const ready=b.game_ok&&b.chosen&&b.prepared&&!working()&&!S.checks.some(c=>c.level==='block');
 const version=String(b.version||b.label||'').replace(/^v/i,'');
 const label='v'+version.replace('2.0.0-beta','2.0.0 Beta');
 return h('section',{class:'vs-home'},
   h('div',{class:'vs-brand'},
     h('div',{class:'vs-edition'},h('img',{src:'eye.svg',alt:''}),'NVIDIA EDITION'),
     h('h1',{class:'vs-title'},h('img',{src:'wordmark.svg',alt:'VICTORY SUSPECT'})),
     h('div',{class:'vs-actions'},
       h('div',{id:'play-slot'},playButton()),
       b.chosen&&h('button',{type:'button',class:'vs-options',onclick:async()=>{await go('settings');$('o-start')?.scrollIntoView({block:'start'})}},
         vsIcon('M2 5h10m4 0h6M2 12h3m4 0h13M2 19h12m4 0h4M16 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0M9 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0M18 19a2 2 0 1 1-4 0 2 2 0 0 1 4 0','vs-sliders'),
         h('span',null,vsLabel(2))))),
   h('footer',{class:'vs-footer'},
     h('button',{type:'button',id:'vs-status','aria-expanded':'false','aria-controls':'vs-info',title:playText(),onclick:()=>vsToggleInfo(true)},
       h('i',{class:'vs-led'+(ready?' live':'')}),h('span',{id:'play-text'},playText().split(/(?<=\.)\s|(?<=。)/)[0].replace(/[.。]$/,''))),
     h('button',{type:'button',class:'vs-version',title:[say('v_launcher')+' '+label,b.chosen&&say('engine')+' '+b.chosen].filter(Boolean).join(' · '),onclick:()=>go('versions')},label),
     h('button',{type:'button',class:'vs-device',title:gpuName,onclick:()=>vsToggleInfo(true)},
       vsIcon('M1 6h21v12H1zM3 18v2m3-2v2m4-2v2M10.5 12a3.3 3.3 0 1 1-6.6 0 3.3 3.3 0 0 1 6.6 0M19.5 12a3.3 3.3 0 1 1-6.6 0 3.3 3.3 0 0 1 6.6 0M6 13l2-2m7 2 2-2','vs-gpuchip'),h('span',null,gpuName)),
     session&&h('button',{type:'button',class:'vs-history',title:say('m_real_fps'),onclick:()=>{S.open=session.id;go('diag')}},
       h('span',null,say('last_session')),hasFPS&&h('b',null,num(fps,1)+' FPS'),
       vsIcon('M6 18 18 6M6 6h12v12','vs-external'))));
}

function nav() {
  const news = S.update?.manifest.news?.[0];
  const dots = { versions: Object.values(newer()).some(Boolean), news: news && cfg().news_seen !== news.id };
  const c = S.boot.pc.card;
  // Drawn again in the background: a list that is open stays open.
  const open = document.querySelector('#nav .vs-menu[aria-expanded=true]')?.getAttribute('aria-controls');
  $('nav').replaceChildren(...ORDER.flatMap((p) => [h('button', { type: 'button', 'data-view': p, 'aria-label': say(`nav_${p}`), title: say(`nav_${p}`), 'aria-current': p === S.page ? 'page' : null, onclick: () => go(p) }, icon(p), h('span', { 'data-text': say(`nav_${p}`) }, say(`nav_${p}`)), dots[p] && h('i', { class: 'dot' })),
    p === 'discord' && languageSelect({ class: 'nav-lang', 'aria-label': say('s_language'), title: say('s_language') })].filter(Boolean)),
    h('div', { class: 'gap' }), h('div', { class: 'nav-card' }, h('b', null, c ? c.name.replace('NVIDIA GeForce ', '') : say('no_card')), c && `${say('pc_driver')} ${c.driver}`));
  vsArrangeNav(open);
}

/** The window's own buttons, in the language chosen. */
function titleBar() {
  for (const [id, key] of [['btn-min', 'minimise'], ['btn-max', 'maximise'], ['btn-close', 'close']]) {
    $(id).title = say(key);
    $(id).setAttribute('aria-label', say(key));
  }

  $('tb-version').textContent = S.boot?.version || '';
}


// The garage shell keeps the same actions and backend as the detailed pages.
const garageGroups = {
 graphics: ['graphics','display','nvidia'], performance: ['performance','bench'], mods:['mods'],
 saves:['saves','achievements','storage','versions'], diag:['diag','pc','news','discord'], settings:['settings','controls','overlay','options','presets']
};
// Pages without a picture of their own have that of their group.
const artOf={display:'graphics',pc:'performance',achievements:'saves',controls:'settings',overlay:'settings',options:'settings',presets:'settings'};
const artStarts={graphics:345,nvidia:345,performance:382,bench:382,mods:326,saves:359,storage:348,versions:326,diag:316,news:316,discord:316,settings:325};
function supportsPro(){
 const v=String(chosenVersion()||S.boot.chosen||'').replace(/^v/,'');
 return v==='2.0.0-beta' || versionAtLeast(v,'2.0.0');
}
function canPro(){return supportsPro() && S.boot.pc.features.ray_tracing}
function setPicture(c,v){
 c.picture=v;
 if(v==='ps5-pro'){
  c.options.ray_tracing='full';
  c.options.rt_directional_shadows='high';
  c.options.rt_local_shadows='high';
 }
}
function garageEditor(page){
 const b=S.boot, staged=S.draft||{}, opts=cfg().options;
 const pick=(k,def)=>Object.hasOwn(staged,k)?staged[k]:def;
 const change=(k,v)=>{(S.draft??={})[k]=v;};
 const rows=[];
 const select=(key,label,cur,values,name,action)=> {
   const node=h('select',{'aria-label':label,id:'quick-'+key,onchange:e=>{change(key,e.target.value);action?.(e.target.value)}},
      [...new Set(values)].map(v=>h('option',{value:v,selected:v===(cur||'')},name(v))));
   rows.push(h('label',{class:'g-row'},h('span',null,label),node));
 };
 const note=h('div',{class:'g-notes','aria-live':'polite'});
 function showNotes(){
   const pro=(pick('picture',cfg().picture)||b.in_game.values.picture_mode)==='ps5-pro';
   const [w,hgt]=String(pick('resolution',opts.resolution)||'').split('x').map(Number);
   note.textContent=[page==='graphics' && pro && say('pro_help'),
     page==='graphics' && b.screen.width && (w>b.screen.width||hgt>b.screen.height) && say('pro_driver')].filter(Boolean).join(' ');
 }
 if(page==='graphics'){
   select('picture',say('pro_mode'),pick('picture',cfg().picture),['',...b.pictures.filter(p=>p!=='ps5-pro'||canPro())],
    v=>v?say('p_'+v):b.in_game.values.picture_mode==='ps5-pro'?say('as_game')+' (PS5 Pro)':say('as_game'),v=>{
      if(v==='ps5-pro'){change('ray_tracing','full');const rt=$('quick-ray_tracing');if(rt)rt.value='full'}
      else if(S.draft?.ray_tracing==='full'){delete S.draft.ray_tracing;const rt=$('quick-ray_tracing');if(rt)rt.value=opts.ray_tracing||''}
      showNotes()
    });
 }
 if(page==='performance'){
   select('profile',say('pf'),pick('profile',profileNow()),['',...b.profiles.map(p=>p.key)],k=>k==='current'?say('v_default'):k?say('pf_'+k):say('pf_custom'));
   select('vram',say('vram'),pick('vram',cfg().vram.profile),['auto','engine','custom'],k=>say('vram_'+k));
 }
 const keys=({graphics:['resolution','display_mode','hdr','texture_detail','ray_tracing','motion_blur'],
   nvidia:['upscaler','upscaler_mode','dlss_preset','upscaler_sharpening','ray_reconstruction','reflex','frame_generation'],
   performance:['frame_rate','vsync','draw_scale','crowd_density','traffic_density']})[page];
 for(const k of keys){
   const o=b.options.find(o=>o.key===k);
   if(!o)continue;
   const values=betaValues(k,o.values,b);
   const name=optionValue(k), label=say('o_'+k);
   const actual=b.in_game.values[k];
   const cur=pick(k,opts[k]);
   if(['motion_blur','vsync','ray_reconstruction'].includes(k)&&values.includes('on')&&values.includes('off')&&['off','on'].includes(cur||actual)){
     const sw=h('input',{type:'checkbox',class:'switch',id:'quick-'+k,'aria-label':label,checked:(cur||actual)==='on',onchange:e=>change(k,e.target.checked?'on':'off')});
     rows.push(h('label',{class:'g-row'},h('span',null,label),sw));
   }else if(['upscaler_sharpening','draw_scale','crowd_density','traffic_density'].includes(k)&&values.includes(cur||actual)){
     const ix=values.indexOf(cur||actual);
     const format=v=>k==='upscaler_sharpening'?(v==='off'?value(v):Math.round(Number(v)*100)+'%'):name(v);
     const out=h('output',null,format(values[ix]));
     const slider=h('input',{type:'range','aria-label':label,id:'quick-'+k,min:0,max:values.length-1,step:1,value:ix,
       oninput:e=>{const v=values[Number(e.target.value)];change(k,v);out.textContent=format(v);e.target.setAttribute('aria-valuetext',format(v))}});
     slider.setAttribute('aria-valuetext',out.textContent);
     rows.push(h('label',{class:'g-row'},h('span',null,label),h('span',{class:'g-range'},slider,out)));
   }else{
     select(k,label,cur,['',...values],v=>v?name(v):actual&&values.includes(actual)?(k==='resolution'?actual.replace('x',' \u00d7 '):name(actual))+' \u00b7 '+say('as_game'):say('as_game'),showNotes);
   }
 }
 showNotes();
 async function apply(){
   const next=structuredClone(cfg());
   const updates=S.draft||{};
   if(Object.hasOwn(updates,'picture')) setPicture(next,updates.picture);
   if(updates.profile){
     for(const k of profileKeys())delete next.experiments[k];
     Object.assign(next.experiments,b.profiles.find(p=>p.key===updates.profile).set);
   }
   if(updates.vram)next.vram.profile=updates.vram;
   for(const k of keys)if(Object.hasOwn(updates,k)){
     if(updates[k])next.options[k]=updates[k];else delete next.options[k]
   }
   const kept=await attempt('save_config',{config:next});
   if(kept===undefined)return;
   S.draft=null;
   await reload();await draw();toast(say('done'));
 }
 const reset=btn(say('pro_reset'),async()=>{
   S.draft=null;
   await saveAndReload(c=>{
     for(const o of b.options.filter(x=>x.page===page))delete c.options[o.key];
     if(page==='graphics'){c.picture='';if(b.fsr4xyz_available)c.fsr4xyz_enabled=false}
     if(page==='performance'){c.vram.profile='auto';for(const k of profileKeys())delete c.experiments[k]}
   });
 },'quiet');
 return h('div',{class:'quick-rows'},rows,note,h('div',{class:'g-actions'},btn(say('pro_apply'),apply,'primary'),reset));
}
function garage(page,parts){
 const group=Object.keys(garageGroups).find(k=>garageGroups[k].includes(page));
 const pages=garageGroups[group].filter(pageThere);
 const title=group==='saves'?vsLabel(0):group==='diag'?vsLabel(1):say('nav_'+group);
 const label=k=>k==='graphics'?say(toml()?'g_detail':'pro_quality'):k==='performance'?say('pro_tuning'):k==='settings'?say('tab_settings'):say('nav_'+k);
 const tabs=pages.length>1?h('div',{class:'g-tabs'},pages.map(k=>h('button',{type:'button','data-text':label(k),'aria-current':page===k?'page':null,onclick:()=>go(k)},label(k)))):null;
 const art=h('div',{class:'g-art','aria-hidden':'true'},h('img',{src:'garage/'+(artOf[page]||page)+'.jpg',alt:'',draggable:'false'}));
 art.style.setProperty('--start',(artStarts[artOf[page]||page]/7.2)+'%');
 const heading=h('h1',{class:'g-title','aria-label':title},lang==='en'?h('img',{alt:title,src:'garage/title-'+group+'.jpg'}):h('span',{class:/^A/i.test(title)?'lean':null,style:title.length>13?'font-size:min('+(62.4/title.length).toFixed(2)+'vw,'+(101.4/title.length).toFixed(2)+'vh)':null},title));
 const actions=parts[0]?.querySelector(':scope > .row-flex');
 const rest=parts.slice(1);
 const form=toml()?QUICK_OPTIONS[page]&&S.view:NEEDS_ENGINE.includes(page)&&S.boot.chosen;
 const more=form?h('details',{class:'g-more',open:S.advanced,ontoggle:e=>{if(S.page===page)S.advanced=e.target.open}},
   h('summary',null,say('pro_more')),h('p',{class:'note'},say('pro_autoSave')),rest):null;
 if(more)more.querySelector('summary').addEventListener('click',async e=>{
   if(!S.draft||more.open)return;
   e.preventDefault();
   if(await ask(say('pro_change'),{yes:say('pro_discard')})){S.draft=null;S.advanced=true;await draw();document.querySelector('.g-more')?.scrollIntoView({block:'start'})}
 });
 const content=h('div',{class:'g-scroll'},form?[toml()&&S.view.running&&runningNote(),toml()?optionEditor(page):garageEditor(page),more]:[actions,rest]);
 if(page==='news'){
   const fresh=toml()?[['options',say('nav_options'),say('news_options')],['achievements',say('nav_achievements'),say('news_achievements')],['pc',say('nav_pc'),say('news_pc')]]
     :[['graphics','PS5 Pro',say('pd_ps5-pro')],['nvidia','70%',say('v_70%')],['mods','Spotify Radio & VI Emotes',say('cm_title')]];
   content.prepend(h('div',{class:'g-news'},h('h2',null,'VIctory Suspect '+String(S.boot.version).replace('-beta',' Beta')),
     ...fresh.map(([p,k,d])=>h('button',{type:'button',onclick:()=>go(p)},icon(p),h('span',null,h('strong',null,k),h('small',null,d)),h('i',{class:'vs-chevron'})))));
 }
 return [art,h('section',{class:'g-inner'},heading,tabs,content)];
}

// ---- the launcher's music: a song of the player's own, from this PC. The launcher brings none. ----

const SONGS=['mp3','m4a','ogg','opus','flac','wav'];
/** The game opens: the song fades out, and stays where it was for whoever plays it again. */
function hushMusic(){
 $('music-box').hidden=true;
 $('music-key').setAttribute('aria-expanded','false');
 const audio=S.music;
 if(!audio||audio.paused||S.hush)return;
 const since=performance.now();
 S.hush=setInterval(()=>{
  const left=1-(performance.now()-since)/1500;
  if(left>0&&!audio.paused){audio.volume=S.loud*left;return}
  clearInterval(S.hush);S.hush=0;
  audio.pause();audio.volume=S.loud;
 },50);
}
async function initMusic(){
 S.musicInit=true;
 const key=$('music-key'), box=$('music-box'), audio=S.music=new Audio();
 const kept=(name,otherwise)=>{try{return localStorage.getItem('vs.music.'+name)??otherwise}catch{return otherwise}};
 const keep=(name,v)=>{try{localStorage.setItem('vs.music.'+name,v)}catch{}};
 const clock=s=>`${Math.floor(s/60)}:${String(s%60).padStart(2,'0')}`;
 // `2:50`, or seconds alone.
 const seconds=t=>{const m=/^\s*(?:(\d{1,3})\s*[:.,]\s*)?(\d{1,4})\s*$/.exec(t);return m?(Number(m[1])||0)*60+Number(m[2]):null};
 let song=null, url='', toggle=null;
 S.loud=audio.volume=Math.min(1,Math.max(0,Number(kept('volume','0.12'))||0));
 key.title=say('pro_music');key.setAttribute('aria-label',key.title);
 const play=async()=>{
  const now=song;
  if(!now||gameOpen())return;
  if(!url){
   const file=await attempt('music_bytes');
   // Changed, removed or loaded by another click meanwhile.
   if(!file||url||song!==now)return;
   url=URL.createObjectURL(new Blob([new Uint8Array(file)],{type:now.kind}));
   audio.src=url;
   audio.currentTime=now.from;
  }
  if(!gameOpen())await audio.play().catch(()=>{});
 };
 /** Back to the second it starts at; a shorter song starts at its start. */
 const begin=()=>{audio.currentTime=song&&song.from<audio.duration-1?song.from:0};
 const unload=()=>{
  audio.pause();audio.removeAttribute('src');audio.load();
  if(url)URL.revokeObjectURL(url);
  url='';
 };
 const choose=async()=>{
  const path=await T.dialog.open({filters:[{name:SONGS.join(', '),extensions:SONGS}]});
  const next=path&&await attempt('music_choose',{path});
  if(!next)return;
  unload();song=next;render();await play();
 };
 const remove=async()=>{
  if(await attempt('music_remove')===undefined)return;
  unload();song=null;render();
 };
 const from=async e=>{
  const now=song, second=seconds(e.target.value);
  if(second===null||second>=(audio.duration||Infinity)-1||await attempt('music_from',{second})===undefined){e.target.value=clock(now.from);return}
  now.from=second;e.target.value=clock(second);
  // Heard at once.
  if(url&&song===now)begin();
 };
 const lit=()=>{
  key.classList.toggle('listening',!audio.paused);
  if(toggle){toggle.textContent=say(audio.paused?'song_play':'song_pause');toggle.disabled=gameOpen()}
 };
 // The page is drawn again as the game opens and as it closes.
 S.musicLit=lit;
 const render=()=>{
  toggle=song&&btn('',async()=>{
   if(!audio.paused){audio.pause();return}
   if(S.engine.state!=='idle'||!await call('game_on').catch(()=>false))await play();
  },'quiet');
  const range=h('input',{type:'range',min:0,max:100,step:1,'aria-label':say('song_volume'),oninput:e=>loud(Number(e.target.value))}), shown=h('output');
  const loud=n=>{S.loud=audio.volume=Math.min(100,Math.max(0,n))/100;keep('volume',String(S.loud));told()};
  const told=()=>{range.value=Math.round(S.loud*100);shown.textContent=percent(Number(range.value))};
  const step=(sign,by)=>h('button',{type:'button',class:'step','aria-label':say('song_volume')+' '+sign,onclick:()=>loud(Math.round(S.loud*100)+by)},sign);
  told();
  box.replaceChildren(...[h('div',{class:'track-head'},h('b',{title:song?.name},song?song.name:say('pro_music')),toggle),
   song?h('div',{class:'track-head loud'},h('span',null,say('song_volume')),step('−',-5),range,step('+',5),shown)
    :h('p',{class:'note'},say('song_none')),
   song&&!song.fixed&&h('label',{class:'track-head'},say('song_from'),h('input',{type:'text',maxlength:7,value:clock(song.from),onchange:from})),
   song&&h('label',{class:'track-head'},say('pro_auto'),h('input',{type:'checkbox',class:'switch',checked:kept('start','on')!=='off',
     onchange:e=>keep('start',e.target.checked?'on':'off')})),
   !song?.fixed&&h('div',{class:'row-flex'},btn(say(song?'song_change':'song_choose'),choose,'quiet'),song&&btn(say('song_remove'),remove,'quiet'))].filter(Boolean));
  lit();
 };
 // The keyboard's media keys start it too: not over the game.
 audio.addEventListener('play',()=>{if(gameOpen())audio.pause();lit()});
 audio.addEventListener('pause',()=>{if(!audio.ended)lit()});
 audio.addEventListener('loadedmetadata',()=>{if(song&&song.from>=audio.duration-1)begin()});
 // Over and over, from the second the player chose.
 audio.addEventListener('ended',()=>{begin();play()});
 // A game that a shortcut or Steam started is not told to this window.
 // Seen twice in a row: the engine's program also runs for a moment by itself, as for the driver's profile.
 let seen=false;
 setInterval(async()=>{
  const on=!audio.paused&&S.engine.state==='idle'&&await call('game_on').catch(()=>false);
  if(on&&seen&&S.engine.state==='idle')hushMusic();
  seen=on;
 },3000);
 audio.addEventListener('error',()=>{if(!url)return;audio.pause();render();toast(say('e_song_kind'),true)});
 // Drawn again as it opens: the language may be another by now.
 const show=open=>{if(open){key.title=say('pro_music');key.setAttribute('aria-label',key.title);render()}box.hidden=!open;key.setAttribute('aria-expanded',String(open))};
 key.addEventListener('click',()=>show(box.hidden));
 document.addEventListener('pointerdown',e=>{if(!key.contains(e.target)&&!box.contains(e.target))show(false)});
 document.addEventListener('keydown',e=>{if(e.key==='Escape')show(false)});
 render();
 song=await attempt('music_song');
 render();
 if(kept('start','on')!=='off')await play();
}
let drawing = 0;
/** Draws the page; a later call wins over one still reading its data. */
async function draw(top) {
  const mine = ++drawing;
  const page = S.page;
  const parts = await pageOf(page)();
  if (mine !== drawing) return;
  const main = $('main');
  // What was being used keeps the focus in the page drawn again.
  const used = main.contains(document.activeElement) && document.activeElement.closest('[data-focus]')?.dataset.focus;
  const at = top ? 0 : main.scrollTop;
  const innerAt=top?0:main.querySelector('.g-scroll')?.scrollTop||0;
  const el = h('div', { class: 'page' }, page==='play' ? parts : garage(page,parts));
  if(gameOpen()) hushMusic();
  S.musicLit?.();
  if(page==='play' && !S.musicInit) initMusic();
  if(page!=='play') {
    const foot=vsHome(S.boot,S.latestSession).querySelector('footer');
    for (const b of foot.querySelectorAll('.vs-device,#vs-status')) b.addEventListener('click',async()=>{await go('play');if(S.page==='play')vsToggleInfo(true)});
    el.append(foot);
  }
  if (!top) el.style.animation = 'none';
  const previous = !top && window.SuspectMotion.capture();
  main.replaceChildren(el);
  window.SuspectMotion.mount(main, previous);
  main.scrollTop = at;
  if(innerAt&&main.querySelector('.g-scroll'))main.querySelector('.g-scroll').scrollTop=innerAt;
  const back = used && main.querySelector(`[data-focus="${CSS.escape(used)}"]`);
  if (back) (back.matches('.seg') ? back.querySelector('[aria-pressed=true]') : back)?.focus({ preventScroll: true });
  nav();
}

async function go(page) {
  vsCloseMenus();
  if (S.draft && S.page !== page && !(await ask(say('pro_change'), { yes: say('pro_discard') }))) return;
  if (S.page !== page) { S.draft=null; S.advanced=false; }
  if (!pageThere(page)) page = 'settings';
  S.page = page;
  // The game's menu may have written the file since.
  S.view = null;
  nav();
  if (['play', 'nvidia', 'pc'].includes(page)) await refreshChecks();
  if (page === 'mods') await reload();
  await draw(true);
}

async function start() {
  document.querySelector('.vs-mark').addEventListener('click',()=>go('play'));
  const heroArt=new Image();
  heroArt.src='vs-cover.png';
  const picture=heroArt.decode().catch(()=>{});
  $('splash-text').textContent = say('loading');
  $('btn-min').addEventListener('click', () => win.minimize());
  $('btn-max').addEventListener('click', () => win.toggleMaximize());
  $('btn-close').addEventListener('click', () => win.close());
  for (const which of ['x', 'tiktok', 'patreon', 'discord', 'fluxer']) $(`btn-${which}`).addEventListener('click', () => attempt('open_link', { which }));
  T.event.listen('engine', async ({ payload: p }) => {
    const old = S.engine;
    if (p.state === 'preparing' || p.state === 'running') {
      if (p.state === 'running') hushMusic();
      S.engine = p;
      // Often: only the button's part is drawn again.
      if (S.page === 'play' && old.state === p.state && $('play-slot')) $('play-slot').replaceChildren(...playButton());
      else if (S.page === 'play') draw();
      return;
    }
    S.engine = { state: 'idle' };
    S.quick = null;
    S.cache = null;
    if (p.state === 'failed') toast(errorText(p.message), true);
    await reload(true);
    await refreshChecks();
    draw();
  });
  T.event.listen('session', ({ payload }) => { S.open = payload.id; });
  T.event.listen('download', ({ payload }) => {
    S.down = payload;
    if ($('down')) $('down').replaceWith(downPanel());
  });
  try {
    S.boot = await call('boot', { again: false });
  } catch (e) {
    $('splash').classList.add('failed');
    await attempt('ready',{failed:true});
    $('splash-text').textContent = `${say('loading_failed')}: ${e}`;
    return;
  }
  applyLanguage(cfg().lang || S.boot.windows_lang);
  titleBar();
  await go('play');
  await Promise.race([picture,new Promise(resolve=>setTimeout(resolve,3000))]);
  $('splash').classList.add('gone');
  await attempt('ready');
  // Opened by a start from a desktop shortcut or Steam: why, and the preparation it needs is started here, with its progress.
  S.quick = await attempt('quick_reason');
  if (S.quick === 'prepare_first') doPlay(false, true);
  else if (S.quick) draw();
  if (cfg().check_updates) checkUpdates(true);
}
start().catch(async e=>{
  $('splash').classList.remove('gone');
  $('splash').classList.add('failed');
  $('splash-text').textContent=`${say('loading_failed')}: ${e}`;
  await attempt('ready',{failed:true});
});
