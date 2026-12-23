// SPDX-License-Identifier: GPL-3.0-or-later
// The rim of a piece of floating glass bends what is behind it, as a thick pane with a round edge does. A picture of how
// far each point is moved is drawn once for the size of the pane and given to an SVG filter; where the browser does not
// take one for what is behind an element, glass.css only softens it.
'use strict';

/** How far the edge reaches in, and how far it moves what is behind it, in pixels. */
const RIM = 34, BEND = 62;

/** For each point of a pane `w` x `h` with corners of `r`: red and green say how far across and down its light comes from. */
function bendMap(w, h, r) {
  const canvas = document.createElement('canvas');
  const scale = 0.5, cw = Math.max(1, Math.round(w * scale)), ch = Math.max(1, Math.round(h * scale));
  canvas.width = cw; canvas.height = ch;
  const ctx = canvas.getContext('2d'), image = ctx.createImageData(cw, ch), d = image.data;
  for (let j = 0, at = 0; j < ch; j++) {
    for (let i = 0; i < cw; i++, at += 4) {
      const x = (i + 0.5) / scale - w / 2, y = (j + 0.5) / scale - h / 2;
      const qx = Math.abs(x) - (w / 2 - r), qy = Math.abs(y) - (h / 2 - r);
      const ox = Math.max(qx, 0), oy = Math.max(qy, 0), len = Math.hypot(ox, oy);
      const inside = -(len + Math.min(Math.max(qx, qy), 0) - r);
      // Out of the edge, the way the pane's surface leans there.
      let nx = len > 0 ? ox / len : qx > qy ? 1 : 0, ny = len > 0 ? oy / len : qx > qy ? 0 : 1;
      nx *= Math.sign(x); ny *= Math.sign(y);
      const t = Math.min(1, Math.max(0, 1 - inside / RIM)), lean = 1 - Math.sqrt(1 - t * t);
      d[at] = 128 - 127 * nx * lean; d[at + 1] = 128 - 127 * ny * lean; d[at + 2] = 128; d[at + 3] = 255;
    }
  }
  ctx.putImageData(image, 0, 0);
  return canvas.toDataURL();
}

function liquid(pane, name) {
  if (typeof ResizeObserver === 'undefined' || !CSS.supports('backdrop-filter', 'url(#x)')) return;
  const NS = 'http://www.w3.org/2000/svg';
  const make = (tag, attrs) => {
    const node = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
    return node;
  };
  const svg = make('svg', { width: 0, height: 0, 'aria-hidden': 'true', style: 'position:absolute' });
  const filter = make('filter', { id: name, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', x: 0, y: 0, 'color-interpolation-filters': 'sRGB' });
  const map = make('feImage', { x: 0, y: 0, preserveAspectRatio: 'none', result: 'map' });
  filter.append(make('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: 5, result: 'soft' }), map, make('feDisplacementMap', { in: 'soft', in2: 'map', scale: 2 * BEND, xChannelSelector: 'R', yChannelSelector: 'G' }));
  svg.append(filter);
  document.body.append(svg);
  let was = '', wait = 0;
  new ResizeObserver(() => {
    clearTimeout(wait);
    wait = setTimeout(() => {
      const w = pane.offsetWidth, h = pane.offsetHeight, size = `${w}x${h}`;
      if (size === was || !w || !h) return;
      was = size;
      map.setAttribute('href', bendMap(w, h, Number.parseFloat(getComputedStyle(pane).borderTopLeftRadius) || 0));
      for (const node of [filter, map]) { node.setAttribute('width', w); node.setAttribute('height', h); }
      pane.style.setProperty('--lens', `url(#${name})`);
    }, was ? 120 : 0);
  }).observe(pane);
}

if (typeof document !== 'undefined' && document.querySelector) {
  const side = document.querySelector('.side');
  if (side) liquid(side, 'lens-side');
}
