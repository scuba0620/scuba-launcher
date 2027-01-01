// SPDX-License-Identifier: GPL-3.0-or-later
// What floats is a pane of glass with a round edge. Its middle frosts what is behind it, so that words on it stay easy to
// read; its rim is clear and bends what is behind it, red a little less than blue, as real glass does. How far each point
// is moved is worked out once for the size of the pane, drawn into a picture and given to an SVG filter; where the browser
// does not take one for what is behind an element, glass.css only softens it.
'use strict';

/** In pixels: how wide the round edge is, how far it moves what is behind it at most, and how soft the middle is. */
const RIM = 30, BEND = 58, FROST = 12;
/** Glass bends light by this much more than air does. */
const INDEX = 1.5;

/** How far light is moved at `t` of the way in from the edge (0 to 1), by Snell's law on a rounded edge: 1 at the most. */
const bent = (() => {
  const height = (t) => (1 - (1 - t) ** 4) ** 0.25, N = 64, table = [];
  for (let i = 0; i <= N; i++) {
    const t = Math.max(i / N, 0.02), slope = (height(Math.min(1, t + 0.005)) - height(t - 0.005)) / (Math.min(1, t + 0.005) - t + 0.005);
    const into = Math.atan(slope), turned = into - Math.asin(Math.sin(into) / INDEX);
    table.push((height(t) + 0.35) * Math.tan(turned));
  }
  const most = Math.max(...table);
  return (t) => (t >= 1 ? 0 : table[Math.round(t * N)] / most);
})();

/** For each point of a pane `w` x `h` with corners of `r`: red and green say how far across and down its light comes from,
    blue how much of the clear rim is seen there. */
function bendMap(w, h, r) {
  const canvas = document.createElement('canvas');
  const scale = Math.min(1, 900 / Math.max(w, h)), cw = Math.max(1, Math.round(w * scale)), ch = Math.max(1, Math.round(h * scale));
  canvas.width = cw; canvas.height = ch;
  const ctx = canvas.getContext('2d'), image = ctx.createImageData(cw, ch), d = image.data;
  const round = Math.min(r, w / 2, h / 2), rim = Math.min(RIM, w / 2, h / 2);
  for (let j = 0, at = 0; j < ch; j++) {
    for (let i = 0; i < cw; i++, at += 4) {
      const x = (i + 0.5) / scale - w / 2, y = (j + 0.5) / scale - h / 2;
      const qx = Math.abs(x) - (w / 2 - round), qy = Math.abs(y) - (h / 2 - round);
      const ox = Math.max(qx, 0), oy = Math.max(qy, 0), len = Math.hypot(ox, oy);
      const inside = round - len - Math.min(Math.max(qx, qy), 0), t = Math.min(1, Math.max(0, inside / rim));
      // Out of the edge, the way the pane's surface leans there.
      const nx = (len > 0 ? ox / len : qx > qy ? 1 : 0) * Math.sign(x), ny = (len > 0 ? oy / len : qx > qy ? 0 : 1) * Math.sign(y);
      const far = bent(t), clear = (1 - t) ** 1.5;
      d[at] = 128 - 127 * nx * far; d[at + 1] = 128 - 127 * ny * far; d[at + 2] = 255 * clear; d[at + 3] = 255;
    }
  }
  ctx.putImageData(image, 0, 0);
  return canvas.toDataURL();
}

const panes = new Map();

