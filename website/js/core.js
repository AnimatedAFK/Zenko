/* ZENKO core: store, time helpers, motion system, ui primitives. */
(function () {
  'use strict';
  const Z = (window.Z = {});
  const $ = (Z.$ = (s, r = document) => r.querySelector(s));
  Z.$$ = (s, r = document) => Array.from(r.querySelectorAll(s));
  Z.clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  Z.lerp = (a, b, t) => a + (b - a) * t;
  Z.uid = () => Math.random().toString(36).slice(2, 9) + Date.now().toString(36).slice(-3);
  Z.esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  Z.ico = (n, cls = '') => `<svg class="ico ${cls}"><use href="#i-${n}"/></svg>`;
  const pad = (n) => String(n).padStart(2, '0');
  Z.pad = pad;

  /* ——— dates ——— */
  Z.dkey = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  Z.parse = (k) => { const [y, m, d] = k.split('-').map(Number); return new Date(y, m - 1, d); };
  Z.addDays = (d, n) => { const x = new Date(d); x.setDate(x.getDate() + n); return x; };
  Z.weekStart = (d = new Date()) => { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate()); const wd = (x.getDay() + 6) % 7; return Z.addDays(x, -wd); };
  Z.hm = (min) => `${pad(Math.floor(min / 60) % 24)}:${pad(Math.round(min % 60))}`;
  Z.dur = (min) => { min = Math.round(min); const h = Math.floor(min / 60), m = min % 60; return h ? (m ? `${h}h ${m}m` : `${h}h`) : `${m}m`; };
  Z.DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  Z.MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  Z.fmtDate = (d) => `${['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'][d.getDay()]}, ${d.getDate()} ${Z.MONTHS[d.getMonth()]}`;

  /* ——— where the page runs: the Android app (native bridge), a home-screen app, or a phone's browser ——— */
  Z.native = window.ZenkoApp || null;
  Z.app = document.documentElement.classList.contains('app');
  const ua = navigator.userAgent;
  Z.ios = /iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
  Z.mobile = !!Z.native || /Android/.test(ua) || Z.ios;

  /* ——— store ——— */
  const KEY = 'zenko.sanctuary.v1';
  const fresh = () => ({
    v: 1, name: '', created: Date.now(),
    settings: { sound: false, music: 0.55, sfx: 0.7, track: 'auto', ambient: 'wind', perf: Z.mobile ? 'balanced' : 'full', skipIntro: false, notify: false, cursor: true },
    blocks: [], objectives: {}, subjects: [], sessions: [], books: [], notes: [],
    gym: { routines: [], logs: [], weights: [], goal: { weight: null, sessions: 3 } },
    reflect: { entries: {}, habits: [] }, ward: { leaves: [], env: 'moon', mins: 25, sessions: 0 }, badges: {}
  });
  function deepMerge(base, add) {
    for (const k in add) {
      if (add[k] && typeof add[k] === 'object' && !Array.isArray(add[k]) && base[k] && typeof base[k] === 'object' && !Array.isArray(base[k])) deepMerge(base[k], add[k]);
      else base[k] = add[k];
    }
    return base;
  }
  let S;
  try { S = deepMerge(fresh(), JSON.parse(localStorage.getItem(KEY) || '{}')); } catch (e) { S = fresh(); }
  Z.S = S;
  let saveT;
  const subs = new Set();
  Z.save = (quiet) => { clearTimeout(saveT); saveT = setTimeout(() => { try { localStorage.setItem(KEY, JSON.stringify(S)); } catch (e) { Z.toast('Could not save', 'This browser is refusing local storage.', 'info'); } }, 120); if (!quiet) subs.forEach((f) => f()); };
  Z.onChange = (f) => subs.add(f);
  Z.resetAll = () => { localStorage.removeItem(KEY); location.hash = '#/'; location.reload(); };
  Z.exportData = () => { if (Z.native) return Z.native.save(`zenko-sanctuary-${Z.dkey()}.json`, JSON.stringify(S, null, 2)); const b = new Blob([JSON.stringify(S, null, 2)], { type: 'application/json' }); const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = `zenko-sanctuary-${Z.dkey()}.json`; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000); };
  Z.importData = (file) => new Promise((res, rej) => { const r = new FileReader(); r.onload = () => { try { const d = JSON.parse(r.result); if (!d || typeof d !== 'object' || !('blocks' in d)) throw 0; localStorage.setItem(KEY, JSON.stringify(deepMerge(fresh(), d))); res(); } catch (e) { rej(e); } }; r.readAsText(file); });

  /* ——— environment flags ——— */
  const mq = matchMedia('(prefers-reduced-motion: reduce)');
  Z.reduced = () => mq.matches || S.settings.perf === 'still';
  Z.fine = matchMedia('(hover:hover) and (pointer:fine)').matches;
  Z.applyPerf = () => { document.documentElement.classList.toggle('mobile', Z.mobile); document.body.classList.toggle('perf-still', S.settings.perf === 'still'); document.body.classList.toggle('perf-balanced', S.settings.perf === 'balanced'); };

  /* ——— easing + tween ——— */
  Z.ease = { out: (t) => 1 - Math.pow(1 - t, 4), io: (t) => (t < 0.5 ? 8 * t * t * t * t : 1 - Math.pow(-2 * t + 2, 4) / 2), outBack: (t) => 1 + 2.2 * Math.pow(t - 1, 3) + 1.2 * Math.pow(t - 1, 2) };
  Z.tween = (dur, fn, ease = Z.ease.out) => new Promise((res) => {
    if (Z.reduced()) { fn(1); return res(); }
    const t0 = performance.now();
    const step = (t) => { const k = Z.clamp((t - t0) / dur, 0, 1); fn(ease(k)); k < 1 ? requestAnimationFrame(step) : res(); };
    requestAnimationFrame(step);
  });
  /* number transitions: counts with easing; keeps decimals */
  Z.count = (el, to, { dur = 1400, dec = 0, suffix = '' } = {}) => {
    const from = parseFloat(el.dataset.v || '0') || 0; el.dataset.v = to;
    Z.tween(dur, (k) => { el.textContent = (from + (to - from) * k).toFixed(dec) + suffix; });
  };
  Z.countAll = (root) => Z.$$('[data-count]', root).forEach((el) => Z.count(el, parseFloat(el.dataset.count), { dec: +(el.dataset.dec || 0), suffix: el.dataset.suffix || '' }));

  /* ——— chamfered engraved edges (pixel accurate, redrawn on resize) ——— */
  const ro = new ResizeObserver((es) => es.forEach((e) => drawEdge(e.target)));
  function drawEdge(el) {
    let svg = el.querySelector(':scope>.edge');
    if (!svg) { svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); svg.setAttribute('class', 'edge'); svg.setAttribute('aria-hidden', 'true'); el.prepend(svg); }
    const w = el.offsetWidth, h = el.offsetHeight; if (!w || !h) return;
    const nav = el.classList.contains('nav');
    const c = nav ? 14 : parseFloat(getComputedStyle(el).getPropertyValue('--c')) || 12;
    svg.setAttribute('viewBox', `0 0 ${w} ${h}`);
    const o = 0.5;
    const d = nav
      ? `M${c} ${o}H${w - c}L${w - o} ${h / 2}L${w - c} ${h - o}H${c}L${o} ${h / 2}Z`
      : `M${c} ${o}H${w - c}L${w - o} ${c}V${h - c}L${w - c} ${h - o}H${c}L${o} ${h - c}V${c}Z`;
    const k = 7;
    const corners = nav ? '' : `<path class="corner" d="M${o} ${c + k}V${c}L${c} ${o}H${c + k}M${w - c - k} ${o}H${w - c}L${w - o} ${c}V${c + k}M${w - o} ${h - c - k}V${h - c}L${w - c} ${h - o}H${w - c - k}M${c + k} ${h - o}H${c}L${o} ${h - c}V${h - c - k}"/>`;
    svg.innerHTML = `<path d="${d}"/>${corners}`;
  }
  Z.edges = (root = document) => Z.$$('.panel,.nav', root).forEach((el) => { if (!el._edge) { el._edge = 1; ro.observe(el); } drawEdge(el); });

  /* ——— pointer light + tilt + magnetic ——— */
  Z.bindPointer = (root = document) => {
    Z.$$('.panel', root).forEach((el) => {
      if (el._pl) return; el._pl = 1;
      el.addEventListener('pointermove', (e) => {
        const r = el.getBoundingClientRect(); const x = e.clientX - r.left, y = e.clientY - r.top;
        el.style.setProperty('--mx', x + 'px'); el.style.setProperty('--my', y + 'px');
        if (el.classList.contains('tilt') && !Z.reduced()) { el.style.setProperty('--ry', ((x / r.width - 0.5) * 6).toFixed(2) + 'deg'); el.style.setProperty('--rx', ((0.5 - y / r.height) * 5).toFixed(2) + 'deg'); }
      });
      el.addEventListener('pointerleave', () => { el.style.setProperty('--rx', '0deg'); el.style.setProperty('--ry', '0deg'); });
    });
    Z.$$('.btn', root).forEach((b) => {
      if (b._pb) return; b._pb = 1;
      b.addEventListener('pointermove', (e) => {
        const r = b.getBoundingClientRect(); b.style.setProperty('--bx', e.clientX - r.left + 'px'); b.style.setProperty('--by', e.clientY - r.top + 'px');
        if (b.classList.contains('mag') && Z.fine && !Z.reduced()) b.style.transform = `translate(${((e.clientX - r.left) / r.width - 0.5) * 10}px,${((e.clientY - r.top) / r.height - 0.5) * 8}px)`;
      });
      b.addEventListener('pointerleave', () => { b.style.transform = ''; });
    });
  };

  /* ——— scroll reveal ——— */
  const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); } }), { rootMargin: '0px 0px -8% 0px', threshold: 0.08 });
  Z.reveal = (root = document) => Z.$$('[data-rv]:not(.in),.reveal-line', root).forEach((el) => io.observe(el.closest('h1,h2,[data-rv]') || el));

  /* ——— system notifications: Android browsers only allow them through a service worker, iPhones only in the home-screen app ——— */
  Z.canNotify = () => !Z.native && 'Notification' in window && Notification.permission === 'granted';
  Z.notify = async (title, body) => {
    if (!Z.canNotify()) return;
    const opt = { body, icon: 'icons/icon-192.png', badge: 'icons/badge-96.png' };
    try { const reg = navigator.serviceWorker && (await navigator.serviceWorker.getRegistration()); if (reg) return await reg.showNotification(title, opt); new Notification(title, opt); } catch (e) {}
  };

  /* ——— toasts ——— */
  Z.toast = (title, body = '', icon = 'spark') => {
    const t = document.createElement('div'); t.className = 'toast';
    t.innerHTML = `<span class="t-ico">${Z.ico(icon)}</span><div><b>${Z.esc(title)}</b>${body ? `<p>${Z.esc(body)}</p>` : ''}</div>`;
    const box = $('#toasts'); while (box.children.length > 2) box.firstChild.remove(); box.append(t);
    Z.sfx && Z.sfx(icon === 'spark' ? 'chime' : 'soft');
    const kill = () => { t.classList.add('out'); setTimeout(() => t.remove(), 400); };
    t.addEventListener('click', kill); setTimeout(kill, 4800);
  };

  /* ——— modal ——— */
  let lastFocus;
  Z.modal = (html, onMount) => {
    const m = $('#modal'), box = $('#modalBox'); lastFocus = document.activeElement;
    box.innerHTML = html; m.classList.add('open'); m.setAttribute('aria-hidden', 'false');
    Z.edges(m); Z.bindPointer(m); Z.sfx && Z.sfx('open');
    onMount && onMount(box);
    setTimeout(() => { const f = box.querySelector('input,textarea,select,button'); f && f.focus(); }, 60);
  };
  Z.closeModal = () => { const m = $('#modal'); if (!m.classList.contains('open')) return; m.classList.remove('open'); m.setAttribute('aria-hidden', 'true'); Z.sfx && Z.sfx('close'); lastFocus && lastFocus.focus && lastFocus.focus(); };
  document.addEventListener('click', (e) => { if (e.target.closest('[data-close]')) Z.closeModal(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') { Z.closeModal(); Z.closeDrawer && Z.closeDrawer(); } });
  Z.confirm = (title, body, okLabel = 'Confirm') => new Promise((res) => {
    Z.modal(`<span class="kicker"><i class="lz"></i>Are you sure</span><h3 class="h2" style="margin:16px 0 12px">${Z.esc(title)}</h3><p class="small" style="margin:0">${Z.esc(body)}</p><div class="modal-actions"><button class="btn ghost small" data-close data-r="0"><span class="shine"></span><span>Keep it</span></button><button class="btn danger small" data-r="1"><span class="shine"></span><span>${Z.esc(okLabel)}</span></button></div>`, (box) => {
      box.addEventListener('click', (e) => { const b = e.target.closest('[data-r]'); if (!b) return; Z.closeModal(); res(b.dataset.r === '1'); }, { once: false });
    });
  });

  /* ——— segmented control with gliding indicator ——— */
  Z.seg = (el, value, onPick) => {
    let ind = el.querySelector('.seg-ind'); if (!ind) { ind = document.createElement('i'); ind.className = 'seg-ind'; el.prepend(ind); }
    const place = () => { const on = el.querySelector('button.on'); if (on) { ind.style.width = on.offsetWidth + 'px'; ind.style.transform = `translateX(${on.offsetLeft - 3}px)`; } };
    Z.$$('button', el).forEach((b) => { b.classList.toggle('on', b.dataset.v === String(value)); b.onclick = () => { Z.$$('button', el).forEach((x) => x.classList.toggle('on', x === b)); place(); Z.sfx && Z.sfx('tick'); onPick(b.dataset.v); }; });
    requestAnimationFrame(place); setTimeout(place, 300);
  };

  /* ——— cursor ring ——— */
  Z.cursor = () => {
    const r = $('#ring'); if (!Z.fine) return;
    let x = -100, y = -100, cx = x, cy = y, on = false;
    addEventListener('pointermove', (e) => { x = e.clientX; y = e.clientY; if (!on && S.settings.cursor && S.settings.perf !== 'still') { on = true; r.classList.add('on'); } const hot = e.target.closest && e.target.closest('a,button,[role=slider],.blk,.book,.node,.lr-lamp,input,select,textarea,label'); r.classList.toggle('hot', !!hot); });
    addEventListener('pointerdown', () => r.classList.add('down')); addEventListener('pointerup', () => r.classList.remove('down'));
    document.addEventListener('pointerleave', () => { on = false; r.classList.remove('on'); });
    const loop = () => { cx += (x - cx) * 0.2; cy += (y - cy) * 0.2; r.style.transform = `translate(${cx}px,${cy}px)`; requestAnimationFrame(loop); };
    loop();
    Z.setCursor = (v) => { if (!v) { on = false; r.classList.remove('on'); } };
  };

  /* ——— moon phase (synodic month from a known new moon) ——— */
  Z.moon = (d = new Date()) => {
    const syn = 29.530588853, ref = Date.UTC(2000, 0, 6, 18, 14);
    const age = ((((d.getTime() - ref) / 864e5) % syn) + syn) % syn; const p = age / syn;
    const illum = (1 - Math.cos(2 * Math.PI * p)) / 2;
    const names = ['New moon', 'Waxing crescent', 'First quarter', 'Waxing gibbous', 'Full moon', 'Waning gibbous', 'Last quarter', 'Waning crescent'];
    return { p, illum, age, name: names[Math.round(p * 8) % 8] };
  };
  Z.drawPhase = (cv, p, size) => {
    const c = cv.getContext('2d'), s = size || cv.width, r = s * 0.42, cx = s / 2, cy = s / 2; c.clearRect(0, 0, s, s);
    const g = c.createRadialGradient(cx - r * 0.3, cy - r * 0.3, r * 0.1, cx, cy, r); g.addColorStop(0, '#fbf5e4'); g.addColorStop(1, '#cfc6ad');
    c.fillStyle = 'rgba(236,231,218,.07)'; c.beginPath(); c.arc(cx, cy, r, 0, 7); c.fill();
    c.save(); c.beginPath(); c.arc(cx, cy, r, 0, 7); c.clip();
    // lit region: half disc + terminator ellipse
    const waxing = p < 0.5, k = Math.cos(2 * Math.PI * p); // 1 new, -1 full
    c.fillStyle = g; c.beginPath();
    if (waxing) { c.arc(cx, cy, r, -Math.PI / 2, Math.PI / 2); c.ellipse(cx, cy, Math.abs(k) * r, r, 0, Math.PI / 2, -Math.PI / 2, k > 0); }
    else { c.arc(cx, cy, r, Math.PI / 2, -Math.PI / 2); c.ellipse(cx, cy, Math.abs(k) * r, r, 0, -Math.PI / 2, Math.PI / 2, k > 0); }
    c.fill(); c.restore();
    c.strokeStyle = 'rgba(212,177,106,.45)'; c.lineWidth = 1; c.beginPath(); c.arc(cx, cy, r + 4, 0, 7); c.stroke();
  };
})();
