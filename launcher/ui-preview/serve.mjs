// SPDX-License-Identifier: GPL-3.0-or-later
// `node ui-preview/serve.mjs`: the window's files on http://localhost:4173, with mock.js standing in
// for the backend. Query: ?lang=en, ?new (nothing set up), ?bad (last session crashed), ?files (?somefiles: three missing), ?updates,
// ?card=20|30|40|50 (or ?rtx50), ?nr (the DLSS 5 model there), ?uw (a 21:9 screen), ?dlc (an add-on package found),
// ?mods: some mods on, some failed,
// ?mfg / ?mfggone (an MFG Unlocker chosen / moved away), ?nohags, ?nofsr; ?later: an engine with scuba.toml, with
// ?rich and ?running (mock.js). Its options come from `options.json`, beside this file, which
// `cargo test -- --ignored the_options_for_the_preview` writes.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

const here = new URL('.', import.meta.url);
const TYPES = { html: 'text/html', css: 'text/css', js: 'text/javascript', png: 'image/png', jpg: 'image/jpeg', svg: 'image/svg+xml', woff2: 'font/woff2' };

createServer(async (req, res) => {
  const path = new URL(req.url, 'http://localhost').pathname;
  // Only the window's own files, by plain names, and the two of the preview.
  const name = path === '/' ? 'index.html' : /^\/((?:fonts\/)?[\w-]+\.(?:html|css|js|png|jpg|svg|woff2))$/.exec(path)?.[1];
  const type = TYPES[name?.split('.').pop()];
  let body;
  try {
    body = name === 'preview-options.js' ? `window.PREVIEW_MODS = ${await readFile(fileURLToPath(new URL('../src-tauri/modlist.json', here)), 'utf8')}; window.PREVIEW_OPTIONS = ${await readFile(fileURLToPath(new URL('options.json', here)), 'utf8').catch(() => '[]')};` : await readFile(fileURLToPath(new URL(name === 'mock.js' ? name : `../ui/${name}`, here)));
  } catch {
    return res.writeHead(404).end();
  }
  if (type === 'text/html') body = body.toString().replace('<script src="i18n.js">', '<script src="preview-options.js"></script>\n  <script src="mock.js"></script>\n  <script src="i18n.js">');
  res.writeHead(200, { 'content-type': `${type}; charset=utf-8`, 'cache-control': 'no-store' }).end(body);
}).listen(4173, '127.0.0.1');
