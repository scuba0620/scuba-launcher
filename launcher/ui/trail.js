// SPDX-License-Identifier: GPL-3.0-or-later
// A thin green trail behind the mouse. One sheet over the window that takes no clicks. It is there, and
// drawn, only while the mouse moves and the quarter of a second after; only the piece it touches is wiped.
// None with Windows' animations off, nor while the game is open.
(() => {
  'use strict';
  const LIFE = 280, MOST = 40, WIDE = 3.2;
  const still = matchMedia('(prefers-reduced-motion: reduce), (forced-colors: active)');
  const sheet = document.createElement('canvas');
  sheet.id = 'trail';
  sheet.setAttribute('aria-hidden', 'true');
  sheet.hidden = true;
  document.body.append(sheet);
  const pen = sheet.getContext('2d');
  let scale = 1, points = [], frame = 0, last = null;

  function fit() {
    // Fine lines on a dense screen, and never more than a full HD sheet or so.
    scale = Math.min(devicePixelRatio || 1, Math.max(1, Math.sqrt(2.6e6 / (innerWidth * innerHeight))));
    sheet.width = Math.round(innerWidth * scale);
    sheet.height = Math.round(innerHeight * scale);
    last = null;
  }
  function add(x, y, t) {
    const p = points.at(-1);
    if (p && Math.hypot(x - p.x, y - p.y) < 2) { p.t = t; return; }
    points.push({ x, y, t });
    if (points.length > MOST) points.shift();
  }
  /** The ribbon through the points, `wide` at the mouse and nothing at its end. */
  function ribbon(at, wide) {
    const one = [], other = [];
    at.forEach((p, i) => {
      const a = at[Math.max(0, i - 1)], b = at[Math.min(at.length - 1, i + 1)];
      const long = Math.hypot(b.x - a.x, b.y - a.y) || 1, half = wide * p.left * p.left / 2;
      const nx = -(b.y - a.y) / long * half, ny = (b.x - a.x) / long * half;
      one.push([p.x + nx, p.y + ny]);
      other.push([p.x - nx, p.y - ny]);
    });
    const along = (side) => {
      for (let i = 1; i < side.length - 1; i++) pen.quadraticCurveTo(...side[i], (side[i][0] + side[i + 1][0]) / 2, (side[i][1] + side[i + 1][1]) / 2);
      pen.lineTo(...side.at(-1));
    };
    const head = at.at(-1), way = Math.atan2(head.y - at.at(-2).y, head.x - at.at(-2).x);
    pen.beginPath();
    pen.moveTo(...one[0]);
    along(one);
    pen.arc(head.x, head.y, wide * head.left * head.left / 2, way + Math.PI / 2, way - Math.PI / 2, true);
    pen.lineTo(...other.at(-1));
    along(other.reverse());
    pen.closePath();
    pen.fill();
  }
  function draw(now) {
    frame = 0;
    pen.setTransform(1, 0, 0, 1, 0, 0);
    if (last) pen.clearRect(...last);
    last = null;
    while (points.length && now - points[0].t > LIFE) points.shift();
    if (!points.length) { sheet.hidden = true; return; }
    if (points.length > 1) {
      const at = points.map((p) => ({ x: p.x, y: p.y, left: Math.max(0, Math.min(1, 1 - (now - p.t) / LIFE)) }));
      const xs = at.map((p) => p.x), ys = at.map((p) => p.y), room = WIDE * 3 + 2;
      const [l, t] = [Math.min(...xs) - room, Math.min(...ys) - room], [r, b] = [Math.max(...xs) + room, Math.max(...ys) + room];
      last = [Math.floor(l * scale), Math.floor(t * scale), Math.ceil((r - l) * scale) + 1, Math.ceil((b - t) * scale) + 1];
      pen.setTransform(scale, 0, 0, scale, 0, 0);
      const end = at[0], head = at.at(-1), fade = pen.createLinearGradient(end.x, end.y, head.x, head.y);
      fade.addColorStop(0, 'rgba(185, 245, 41, 0)');
      fade.addColorStop(1, 'rgba(185, 245, 41, .75)');
      pen.fillStyle = 'rgba(185, 245, 41, .10)';
      ribbon(at, WIDE * 3.4);
      pen.fillStyle = Math.hypot(head.x - end.x, head.y - end.y) > 1 ? fade : 'rgba(185, 245, 41, .4)';
      ribbon(at, WIDE);
    }
    frame = requestAnimationFrame(draw);
  }

  document.addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse' || still.matches || document.hidden || (typeof gameOpen === 'function' && typeof S === 'object' && S.boot && gameOpen())) return;
    const now = performance.now(), p = points.at(-1);
    // It came back in by another side, or a drag ended elsewhere: no line across the window.
    if (p && (now - p.t > 120 && Math.hypot(e.clientX - p.x, e.clientY - p.y) > 60)) points = [];
    if (sheet.hidden) { sheet.hidden = false; if (!sheet.width || last === null) fit(); }
    const all = e.getCoalescedEvents?.() || [];
    for (const c of all.length ? all : [e]) add(c.clientX, c.clientY, now);
    if (!frame) frame = requestAnimationFrame(draw);
  }, { passive: true, capture: true });
  window.addEventListener('resize', () => { points = []; if (!sheet.hidden) fit(); else sheet.width = 0; });
})();
