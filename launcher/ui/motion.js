// SPDX-License-Identifier: GPL-3.0-or-later
// Native buttons keep their event handlers. Only a completed drag synthesizes a click.
(() => {
  'use strict';
  let drag = null, suppress = null, last = null;
  const groups = new Map();
  const enabled = b => b && !b.disabled && b.getAttribute('aria-disabled') !== 'true';
  const active = s => s.querySelector('button[aria-pressed="true"]');
  const buttons = s => Array.from(s.querySelectorAll(':scope > button'));
  const box = b => [b.offsetLeft, b.offsetTop, b.offsetWidth, b.offsetHeight];
  const coordinates = ['left','top','width','height'];
  const draw = (s, rect) => {
    coordinates.forEach((v,i) => s.style.setProperty('--thumb-'+v,rect[i]+'px'));
  };
  function show(s,b,rect) {
    for (const k of buttons(s)) k.toggleAttribute('data-highlight',k===b);
    s.toggleAttribute('data-selected',!!b);
    if (b) draw(s,rect || box(b));
  }
  function settle(s) {
    if (drag?.s !== s && s?.isConnected) {
      s.toggleAttribute('data-multi',s.firstElementChild?.offsetTop!==s.lastElementChild?.offsetTop);
      show(s,active(s));
    }
  }
  function locate(e,d) {
    const bounds = d.s.getBoundingClientRect();
    const x = e.clientX-bounds.left-d.s.clientLeft;
    const y = e.clientY-bounds.top-d.s.clientTop;
    let target = null, best = Infinity;
    for (const b of buttons(d.s).filter(enabled)) {
      const [l,t,w,h]=box(b);
      const dy=Math.max(0,t-y,y-t-h), dx=Math.max(0,l-x,x-l-w);
      const score = dy*dy*8+dx*dx;
      if (score<best) { target=b; best=score; }
    }
    return {target,x};
  }
  function move(e) {
    if (!drag || drag.id!==e.pointerId) return;
    if (!drag.moved && Math.hypot(e.clientX-drag.x,e.clientY-drag.y)<4) return;
    const {s}=drag;
    drag.moved = true;
    const {target,x}=locate(e,drag);
    if (!target) return;
    s.classList.add('is-tracking');
    const r=box(target);
    const row=buttons(s).filter(k=>k.offsetTop===r[1]).sort((a,b)=>a.offsetLeft-b.offsetLeft);
    const min=row[0].offsetLeft, max=row.at(-1).offsetLeft+row.at(-1).offsetWidth;
    // Keep the label legible while the thumb follows the finger between stops.
    const delta=Math.min(r[2]*.16,Math.max(-r[2]*.16,(x-(r[0]+r[2]/2))*.48));
    r[0]=Math.max(min,Math.min(max-r[2],r[0]+delta));
    show(s,target,r);
  }
  function finish(e,cancel) {
    if (!drag || (e && drag.id!==e.pointerId)) return;
    const d=drag, s=d.s;
    drag=null;
    s.classList.remove('is-tracking');
    if (!d.moved && !cancel) return;
    suppress=s;
    if (cancel || !s.isConnected) { settle(s); return; }
    const {target}=locate(e,d);
    const bounds=s.getBoundingClientRect();
    if (!target || e.clientY<bounds.top-26 || e.clientY>bounds.bottom+26 || target===active(s)) {
      settle(s); return;
    }
    target.focus({preventScroll:true});
    target.click();
  }
  const getButton=e=>e.target.closest?.('.seg[data-motion] > button');
  document.addEventListener('pointerdown',e=>{
    if (drag || !e.isPrimary || e.button!==0) return;
    suppress=null;
    const b=getButton(e);
    if (!enabled(b)) return;
    const s=b.parentNode;
    drag={s,id:e.pointerId,x:e.clientX,y:e.clientY,moved:false};
    if (b.hasPointerCapture?.(e.pointerId)===false) {
      try { b.setPointerCapture(e.pointerId); } catch { /* synthetic preview events */ }
    }
  },true);
  document.addEventListener('pointermove',move,true);
  document.addEventListener('pointerup',e=>finish(e,false),true);
  for (const event of ['pointercancel','lostpointercapture']) document.addEventListener(event,e=>finish(e,true),true);
  window.addEventListener('blur',()=>finish(null,true));
  document.addEventListener('keydown',e=>{
    if (e.key==='Escape' && drag) { finish(null,true); return; }
    const b=getButton(e);
    if (!b || !['ArrowLeft','ArrowRight','Home','End'].includes(e.key) || e.altKey || e.ctrlKey || e.metaKey) return;
    const group=b.parentNode, items=buttons(group).filter(enabled);
    if (!items.length) return;
    const rtl=getComputedStyle(group).direction==='rtl';
    const direction=(e.key==='ArrowRight')!==rtl?1:-1;
    const n=e.key==='Home'?0:e.key==='End'?items.length-1:(items.indexOf(b)+direction+items.length)%items.length;
    e.preventDefault();
    items[n].focus({preventScroll:true});
    if (items[n]!==active(group)) items[n].click();
  },true);
  document.addEventListener('click',e=>{
    const b=getButton(e);
    if (!b) return;
    const s=b.parentNode;
    if (e.detail!==0 && suppress===s) {
      e.preventDefault(); e.stopImmediatePropagation(); suppress=null; return;
    }
    if (!enabled(b)) return;
    last={s,key:groups.get(s),at:performance.now()};
    show(s,b);
  },true);
  const resize=new ResizeObserver(entries=>{
    for (const {target} of entries) settle(target.matches('.seg')?target:target.parentNode);
  });
  const changed=new MutationObserver(entries=>{
    for (const s of new Set(entries.map(v=>v.target.parentNode))) if (groups.has(s)) settle(s);
  });
  function capture(){
    if (!last || !last.s.isConnected || performance.now()-last.at>400) return null;
    const cs=getComputedStyle(last.s,'::before');
    return {key:last.key,rect:coordinates.map(v=>parseFloat(cs[v])),focus:last.s.contains(document.activeElement)};
  }
  function mount(root,previous) {
    finish(null,true);
    resize.disconnect(); changed.disconnect(); groups.clear(); last=null; suppress=null;
    const seen=new Map();
    for (const s of root.querySelectorAll('.seg')) {
      const items=buttons(s);
      if (!items.length) continue;
      const name=JSON.stringify(items.map(x=>x.textContent));
      const key=name+'#'+(seen.get(name)||0);
      seen.set(name,(seen.get(name)||0)+1);
      groups.set(s,key);
      s.setAttribute('data-motion','');
      s.setAttribute('data-initial','');
      if (!s.hasAttribute('role')) s.setAttribute('role','group');
      resize.observe(s);
      for (const b of items) {
        resize.observe(b);
        changed.observe(b,{attributes:true,attributeFilter:['aria-pressed']});
      }
      if (previous?.key===key && previous.rect.every(Number.isFinite) && active(s)) {
        show(s,active(s),previous.rect);
        void s.offsetWidth;
        s.removeAttribute('data-initial');
        if (previous.focus) active(s).focus({preventScroll:true});
      }
      settle(s);
    }
    // Establish the starting positions before allowing the thumbs to move.
    void root.offsetWidth;
    for (const s of groups.keys()) s.removeAttribute('data-initial');
  }
  window.SuspectMotion=Object.freeze({mount,capture});
})();
