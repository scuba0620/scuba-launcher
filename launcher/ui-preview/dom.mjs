// SPDX-License-Identifier: GPL-3.0-or-later
// As much of a document as the window's scripts use, to draw its pages in Node without a browser
// (pages.test.mjs). Never shipped.

class Node_ {
  parentNode = null;
  remove() {
    const p = this.parentNode;
    if (p) p.childNodes.splice(p.childNodes.indexOf(this), 1);
    this.parentNode = null;
  }
}
class Text_ extends Node_ {
  constructor(text) { super(); this.textContent = String(text); }
}

const camel = (k) => k.replace(/-(\w)/g, (_, c) => c.toUpperCase());

/** One simple selector (`button.card[aria-pressed=true]`) against one element. */
function fits(el, simple) {
  const rest = simple.replace(/\[([\w-]+)(?:=("?)([^\]"]*)\2)?\]/g, (_, name, q, want) => {
    const has = el.getAttribute(name);
    if (has == null || (want !== undefined && has !== want)) throw 0;
    return '';
  });
  for (const m of rest.matchAll(/([.#]?)([\w-]+)/g)) {
    if (m[1] === '.' ? !el.classList.contains(m[2]) : m[1] === '#' ? el.id !== m[2] : el.localName !== m[2]) return false;
  }
  return true;
}
function matches(el, selector, root) {
  return selector.split(',').some((one) => {
    const steps = one.trim().split(/\s+(?![^[]*\])/);
    let at = el;
    for (let i = steps.length - 1; i >= 0; i--) {
      if (steps[i] === '>') continue;
      if (steps[i] === ':scope') return at === root;
      const direct = steps[i + 1] === '>' || i === steps.length - 1;
      try {
        while (at && !tryFits(at, steps[i])) { if (direct) return false; at = at.parentNode; }
      } catch { return false; }
      if (!at) return false;
      if (i) at = at.parentNode;
    }
    return true;
  });
}
const tryFits = (el, s) => { try { return el instanceof Element_ && fits(el, s); } catch (e) { if (e === 0) return false; throw e; } };

export class Element_ extends Node_ {
  childNodes = [];
  attributes = new Map();
  listeners = {};
  style = { setProperty() {}, removeProperty() {} };
  scrollTop = 0; clientWidth = 1000; scrollWidth = 1000; offsetTop = 0;
  constructor(name) {
    super();
    this.localName = name;
    this.dataset = new Proxy({}, { get: (_, k) => this.getAttribute(`data-${String(k).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`) ?? undefined, set: (_, k, v) => { this.setAttribute(`data-${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`, v); return true; } });
    const list = () => (this.attributes.get('class') || '').split(/\s+/).filter(Boolean);
    const put = (all) => this.attributes.set('class', [...new Set(all)].join(' '));
    this.classList = { contains: (c) => list().includes(c), add: (...c) => put([...list(), ...c]), remove: (...c) => put(list().filter((x) => !c.includes(x))), toggle: (c, on = !list().includes(c)) => (on ? put([...list(), c]) : put(list().filter((x) => x !== c))) };
  }
  get id() { return this.attributes.get('id') || ''; }
  set id(v) { this.attributes.set('id', v); }
  get className() { return this.attributes.get('class') || ''; }
  set className(v) { this.attributes.set('class', v); }
  get children() { return this.childNodes.filter((c) => c instanceof Element_); }
  get childElementCount() { return this.children.length; }
  get firstChild() { return this.childNodes[0] ?? null; }
  get firstElementChild() { return this.children[0] ?? null; }
  get lastElementChild() { return this.children.at(-1) ?? null; }
  get nextElementSibling() { const all = this.parentNode?.children || []; return all[all.indexOf(this) + 1] ?? null; }
  get isConnected() { return true; }
  setAttribute(k, v) { this.attributes.set(k, String(v)); }
  getAttribute(k) { return this.attributes.get(k) ?? null; }
  toggleAttribute(k, on) { if (on) this.attributes.set(k, ''); else this.attributes.delete(k); }
  addEventListener(name, f) { (this.listeners[name] ??= []).push(f); }
  /** Runs what listens here and above, as an event that bubbles. */
  async fire(name, target = this) {
    for (let el = this; el; el = el.parentNode) for (const f of el.listeners[name] || []) await f({ target, currentTarget: el, preventDefault() {}, stopPropagation() {} });
  }
  append(...nodes) {
    for (const n of nodes) {
      const node = n instanceof Node_ ? n : new Text_(n);
      node.remove();
      node.parentNode = this;
      this.childNodes.push(node);
    }
  }
  prepend(...nodes) {
    const had = this.childNodes.splice(0);
    this.append(...nodes);
    this.childNodes.push(...had);
  }
  replaceChildren(...nodes) { for (const c of [...this.childNodes]) c.remove(); this.append(...nodes); }
  replaceWith(node) { const p = this.parentNode; p.childNodes[p.childNodes.indexOf(this)] = node; node.parentNode = p; }
  get textContent() { return this.childNodes.map((c) => c.textContent).join(''); }
  set textContent(v) { this.replaceChildren(v); }
  matches(s) { return matches(this, s, null); }
  closest(s) { for (let el = this; el; el = el.parentNode) if (el.matches(s)) return el; return null; }
  contains(el) { for (; el; el = el.parentNode) if (el === this) return true; return false; }
  querySelectorAll(s) {
    const out = [];
    const walk = (el) => { for (const c of el.children) { if (matches(c, s, this)) out.push(c); walk(c); } };
    walk(this);
    return out;
  }
  querySelector(s) { return this.querySelectorAll(s)[0] ?? null; }
  focus() { this.ownerDocument.activeElement = this; }
  getBoundingClientRect() { return { left: 0, top: 0, width: 100, height: 100 }; }
  scrollIntoView() {}
}

export function makeDocument() {
  const document = new Element_('document');
  Element_.prototype.ownerDocument = document;
  document.documentElement = new Element_('html');
  document.body = new Element_('body');
  document.append(document.documentElement);
  document.documentElement.append(document.body);
  document.createElement = (name) => new Element_(name);
  document.createElementNS = (_, name) => new Element_(name);
  document.getElementById = (id) => document.querySelectorAll(`#${id}`)[0] ?? null;
  document.fonts = { ready: Promise.resolve() };
  document.activeElement = document.body;
  document.removeEventListener = () => {};
  return document;
}
export { camel };
