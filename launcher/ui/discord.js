// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
// What Discord shows while the game runs: the setting, and a preview of it. `discord.rs` keeps the choice and writes the
// card for the engine. Discord only shows pictures that have a public address: the jokes' are this repository's.

const JOKE_PICTURES = 'https://raw.githubusercontent.com/scuba0620/scuba-launcher/main/launcher/ui/joke-';
/** `kind`: 0 Playing, 2 Listening to, 3 Watching, 5 Competing in. */
const JOKES = [
  { id: 'spreadsheet', picture: 'spreadsheet', label: 'Spreadsheet boss fight', kind: 0, name: 'Spreadsheet Simulator VI', details: 'Boss fight: the quarterly budget', state: 'Weapon: VLOOKUP', image_text: 'Row 6 has fallen' },
  { id: 'grass', picture: 'grass', label: 'Touching grass', kind: 0, name: 'Touching Grass', details: 'Graphics: 10/10, no loading screens', state: 'Bugs: mostly ants', image_text: 'It is greener out here' },
  { id: 'seven', picture: 'seven', label: 'Waiting for GTA VII', kind: 0, name: 'Waiting for GTA VII', details: 'Day 1 of about 4,700', state: 'Trailer watched: 0 times, there is none', image_text: 'Any decade now' },
  { id: 'aussie', picture: 'aussie', label: 'Dog driving school', kind: 0, name: 'Dog Driving School', details: 'The Aussie has the wheel', state: '14 hydrants visited, 0 exams passed', image_text: 'Scuba, learner driver' },
  { id: 'odin', picture: 'odin', label: 'Bernadoodle simulator', kind: 0, name: 'Bernadoodle Simulator', details: 'Main quest: find the tennis ball', state: 'It was under the couch', image_text: 'Odin, level 99 good boy' },
  { id: 'homework', picture: 'homework', label: 'Definitely homework', kind: 0, name: 'Definitely Homework', details: 'Chapter 6: Advanced Traffic', state: 'Due yesterday', image_text: 'The dog ate the rest' },
  { id: 'parking', picture: 'parking', label: 'Parallel parking finals', kind: 5, name: 'Parallel Parking Finals', details: 'Attempt 47', state: 'The cone started it', image_text: 'Technically between the lines' },
  { id: 'heater', picture: 'heater', label: 'Space heater simulator', kind: 0, name: 'Space Heater Simulator', details: 'GPU at 99%, room at 31 °C', state: 'Heating bill: $0', image_text: 'Ray traced warmth' },
];
const jokeCard = ({ kind, name, details, state, image_text, picture }) => ({ kind, name, details, state, image: `${JOKE_PICTURES}${picture}.png`, image_text, badge: '', badge_text: '', no_time: false });
const NO_CARD = { kind: 0, name: '', details: '', state: '', image: '', image_text: '', badge: '', badge_text: '', no_time: false };
const GAME_NAME = 'Grand Theft Auto VI';
const KIND_WORDS = [[0, 'Playing'], [5, 'Competing in'], [3, 'Watching'], [2, 'Listening to']];

const presence = () => ({ mode: '', joke: '', ...cfg().discord, own: { ...NO_CARD, ...cfg().discord?.own } });
const jokeOf = (p) => JOKES.find((j) => j.id === p.joke) || JOKES[0];
const shownCard = (p) => (p.mode === 'own' ? p.own : p.mode === 'joke' ? jokeCard(jokeOf(p)) : NO_CARD);

// ---- pictures ----

/** What the window has of each address: a `data:` address, '' while it is on its way, null when there is none. */
const discordPictures = new Map();
/** The panel last made. A picture can arrive while its page is still being put together, before it is in the window. */
let discordBox = null;
/** The picture of an address for the preview; '' is the game's icon, which Discord has. */
function pictureOf(url) {
  if (url.startsWith(JOKE_PICTURES)) return `joke-${url.slice(JOKE_PICTURES.length)}`;
  if (!discordPictures.has(url)) {
    discordPictures.set(url, '');
    call('discord_picture', { url }).then((data) => discordPictures.set(url, data || null), () => discordPictures.set(url, null)).then(() => {
      drawPresence();
      const data = discordPictures.get(url);
      for (const drop of discordBox?.querySelectorAll('.dc-drop') || []) if (data && drop.getAttribute('data-picture') === url) drop.replaceChildren(h('img', { src: data, alt: '' }));
    });
  }
  return discordPictures.get(url);
}