/** Makes `pane` bend what is behind it, at every size it takes. */
function liquid(pane) {
  if (!pane || panes.has(pane) || typeof ResizeObserver === 'undefined' || !CSS.supports('backdrop-filter', 'url(#x)')) return;
  const name = `lens-${++liquid.count}`;
  const make = (tag, attrs, ...children) => {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
    node.append(...children);
    return node;
  };
  const map = make('feImage', { x: 0, y: 0, preserveAspectRatio: 'none', result: 'map' });
  // One color at a time, each moved a little further than the one before.
  const color = (row, by, out) => [
    make('feDisplacementMap', { in: 'near', in2: 'map', scale: 2 * BEND * by, xChannelSelector: 'R', yChannelSelector: 'G', result: `moved-${out}` }),
    make('feColorMatrix', { in: `moved-${out}`, values: [0, 1, 2].map((n) => (n === row ? [0, 1, 2].map((m) => +(m === row)).join(' ') : '0 0 0') + ' 0 0').join(' ') + ' 0 0 0 1 0', result: out })];
  const filter = make('filter', { id: name, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', x: 0, y: 0, 'color-interpolation-filters': 'sRGB' },
    map,
    make('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: FROST, edgeMode: 'duplicate', result: 'frost' }),
    make('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: 1.6, edgeMode: 'duplicate', result: 'near' }),
    ...color(0, 0.92, 'red'), ...color(1, 1, 'green'), ...color(2, 1.08, 'blue'),
    make('feBlend', { in: 'red', in2: 'green', mode: 'screen', result: 'two' }), make('feBlend', { in: 'two', in2: 'blue', mode: 'screen', result: 'rim' }),
    make('feColorMatrix', { in: 'map', values: '0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0', result: 'where' }),
    make('feComposite', { in: 'rim', in2: 'where', operator: 'in', result: 'edge' }),
    make('feComposite', { in: 'edge', in2: 'frost', operator: 'over' }));
  const svg = make('svg', { width: 0, height: 0, 'aria-hidden': 'true', style: 'position:absolute' }, filter);
  document.body.append(svg);
  let was = '', wait = 0;
  const fit = async () => {
    const w = pane.offsetWidth, h = pane.offsetHeight, size = `${w}x${h}`;
    if (size === was || w < 40 || h < 24) return;
    was = size;
    // Read before it is used: a filter whose picture is still on its way shows nothing at all.
    const picture = new Image();
    picture.src = bendMap(w, h, Number.parseFloat(getComputedStyle(pane).borderTopLeftRadius) || 0);
    try { await picture.decode(); } catch { return; }
    if (size !== was || !svg.isConnected) return;
    map.setAttribute('href', picture.src);
    for (const node of [filter, map]) { node.setAttribute('width', w); node.setAttribute('height', h); }
    pane.style.setProperty('--lens', `url(#${name})`);
  };
  const watch = new ResizeObserver(() => { clearTimeout(wait); if (was) wait = setTimeout(fit, 120); else fit(); });
  watch.observe(pane);
  panes.set(pane, () => { clearTimeout(wait); watch.disconnect(); svg.remove(); });
}
liquid.count = 0;

if (typeof document !== 'undefined' && document.querySelector) {
  // The sidebar and the music box are there from the start; a dialog and the "Apply" bar come and go.
  const look = () => {
    for (const [pane, drop] of panes) if (!pane.isConnected) { drop(); panes.delete(pane); }
    for (const pane of document.querySelectorAll('.side, #music-box, #apply-bar, .dialog')) liquid(pane);
  };
  look();
  for (const place of [document.body, document.querySelector('#modal')]) if (place) new MutationObserver(look).observe(place, { childList: true });

  // The light under the pointer, for glass.css: where it is on the thing it is over.
  let over = [], event = null;
  const light = () => {
    const e = event;
    event = null;
    const now = [e.target.closest?.('.btn, .play, .card'), e.target.closest?.('.side, .dialog, #music-box, #apply-bar')].filter(Boolean);
    for (const el of over) if (!now.includes(el)) for (const k of ['--mx', '--my']) el.style.removeProperty(k);
    for (const el of now) {
      const box = el.getBoundingClientRect();
      el.style.setProperty('--mx', `${Math.round(e.clientX - box.left)}px`);
      el.style.setProperty('--my', `${Math.round(e.clientY - box.top)}px`);
    }
    over = now;
  };
  document.addEventListener('pointermove', (e) => { if (!event) requestAnimationFrame(light); event = e; }, { passive: true });
}
