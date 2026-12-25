/* ZENKO on a phone: the laptop remote, health from the phone, asking Zenko, linking, and what the Android app adds.
   In the Android app window.ZenkoApp is the native side (android/app/.../Bridge.kt); it calls back through ZenkoPhone.on(). */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S, N = Z.native, $ = Z.$, $$ = Z.$$, esc = Z.esc, ico = Z.ico, R = Z.relay;
  const SITE = 'https://zenkoshrine.vercel.app';
  const json = (s, d) => { try { return JSON.parse(s); } catch (e) { return d; } };
  const info = () => (N ? json(N.info(), {}) : {});
  const btn = (label, attrs = '', cls = 'small', icon = '') => `<button class="btn ${cls}" ${attrs}><span class="shine"></span><span>${icon ? ico(icon) : ''}${label}</span></button>`;
  const mmss = (s) => { s = Math.max(0, Math.floor(s)); const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60); return h ? `${h}:${Z.pad(m)}:${Z.pad(s % 60)}` : `${m}:${Z.pad(s % 60)}`; };
  const kick = (t) => `<span class="kicker"><i class="lz"></i>${t}</span>`;
  const again = () => { const s = $('#sanct'); if (s && !s.hidden && Z.hallNow && !$('#modal').classList.contains('open') && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || '')) Z.renderHall(Z.hallNow(), true); };

  /* ——— the laptop, as it last described itself; the phone counts on by itself between messages ——— */
  function lap() {
    const l = R.lap(); if (!l || !R.live()) return null;
    const gone = Math.max(0, (Date.now() - (l.recv || Date.now())) / 1000), s = l.s, b = l.brk;
    const done = s ? Math.min(s.planned, s.elapsed + (s.paused ? 0 : gone)) : 0;
    const bl = b ? Math.max(0, b.planned - b.elapsed - gone) : 0;
    return { s, done, left: s ? s.planned - done : 0, k: s && s.planned ? done / s.planned : 0, brk: b && bl > 0 ? bl : 0, lock: l.lock && l.lock * 1000 > Date.now(), today: l.today + (s ? done : 0) };
  }
  /* what "Start" means now: the block that is on, or about to be, else a plain focus */
  function nextUp() {
    const d = new Date(), m = d.getHours() * 60 + d.getMinutes(), it = Z.dayItems(d).filter((x) => x.kind === 'block' && !x.done);
    const on = it.find((x) => x.start <= m && m < x.end), soon = it.find((x) => x.start > m && x.start - m <= 15), x = on || soon;
    return x ? { ref: x.ref, task: x.title, mins: Z.clamp(on ? x.end - m : x.end - x.start, 5, 240) } : { task: 'Focus', mins: phone._mins || 25 };
  }
  const busy = () => (R.busy() ? ' disabled' : '');
  const controls = (l) => l.brk ? btn('End break', 'data-cmd="endbreak"' + busy(), 'small solid', 'check')
    : l.s ? btn(l.s.paused ? 'Resume' : 'Pause', `data-cmd="${l.s.paused ? 'resume' : 'pause'}"` + busy(), 'small', l.s.paused ? 'play' : 'pause') + btn('Done', 'data-cmd="finish"' + busy(), 'small solid', 'check') : '';

  const phone = (Z.phone = {
    /* one quiet line at the top of the Sanctuary, only when there is something to say */
    strip() {
      if (!Z.mobile) return '';
      const up = phone._update; const out = [];
      if (up) out.push(`<section class="panel c-12 strip"><span class="fi">${ico('download')}</span><span class="body"><b>Version ${esc(up.name)} is ready</b><small>${esc(up.note || 'Installs over this one. Your data stays.')}</small></span>${btn('Get it', 'data-update', 'small solid')}</section>`);
      const l = lap();
      if (l && (l.s || l.brk)) out.push(`<section class="panel c-12 strip lapnow"><span class="fi">${ico(l.brk ? 'moon' : 'flame')}</span><span class="body"><b>${l.brk ? 'On a break' : esc(l.s.task)}</b><small>On your laptop · <span class="num" data-lapt></span> ${l.s && l.s.paused ? 'left, paused' : 'left'}</small></span><span class="row">${controls(l)}</span><span class="live-bar"><i data-lapb></i></span></section>`);
      else if (!R.paired() && !S.settings.noLink) out.push(`<section class="panel c-12 strip"><span class="fi">${ico('repeat')}</span><span class="body"><b>Do you use Zenko on a laptop?</b><small>Link it once. Plans, reminders, exams and study time then move both ways.</small></span><span class="row">${btn('Link', 'data-pairphone', 'small solid')}<button class="iconbtn" data-nolink aria-label="Hide this">${ico('x')}</button></span></section>`);
      return out.join('');
    },
    /* the remote, in the Ward */
    remote() {
      if (!Z.mobile) return '';
      const h = (k, body) => `<section class="panel c-12 remote"><div class="panel-h"><h3>On your laptop</h3><span class="kicker">${k}</span></div>${body}</section>`;
      if (!R.paired()) return h('Remote', `<p class="small" style="margin:0 0 16px">Start and pause Zenko's focus sessions, breaks and lock-in from here.</p>${btn('Link your laptop', 'data-pairphone', 'small', 'repeat')}`);
      const l = lap();
      if (!l) return h(R.state() === 'wait' ? 'Looking' : 'Resting', `<p class="small" style="margin:0 0 16px">${R.state() === 'old' ? 'Your laptop answered, but its Zenko is too old for this app. Update ZenkoRust there and open this again.' : 'Your laptop is asleep, offline, or Zenko is closed there. Whatever you change here waits for it.'}</p>${btn('Look again', 'data-look', 'small ghost', 'repeat')}`);
      const nx = nextUp();
      return h(l.lock ? 'Locked in' : l.s ? (l.s.paused ? 'Paused' : 'Focusing') : l.brk ? 'Break' : 'Ready', `<div class="rm">
        <div class="rm-t"><b class="num" data-lapt>${l.s || l.brk ? '' : nx.mins + ':00'}</b><span>${l.brk ? 'Break' : esc(l.s ? l.s.task : nx.task)}</span><small>${Z.dur(Math.floor(l.today / 60))} focused today</small></div>
        <span class="live-bar"><i data-lapb></i></span>
        <div class="controls">${l.s || l.brk ? controls(l) + (l.s ? btn('Stop', 'data-cmd="stop"' + busy(), 'small ghost', 'stop') : '') : btn('Start', 'data-start' + busy(), 'small solid', 'play') + btn('Break', 'data-cmd="break"' + busy(), 'small ghost', 'moon')}${btn(l.lock ? 'Unlock' : 'Lock in', `data-cmd="${l.lock ? 'unlock' : 'lockin'}"` + busy(), 'small ghost', 'ward')}</div>
        ${l.s || l.brk || nx.ref ? '' : `<div class="seg" id="rmMins">${[15, 25, 45, 60].map((m) => `<button data-v="${m}">${m}</button>`).join('')}</div>`}</div>`);
    },
    /* steps, sleep and heart from the phone (Health Connect), in the Mountain */
    health() {
      if (!N) return '';
      const st = info().health, h = (b, k = 'From your watch') => `<section class="panel c-12 health"><div class="panel-h"><h3>Your body today</h3><span class="kicker">${k}</span></div>${b}</section>`;
      if (st === 'none') return '';
      if (st !== 'ok') return h(`<p class="small" style="margin:0 0 16px">Steps, sleep and heart rate can come from your Fitbit or watch, through Health Connect on this phone. Zenko only reads them.</p>${btn(st === 'install' ? 'Get Health Connect' : 'Connect', 'data-health', 'small', 'flame')}`, 'Health Connect');
      const days = json(N.health(), []), tk = Z.dkey(), t = days.find((d) => d.d === tk) || {}, goal = info().stepGoal || 8000;
      const week = Array.from({ length: 7 }, (_, i) => { const d = Z.addDays(new Date(), i - 6), x = days.find((y) => y.d === Z.dkey(d)) || {}; return { l: Z.DAYS[(d.getDay() + 6) % 7][0], v: x.steps || 0 }; }), mx = Math.max(goal, ...week.map((x) => x.v));
      const stat = (v, l) => `<div class="stat"><b class="num">${v}</b><span>${l}</span></div>`;
      return h(`<div class="stats">${stat((t.steps || 0).toLocaleString('en'), 'Steps')}${stat(t.sleep_min ? Z.dur(t.sleep_min) : '–', 'Sleep')}${stat(t.rhr || t.hr_avg || '–', t.rhr ? 'Resting bpm' : 'Average bpm')}${stat(t.kcal ? t.kcal.toLocaleString('en') : '–', 'kcal')}</div>
        <div class="stepbars" style="--goal-n:${goal / mx}">${week.map((x) => `<span class="${x.v >= goal ? 'hit' : ''}"><i style="height:${(x.v / mx) * 100}%"></i><small>${x.l}</small></span>`).join('')}</div>
        ${t.deep || t.rem ? `<p class="small" style="margin:16px 0 0">Last night: ${Z.dur(t.deep || 0)} deep, ${Z.dur(t.rem || 0)} REM${t.awake ? `, ${Z.dur(t.awake)} awake` : ''}.</p>` : ''}
        ${(t.workouts || []).map((w) => `<p class="small" style="margin:8px 0 0">${esc(w.type)}, ${Z.dur(w.mins)}${w.kcal ? `, ${w.kcal} kcal` : ''}</p>`).join('')}`);
    },
    bind(r) {
      tick();
      const on = (sel, f) => $$(sel, r).forEach((b) => (b.onclick = () => f(b)));
      on('[data-cmd]', (b) => { N && N.haptic(); Z.sfx('tap'); R.cmd(b.dataset.cmd); again(); });
      on('[data-start]', () => { N && N.haptic(); const n = nextUp(); Z.sfx('start'); R.cmd('start', n); again(); });
      on('[data-look]', () => R.hello());
      on('[data-nolink]', () => { S.settings.noLink = true; Z.save(true); again(); });
      on('[data-health]', () => N.askHealth());
      on('[data-update]', () => N.open(phone._update.url));
      const m = $('#rmMins', r); m && Z.seg(m, phone._mins || 25, (v) => { phone._mins = +v; again(); });
    },

    /* ——— linking ——— */
    pairSheet() {
      if (R.paired()) {
        const seen = R.seen(), st = R.state();
        return Z.modal(`${kick('Your laptop')}<h3 class="h2" style="margin:14px 0 10px">${st === 'live' ? 'Live with your laptop.' : 'Linked, and waiting.'}</h3>
          <p class="small" style="margin:0;line-height:1.7">${st === 'live' ? 'What you change here appears there in a moment, and the other way round.' : st === 'old' ? 'Your laptop has an older Zenko. Update ZenkoRust there, then open this again.' : st === 'offline' ? 'This phone is offline. Your changes are kept and sent when it is back.' : st === 'limit' ? 'The free relay allows 250 messages a day and today’s are used up. Your changes are kept and sent tomorrow.' : 'Zenko is closed or the laptop is asleep. Your changes are kept and arrive when she opens.'}${seen ? ` Last heard ${ago(seen)}.` : ''}${R.pending() ? ' Some changes are still on their way.' : ''}</p>
          <div class="modal-actions">${btn('Unlink', 'data-unlink', 'small danger')}${btn('Refresh everything', 'data-refresh', 'small ghost', 'repeat')}${btn('Close', 'data-close', 'small solid')}</div>`, (box) => {
          $('[data-refresh]', box).onclick = () => { R.refresh(); Z.closeModal(); };
          $('[data-unlink]', box).onclick = async () => { Z.closeModal(); if (await Z.confirm('Unlink this phone?', 'Everything already here stays. Changes stop moving between the phone and the laptop.', 'Unlink')) { R.unpair(); N && N.setPair(''); again(); } };
        });
      }
      const cam = !!N || 'BarcodeDetector' in window;
      Z.modal(`${kick('Link your laptop')}<h3 class="h2" style="margin:14px 0 14px">One code, once.</h3>
        <ol class="steps"><li>On the laptop, open Zenko and type <b>pair phone</b> in her chat.</li><li>A page with a square code opens.</li><li>${cam ? 'Scan it here.' : 'Open the text under it, copy it, and paste it here.'}</li></ol>
        ${cam ? btn('Scan the code', 'data-scan', 'solid', 'eye') : ''}
        <video id="scanV" playsinline muted hidden></video>
        <form id="pf" class="addline"><label class="field"><input name="c" placeholder=" " autocomplete="off" autocapitalize="off" spellcheck="false"><span>${cam ? 'Or paste the code' : 'Paste the code'}</span></label>${btn('Link', 'type="submit"', 'small')}</form>
        <p class="small" id="pErr" style="min-height:1.4em;margin:12px 0 0;color:var(--crimson-hi)"></p>
        <p class="small" style="margin:0">The code holds a secret key. Everything between the two is locked with it, so only they can read it.</p>`, (box) => {
        const go = (c) => { if (link(c)) Z.closeModal(); else $('#pErr', box).textContent = R.supported() ? 'That is not a Zenko code. Try again.' : 'This browser is too old to link. Update it and try again.'; };
        phone._scan = go;
        $('#pf', box).onsubmit = (e) => { e.preventDefault(); go(new FormData(e.target).get('c')); };
        const sc = $('[data-scan]', box); sc && (sc.onclick = () => (N ? N.scan() : webScan($('#scanV', box), go, (m) => ($('#pErr', box).textContent = m))));
        document.activeElement && document.activeElement.blur();
      });
    },

    /* ——— asking Zenko (Android app) ——— */
    ask() {
      const log = json(N.chat(), []);
      const line = (m) => `<div class="msg ${m.me ? 'me' : ''}">${esc(m.t)}</div>`;
      Z.modal(`${kick('Ask Zenko')}<div class="chat" id="chat">${log.length ? log.map(line).join('') : `<p class="small">Ask about today, an exam date, your sleep or your steps. ${info().brain ? 'She can answer other small questions too.' : 'Link a laptop with her online brain turned on and she can answer other small questions too.'}</p>`}</div>
        <form id="af" class="addline"><label class="field"><input name="q" placeholder=" " autocomplete="off" maxlength="400"><span>Your question</span></label>${btn('Ask', 'type="submit"', 'small solid')}</form>
        <div class="modal-actions">${log.length ? btn('Clear', 'data-clear', 'small ghost') : ''}${btn('Close', 'data-close', 'small ghost')}</div>`, (box) => {
        const c = $('#chat', box), end = () => (c.scrollTop = c.scrollHeight); end();
        $('#af', box).onsubmit = (e) => { e.preventDefault(); const f = e.target.q, q = f.value.trim(); if (!q || c.querySelector('.wait')) return; f.value = ''; if (!c.querySelector('.msg')) c.innerHTML = ''; c.insertAdjacentHTML('beforeend', line({ me: 1, t: q }) + '<div class="msg wait">…</div>'); end(); N.ask(q); };
        phone._answer = (t) => { const w = c.querySelector('.wait'); if (w) { w.classList.remove('wait'); w.textContent = t; end(); } };
        const cl = $('[data-clear]', box); cl && (cl.onclick = () => { N.clearChat(); Z.closeModal(); });
      });
    },

    /* ——— settings ——— */
    settings() {
      const i = info(), tg = (id, l, on) => `<label class="toggle"><span>${l}</span><input type="checkbox" data-n="${id}" ${on ? 'checked' : ''}><span class="sw"><i></i></span></label>`;
      return `<h4>Your laptop</h4><div class="sync-box"><span data-sync>${R.chip()}</span><p class="small" style="margin:12px 0 0;line-height:1.7">${R.paired() ? 'Timetable, reminders, exams, study time, check-ins, notes and body weight are shared with Zenko on the laptop.' : 'With Zenko on a laptop, link once and everything moves both ways. Without one, this works by itself.'}</p></div>
        ${N ? `<h4>This phone</h4>${tg('notify', 'Ring for blocks and reminders', i.notify)}${tg('h24', '24-hour clock at the bedside', i.h24)}${tg('auto', 'Open the bedside clock while charging', i.auto)}${tg('red', 'Red numbers at night', i.red)}
          <label class="field"><input type="number" min="1000" max="50000" step="500" id="stSteps" placeholder=" " value="${i.stepGoal || 8000}"><span>Daily step goal</span></label>
          <div class="row" style="margin-top:16px">${btn('Bedside clock', 'data-bed', 'small ghost', 'moon')}${i.health === 'ask' ? btn('Connect health', 'data-health', 'small ghost', 'flame') : ''}</div>
          <p class="small" style="margin:16px 0 0">Zenko for Android ${esc(i.version)}. ${phone._update ? `<button class="link" data-update>Get version ${esc(phone._update.name)}</button>` : 'You have the newest version.'}</p>`
        : Z.app ? '' : `<h4>On your home screen</h4><p class="small" style="margin:0;line-height:1.7">${Z.ios ? 'In Safari, tap Share, then “Add to Home Screen”. Zenko then opens full screen, like an app, and works offline.' : `The Android app adds reminders that ring, the bedside clock and health. <a class="link" href="app/Zenko.apk" data-apk>Download it</a>.`}</p>`}`;
    },
    bindSettings(d) {
      const on = (sel, f) => $$(sel, d).forEach((b) => (b.onclick = () => f(b)));
      $$('[data-n]', d).forEach((x) => (x.onchange = () => { N.set(x.dataset.n, x.checked ? '1' : '0'); Z.sfx('tick'); }));
      const g = $('#stSteps', d); g && (g.onchange = () => { N.set('steps', String(Z.clamp(+g.value || 8000, 1000, 50000))); again(); });
      on('[data-bed]', () => N.bedside()); on('[data-health]', () => N.askHealth()); on('[data-update]', () => N.open(phone._update.url));
    },
    /* the phone's back gesture: close what is open, then go home, then leave */
    back() {
      if ($('#modal').classList.contains('open')) { Z.closeModal(); return true; }
      if ($('#settings').classList.contains('open')) { Z.closeDrawer(); return true; }
      if (location.hash && location.hash !== '#/sanctuary') { location.hash = '#/sanctuary'; return true; }
      return false;
    }
  });
  const ago = (t) => { const m = Math.round((Date.now() - t) / 60000); return m < 1 ? 'just now' : m < 60 ? m + ' min ago' : m < 1440 ? Math.round(m / 60) + ' h ago' : Math.round(m / 1440) + ' days ago'; };
  function link(code) { if (!R.supported() || !R.pair(code)) return false; if (N) N.setPair(R.code()); delete S.settings.noLink; Z.save(true); Z.toast('Looking for your laptop', 'Keep Zenko open there for a moment.', 'spark'); again(); return true; }

  /* a phone browser that can read codes itself */
  async function webScan(v, go, err) {
    let st; try { st = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' } }); } catch (e) { return err('The camera is not allowed. Paste the code instead.'); }
    v.srcObject = st; v.hidden = false; await v.play(); const det = new window.BarcodeDetector({ formats: ['qr_code'] });
    const stop = () => { st.getTracks().forEach((t) => t.stop()); v.hidden = true; };
    const loop = async () => { if (!v.isConnected || !$('#modal').classList.contains('open')) return stop(); try { const c = await det.detect(v); if (c.length) { stop(); return go(c[0].rawValue); } } catch (e) {} setTimeout(loop, 250); }; loop();
  }

  /* ——— the running numbers ——— */
  function tick() {
    const l = lap(); if (!l || !(l.s || l.brk)) return;
    $$('[data-lapt]').forEach((e) => (e.textContent = mmss(l.brk || l.left))); $$('[data-lapb]').forEach((e) => (e.style.width = (l.brk ? 100 : l.k * 100) + '%'));
  }
  if (Z.mobile) setInterval(() => { if (!document.hidden) tick(); }, 1000);
  let sig = ''; R.on(() => { const l = R.lap(), x = JSON.stringify([R.state(), R.busy(), l && l.s && [l.s.task, l.s.paused, l.s.planned], l && !!l.brk, l && l.lock]); if (x !== sig) { sig = x; if (Z.hallNow && ['sanctuary', 'ward'].includes(Z.hallNow())) again(); } });

  /* ——— the plan as the phone's own alarms and bedside clock read it (same shape and ids as the laptop's agenda) ——— */
  function agenda() {
    const items = [], anytime = [], soon = [], d0 = new Date();
    for (let i = 0; i < 7; i++) {
      const d = Z.addDays(Z.parse(Z.dkey(d0)), i), k = Z.dkey(d), t0 = Math.floor(d.getTime() / 1000);
      Z.dayItems(d).forEach((x) => {
        const id = x.kind === 'block' ? x.ref : x.kind === 'ema' ? 'ema:' + String(x.g.id).replace(/^ema-/, '') + (x.g.repeat === 'daily' ? ':' + k : '') : 'dl:' + x.g.id;
        const done = x.g && x.g.repeat === 'daily' ? x.done && i === 0 : x.done;
        if (x.kind === 'ema' && !x.g.date) { if (!done) anytime.push({ id, k: 'ema', title: x.title, done }); return; }
        const day = x.late ? Math.floor(Z.parse(x.g.date).getTime() / 1000) : t0;
        items.push({ id, k: x.kind, title: x.title, at: day + (x.start || 0) * 60, allday: x.start == null, mins: x.end ? x.end - x.start : 0, cat: x.b ? x.b.cat : x.kind === 'ema' ? 'Reminder' : x.g.kind || '', done, late: !!x.late });
      });
    }
    const a = Z.dkey(Z.addDays(d0, 7)), b = Z.dkey(Z.addDays(d0, 200));
    S.goals.filter((g) => !g.done && g.src !== 'ema' && g.date >= a && g.date < b).sort((x, y) => x.date.localeCompare(y.date)).slice(0, 8).forEach((g) => soon.push({ title: g.text, date: g.date, kind: g.kind || '' }));
    return { t: 'agenda', v: 1, at: Math.floor(Date.now() / 1000), name: S.name || '', items, anytime, soon };
  }
  phone.agenda = agenda;
  if (N) {
    let t = 0, last = '';
    const give = () => { clearTimeout(t); t = setTimeout(() => { if (S.sample) return; const a = agenda(), k = JSON.stringify([a.name, a.items, a.anytime, a.soon]); if (k !== last) { last = k; N.agenda(JSON.stringify(a)); } }, 1200); };
    /* reminders ticked on their notification while the app was closed */
    const ticks = () => { const l = json(N.takeDone(), []); if (!l.length) return; l.forEach((id) => { const [k, a, d] = id.split(':'); if (k === 'tt') Z.toggleItem('tt:' + a, d, true); else if (k === 'dl') Z.toggleItem('g:' + a, undefined, true); else if (!d || d === Z.dkey()) Z.toggleItem('g:ema-' + a, undefined, true); }); Z.save(); again(); };
    phone.changed = give; R.changed = give; Z.onChange(give);
    const check = async () => { try { const v = await (await fetch(SITE + '/app/version.json', { cache: 'no-store' })).json(); if (v && v.code > (info().code || 0)) { phone._update = { name: v.name, note: v.note, url: SITE + '/app/Zenko.apk' }; again(); } } catch (e) {} };
    window.ZenkoPhone = { on(what, data) {
      if (what === 'scan') { if (data && phone._scan) phone._scan(data); }
      else if (what === 'answer') phone._answer && phone._answer(data);
      else if (what === 'health') again();
      else if (what === 'resume') { ticks(); give(); again(); }
      else if (what === 'toast') Z.toast(data, '', 'info');
      else if (what === 'insets') { const [t2, b] = String(data).split(','); const r = document.documentElement.style; r.setProperty('--sat', t2 + 'px'); r.setProperty('--sab', b + 'px'); }
    }, back: () => phone.back() };
    const i = info(); if (i.top != null) window.ZenkoPhone.on('insets', i.top + ',' + i.bottom);
    if (i.pair && !R.paired()) R.pair(i.pair); // linked before this version: carry the link over
    const s0 = Z.sfx; Z.sfx = (n, a) => { if (n === 'done' || n === 'achieve') N.haptic(); s0(n, a); };
    setTimeout(() => { ticks(); give(); check(); }, 1500);
  } else window.ZenkoPhone = { back: () => phone.back() };

  document.addEventListener('click', (e) => {
    if (e.target.closest('[data-pairphone]')) { e.preventDefault(); phone.pairSheet(); }
    const x = e.target.closest('a[href^="http"]'); if (N && x) { e.preventDefault(); N.open(x.href); }
    if (e.target.closest('[data-apk]')) Z.toast('Your download has begun', 'Open Zenko.apk when it is done. Android asks once to allow installs from your browser.', 'download');
  });
  /* a scanned code can also open the page itself: #/pair/ZENKO1:… */
  const m = /^#\/pair\/(.+)$/.exec(location.hash); if (m && Z.mobile) { history.replaceState(null, '', '#/sanctuary'); setTimeout(() => link(decodeURIComponent(m[1])), 1200); }

  if (Z.mobile) {
    const ask = $('#askBtn'), bed = $('#bedBtn'); if (N) { ask.hidden = bed.hidden = false; ask.onclick = phone.ask; bed.onclick = () => N.bedside(); }
  }
  if (!N && 'serviceWorker' in navigator && /^https:|localhost/.test(location.protocol + location.hostname)) navigator.serviceWorker.register('sw.js').catch(() => {});
})();