const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
/** The file as a square picture of at most 1024, without what else a photo's file says (place, camera). A GIF stays as it is, so that it moves. */
async function squared(file) {
  const asData = (blob) => new Promise((done, failed) => { const r = new FileReader(); r.onload = () => done(r.result); r.onerror = () => failed(new Error('picture_wrong')); r.readAsDataURL(blob); });
  if (file.type === 'image/gif') return asData(file);
  const bitmap = await createImageBitmap(file).catch(() => { throw new Error('picture_wrong'); });
  const side = Math.min(bitmap.width, bitmap.height), to = Math.min(side, 1024);
  const canvas = Object.assign(document.createElement('canvas'), { width: to, height: to });
  canvas.getContext('2d').drawImage(bitmap, (bitmap.width - side) / 2, (bitmap.height - side) / 2, side, side, 0, 0, to, to);
  return canvas.toDataURL('image/png');
}
const PICTURE_ERRORS = { picture_wrong: 'That is not a picture Discord can show. Use a PNG, JPG, WebP or GIF.', picture_large: 'That picture is too large. The most is 8 MB.', picture_address: 'That link does not work. It has to start with https:// and be under 256 characters.', offline: 'The picture could not be reached. Check your connection and try again.', upload_failed: 'Catbox did not take the picture. Try again in a moment, or paste a link to a picture instead.' };
const pictureError = (e) => toast(PICTURE_ERRORS[String(e?.message ?? e)] || errorText(e), true);

/** A dropped or chosen file: uploaded, after the player was told once what that means, and put in the card. */
async function takePicture(slot, file) {
  if (!file || S.discordBusy) return;
  if (!PICTURE_TYPES.includes(file.type)) return pictureError('picture_wrong');
  if (!cfg().discord?.told) {
    if (!(await ask('Discord can only show pictures that are on the internet, so this one is uploaded to catbox.moe, a free picture host. Anyone with its link can open it, and Scuba cannot delete it afterwards. Don’t use anything private.', { yes: 'Upload' }))) return;
    await savePresence((p) => { p.told = true; });
  }
  S.discordBusy = slot;
  await draw();
  try {
    const data = await squared(file);
    const url = await call('discord_upload', { picture: data.slice(data.indexOf(',') + 1) });
    discordPictures.set(url, data);
    await savePresence((p) => { p.own[slot] = url; });
  } catch (e) {
    pictureError(e);
  } finally {
    S.discordBusy = '';
    await draw();
  }
}
async function linkPicture(slot) {
  const text = await askPictureLink();
  if (!text) return;
  try {
    discordPictures.set(text, await call('discord_picture', { url: text }));
    await savePresence((p) => { p.own[slot] = text; });
    if (presence().own[slot] !== text) discordPictures.set(presence().own[slot], discordPictures.get(text));
  } catch (e) {
    discordPictures.delete(text);
    pictureError(e);
  }
  draw();
}
const askPictureLink = async () => ((await dialog('Link to the picture (https://…)', { input: '', most: 256 })) || '').trim();

// A file let go beside a slot would be opened in place of the window's page.
for (const name of ['dragover', 'drop']) document.addEventListener(name, (e) => e.preventDefault());

// ---- the setting ----

async function savePresence(change) {
  await save((c) => {
    const p = presence();
    change(p);
    p.joke_card = p.mode === 'joke' ? jokeCard(jokeOf(p)) : p.joke_card || NO_CARD;
    c.discord = p;
  });
}

/** As Discord shows it on a profile, and in the list of a server. */
function presenceCard(card, on) {
  const name = card.name.trim() || GAME_NAME;
  const picture = pictureOf(card.image), badge = card.image && card.badge && pictureOf(card.badge);
  const verb = KIND_WORDS.find(([k]) => k === card.kind)?.[1] || 'Playing';
  const face = (cls) => h('i', { class: `dc-face ${cls}`, 'aria-hidden': 'true' }, h('img', { src: cfg().odin ? 'odin.svg' : 'mark.svg', alt: '' }));
  return [
    h('div', { class: 'dc-card' }, h('div', { class: 'dc-top' }), face('large'), h('div', { class: 'dc-who' }, h('b', null, 'You'), h('span', null, 'as your friends see you')),
      h('div', { class: 'dc-activity' }, on ? [h('div', { class: 'dc-verb' }, verb),
        h('div', { class: 'dc-row' }, h('div', { class: 'dc-art', title: card.image ? card.image_text || null : null }, picture ? h('img', { src: picture, alt: '' }) : h('span', null, 'VI'), badge && h('img', { class: 'dc-badge', src: badge, alt: '', title: card.badge_text || null })),
          h('div', { class: 'dc-words' }, h('b', null, name), card.details.trim() && h('span', null, card.details), card.state.trim() && h('span', null, card.state), !card.no_time && h('span', { class: 'dc-time num' }, '12:34')))] : h('div', { class: 'dc-verb' }, 'Nothing is shown'))),
    h('div', { class: 'dc-card dc-member' }, face('small'), h('div', { class: 'dc-words' }, h('b', null, 'You'), on && h('span', null, `${verb} `, h('strong', null, name)))),
  ];
}
/** The preview again, without the page: a text that is being written keeps its place. */
function drawPresence(card) {
  const at = discordBox?.querySelector('#discord-preview');
  if (at) at.replaceChildren(...presenceCard(card || shownCard(presence()), presenceOn()));
}
const PRESENCE = 'scuba.discord_presence';
const presenceOn = () => chosenOf(optionById(PRESENCE)) !== 'off';

