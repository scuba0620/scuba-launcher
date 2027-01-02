// SPDX-License-Identifier: GPL-3.0-or-later
// Draws the pictures of the joke cards (../../ui/joke-*.png, which Discord reads from GitHub) from the drawings here
// and the two dogs' marks. Needs Playwright: `node make-jokes.mjs`.
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
const at = (path) => new URL(path, import.meta.url);
const pictures = Object.fromEntries(readdirSync(at('.')).filter((f) => f.endsWith('.svg')).map((f) => [f.slice(0, -4), readFileSync(at(f), 'utf8')]));
const dog = (file, from, to) => `<div style="width:512px;height:512px;display:grid;place-items:center;background:linear-gradient(${from},${to})"><img style="width:400px;height:400px;object-fit:contain" src="data:image/svg+xml;base64,${readFileSync(at(`../../ui/${file}.svg`)).toString('base64')}"></div>`;
pictures.aussie = dog('mark', '#2aa7b8', '#0b3d4a');
pictures.odin = dog('odin', '#e5a04b', '#7a3b1d');
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 512, height: 512 } });
for (const [name, picture] of Object.entries(pictures)) {
  await page.setContent(`<style>body{margin:0}svg{display:block}</style>${picture}`);
  await page.screenshot({ path: at(`../../ui/joke-${name}.png`).pathname });
}
await browser.close();
