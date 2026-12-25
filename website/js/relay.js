/* ZENKO relay: the sanctuary on a phone and Zenko on the laptop keep one shared copy of everything.
   They talk through a private ntfy.sh topic pair that only they know. Every message is sealed with AES-256-GCM under a
   key that travels once, inside the pairing code on the laptop's own screen, so the relay only ever sees noise.
     phone -> laptop  <topic>p   {t:"sync", n, rev, ops}  my changes (path patches), or n=0: "I'm here, anything new?"
                                 {t:"cmd", c}             the remote: start, pause, finish, break, lock-in
     laptop -> phone  <topic>d   {t:"doc", n, from, rev, ops | full}   what changed there (n = my newest change it has)
                                 {t:"status"}             focus session, break, lock-in, today's focus
   A sealed message too long for one ntfy message travels in pieces: z1p.<id>.<i>.<count>.<piece>
   ntfy.sh allows 250 messages a day per network, so nothing is polled and edits are gathered before they are sent.
   The laptop's half is RUST_REWRITE/crates/zenko-desktop/src/phonesync.rs. */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S, N = window.ZenkoApp || null;
  const SERVER = window.ZENKO_RELAY || 'https://ntfy.sh', KEY = 'zenko.relay.v1', PIECE = 3800, LIVE_MS = 11 * 60e3, HELLO_MS = 8 * 60e3;
  const clone = (x) => JSON.parse(JSON.stringify(x));
  const { diff, shared, LOCAL } = Z.sync;

  /* ——— what this phone remembers ——— */
  let M = { code: '', since: '', base: null, rev: '', seen: 0, lap: null, queued: null, sent: [] };
  try { Object.assign(M, JSON.parse(localStorage.getItem(KEY) || '{}')); } catch (e) {}
  if (!Array.isArray(M.sent)) M.sent = [];
  const keep = () => { try { localStorage.setItem(KEY, JSON.stringify(M)); } catch (e) {} };

  /* ——— sealing: "z1." + base64url(nonce[12] | AES-256-GCM(raw deflate(JSON), aad "zenko1")) ——— */
  const AAD = new TextEncoder().encode('zenko1');
  const b64 = (u) => { let s = ''; for (let i = 0; i < u.length; i += 8192) s += String.fromCharCode.apply(null, u.subarray(i, i + 8192)); return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); };
  const unb64 = (s) => Uint8Array.from(atob(s.trim().replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
  const pipe = async (u, tr) => new Uint8Array(await new Response(new Blob([u]).stream().pipeThrough(tr)).arrayBuffer());
  const supported = () => !!(window.crypto && crypto.subtle && window.CompressionStream && window.DecompressionStream);
  let pair = null, ckey = null;
  function parse(code) {
    try {
      const at = String(code).indexOf('ZENKO1:'); if (at < 0) return null;
      const j = JSON.parse(new TextDecoder().decode(unb64(String(code).slice(at + 7).split(/[\s&]/)[0])));
      const k = unb64(j.k); if (k.length !== 32 || !/^[A-Za-z0-9_-]{8,60}$/.test(j.t)) return null;
      return { topic: j.t, k, name: j.n || '', code: 'ZENKO1:' + String(code).slice(at + 7).split(/[\s&]/)[0] };
    } catch (e) { return null; }
  }
  const useKey = async () => (ckey = ckey || (await crypto.subtle.importKey('raw', pair.k, 'AES-GCM', false, ['encrypt', 'decrypt'])));
  async function seal(o) {
    const iv = crypto.getRandomValues(new Uint8Array(12)), z = await pipe(new TextEncoder().encode(JSON.stringify(o)), new CompressionStream('deflate-raw'));
    const ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: AAD }, await useKey(), z));
    const u = new Uint8Array(12 + ct.length); u.set(iv); u.set(ct, 12); return 'z1.' + b64(u);
  }
  async function open(s) {
    if (!s.startsWith('z1.')) return null;
    try {
      const u = unb64(s.slice(3)); const z = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: u.subarray(0, 12), additionalData: AAD }, await useKey(), u.subarray(12));
      return JSON.parse(new TextDecoder().decode(await pipe(new Uint8Array(z), new DecompressionStream('deflate-raw'))));
    } catch (e) { return null; }
  }
  /* pieces of long messages, joined when the last one is here */
  const parts = new Map();
  function join(s) {
    if (!s.startsWith('z1p.')) return s;
    const [, id, i, n, body] = s.split('.'); if (!body || !(+n > 0 && +n < 400)) return null;
    const p = parts.get(id) || { n: +n, got: {} }; parts.set(id, p); p.got[+i] = body;
    if (Object.keys(p.got).length < p.n) return null;
    parts.delete(id); return Array.from({ length: p.n }, (_, k) => p.got[k]).join('');
  }

  /* ——— patches: apply(doc, ops) mirrors shrine_apply on the laptop ——— */
  function apply(doc, ops) {
    for (const op of ops) {
      const p = op.p; if (!p || !p.length) continue; let cur = doc, ok = true;
      for (let i = 0; i < p.length - 1 && ok; i++) {
        const k = p[i], list = String(p[i + 1])[0] === '#';
        if (Array.isArray(cur)) { const id = String(k).slice(1); let x = cur.find((y) => y && String(y.id) === id); if (!x) { x = { id }; cur.push(x); } cur = x; }
        else if (cur && typeof cur === 'object') { if (!cur[k] || typeof cur[k] !== 'object') cur[k] = list ? [] : {}; cur = cur[k]; } else ok = false;
      }
      if (!ok || !cur) continue; const k = p[p.length - 1];
      if (Array.isArray(cur)) { const i = cur.findIndex((y) => y && String(y.id) === String(k).slice(1)); if (op.o === 'del') { if (i >= 0) cur.splice(i, 1); } else if (i >= 0) cur[i] = op.v; else cur.push(op.v); }
      else if (op.o === 'del') delete cur[k]; else cur[k] = op.v;
    }
    return doc;
  }
  const at = (doc, p) => p.reduce((c, k) => (c == null ? undefined : Array.isArray(c) ? c.find((y) => y && '#' + y.id === k) : c[k]), doc);

  /* ——— state ——— */
  let state = 'off', es = null, esWait = 1500, esT = 0, helloT = 0, pushT = 0, waitT = 0, held = null, seenIds = [], loud = false, chain = Promise.resolve();
  const subs = new Set();
  const tell = () => { document.querySelectorAll('[data-sync]').forEach((el) => (el.innerHTML = Z.sync.chip())); subs.forEach((f) => f()); };
  function set(s) { if (s !== state) { state = s; tell(); } }
  const live = () => !!pair && Date.now() - M.seen < LIVE_MS;
  const pending = () => !!(pair && M.base && diff(M.base, shared()).length);

  async function post(o) {
    const s = await seal(o); let out = [s];
    if (s.length > PIECE) { const id = Z.uid(), n = Math.ceil(s.length / PIECE); out = Array.from({ length: n }, (_, i) => `z1p.${id}.${i}.${n}.${s.slice(i * PIECE, (i + 1) * PIECE)}`); }
    for (const body of out) {
      const r = await fetch(`${SERVER}/${pair.topic}p`, { method: 'POST', body, headers: { 'Content-Type': 'text/plain' } });
      if (r.status === 429) throw new Error('limit'); if (!r.ok) throw new Error('http ' + r.status);
    }
  }
  const fail = (e) => { set(e && e.message === 'limit' ? 'limit' : 'offline'); return false; };

  /* say hello: the laptop answers with its status and anything that changed. full = the whole document again */
  async function hello(full) {
    if (!pair || document.hidden) return;
    clearTimeout(helloT); helloT = setTimeout(hello, HELLO_MS);
    const asked = Date.now();
    try { await post({ t: 'sync', n: 0, rev: full ? '' : M.rev, hi: 1 }); } catch (e) { fail(e); clearTimeout(helloT); helloT = setTimeout(hello, 60e3); return; }
    if (!live()) set('wait');
    clearTimeout(waitT); waitT = setTimeout(async () => {
      if (M.seen >= asked) return;
      set('away');
      if (!M.base) { try { await post({ t: 'cmd', c: 'ping' }); } catch (e) {} } // an older Zenko answers this, but not "sync"
    }, 9000);
  }

  /* send what changed here, a moment after the last edit */
  function later(ms = 2500) { if (!pair) return; clearTimeout(pushT); pushT = setTimeout(push, ms); }
  /* M.sent: patches the laptop hasn't answered yet. what it holds once it has taken those up to n: */
  const after = (n) => M.sent.reduce((d, x) => (x.n <= n ? apply(d, clone(x.ops)) : d), clone(M.base));
  async function push() {
    if (!pair || !M.base) return;
    const last = M.sent[M.sent.length - 1], now = shared(), ops = diff(M.base, now), sig = JSON.stringify(ops);
    if (!ops.length && !M.queued) return;
    if (last && Date.now() - last.n < 20000) return later(4000);
    if (M.queued && M.queued.sig === sig && Date.now() - M.queued.at < 11 * 3600e3) return; // already waiting for the laptop (the relay keeps it 12 h)
    // something sent earlier may still be waiting there: also say what was changed back since
    if (M.queued && last) { const seen = new Set(ops.map((x) => JSON.stringify(x))); ops.push(...diff(after(last.n), now).filter((x) => !seen.has(JSON.stringify(x)))); }
    const n = Date.now(), had = M.sent; M.sent = had.concat({ n, ops: clone(ops) });
    try { await post({ t: 'sync', n, rev: M.rev, ops }); M.queued = { sig, at: n, n }; keep(); clearTimeout(waitT); waitT = setTimeout(() => { if (M.seen < n) set('away'); }, 9000); }
    catch (e) { M.sent = had; fail(e); clearTimeout(pushT); pushT = setTimeout(push, 45e3); }
  }

  /* ——— messages from the laptop ——— */
  const editing = () => { const m = document.getElementById('modal'), a = document.activeElement; return (m && m.classList.contains('open')) || (a && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) && a.closest('#sanct')); };
  function take(o) {
    if (o.t === 'status') { if (!M.lap || o.at >= M.lap.at) M.lap = o; heard(o); if (!M.base && !M.rev) old(); return; }
    if (o.t !== 'doc') return;
    heard(o);
    if (editing()) { held = held || []; held.push(o); return; } // never swap the page under your fingers
    doc(o);
  }
  let oldT = 0; const old = () => { clearTimeout(oldT); oldT = setTimeout(() => { if (!M.base) set('old'); }, 12000); };
  function heard(o) { if (o.old) return; M.seen = Date.now(); clearTimeout(waitT); set('live'); keep(); tell(); }
  function doc(o) {
    let base;
    if (o.full) base = clone(o.full); else if (M.base && o.from === M.rev) base = apply(clone(M.base), o.ops || []);
    else { if (o.rev !== M.rev) { clearTimeout(helloT); helloT = setTimeout(() => hello(true), 1500); } return; }
    const first = !M.base; let mine;
    if (first) {
      // first link: Zenko's copy wins, anything made here that she lacks is added, nothing is deleted
      const mineDoc = S.sample ? null : shared();
      if (mineDoc && mineDoc.gym) mineDoc.gym.routines = (mineDoc.gym.routines || []).filter((r) => !['push', 'pull', 'legs'].includes(r.id) || (mineDoc.gym.logs || []).some((l) => l.routine === r.id));
      mine = mineDoc ? diff(base, mineDoc).filter((x) => x.o === 'set' && at(base, x.p) === undefined && x.v !== '' && x.v != null) : [];
      delete S.sample;
    } else mine = diff(after(o.n || 0), shared()); // what I changed since the edits this answer already has
    M.sent = M.sent.filter((x) => x.n > (o.n || 0));
    if (M.queued && o.n >= M.queued.n) M.queued = null;
    const before = shared(), next = apply(clone(base), mine);
    for (const k of Object.keys(S)) if (!LOCAL.includes(k) && !(k in next)) delete S[k];
    for (const k in next) if (!LOCAL.includes(k)) S[k] = next[k];
    M.base = base; M.rev = o.rev; keep(); Z.saveLocal();
    if (JSON.stringify(before) !== JSON.stringify(shared())) { const s = document.getElementById('sanct'); if (s && !s.hidden && Z.hallNow) Z.renderHall(Z.hallNow(), true); Z.relay.changed && Z.relay.changed(); }
    if (first) Z.toast('Linked with your laptop', 'Everything in Zenko is here now, and what you tick here is ticked there.', 'spark');
    if (mine.length) later(1200);
  }
  const release = () => { if (held && !editing()) { const h = held; held = null; h.forEach(doc); } };
  document.addEventListener('focusout', () => setTimeout(release, 80)); document.addEventListener('click', () => setTimeout(release, 500));

  /* ——— the live line, only while the page is on screen ——— */
  function line() {
    if (!pair || document.hidden) return; hang();
    es = new EventSource(`${SERVER}/${pair.topic}d/sse?since=${M.since || '12h'}`);
    const born = Date.now(), me = es;
    es.onmessage = (e) => {
      let m; try { m = JSON.parse(e.data); } catch (x) { return; }
      if (m.event !== 'message' || seenIds.includes(m.id)) return; seenIds.push(m.id); if (seenIds.length > 200) seenIds = seenIds.slice(-100);
      const old = Date.now() / 1000 - m.time > 600;
      chain = chain.then(async () => { const s = join(m.message || ''); if (s) { const o = await open(s); if (o && !(old && o.t === 'status')) { o.old = old; o.recv = Math.min(Date.now(), m.time * 1000); take(o); } } if (!parts.size) { M.since = m.id; keep(); } }).catch(() => {});
    };
    es.onerror = () => { if (es !== me) return; hang(); esWait = Date.now() - born > 30000 ? 1500 : Math.min(60000, esWait * 2); if (navigator.onLine === false) set('offline'); esT = setTimeout(line, esWait); };
  }
  function hang() { clearTimeout(esT); if (es) { es.onerror = null; es.close(); es = null; } }
  function wake() { if (!pair) return; if (document.hidden) { hang(); clearTimeout(helloT); if (pending()) push(); return; } if (!es) { esWait = 1500; line(); } if (Date.now() - M.seen > 20000) hello(); later(1500); }

  /* ——— the remote ——— */
  async function cmd(c, extra) {
    if (!pair) return false; const t = Date.now();
    M.busy = c; tell();
    const end = (msg) => { delete M.busy; tell(); if (msg) Z.toast('Nothing changed on the laptop', msg, 'info'); };
    try { await post(Object.assign({ t: 'cmd', c }, extra)); } catch (e) { fail(e); end(e.message === 'limit' ? 'Today’s free message limit is used up. It resets tomorrow.' : 'This phone could not reach the internet.'); return false; }
    return new Promise((res) => { const f = () => { if (M.seen > t) { clearTimeout(to); subs.delete(f); end(); res(true); } }; const to = setTimeout(() => { subs.delete(f); end('It did not answer. Is Zenko open there?'); set('away'); res(false); }, 14000); subs.add(f); });
  }

  const LINES = { live: ['on', 'Live with your laptop'], wait: ['wait', 'Finding your laptop'], away: ['off', 'Laptop is resting'], offline: ['off', 'Offline'], old: ['off', 'Update Zenko on the laptop'], limit: ['off', 'Sync rests until tomorrow'] };
  const start = () => { ckey = null; pair = parse(M.code); if (!pair) { set('off'); return; } if (!supported()) { set('off'); return; } state = live() ? 'live' : 'wait'; line(); hello(); later(1500); tell(); };
  Z.relay = {
    parse, apply, seal, open, join, supported,
    paired: () => !!pair, state: () => state, live: () => state === 'live', pending,
    lap: () => M.lap, busy: () => M.busy, seen: () => M.seen, on: (f) => subs.add(f), cmd, code: () => (pair ? pair.code : ''),
    refresh: () => hello(true), hello, later,
    pair(code) {
      const p = parse(code); if (!p) return false;
      hang(); if (!pair || pair.topic !== p.topic) Object.assign(M, { since: '', base: null, rev: '', seen: 0, lap: null, queued: null, sent: [] });
      held = null; M.code = p.code; keep(); start(); return true;
    },
    unpair() { hang(); clearTimeout(helloT); clearTimeout(pushT); pair = null; held = null; M = { code: '', since: '', base: null, rev: '', seen: 0, lap: null, queued: null, sent: [] }; keep(); set('off'); tell(); },
    chip() {
      if (!pair) return `<button class="sync-chip link" data-pairphone><i></i>Link your laptop</button>`;
      const [c, l] = LINES[state] || LINES.away; return `<button class="sync-chip ${c}" data-pairphone><i></i>${l}</button>`;
    }
  };
  delete M.busy;
  Z.onChange(() => later());
  document.addEventListener('visibilitychange', wake); addEventListener('online', wake); addEventListener('pagehide', hang);
  if (Z.mobile) start();
})();