function pictureSlot(slot, name, about, own) {
  const url = own[slot], busy = S.discordBusy === slot, picture = url && pictureOf(url);
  const pick = h('input', { type: 'file', accept: PICTURE_TYPES.join(','), hidden: true, onchange: (e) => takePicture(slot, e.target.files[0]) });
  const over = (on) => (e) => { e.preventDefault(); e.currentTarget.classList.toggle('over', on); };
  const drop = h('button', { type: 'button', class: 'dc-drop', 'data-picture': url, 'data-focus': `discord-${slot}`, disabled: !!S.discordBusy, 'aria-label': `${name}: choose a picture`, onclick: () => pick.click(), ondragenter: over(true), ondragover: over(true), ondragleave: over(false),
    ondrop: (e) => { over(false)(e); return takePicture(slot, e.dataTransfer.files[0]); } }, picture ? h('img', { src: picture, alt: '' }) : h('span', null, busy ? 'Uploading' : 'Drop a picture'));
  return h('div', { class: 'dc-slot' }, drop, pick, h('div', null, h('div', { class: 'name' }, name), h('div', { class: 'hint' }, about),
    h('div', { class: 'row-flex' }, btn('Paste a link', () => linkPicture(slot), 'quiet', { disabled: !!S.discordBusy }), url && btn('Remove', async () => { await savePresence((p) => { p.own[slot] = ''; }); draw(); }, 'quiet', { disabled: !!S.discordBusy }))));
}

function ownCard(p) {
  const field = (key, name, hint) => h('label', { class: 'dc-field' }, h('span', null, name), h('input', { type: 'text', maxlength: 128, value: p.own[key], placeholder: hint, 'data-focus': `discord-${key}`,
    oninput: (e) => { p.own[key] = e.target.value; drawPresence(p.own); }, onchange: (e) => { const text = e.target.value; return savePresence((now) => { now.own[key] = text; }); } }));
  return h('div', { class: 'dc-own' },
    h('label', { class: 'dc-field' }, h('span', null, 'Starts with'), h('select', { 'data-focus': 'discord-kind', onchange: async (e) => { const kind = Number(e.target.value); await savePresence((now) => { now.own.kind = kind; }); drawPresence(); } }, KIND_WORDS.map(([k, word]) => h('option', { value: k, selected: k === p.own.kind }, word)))),
    field('name', 'Title', GAME_NAME), field('details', 'First line', 'Causing traffic'), field('state', 'Second line', 'With style'),
    h('p', { class: 'note dc-told' }, 'Pictures you drop here are uploaded to catbox.moe and become public: anyone with the link can see them, and they cannot be deleted from Scuba.'),
    pictureSlot('image', 'Large picture', 'PNG, JPG, WebP or GIF. Without one, Discord shows the game’s icon.', p.own), p.own.image && field('image_text', 'Text under the pointer', 'Shown over the large picture'),
    p.own.image && pictureSlot('badge', 'Small picture', 'A round one over the corner of the large one.', p.own), p.own.image && p.own.badge && field('badge_text', 'Text under the pointer', 'Shown over the small picture'),
    optionRow('Show how long you have played', null, h('input', { type: 'checkbox', class: 'switch', 'data-focus': 'discord-time', checked: !p.own.no_time, onchange: async (e) => { const on = e.target.checked; await savePresence((now) => { now.own.no_time = !on; }); drawPresence(); } })));
}

const PRESENCE_MODES = [['', 'Official GTA VI', 'The game’s own name and icon, like any other game'], ['joke', 'Joke', 'Pick one of ours'], ['own', 'Your own', 'Your words and pictures']];
function discordPanel() {
  const row = optionById(PRESENCE);
  if (!row) return null;
  const p = presence();
  const choose = async (mode) => { await savePresence((now) => { now.mode = mode; }); await draw(); };
  const joke = jokeOf(p);
  discordBox = panel('Discord status', 'Open the Discord app on this PC, and let it share your activity in its settings. What you change here shows up within seconds, also during a game.',
    optionRows([row]),
    h('div', { class: 'dc' }, h('div', { class: 'dc-choose' },
      h('div', { class: 'dc-modes', role: 'group', 'aria-label': 'Discord status' }, PRESENCE_MODES.map(([mode, name, about]) => h('button', { type: 'button', class: 'card', 'data-focus': `discord-mode-${mode}`, 'aria-pressed': String(mode === (p.mode || '')), onclick: () => choose(mode) }, h('b', null, name), h('span', null, about)))),
      p.mode === 'joke' && h('label', { class: 'dc-field' }, h('span', null, 'Joke'), h('select', { 'data-focus': 'discord-joke', onchange: async (e) => { const id = e.target.value; await savePresence((now) => { now.joke = id; }); drawPresence(); } }, JOKES.map((j) => h('option', { value: j.id, selected: j === joke }, j.label)))),
      p.mode === 'own' && ownCard(p)),
    h('div', { class: 'dc-side' }, h('div', { class: 'note' }, 'Preview'), h('div', { id: 'discord-preview' }, presenceCard(shownCard(p), presenceOn())))));
  return discordBox;
}
