/* ZENKO live sync: the sanctuary and the Zenko app on this PC share one copy of everything.
   Zenko listens on 127.0.0.1 only. A page must be allowed once inside Zenko before it can read or write.
   Changes travel as small patches (path + value), so edits made at the same moment on both sides both survive. */
(function () {
  const Z = window.Z, S = Z.S;
  const PORTS = [47213, 47214, 47215];
  const LOCAL = ['settings', 'timer', 'focusRun', 'sample', 'v', 'created'];
  const MEMO = 'zenko.sync.v1';
  let base = null, port = null, rev = '', state = 'idle', timer = 0, pushing = false, pairT = 0, lastOps = '', lastRev = '';
  try { const m = JSON.parse(localStorage.getItem(MEMO) || 'null'); if (m && m.base) { base = m.base; rev = m.rev || ''; port = m.port || null; } } catch (e) {}
  // Browsers may ask before a page reaches this PC, so only look for Zenko once you have asked to link
  // (or in Zenko Browser, whose home button adds ?from=zenko-browser).
  // A phone is never on the same machine as Zenko: there relay.js does the syncing instead.
  let auto = !Z.mobile && (!!base || /[?&]from=zenko/.test(location.search));
  const memo = () => { try { localStorage.setItem(MEMO, JSON.stringify({ base, rev, port })); } catch (e) {} };

  const shared = () => { const o = {}; for (const k in S) if (!LOCAL.includes(k)) o[k] = S[k]; return JSON.parse(JSON.stringify(o)); };
  const isObj = (x) => x && typeof x === 'object' && !Array.isArray(x);
  const byId = (a) => Array.isArray(a) && a.every((x) => isObj(x) && x.id != null);
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  /* the changes that turn a into b */
  function diff(a, b, p = [], out = []) {
    if (same(a, b)) return out;
    if (isObj(a) && isObj(b)) {
      for (const k in a) if (!(k in b)) out.push({ p: [...p, k], o: 'del' });
      for (const k in b) diff(a[k], b[k], [...p, k], out);
    } else if (byId(a) && byId(b) && p.length) {
      const A = new Map(a.map((x) => [String(x.id), x]));
      const B = new Set(b.map((x) => String(x.id)));
      for (const [id] of A) if (!B.has(id)) out.push({ p: [...p, '#' + id], o: 'del' });
      for (const x of b) { const id = String(x.id); if (A.has(id)) diff(A.get(id), x, [...p, '#' + id], out); else out.push({ p: [...p, '#' + id], o: 'set', v: x }); }
    } else out.push({ p, o: 'set', v: b === undefined ? null : b });
    return out;
  }

  async function call(path, body, ms = 6000, prt = port) {
    const c = new AbortController(); const t = setTimeout(() => c.abort(), ms);
    try {
      const r = await fetch(`http://127.0.0.1:${prt}/zenko/${path}`, body === undefined ? { signal: c.signal, cache: 'no-store' } : { method: 'POST', body: JSON.stringify(body), headers: { 'Content-Type': 'application/json' }, signal: c.signal });
      if (r.status === 401) { setState('unpaired'); return null; }
      return r.ok ? await r.json() : null;
    } finally { clearTimeout(t); }
  }
  function setState(s) { if (s === state) return; const was = state; state = s; paint(); document.dispatchEvent(new CustomEvent('zenko:sync', { detail: { state: s, was } })); }

  /* find Zenko on this PC */
  async function look() {
    for (const p of port ? [port, ...PORTS.filter((x) => x !== port)] : PORTS) {
      try { const h = await call('hello', undefined, 1500, p); if (h && h.app === 'zenko') { port = p; return h; } } catch (e) {}
    }
    return null;
  }

  /* make the page show the document Zenko holds */
  const editing = () => { const a = document.activeElement; return $open() || (a && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) && a.closest('#sanct')); };
  const $open = () => { const m = document.getElementById('modal'); return m && m.classList.contains('open'); };
  function adopt(doc, r) {
    const before = shared();
    for (const k of Object.keys(S)) if (!LOCAL.includes(k) && !(k in doc)) delete S[k];
    for (const k in doc) if (!LOCAL.includes(k)) S[k] = doc[k];
    base = JSON.parse(JSON.stringify(doc)); rev = r; memo();
    Z.saveLocal();
    if (same(before, shared())) return;                   // nothing on screen changed: leave the page alone
    const sanct = document.getElementById('sanct');
    if (sanct && !sanct.hidden && Z.hallNow) Z.renderHall(Z.hallNow(), true);
  }

  async function tick() {
    clearTimeout(timer);
    if (state === 'off' || !auto) return;
    try {
      if (state !== 'linked') {
        const h = await look();
        if (!h) setState('none');
        else if (!h.paired) setState(state === 'pending' ? 'pending' : 'unpaired');
        else { setState('linked'); await first(); }
      } else await step();
    } catch (e) { setState(navigator.onLine === false ? 'none' : 'lost'); if (state === 'lost') port = null; }
    timer = setTimeout(tick, document.hidden ? 12000 : state === 'linked' ? 2500 : state === 'pending' ? 2000 : 9000);
  }
  /* first contact: Zenko's data wins, but anything made here that Zenko lacks is added, never deleted */
  async function first() {
    const res = await call('state');
    if (!res || !res.doc) return;
    const had = !!base, now = shared();
    let ops = [];
    if (had) ops = diff(base, now);                                                   // made here while Zenko was closed
    else if (!S.sample) ops = diff(res.doc, now).filter((o) => o.o === 'set');        // first link: add, never delete
    if (S.sample) { delete S.sample; Z.saveLocal(); }
    if (ops.length) { const r2 = await call('state', { ops }); if (r2 && r2.doc) adopt(r2.doc, r2.rev); else return; }
    else adopt(res.doc, res.rev);
    if (!had) Z.toast('Linked with Zenko', 'Your plans, deadlines, study and check-ins now move both ways, live.', 'windows');
  }
  async function step() {
    if (pushing || editing()) return;                     // typing or a dialog open: wait until it is done
    const now = shared();
    if (base && !same(now, base)) {
      const ops = diff(base, now), key = JSON.stringify(ops);
      // Zenko already took these exact changes and answered with this rev: it keeps those fields its own way,
      // so stop offering them again (that ping-pong redrew the page every few seconds)
      if (key === lastOps && rev === lastRev) { base = now; memo(); return; }
      pushing = true;
      try { const r = await call('state', { ops }); if (r && r.doc) { adopt(r.doc, r.rev); lastOps = key; lastRev = r.rev; } } finally { pushing = false; }
      return;
    }
    const r = await call('state?rev=' + rev);
    if (r && r.doc && r.rev !== rev) adopt(r.doc, r.rev);
  }

  /* little status chip in every hall's header */
  function paint() {
    document.querySelectorAll('[data-sync]').forEach((el) => { el.innerHTML = Z.sync.chip(); });
  }
  Z.sync = {
    state: () => state,
    linked: () => state === 'linked',
    port: () => port,
    LOCAL, shared,
    chip: () => Z.mobile ? (Z.relay ? Z.relay.chip() : '') : state === 'linked' ? `<span class="sync-chip on" data-tip="Every change here appears in Zenko on this PC, and the other way round"><i></i>Live with Zenko</span>`
      : state === 'pending' ? `<span class="sync-chip wait"><i></i>Allow it in Zenko</span>`
      : ['unpaired', 'idle', 'none'].includes(state) ? `<button class="sync-chip link" data-pair><i></i>Link with Zenko</button>`
      : state === 'lost' ? `<span class="sync-chip off"><i></i>Zenko is closed</span>` : '',
    async pair() {
      if (Z.mobile) return Z.phone && Z.phone.pairSheet();
      auto = true;
      if (!port) await look();
      if (!port) return Z.toast('Zenko is not open', 'Open Zenko on this PC (version zenko24 or newer), then try again.', 'info');
      try { await call('pair', {}); setState('pending'); Z.toast('Look at Zenko', 'She is asking whether this page may sync. Choose “Link them”.', 'windows'); clearTimeout(pairT); pairT = setTimeout(() => state === 'pending' && setState('unpaired'), 120000); tick(); } catch (e) { Z.toast('Zenko did not answer', 'Your browser may have blocked the connection. Allow access to devices on your network if it asks.', 'info'); }
    },
    async open(where) { try { const r = await call('open', { where }, 2500); return !!(r && r.ok); } catch (e) { return false; } },
    now: () => { clearTimeout(timer); tick(); },
    diff,
  };
  /* every save is sent to Zenko a moment later */
  const save = Z.save;
  Z.saveLocal = () => save(true);
  Z.save = (quiet) => { save(quiet); if (state === 'linked') { clearTimeout(timer); timer = setTimeout(tick, 500); } };
  document.addEventListener('click', (e) => { if (e.target.closest('[data-pair]')) { e.preventDefault(); Z.sync.pair(); } });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) Z.sync.now(); });
  document.addEventListener('focusout', () => state === 'linked' && setTimeout(() => !editing() && Z.sync.now(), 50));
  setTimeout(tick, 900);
})();
