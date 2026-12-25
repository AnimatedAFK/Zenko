/* ZENKO halls: the sanctuary and its six places. All data is real and stored locally. */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S, $ = Z.$, $$ = Z.$$, esc = Z.esc, ico = Z.ico;
  const root = () => $('#halls-root');
  const CATS = { study: ['Study', '#d4b16a'], training: ['Training', '#c4555a'], focus: ['Focus', '#8d9be0'], rest: ['Rest', '#5e9e88'], life: ['Life', '#9aa3b5'] };
  const SUBJ_COLORS = ['#d4b16a', '#c4555a', '#5e9e88', '#8d9be0', '#c98fb0', '#9aa3b5', '#d68f52'];
  const today = () => Z.dkey();
  S.intent = S.intent || {}; S.goals = S.goals || []; S.timer = S.timer || null; S.focusRun = S.focusRun || null;

  /* ——— shared bits ——— */
  const head = (k, kicker, title, desc, actions = '') => `<header class="hall-head"><div class="t"><span class="kanji-big">${k}</span><span class="kicker"><i class="lz"></i>${kicker}</span><h2>${title}</h2>${desc ? `<p>${desc}</p>` : ''}</div><div class="row"><span data-sync>${Z.sync ? Z.sync.chip() : ''}</span>${actions}${Z.mobile ? '' : `<button class="btn small ghost" data-app="${current}" data-tip="Opens Zenko on this PC"><span class="shine"></span><span>${ico('windows')}${['path', 'library', 'mountain', 'pond'].includes(current) ? 'Open in the app' : 'Open Zenko'}</span></button>`}</div></header>`;
  const panel = (cls, h, body, kick = '') => `<section class="panel ${cls}">${h ? `<div class="panel-h"><h3>${h}</h3>${kick ? `<span class="kicker">${kick}</span>` : ''}</div>` : ''}${body}</section>`;
  const empty = (icon, title, body) => `<div class="empty"><svg viewBox="0 0 24 24" class="ico" style="width:44px;height:44px;stroke-width:1"><use href="#i-${icon}"/></svg><b>${title}</b><span>${body}</span></div>`;
  const btn = (label, attrs = '', cls = 'small', icon = '') => `<button class="btn ${cls}" ${attrs}><span class="shine"></span><span>${icon ? ico(icon) : ''}${label}</span></button>`;
  const check = (on) => `<span class="check ${on ? 'on' : ''}"><svg viewBox="0 0 12 12"><path d="M2.5 6.2l2.4 2.4L9.6 3.6"/></svg></span>`;
  /* quiet = the same hall drawn again with new data (a sync from Zenko, or an edit here):
     everything lands in its final state at once, so entrance animations only play when you enter a hall */
  let quiet = false;
  function mount(html, after) {
    const r = root(); r.innerHTML = html;
    r.classList.toggle('hall-quiet', quiet);
    if (quiet) {
      $$('[data-rv],.reveal-line', r).forEach((el) => (el.closest('h1,h2,[data-rv]') || el).classList.add('in'));
      $$('[data-count]', r).forEach((el) => { el.dataset.v = el.dataset.count; el.textContent = (parseFloat(el.dataset.count) || 0).toFixed(+(el.dataset.dec || 0)) + (el.dataset.suffix || ''); });
      $$('[data-w]', r).forEach((el) => (el.style.transform = `scaleX(${el.dataset.w})`));
    }
    Z.edges(r); Z.bindPointer(r);
    if (!quiet) { Z.reveal(r); Z.countAll(r); }
    $$('.chart .ln', r).forEach((p) => { try { p.style.setProperty('--len', Math.ceil(p.getTotalLength()) + 1); } catch (e) {} });
    $$('input[type=range]', r).forEach((x) => x.style.setProperty('--v', ((x.value - x.min) / (x.max - x.min)) * 100 + '%'));
    if (!quiet) requestAnimationFrame(() => $$('[data-w]', r).forEach((el) => (el.style.transform = `scaleX(${el.dataset.w})`)));
    after && after(r);
    if (quiet) {
      // skip one-off entrance animations to their end; looping ones (spinning rings, the live dot) keep going
      try { r.getAnimations({ subtree: true }).forEach((a) => { const t = a.effect && a.effect.getTiming(); if (t && t.iterations !== Infinity) a.finish(); }); } catch (e) {}
      requestAnimationFrame(() => requestAnimationFrame(() => r.classList.remove('hall-quiet')));
    }
  }
  let current = 'sanctuary';
  const rerender = () => Z.renderHall(current, true);

  /* ——— derived data ——— */
  const sessionsOn = (k, kind) => S.sessions.filter((s) => Z.dkey(new Date(s.start)) === k && (!kind || s.kind === kind));
  const minsOn = (k, kind) => sessionsOn(k, kind).reduce((a, s) => a + s.mins, 0);
  const weekKeys = (off = 0) => { const w = Z.addDays(Z.weekStart(), off * 7); return Array.from({ length: 7 }, (_, i) => Z.dkey(Z.addDays(w, i))); };
  Z.weekStudyMins = () => weekKeys().reduce((a, k) => a + minsOn(k, 'study'), 0);
  const subjWeekMins = (id) => weekKeys().reduce((a, k) => a + sessionsOn(k, 'study').filter((s) => s.subj === id).reduce((x, s) => x + s.mins, 0), 0);
  const streak = (has) => { let n = 0, d = new Date(); if (!has(Z.dkey(d))) d = Z.addDays(d, -1); while (has(Z.dkey(d))) { n++; d = Z.addDays(d, -1); } return n; };
  const studyStreak = () => streak((k) => minsOn(k, 'study') > 0);
  const objs = (k = today()) => (S.objectives[k] = S.objectives[k] || []);
  Z.blocksOn = (d) => { const k = Z.dkey(d), wd = (d.getDay() + 6) % 7; return S.blocks.filter((b) => { if (b.repeat === 'none') return b.date === k; if (k < b.date) return false; if (b.repeat === 'daily') return true; if (b.repeat === 'weekdays') return wd < 5; if (b.repeat === 'weekly') return (Z.parse(b.date).getDay() + 6) % 7 === wd; return false; }).sort((a, b) => a.start - b.start); };
  const blockDone = (b, k) => !!(b.done && b.done[k]);
  const workouts = () => S.gym.logs.filter((l) => l.sets.length || l.app);
  const e1rm = (w, r) => w * (1 + r / 30);

  /* ——— everything that is on for a day: timetable blocks, reminders (emas) and deadlines, each with its own tick ——— */
  const hmOf = (t) => { const m = /^(\d{1,2}):(\d{2})/.exec(t || ''); return m ? +m[1] * 60 + +m[2] : null; };
  Z.dayItems = (d = new Date()) => {
    const k = Z.dkey(d), isToday = k === today();
    const out = Z.blocksOn(d).map((b) => ({ key: 'tt:' + b.id, ref: `tt:${b.id}:${k}`, title: b.title, start: b.start, end: b.start + b.dur, color: (CATS[b.cat] || CATS.life)[1], kind: 'block', done: blockDone(b, k), b }));
    S.goals.forEach((g) => {
      const ema = g.src === 'ema', daily = ema && g.repeat === 'daily';
      const on = daily || g.date === k || (isToday && (!g.done && (ema && !g.date || g.date && g.date < k)));
      if (!on) return;
      out.push({ key: 'g:' + g.id, ref: g.id, title: g.text, start: hmOf(g.time), end: null, color: ema ? '#c4555a' : '#f4e4b4', kind: ema ? 'ema' : 'deadline', late: !daily && !!g.date && g.date < k, label: ema ? 'Reminder' : g.kind || 'Deadline', done: !!g.done, g });
    });
    const rank = (x) => (x.late ? -1 : x.start == null ? 1e4 : x.start);
    return out.sort((a, b) => rank(a) - rank(b));
  };
  Z.toggleItem = (key, k = today(), to) => {
    if (key.startsWith('tt:')) { const b = S.blocks.find((x) => x.id === key.slice(3)); if (!b) return null; b.done = b.done || {}; const on = to == null ? !b.done[k] : to; if (on) b.done[k] = true; else delete b.done[k]; return on; }
    const g = S.goals.find((x) => String(x.id) === key.slice(2)); if (!g) return null; g.done = to == null ? !g.done : to; return g.done;
  };
  const daysTo = (k) => Math.round((Z.parse(k) - Z.parse(today())) / 864e5);
  const dayItem = (x, nowM) => { const now = x.kind === 'block' && !x.done && x.start <= nowM && nowM < x.end; return `<div class="item day-item ${x.done ? 'done' : ''} ${now ? 'now' : ''}" data-it="${esc(x.key)}"><button data-ittog aria-label="${x.done ? 'Mark not done' : 'Mark done'}: ${esc(x.title)}">${check(x.done)}</button><span class="body"><span class="txt">${esc(x.title)}</span><span class="meta num"><i class="dot" style="--c:${x.color}"></i>${x.late ? 'Since ' + shortD(x.g.date) : x.start == null ? 'Any time' : x.end ? Z.hm(x.start) + ' to ' + Z.hm(x.end) : Z.hm(x.start)}${x.label ? ' · ' + esc(x.label) : ''}${x.done ? '' : now ? ' · now' : x.start != null && x.start > nowM && !x.late ? ' · in ' + Z.dur(x.start - nowM) : ''}</span></span>${now ? `<span class="live-bar"><i style="width:${((nowM - x.start) / (x.end - x.start)) * 100}%"></i></span>` : ''}</div>`; };

  /* ——— charts (SVG, real data only) ——— */
  function lineChart(vals, { w = 560, h = 170, fmt = (v) => v, min, max } = {}) {
    if (vals.length < 2) return '';
    const pad = [28, 10, 22, 8]; const vs = vals.map((v) => v.v); let lo = min != null ? min : Math.min(...vs), hi = max != null ? max : Math.max(...vs); if (hi === lo) { hi += 1; lo -= 1; } const span = hi - lo; lo -= span * 0.08; hi += span * 0.08;
    const X = (i) => pad[3] + pad[0] + (i / (vals.length - 1)) * (w - pad[0] - pad[1] - pad[3]), Y = (v) => pad[2] / 2 + (1 - (v - lo) / (hi - lo)) * (h - pad[2] - 6);
    const d = vals.map((v, i) => `${i ? 'L' : 'M'}${X(i).toFixed(1)} ${Y(v.v).toFixed(1)}`).join('');
    const grid = [0, 0.5, 1].map((k) => { const v = lo + (hi - lo) * (0.1 + 0.8 * k); return `<line class="gl" x1="${pad[0]}" x2="${w - pad[1]}" y1="${Y(v)}" y2="${Y(v)}"/><text x="${pad[0] - 6}" y="${Y(v) + 3}" text-anchor="end">${fmt(Math.round(v * 10) / 10)}</text>`; }).join('');
    const labs = vals.map((v, i) => (i % Math.ceil(vals.length / 7) === 0 || i === vals.length - 1 ? `<text x="${X(i)}" y="${h - 4}" text-anchor="middle">${esc(v.l)}</text>` : '')).join('');
    return `<svg class="chart" viewBox="0 0 ${w} ${h}">${grid}<path class="area" d="${d}L${X(vals.length - 1)} ${h - pad[2]}L${X(0)} ${h - pad[2]}Z"/><path class="ln" d="${d}"/>${vals.map((v, i) => `<circle class="pt" cx="${X(i)}" cy="${Y(v.v)}" r="2.6" style="animation-delay:${0.8 + i * 0.04}s"><title>${esc(v.l)}: ${fmt(v.v)}</title></circle>`).join('')}${labs}</svg>`;
  }
  function barChart(vals, { w = 560, h = 160, fmt = (v) => v, cls = '' } = {}) {
    const max = Math.max(1, ...vals.map((v) => v.v)), bw = (w - 20) / vals.length;
    return `<svg class="chart" viewBox="0 0 ${w} ${h}"><line class="ax" x1="10" x2="${w - 10}" y1="${h - 20}" y2="${h - 20}"/>${vals.map((v, i) => { const bh = (v.v / max) * (h - 44); return `<rect class="bar ${cls}" x="${10 + i * bw + bw * 0.28}" y="${h - 20 - bh}" width="${bw * 0.44}" height="${Math.max(bh, v.v ? 1 : 0)}" style="animation-delay:${i * 0.035}s"><title>${esc(v.l)}: ${fmt(v.v)}</title></rect>${v.v ? `<text x="${10 + i * bw + bw / 2}" y="${h - 26 - bh}" text-anchor="middle">${fmt(v.v)}</text>` : ''}<text x="${10 + i * bw + bw / 2}" y="${h - 6}" text-anchor="middle">${esc(v.l)}</text>`; }).join('')}</svg>`;
  }
  const shortD = (k) => { const d = Z.parse(k); return `${d.getDate()} ${Z.MONTHS[d.getMonth()].slice(0, 3)}`; };
  const ring = (frac, big, small) => { const R = 80, C = 2 * Math.PI * R; return `<div class="ring-wrap"><svg viewBox="0 0 180 180"><g class="ticks">${Array.from({ length: 48 }, (_, i) => { const a = (i / 48) * Math.PI * 2; return `<line x1="${90 + Math.cos(a) * 86}" y1="${90 + Math.sin(a) * 86}" x2="${90 + Math.cos(a) * 89}" y2="${90 + Math.sin(a) * 89}"/>`; }).join('')}</g><circle class="track" cx="90" cy="90" r="${R}"/><circle class="bar" cx="90" cy="90" r="${R}" stroke-dasharray="${C}" stroke-dashoffset="${C}" data-off="${C * (1 - Z.clamp(frac, 0, 1))}"/></svg><div class="mid"><b class="num">${big}</b><span>${small}</span></div></div>`; };
  const animRings = (r) => { const go = () => $$('.ring-wrap .bar', r).forEach((c) => (c.style.strokeDashoffset = c.dataset.off)); quiet ? go() : requestAnimationFrame(() => setTimeout(go, 60)); };

  /* ——— badges (the Archive): every one is computed from real data ——— */
  const BADGES = [
    ['first-light', 'First light', 'Complete your first objective', () => [Object.values(S.objectives).flat().filter((o) => o.done).length, 1]],
    ['lantern-road', 'The lantern road', 'Complete seven objectives in one day', () => [Math.max(0, ...Object.values(S.objectives).map((a) => a.filter((o) => o.done).length)), 7]],
    ['path-maker', 'Path maker', 'Place ten blocks on your timetable', () => [S.blocks.length, 10]],
    ['keeper', 'Keeper of hours', 'Complete twenty timetable blocks', () => [S.blocks.reduce((a, b) => a + Object.keys(b.done || {}).length, 0), 20]],
    ['first-page', 'The first page', 'Log your first study session', () => [S.sessions.filter((s) => s.kind === 'study').length, 1]],
    ['ten-hours', 'Ten hours of ink', 'Study for ten hours in total', () => [Math.floor(S.sessions.filter((s) => s.kind === 'study').reduce((a, s) => a + s.mins, 0) / 60), 10]],
    ['fifty-hours', 'Fifty hours of ink', 'Study for fifty hours in total', () => [Math.floor(S.sessions.filter((s) => s.kind === 'study').reduce((a, s) => a + s.mins, 0) / 60), 50]],
    ['unbroken-week', 'Seven moons', 'Study on seven days in a row', () => [studyStreak(), 7]],
    ['bookworm', 'Last page turned', 'Finish a study book', () => [S.books.filter((b) => b.read >= b.pages && b.pages > 0).length, 1]],
    ['scribe', 'Scribe', 'Write five notes', () => [S.notes.length, 5]],
    ['first-climb', 'First steps', 'Log your first workout', () => [workouts().length, 1]],
    ['ten-climbs', 'The second torii', 'Log ten workouts', () => [workouts().length, 10]],
    ['summit', 'The summit', 'Log fifty workouts', () => [workouts().length, 50]],
    ['still-water', 'Still water', 'Write your first reflection', () => [Object.keys(S.reflect.entries).length, 1]],
    ['seven-nights', 'Seven nights', 'Reflect on seven different days', () => [Object.keys(S.reflect.entries).length, 7]],
    ['habit', 'Habit weaver', 'Keep any habit for seven days running', () => [Math.max(0, ...S.reflect.habits.map((h) => streak((k) => h.days[k]))), 7]],
    ['ward', 'Ward keeper', 'Complete a focus session', () => [S.sessions.filter((s) => s.kind === 'focus').length, 1]],
    ['unmoved', 'Unmoved', 'Finish a focus session without leaving', () => [S.sessions.filter((s) => s.kind === 'focus' && s.leaves === 0 && s.mins >= 15).length, 1]]
  ];
  const badgeState = () => BADGES.map(([id, name, desc, f]) => { const [v, goal] = f(); return { id, name, desc, v: Math.min(v, goal), goal, got: v >= goal }; });
  function checkBadges() {
    if (S.sample) return; // sample data never awards gates
    const fresh = badgeState().filter((b) => b.got && !S.badges[b.id]); if (!fresh.length) return;
    fresh.forEach((b) => (S.badges[b.id] = Date.now())); Z.save(true);
    setTimeout(() => { // several at once (a first link, an import) are one message, not a wall of them
      Z.sfx('achieve'); Z.world.shoot();
      if (fresh.length > 2) Z.toast(`${fresh.length} gates are raised`, 'Your progress so far now stands in your Archive.', 'torii');
      else fresh.forEach((b) => Z.toast('A gate is raised: ' + b.name, b.desc + '. It now stands in your Archive.', 'torii'));
    }, 500);
  }
  Z.onChange(checkBadges);

  /* ——— modals ——— */
  function blockModal(b, isNew, dayKey) {
    const cats = Object.entries(CATS).map(([k, [n]]) => `<option value="${k}" ${b.cat === k ? 'selected' : ''}>${n}</option>`).join('');
    const reps = [['none', 'Does not repeat'], ['daily', 'Every day'], ['weekdays', 'Every weekday'], ['weekly', 'Every week']].map(([k, n]) => `<option value="${k}" ${b.repeat === k ? 'selected' : ''}>${n}</option>`).join('');
    const dk = dayKey || b.date;
    Z.modal(`<span class="kicker"><i class="lz"></i>${isNew ? 'A new block' : 'Your block'}</span><h3 class="h2" style="margin:14px 0 8px">${isNew ? 'Place a stone on the path' : esc(b.title)}</h3>
      <form id="bf" class="grid" style="gap:8px">
        <label class="field"><input name="title" placeholder=" " value="${esc(b.title)}" required maxlength="60"><span>Title</span></label>
        <div class="row"><label class="field fixed"><select name="cat">${cats}</select><span>Kind</span></label><label class="field fixed"><select name="repeat">${reps}</select><span>Repeats</span></label></div>
        <div class="row"><label class="field fixed"><input type="date" name="date" value="${b.date}"><span>${b.repeat === 'none' ? 'Date' : 'Starting'}</span></label><label class="field fixed"><input type="time" name="start" step="900" value="${Z.hm(b.start)}"><span>Begins</span></label><label class="field fixed"><input type="number" name="dur" min="15" max="600" step="15" value="${b.dur}"><span>Minutes</span></label></div>
        <div class="modal-actions" style="justify-content:space-between">
          <div class="row">${isNew ? '' : btn('Remove', 'type="button" data-del', 'small danger', 'trash')}${isNew ? '' : btn(blockDone(b, dk) ? 'Mark not done' : 'Mark done', 'type="button" data-done', 'small ghost', 'check')}</div>
          <div class="row">${btn('Cancel', 'type="button" data-close', 'small ghost')}${btn(isNew ? 'Place it' : 'Save', 'type="submit"', 'small solid')}</div>
        </div></form>`, (box) => {
      const f = $('#bf', box);
      f.onsubmit = (e) => { e.preventDefault(); const fd = new FormData(f); const [hh, mm] = String(fd.get('start') || '09:00').split(':').map(Number); Object.assign(b, { title: fd.get('title').trim() || 'Untitled', cat: fd.get('cat'), repeat: fd.get('repeat'), date: fd.get('date') || today(), start: hh * 60 + mm, dur: Z.clamp(+fd.get('dur') || 60, 15, 600) }); if (isNew) S.blocks.push(b); Z.save(); Z.closeModal(); Z.sfx('drop'); rerender(); };
      const del = $('[data-del]', box); del && (del.onclick = () => { S.blocks = S.blocks.filter((x) => x.id !== b.id); Z.save(); Z.closeModal(); Z.sfx('undo'); rerender(); });
      const dn = $('[data-done]', box); dn && (dn.onclick = () => { b.done = b.done || {}; if (b.done[dk]) { delete b.done[dk]; Z.sfx('undo'); } else { b.done[dk] = true; Z.sfx('done'); } Z.save(); Z.closeModal(); rerender(); });
    });
  }

  /* ——— SANCTUARY ——— */
  function sanctuary() {
    const now = new Date(), h = now.getHours(), o = objs(), done = o.filter((x) => x.done).length;
    const bl = Z.blocksOn(now), nowM = h * 60 + now.getMinutes(), bdone = bl.filter((b) => blockDone(b, today())).length;
    const total = o.length + bl.length, frac = total ? (done + bdone) / total : 0;
    const greet = h < 5 ? 'The night is deep' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening';
    const items = Z.dayItems(now), left = items.filter((x) => !x.done).length;
    const ahead = S.goals.filter((g) => !g.done && g.date > today() && g.repeat !== 'daily').sort((a, b) => a.date.localeCompare(b.date)).slice(0, 5);
    const m = Z.moon(), ws = Z.weekStudyMins(), wk = weekKeys(), wkWorkouts = workouts().filter((l) => wk.includes(l.date)).length, wkFocus = S.sessions.filter((s) => s.kind === 'focus' && wk.includes(Z.dkey(new Date(s.start)))).length;
    const entry = S.reflect.entries[today()];
    const isEmpty = !S.blocks.length && !S.sessions.length && !Object.keys(S.reflect.entries).length && !S.gym.logs.length;
    mount(`${head('本殿', Z.fmtDate(now), `${greet}${S.name ? ', ' + esc(S.name) : ''}.`, 'This is your sanctuary. What you do here lights the world outside.', isEmpty ? btn('Explore with a sample week', 'data-sample', 'small ghost', 'spark') : S.sample ? btn('Remove sample data', 'data-unsample', 'small ghost', 'x') : '')}
      <div class="grid g-12">
        ${Z.phone ? Z.phone.strip() : ''}
        <div class="panel c-4 tilt p-hour"><div class="greet"><span class="kicker"><i class="lz"></i>The hour</span><div class="clock num" id="ovClock">${Z.pad(h)}<i>:</i>${Z.pad(now.getMinutes())}</div><div class="when"><span>${Z.world.hourName(h + now.getMinutes() / 60)}</span><span>·</span><span>${m.name}, ${Math.round(m.illum * 100)}% lit</span></div></div>
          <div class="field" style="margin-top:20px"><input id="intent" placeholder=" " value="${esc(S.intent[today()] || '')}" maxlength="90"><span>Today's intention</span></div></div>
        <div class="panel c-4 tilt">${ring(frac, Math.round(frac * 100) + '<small style="font-size:.4em">%</small>', 'of today kept')}<p class="small" style="text-align:center;margin:12px 0 0"><span class="num">${done}</span> of <span class="num">${o.length}</span> objectives · <span class="num">${bdone}</span> of <span class="num">${bl.length}</span> blocks</p></div>
        <div class="panel c-4 tilt"><div class="panel-h"><h3>This week</h3><span class="kicker">${ico('spark')}</span></div><div class="stats">
          <div class="stat"><b class="num" data-count="${(ws / 60).toFixed(1)}" data-dec="1">0</b><span>Hours studied</span></div>
          <div class="stat"><b class="num" data-count="${wkWorkouts}">0</b><span>Workouts</span></div>
          <div class="stat"><b class="num" data-count="${wkFocus}">0</b><span>Focus wards</span></div>
          <div class="stat"><b class="num" data-count="${studyStreak()}">0</b><span>Day streak</span></div></div></div>
        <div class="panel c-7 p-obj"><div class="panel-h"><h3>Objectives</h3><span class="kicker">Each one lights a lantern</span></div>
          <div class="list" id="objList">${o.length ? o.map((x, i) => `<div class="item ${x.done ? 'done' : ''}" data-id="${x.id}"><button data-tog aria-label="Toggle">${check(x.done)}</button><span class="txt">${esc(x.text)}</span><span class="acts"><button data-del aria-label="Remove">${ico('x')}</button></span></div>`).join('') : empty('flame', 'No lanterns yet', 'Write the first thing you mean to do today.')}</div>
          <form class="addline" id="objAdd"><label class="field"><input placeholder=" " maxlength="80" id="objIn"><span>A new objective</span></label>${btn('Add', 'type="submit"', 'small', 'plus')}</form>
          <p class="world-note">${ico('flame')}<span><span class="num">${Math.min(7, done)}</span> of 7 lanterns on the shore are lit${done > 7 ? ', and the road is full' : ''}.</span></p></div>
        <div class="panel c-5 p-today"><div class="panel-h"><h3>Today</h3><a class="link small" href="#/path">${items.length ? (left ? left + ' to go' : 'All kept') : 'Open the path'}</a></div>
          <div class="list" id="dayList">${items.length ? items.map((x) => dayItem(x, nowM)).join('') : empty('path', 'A clear road', 'Nothing is planned today. Add blocks in the Path.')}</div>
          ${ahead.length ? `<div class="sub-h">On the horizon</div><div class="list">${ahead.map((g) => { const n = daysTo(g.date); return `<a class="item ahead" href="#/library"><i class="dot" style="--c:${n < 7 ? 'var(--crimson-hi)' : 'var(--gold)'}"></i><span class="body"><span class="txt">${esc(g.text)}</span><span class="meta num">${shortD(g.date)}${g.time ? ' · ' + esc(g.time) : ''}</span></span><span class="num cd">${n}<small>d</small></span></a>`; }).join('')}</div>` : ''}
          <div class="sep" style="margin:20px 0 16px"><i></i></div>
          <div class="panel-h" style="margin-bottom:8px"><h3>Reflection</h3><a class="link small" href="#/pond">Go to the pond</a></div>
          <p class="small" style="margin:0">${entry ? `Tonight you felt <b style="color:var(--gold-hi);font-weight:400">${MOODS[entry.mood - 1] ? MOODS[entry.mood - 1][0].toLowerCase() : 'something'}</b>. ${entry.text ? esc(entry.text.slice(0, 120)) + (entry.text.length > 120 ? '…' : '') : ''}` : 'You have not reflected today. A few honest lines at the pond are enough.'}</p></div>
      </div>`, (r) => {
      animRings(r); Z.phone && Z.phone.bind(r);
      $('#intent', r).oninput = (e) => { S.intent[today()] = e.target.value; Z.save(true); };
      $('#objAdd', r).onsubmit = (e) => { e.preventDefault(); const v = $('#objIn', r).value.trim(); if (!v) return; objs().push({ id: Z.uid(), text: v, done: false }); Z.save(); Z.sfx('tap'); rerender(); setTimeout(() => { const it = $$('#objList .item', root()).pop(); it && it.classList.add('enter'); $('#objIn', root()) && $('#objIn', root()).focus(); }, 0); };
      $('#objList', r).onclick = (e) => {
        const it = e.target.closest('.item'); if (!it) return; const x = objs().find((y) => y.id === it.dataset.id); if (!x) return;
        if (e.target.closest('[data-tog]')) { x.done = !x.done; const n = objs().filter((y) => y.done).length; x.done ? Z.audio.lantern(n - 1) : Z.sfx('undo'); Z.save(); if (x.done && n === 7) { Z.sfx('achieve'); Z.toast('The road is lit', 'Seven lanterns burn on the shore tonight.', 'flame'); } rerender(); }
        if (e.target.closest('[data-del]')) { it.classList.add('leave'); Z.sfx('undo'); setTimeout(() => { S.objectives[today()] = objs().filter((y) => y.id !== x.id); Z.save(); rerender(); }, 360); }
      };
      $('#dayList', r).onclick = (e) => {
        const it = e.target.closest('[data-it]'); if (!it) return;
        if (e.target.closest('[data-ittog]')) { const on = Z.toggleItem(it.dataset.it); Z.sfx(on ? 'done' : 'undo'); Z.save(); rerender(); return; }
        const b = it.dataset.it.startsWith('tt:') && S.blocks.find((x) => x.id === it.dataset.it.slice(3)); if (b) blockModal(b, false, today());
      };
      const sm = $('[data-sample]', r); sm && (sm.onclick = () => { sample(); Z.toast('A sample week arrived', 'Explore freely. Remove it from the sanctuary whenever you like. Sample data never raises gates.', 'spark'); rerender(); });
      const us = $('[data-unsample]', r); us && (us.onclick = async () => { if (await Z.confirm('Remove the sample week?', 'All sample entries will be cleared. Anything you added yourself in the meantime is removed too.', 'Remove sample')) { const keep = { settings: S.settings, name: S.name }; Object.keys(S).forEach((k) => delete S[k]); Object.assign(S, JSON.parse(JSON.stringify(freshData())), keep); Z.save(); rerender(); } });
    });
    clearInterval(sanctuary._t); sanctuary._t = setInterval(() => { const c = $('#ovClock'); if (!c) return clearInterval(sanctuary._t); const d = new Date(); c.innerHTML = `${Z.pad(d.getHours())}<i>:</i>${Z.pad(d.getMinutes())}`; }, 5000);
  }

  /* ——— PATH (timetable) ——— */
  let pathView = innerWidth < 760 ? 'day' : 'week', pathDate = new Date();
  const H0 = 6, H1 = 24;
  function path() {
    const isWeek = pathView === 'week', start = isWeek ? Z.weekStart(pathDate) : new Date(pathDate.getFullYear(), pathDate.getMonth(), pathDate.getDate());
    const days = isWeek ? 7 : 1, keys = Array.from({ length: days }, (_, i) => Z.addDays(start, i));
    const hh = innerWidth < 760 ? 44 : 48, tk = today();
    const title = isWeek ? `${start.getDate()} ${Z.MONTHS[start.getMonth()].slice(0, 3)} – ${Z.addDays(start, 6).getDate()} ${Z.MONTHS[Z.addDays(start, 6).getMonth()].slice(0, 3)}` : innerWidth < 400 ? `${Z.DAYS[(start.getDay() + 6) % 7].slice(0, 3)} ${shortD(Z.dkey(start))}` : Z.fmtDate(start);
    // analytics for the visible range
    const alloc = {}; let planned = 0, kept = 0;
    keys.forEach((d) => Z.blocksOn(d).forEach((b) => { alloc[b.cat] = (alloc[b.cat] || 0) + b.dur; planned++; if (blockDone(b, Z.dkey(d))) kept++; }));
    const maxA = Math.max(1, ...Object.values(alloc));
    mount(`${head('道', 'The path', 'Your day, as a path.', Z.fine ? 'Click an empty hour to place a block. Drag to move it, pull its lower edge to stretch it, click to edit or mark it done.' : 'Tap an empty hour to place a block, or a block to edit it and mark it done. Hold a block to move it.', btn('New block', 'data-new', 'small solid', 'plus'))}
      <div class="grid g-12">
        <section class="panel c-8"><div class="tt-bar"><div class="navd"><button class="iconbtn" data-prev aria-label="Previous">${ico('left')}</button><b>${title}</b><button class="iconbtn" data-next aria-label="Next">${ico('right')}</button><button class="chip" data-today>Today</button></div><div class="seg" id="ttView"><button data-v="day">Day</button><button data-v="week">Week</button></div></div>
          <div class="tt-head" style="--days:${days}"><div></div>${keys.map((d) => `<div class="${Z.dkey(d) === tk ? 'today' : ''}"><span>${Z.DAYS[(d.getDay() + 6) % 7]}</span><b class="num">${d.getDate()}</b></div>`).join('')}</div>
          <div class="tt-scroll" id="ttScroll"><div class="tt" id="tt" style="--days:${days};--hours:${H1 - H0};--hh:${hh}px">
            <div class="tt-times">${Array.from({ length: H1 - H0 }, (_, i) => `<span style="top:${i * hh}px">${Z.pad(H0 + i)}:00</span>`).join('')}</div>
            ${keys.map((d, ci) => { const k = Z.dkey(d); return `<div class="tt-col ${k === tk ? 'today' : ''}" data-k="${k}" data-ci="${ci}">${Array.from({ length: H1 - H0 }, (_, i) => `<i class="hl" style="top:${i * hh}px"></i>`).join('')}${Z.blocksOn(d).filter((b) => b.start + b.dur > H0 * 60).map((b) => { const top = ((b.start - H0 * 60) / 60) * hh, ht = Math.max(18, (b.dur / 60) * hh - 3); return `<div class="blk ${blockDone(b, k) ? 'done' : ''}" data-id="${b.id}" data-k="${k}" style="--c:${CATS[b.cat][1]};top:${top}px;height:${ht}px;animation-delay:${ci * 30}ms"><b>${esc(b.title)}</b>${ht > 30 ? `<small>${Z.hm(b.start)}–${Z.hm(b.start + b.dur)}</small>` : ''}${b.repeat !== 'none' ? `<span class="rep">${ico('repeat')}</span>` : ''}<span class="rs"></span></div>`; }).join('')}</div>`; }).join('')}
          </div></div>
          <div class="legend" style="margin-top:16px">${Object.values(CATS).map(([n, c]) => `<span><i class="dot" style="--c:${c}"></i>${n}</span>`).join('')}</div>
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Time allocation</h3><span class="kicker">${isWeek ? 'This view' : 'Today'}</span></div>
          ${planned ? `<div class="bars">${Object.entries(CATS).filter(([k]) => alloc[k]).map(([k, [n, c]]) => `<div class="bar-row"><span>${n}</span><span class="tr"><i style="--c:${c}" data-w="${alloc[k] / maxA}"></i></span><span class="num">${Z.dur(alloc[k])}</span></div>`).join('')}</div>
          <div class="sep" style="margin:24px 0"><i></i></div>
          <div class="stats"><div class="stat"><b class="num" data-count="${planned}">0</b><span>Blocks planned</span></div><div class="stat"><b class="num" data-count="${planned ? Math.round((kept / planned) * 100) : 0}" data-suffix="%">0</b><span>Kept</span></div><div class="stat"><b class="num" data-count="${(Object.values(alloc).reduce((a, b) => a + b, 0) / 60).toFixed(1)}" data-dec="1">0</b><span>Hours placed</span></div></div>` : empty('path', 'An empty road', 'Place your first block and the analysis will appear here.')}
          <div class="sep" style="margin:24px 0"><i></i></div>
          <p class="small" style="margin:0">${S.settings.notify && !Z.native ? 'Reminders are on. Zenko rings five minutes before each block while this tab is open.' : Z.native ? 'Your phone rings when each block begins, even with the app closed.' : 'Want a bell before each block? Turn on reminders in <a class="link" href="#/settings">settings</a>.'}</p>
        </section>
      </div>`, (r) => {
      Z.seg($('#ttView', r), pathView, (v) => { pathView = v; rerender(); });
      $('[data-prev]', r).onclick = () => { pathDate = Z.addDays(pathDate, isWeek ? -7 : -1); Z.sfx('tick'); rerender(); };
      $('[data-next]', r).onclick = () => { pathDate = Z.addDays(pathDate, isWeek ? 7 : 1); Z.sfx('tick'); rerender(); };
      $('[data-today]', r).onclick = () => { pathDate = new Date(); Z.sfx('tick'); rerender(); };
      $('[data-new]', r).onclick = () => { const n = new Date(); blockModal({ id: Z.uid(), title: '', cat: 'study', repeat: 'none', date: today(), start: Math.min(22 * 60, Math.ceil((n.getHours() * 60 + n.getMinutes()) / 30) * 30), dur: 60, done: {} }, true); };
      const sc = $('#ttScroll', r); const nowM = new Date().getHours() * 60 + new Date().getMinutes(); sc.scrollTop = Math.max(0, ((nowM - H0 * 60) / 60 - 2) * hh);
      // now line
      const tcol = $('.tt-col.today', r); if (tcol && nowM >= H0 * 60) { const ln = document.createElement('i'); ln.className = 'nowline'; ln.style.top = ((nowM - H0 * 60) / 60) * hh + 'px'; tcol.append(ln); }
      // click empty slot to create
      $$('.tt-col', r).forEach((col) => col.addEventListener('click', (e) => { if (e.target.closest('.blk')) return; const y = e.clientY - col.getBoundingClientRect().top; const m = H0 * 60 + Math.floor(((y / hh) * 60) / 30) * 30; blockModal({ id: Z.uid(), title: '', cat: 'study', repeat: 'none', date: col.dataset.k, start: m, dur: 60, done: {} }, true); }));
      // drag + resize with 15-minute snapping
      $$('.blk', r).forEach((el) => el.addEventListener('touchmove', (e) => { if (el._held && e.cancelable) e.preventDefault(); }, { passive: false }));
      $$('.blk', r).forEach((el) => el.addEventListener('pointerdown', (e) => {
        if (e.button) return; const b = S.blocks.find((x) => x.id === el.dataset.id); if (!b) return;
        if (e.pointerType === 'touch' && !el._held) {
          // a finger scrolls the day; holding for a moment picks the block up
          const x1 = e.clientX, y1 = e.clientY; let t = 0;
          const off = () => { clearTimeout(t); el.removeEventListener('pointermove', far); el.removeEventListener('pointerup', tap); el.removeEventListener('pointercancel', off); };
          const far = (ev) => { if (Math.hypot(ev.clientX - x1, ev.clientY - y1) > 8) off(); };
          const tap = () => { off(); blockModal(b, false, el.dataset.k); };
          t = setTimeout(() => { off(); el._held = true; Z.native && Z.native.haptic(); el.classList.add('drag'); grab(e); }, 380);
          el.addEventListener('pointermove', far); el.addEventListener('pointerup', tap); el.addEventListener('pointercancel', off); return;
        }
        grab(e);
        function grab(e) {
        const resize = !!e.target.closest('.rs'), y0 = e.clientY, x0 = e.clientX, s0 = b.start, d0 = b.dur, cols = $$('.tt-col', r), ci0 = +el.parentElement.dataset.ci; let moved = false, ci = ci0, dmin = 0;
        try { el.setPointerCapture(e.pointerId); } catch (x) {}
        const mv = (ev) => {
          const dy = ev.clientY - y0, dx = ev.clientX - x0; if (!moved && Math.hypot(dx, dy) < 5) return; moved = true; el.classList.add('drag');
          dmin = Math.round(((dy / hh) * 60) / 15) * 15;
          if (resize) { const nd = Z.clamp(d0 + dmin, 15, 600); el.style.height = (nd / 60) * hh - 3 + 'px'; el.querySelector('small') && (el.querySelector('small').textContent = `${Z.hm(s0)}–${Z.hm(s0 + nd)}`); }
          else { const ns = Z.clamp(s0 + dmin, H0 * 60, H1 * 60 - 15); el.style.top = ((ns - H0 * 60) / 60) * hh + 'px'; if (cols.length > 1) { const cw = cols[0].offsetWidth; ci = Z.clamp(ci0 + Math.round(dx / cw), 0, cols.length - 1); el.style.transform = `translateX(${(ci - ci0) * cw}px)`; } el.querySelector('small') && (el.querySelector('small').textContent = `${Z.hm(ns)}–${Z.hm(ns + d0)}`); }
          if (dmin !== mv.last) { mv.last = dmin; Z.sfx('tick'); }
        };
        const up = () => {
          if (el._held) { el._held = false; if (!moved) { el.classList.remove('drag'); return clear(); } }
          clear();
          if (!moved) return blockModal(b, false, el.dataset.k);
          if (resize) b.dur = Z.clamp(d0 + dmin, 15, 600);
          else { b.start = Z.clamp(s0 + dmin, H0 * 60, H1 * 60 - 15); if (ci !== ci0) { const nk = cols[ci].dataset.k; if (b.repeat === 'none') b.date = nk; else if (b.repeat === 'weekly') b.date = Z.dkey(Z.addDays(Z.parse(b.date), ci - ci0)); } }
          Z.save(); Z.sfx('drop'); rerender();
        };
        const clear = () => { el.removeEventListener('pointermove', mv); el.removeEventListener('pointerup', up); el.removeEventListener('pointercancel', up); };
        el.addEventListener('pointermove', mv); el.addEventListener('pointerup', up); el.addEventListener('pointercancel', up);
        }
      }));
    });
  }

  /* ——— LIBRARY (study) ——— */
  let selSubj = null;
  const fmtT = (s) => `${Z.pad(Math.floor(s / 60))}:${Z.pad(Math.floor(s % 60))}`;
  function timerSecs() { const t = S.timer; if (!t) return 0; return t.acc + (t.run ? (Date.now() - t.run) / 1000 : 0); }
  function library() {
    if (!selSubj || !S.subjects.find((s) => s.id === selSubj)) selSubj = S.subjects[0] && S.subjects[0].id;
    const sub = S.subjects.find((s) => s.id === selSubj), t = S.timer, wkMins = Z.weekStudyMins();
    const last14 = Array.from({ length: 14 }, (_, i) => { const d = Z.addDays(new Date(), i - 13); return { l: Z.DAYS[(d.getDay() + 6) % 7].slice(0, 2), v: Math.round(minsOn(Z.dkey(d), 'study')) }; });
    const notes = S.notes.filter((n) => !selSubj || n.subj === selSubj || !n.subj).sort((a, b) => b.updated - a.updated); const note = notes.find((n) => n.id === library._note) || notes[0];
    const goals = S.goals.slice().sort((a, b) => (a.date || '9').localeCompare(b.date || '9') || (a.time || '').localeCompare(b.time || ''));
    mount(`${head('書', 'The library', 'Where the mind is refined.', 'Your subjects, books and notes. Every minute you study here lights the palace windows.', btn('Add subject', 'data-addsub', 'small solid', 'plus'))}
      <div class="grid g-12">
        <section class="panel c-4"><div class="panel-h"><h3>Subjects</h3><span class="kicker">This week</span></div>
          ${S.subjects.length ? `<div class="subj">${S.subjects.map((s) => { const m = subjWeekMins(s.id), g = (+s.goal || 0) * 60; return `<div class="subj-row ${s.id === selSubj ? 'on' : ''}" data-s="${s.id}"><i class="dot" style="--c:${s.color}"></i><span class="nm">${esc(s.name)}</span><span class="small num">${Z.dur(m)}${g ? ' / ' + s.goal + 'h' : ''}</span><span class="pg"><i style="--c:${s.color};width:${g ? Math.min(100, (m / g) * 100) : m ? 100 : 0}%"></i></span></div>`; }).join('')}</div>` : empty('book', 'The shelves are bare', 'Add your first subject to begin.')}
          ${sub ? `<div class="row" style="margin-top:16px">${btn('Edit', 'data-editsub', 'small ghost', 'edit')}</div>` : ''}
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Study timer</h3><span class="kicker">${sub ? esc(sub.name) : 'Choose a subject'}</span></div>
          <div class="timer"><div class="face">${(() => { const R = 108, C = 2 * Math.PI * R; const secs = timerSecs(), goal = t && t.goal ? t.goal * 60 : 0; const fr = goal ? Math.min(1, secs / goal) : (secs % 3600) / 3600; return `<svg viewBox="0 0 240 240"><circle cx="120" cy="120" r="${R}" fill="none" stroke="rgba(236,231,218,.06)" stroke-width="2"/><circle id="tmBar" cx="120" cy="120" r="${R}" fill="none" stroke="url(#gGoldV)" stroke-width="2" stroke-linecap="round" stroke-dasharray="${C}" stroke-dashoffset="${C * (1 - fr)}" transform="rotate(-90 120 120)" style="transition:stroke-dashoffset 1s linear"/>${Array.from({ length: 60 }, (_, i) => { const a = (i / 60) * Math.PI * 2; const r1 = i % 5 ? 98 : 94; return `<line x1="${120 + Math.cos(a) * r1}" y1="${120 + Math.sin(a) * r1}" x2="${120 + Math.cos(a) * 101}" y2="${120 + Math.sin(a) * 101}" stroke="rgba(212,177,106,${i % 5 ? 0.15 : 0.4})"/>`; }).join('')}</svg>`; })()}<div class="mid"><b id="tmT">${fmtT(timerSecs())}</b><span id="tmS">${t ? (t.run ? 'Studying' : 'Paused') : 'Ready'}</span></div></div>
            <div class="seg" id="tmGoal"><button data-v="0">Open</button><button data-v="25">25</button><button data-v="45">45</button><button data-v="60">60</button><button data-v="90">90</button></div>
            <div class="controls">${!t ? btn('Begin', 'data-tstart' + (sub ? '' : ' disabled'), 'small solid', 'play') : (t.run ? btn('Pause', 'data-tpause', 'small', 'pause') : btn('Resume', 'data-tresume', 'small', 'play')) + btn('Finish and log', 'data-tfinish', 'small solid', 'check') + btn('Discard', 'data-tdiscard', 'small ghost', 'x')}</div></div>
          <form class="addline" id="manual"><label class="field"><input type="number" min="5" max="600" step="5" placeholder=" " id="manMins"><span>Or log minutes</span></label>${btn('Log', 'type="submit"' + (sub ? '' : ' disabled'), 'small', 'plus')}</form>
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Your study</h3><span class="kicker">${ico('book')}</span></div>
          <div class="stats"><div class="stat"><b class="num" data-count="${(minsOn(today(), 'study') / 60).toFixed(1)}" data-dec="1">0</b><span>Hours today</span></div><div class="stat"><b class="num" data-count="${(wkMins / 60).toFixed(1)}" data-dec="1">0</b><span>This week</span></div><div class="stat"><b class="num" data-count="${studyStreak()}">0</b><span>Day streak</span></div><div class="stat"><b class="num" data-count="${S.sessions.filter((s) => s.kind === 'study').length}">0</b><span>Sessions</span></div></div>
          <div style="margin-top:20px">${last14.some((v) => v.v) ? barChart(last14, { w: 360, h: 150, fmt: (v) => (v >= 60 ? (v / 60).toFixed(1) + 'h' : v + 'm') }) : '<p class="small">Your last fourteen days will be drawn here.</p>'}</div>
        </section>
        <section class="panel c-7"><div class="panel-h"><h3>Study books</h3>${btn('Add book', 'data-addbook', 'small ghost', 'plus')}</div>
          ${S.books.length ? `<div class="books">${S.books.map((b) => { const s = S.subjects.find((x) => x.id === b.subj); const p = b.pages ? Math.min(1, b.read / b.pages) : 0; return `<div class="book tilt-b" data-b="${b.id}" style="--c:${s ? s.color : '#5d6476'}" tabindex="0"><small>${s ? esc(s.name) : 'General'}</small><b>${esc(b.title)}</b><div><div class="bp"><i style="width:${p * 100}%"></i></div><small class="num">${b.read} / ${b.pages || '?'}</small></div></div>`; }).join('')}</div>` : empty('book', 'No books on the shelf', 'Add the books you are working through and track every page.')}
        </section>
        <section class="panel c-5"><div class="panel-h"><h3>Academic goals</h3><span class="kicker">Countdowns</span></div>
          <div class="list">${goals.length ? goals.map((g) => { const days = g.date ? Math.ceil((Z.parse(g.date) - Z.parse(today())) / 864e5) : null; return `<div class="item ${g.done ? 'done' : ''}" data-g="${g.id}"><button data-gtog>${check(g.done)}</button><span><span class="txt">${esc(g.text)}</span><br><span class="meta num">${[g.date ? shortD(g.date) : 'Any time', g.time, g.src === 'ema' ? 'Ema' : g.kind].filter(Boolean).map(esc).join(' · ')}</span></span><span style="display:flex;align-items:center;gap:8px"><span class="num" style="color:${days === null ? 'var(--silver)' : days < 0 ? 'var(--silver)' : days < 7 ? 'var(--crimson-hi)' : 'var(--gold-hi)'}">${days === null ? '' : days < 0 ? 'past' : days === 0 ? 'today' : days + 'd'}</span><span class="acts"><button data-gdel>${ico('x')}</button></span></span></div>`; }).join('') : empty('spark', 'No goals set', 'Add an exam, a deadline or a target.')}</div>
          <form class="addline wraps" id="goalAdd"><label class="field"><input placeholder=" " id="gText" maxlength="70" required><span>Goal or exam</span></label><label class="field fixed" style="flex:0 0 150px" ><input type="date" id="gDate" required value="${Z.dkey(Z.addDays(new Date(), 14))}"><span>Date</span></label>${btn('Add', 'type="submit"', 'small', 'plus')}</form>
        </section>
        <section class="panel c-12"><div class="panel-h"><h3>Notes</h3>${btn('New note', 'data-newnote', 'small ghost', 'plus')}</div>
          ${notes.length ? `<div class="notes-ed"><div class="note-list">${notes.map((n) => `<button data-n="${n.id}" class="${note && n.id === note.id ? 'on' : ''}">${esc(n.title || 'Untitled')}<small>${new Date(n.updated).toLocaleDateString()}</small></button>`).join('')}</div>
          <div class="note-paper"><input id="nTitle" value="${esc(note.title)}" placeholder="Title" maxlength="80"><textarea id="nBody" placeholder="Write freely. Zenko keeps it as you type.">${esc(note.body)}</textarea><div class="row" style="justify-content:space-between;align-items:center"><span class="small" id="nSaved">Saved</span>${btn('Delete note', 'data-delnote', 'small ghost', 'trash')}</div></div></div>` : empty('scroll', 'A blank scroll', `Notes you write here are kept per subject${sub ? ', starting with ' + esc(sub.name) : ''}.`)}
        </section>
      </div>`, (r) => {
      $$('.subj-row', r).forEach((el) => (el.onclick = () => { selSubj = el.dataset.s; Z.sfx('tick'); rerender(); }));
      const addSub = (s) => {
        const isNew = !s; s = s || { id: Z.uid(), name: '', goal: 4, color: SUBJ_COLORS[S.subjects.length % SUBJ_COLORS.length] };
        Z.modal(`<span class="kicker"><i class="lz"></i>${isNew ? 'A new subject' : 'Subject'}</span><h3 class="h2" style="margin:14px 0 8px">${isNew ? 'Add a shelf' : esc(s.name)}</h3><form id="sf"><label class="field"><input name="name" placeholder=" " required maxlength="40" value="${esc(s.name)}"><span>Name</span></label><label class="field"><input name="goal" type="number" min="0" max="60" step=".5" placeholder=" " value="${s.goal}"><span>Weekly goal in hours</span></label><div style="margin-top:20px" class="row" id="sCol">${SUBJ_COLORS.map((c) => `<button type="button" class="chip ${c === s.color ? 'on' : ''}" data-c="${c}"><i class="dot" style="--c:${c}"></i></button>`).join('')}</div><div class="modal-actions">${isNew || s.app ? '' : btn('Remove', 'type="button" data-del', 'small danger', 'trash')}${btn('Cancel', 'type="button" data-close', 'small ghost')}${btn(isNew ? 'Add' : 'Save', 'type="submit"', 'small solid')}</div></form>`, (box) => {
          let col = s.color; $$('#sCol .chip', box).forEach((c) => (c.onclick = () => { col = c.dataset.c; $$('#sCol .chip', box).forEach((x) => x.classList.toggle('on', x === c)); Z.sfx('tick'); }));
          $('#sf', box).onsubmit = (e) => { e.preventDefault(); const fd = new FormData(e.target); Object.assign(s, { name: fd.get('name').trim(), goal: +fd.get('goal') || 0, color: col }); if (isNew) { S.subjects.push(s); selSubj = s.id; } Z.save(); Z.closeModal(); Z.sfx('done'); rerender(); };
          const d = $('[data-del]', box); d && (d.onclick = async () => { Z.closeModal(); if (await Z.confirm('Remove ' + s.name + '?', 'Its sessions stay in your history, but the subject, its books and notes are removed.', 'Remove')) { S.subjects = S.subjects.filter((x) => x.id !== s.id); S.books = S.books.filter((b) => b.subj !== s.id); S.notes = S.notes.filter((n) => n.subj !== s.id); Z.save(); rerender(); } });
        });
      };
      $('[data-addsub]', r).onclick = () => addSub();
      const es = $('[data-editsub]', r); es && (es.onclick = () => addSub(sub));
      Z.seg($('#tmGoal', r), t ? t.goal || 0 : library._goal || 0, (v) => { library._goal = +v; if (S.timer) { S.timer.goal = +v; Z.save(true); } });
      const startT = $('[data-tstart]', r); startT && (startT.onclick = () => { S.timer = { subj: selSubj, acc: 0, run: Date.now(), goal: library._goal || 0 }; Z.save(true); Z.sfx('start'); rerender(); });
      const p = $('[data-tpause]', r); p && (p.onclick = () => { S.timer.acc = timerSecs(); S.timer.run = null; Z.save(true); Z.sfx('tap'); rerender(); });
      const rs = $('[data-tresume]', r); rs && (rs.onclick = () => { S.timer.run = Date.now(); Z.save(true); Z.sfx('tap'); rerender(); });
      const fin = $('[data-tfinish]', r); fin && (fin.onclick = () => { const mins = Math.round(timerSecs() / 60); const tt = S.timer; S.timer = null; if (mins >= 1) { S.sessions.push({ id: Z.uid(), kind: 'study', subj: tt.subj, start: Date.now() - mins * 60000, mins }); Z.sfx('end'); Z.toast('Session kept', `${Z.dur(mins)} of study logged. The palace grows brighter.`, 'book'); } else Z.toast('Too short to log', 'Sessions under a minute are not recorded.', 'info'); Z.save(); rerender(); });
      const dc = $('[data-tdiscard]', r); dc && (dc.onclick = () => { S.timer = null; Z.save(true); Z.sfx('undo'); rerender(); });
      $('#manual', r).onsubmit = (e) => { e.preventDefault(); const m = +$('#manMins', r).value; if (!m || !selSubj) return; S.sessions.push({ id: Z.uid(), kind: 'study', subj: selSubj, start: Date.now() - m * 60000, mins: m }); Z.save(); Z.sfx('done'); Z.toast('Logged', `${Z.dur(m)} added to ${sub.name}.`, 'book'); rerender(); };
      const bookModal = (b) => {
        const isNew = !b; b = b || { id: Z.uid(), title: '', subj: selSubj, pages: 200, read: 0 };
        Z.modal(`<span class="kicker"><i class="lz"></i>${isNew ? 'A new book' : 'Reading'}</span><h3 class="h2" style="margin:14px 0 8px">${isNew ? 'Place a book on the shelf' : esc(b.title)}</h3><form id="bk"><label class="field"><input name="title" placeholder=" " required maxlength="60" value="${esc(b.title)}"><span>Title</span></label><div class="row"><label class="field fixed"><select name="subj"><option value="">General</option>${S.subjects.map((s) => `<option value="${s.id}" ${s.id === b.subj ? 'selected' : ''}>${esc(s.name)}</option>`).join('')}</select><span>Subject</span></label><label class="field"><input name="pages" type="number" min="1" max="5000" placeholder=" " value="${b.pages}"><span>Pages</span></label></div><div class="range" style="margin-top:20px"><label><span>Pages read</span><span class="num" id="bkv">${b.read}</span></label><input type="range" name="read" min="0" max="${b.pages}" value="${b.read}"></div><div class="modal-actions">${isNew ? '' : btn('Remove', 'type="button" data-del', 'small danger', 'trash')}${btn('Cancel', 'type="button" data-close', 'small ghost')}${btn('Save', 'type="submit"', 'small solid')}</div></form>`, (box) => {
          const rg = $('[name=read]', box), pg = $('[name=pages]', box); const upd = () => { rg.max = pg.value || 1; rg.style.setProperty('--v', (rg.value / (rg.max || 1)) * 100 + '%'); $('#bkv', box).textContent = rg.value; }; upd(); rg.oninput = upd; pg.oninput = upd;
          $('#bk', box).onsubmit = (e) => { e.preventDefault(); const fd = new FormData(e.target); const was = b.read >= b.pages; Object.assign(b, { title: fd.get('title').trim(), subj: fd.get('subj'), pages: +fd.get('pages') || 1, read: +fd.get('read') }); if (isNew) S.books.push(b); Z.save(); Z.closeModal(); if (!was && b.read >= b.pages) { Z.sfx('achieve'); Z.toast('Last page turned', esc(b.title) + ' is finished.', 'book'); } else Z.sfx('done'); rerender(); };
          const d = $('[data-del]', box); d && (d.onclick = () => { S.books = S.books.filter((x) => x.id !== b.id); Z.save(); Z.closeModal(); rerender(); });
        });
      };
      $('[data-addbook]', r).onclick = () => bookModal();
      $$('.book', r).forEach((el) => { el.onclick = () => bookModal(S.books.find((b) => b.id === el.dataset.b)); el.onkeydown = (e) => e.key === 'Enter' && el.click(); el.onpointermove = (e) => { const q = el.getBoundingClientRect(); el.style.setProperty('--ry', ((e.clientX - q.left) / q.width - 0.5) * 16 + 'deg'); el.style.setProperty('--rx', (0.5 - (e.clientY - q.top) / q.height) * 10 + 'deg'); }; el.onpointerleave = () => { el.style.setProperty('--ry', '0deg'); el.style.setProperty('--rx', '0deg'); }; });
      $('#goalAdd', r).onsubmit = (e) => { e.preventDefault(); S.goals.push({ id: Z.uid(), text: $('#gText', r).value.trim(), date: $('#gDate', r).value, done: false }); Z.save(); Z.sfx('done'); rerender(); };
      $$('[data-g]', r).forEach((el) => { const g = S.goals.find((x) => x.id === el.dataset.g); $('[data-gtog]', el).onclick = () => { g.done = !g.done; Z.sfx(g.done ? 'done' : 'undo'); Z.save(); rerender(); }; $('[data-gdel]', el).onclick = () => { S.goals = S.goals.filter((x) => x.id !== g.id); Z.save(); rerender(); }; });
      $('[data-newnote]', r).onclick = () => { const n = { id: Z.uid(), subj: selSubj || '', title: '', body: '', updated: Date.now() }; S.notes.push(n); library._note = n.id; Z.save(); Z.sfx('open'); rerender(); setTimeout(() => $('#nTitle') && $('#nTitle').focus(), 50); };
      $$('.note-list button', r).forEach((b) => (b.onclick = () => { library._note = b.dataset.n; Z.sfx('tick'); rerender(); }));
      if (note) { let tm; const sv = () => { note.title = $('#nTitle', r).value; note.body = $('#nBody', r).value; note.updated = Date.now(); $('#nSaved', r).textContent = 'Saving'; clearTimeout(tm); tm = setTimeout(() => { Z.save(true); $('#nSaved', r).textContent = 'Saved'; }, 500); }; $('#nTitle', r).oninput = sv; $('#nBody', r).oninput = sv; $('#nTitle', r).onchange = () => Z.save(); $('[data-delnote]', r).onclick = async () => { if (await Z.confirm('Delete this note?', 'It cannot be recovered.', 'Delete')) { S.notes = S.notes.filter((n) => n.id !== note.id); Z.save(); rerender(); } }; }
      clearInterval(library._i); library._i = setInterval(() => { const el = $('#tmT'); if (!el) return clearInterval(library._i); const s = timerSecs(); el.textContent = fmtT(s); const tt = S.timer; const bar = $('#tmBar'); if (bar && tt) { const C = 2 * Math.PI * 108, goal = tt.goal * 60; bar.style.strokeDashoffset = C * (1 - (goal ? Math.min(1, s / goal) : (s % 3600) / 3600)); if (goal && s >= goal && !tt.rang) { tt.rang = true; Z.save(true); Z.sfx('end'); Z.toast('The bell has rung', `${tt.goal} minutes reached. Finish and log when you are ready.`, 'bell'); } } }, 1000);
    });
  }

  /* ——— MOUNTAIN (gym) ——— */
  const STATIONS = [[0, 'The foot of the mountain'], [5, 'First torii'], [10, 'The second torii'], [20, 'Cedar stair'], [30, 'The cloud gate'], [40, 'Spirit spring'], [50, 'The summit']];
  function mountain() {
    const g = S.gym; if (!g.routines.length) { g.routines = [{ id: 'push', name: 'Push', ex: ['Bench press', 'Overhead press', 'Incline dumbbell press', 'Triceps dip'] }, { id: 'pull', name: 'Pull', ex: ['Deadlift', 'Pull-up', 'Barbell row', 'Biceps curl'] }, { id: 'legs', name: 'Legs', ex: ['Back squat', 'Romanian deadlift', 'Lunge', 'Calf raise'] }]; Z.save(true); }
    const tk = today(); mountain._r = mountain._r || g.routines[0].id; const rt = g.routines.find((x) => x.id === mountain._r) || g.routines[0];
    let log = g.logs.find((l) => l.date === tk && l.routine === rt.id);
    const W = workouts().length, wk = weekKeys(), wkN = new Set(workouts().filter((l) => wk.includes(l.date)).map((l) => l.date)).size;
    const st = STATIONS.filter((s) => W >= s[0]).pop(), nx = STATIONS.find((s) => s[0] > W);
    const prs = {}; workouts().forEach((l) => l.sets.forEach((s) => { const e = e1rm(s.w, s.r); if (!prs[s.ex] || e > prs[s.ex].e) prs[s.ex] = { e, w: s.w, r: s.r, date: l.date }; }));
    const wts = g.weights.slice().sort((a, b) => a.date.localeCompare(b.date)).slice(-30);
    const hist = workouts().slice().sort((a, b) => b.date.localeCompare(a.date)).slice(0, 8);
    // mountain ascent drawing: path with 50 steps, climbed portion in gold
    const pathPts = Array.from({ length: 51 }, (_, i) => { const k = i / 50; return [40 + k * 268 + Math.sin(k * 15) * 34 * (1 - k), 300 - Math.pow(k, 0.92) * 258]; });
    const climbed = pathPts.slice(0, Math.min(50, W) + 1);
    mount(`${head('山', 'The mountain', 'Physical mastery, step by step.', 'Every workout you log is a step up the sacred mountain.', '')}
      <div class="grid g-12">
        ${Z.phone ? Z.phone.health() : ''}
        <section class="panel c-7"><div class="panel-h"><h3>The ascent</h3><span class="kicker">${W} step${W === 1 ? '' : 's'} climbed</span></div>
          <div class="mount-wrap"><svg viewBox="0 0 540 320" class="chart"><defs><linearGradient id="mtn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b3260"/><stop offset="1" stop-color="#0d1022"/></linearGradient></defs>
            <linearGradient id="mist" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c8cfe6" stop-opacity="0"/><stop offset=".5" stop-color="#c8cfe6" stop-opacity=".08"/><stop offset="1" stop-color="#c8cfe6" stop-opacity="0"/></linearGradient>
            <path d="M0 320V200Q60 168 120 186T250 150T390 168T540 136V320Z" fill="#1b2142" opacity=".8"/>
            <path d="M0 320L60 262Q120 204 170 192L232 120Q270 72 298 44Q311 32 322 42L344 64Q360 50 372 58Q420 112 470 150Q506 176 540 190V320Z" fill="url(#mtn)" stroke="rgba(214,220,240,.22)"/>
            <path d="M280 66Q292 50 298 44Q311 32 322 42L344 64L335 71L326 60L316 76L305 63L293 78Z" fill="rgba(236,240,250,.55)"/>
            <path d="M232 120l40 30M372 58l-26 60M170 192l40 40" stroke="rgba(214,220,240,.08)"/>
            <rect x="0" y="210" width="540" height="70" fill="url(#mist)"/>
            <path d="M${pathPts.map((p) => p.join(' ')).join('L')}" fill="none" stroke="rgba(236,231,218,.16)" stroke-dasharray="2 5"/>
            ${climbed.length > 1 ? `<path class="ln" d="M${climbed.map((p) => p.join(' ')).join('L')}" style="stroke-width:2"/>` : ''}
            ${STATIONS.slice(1).map(([n, name]) => { const [x, y] = pathPts[n]; const got = W >= n; return `<g><path d="M${x - 8} ${y - 10}q8 3 16 0M${x - 6} ${y - 7}v10M${x + 6} ${y - 7}v10M${x - 7} ${y - 4}h14" stroke="${got ? '#c4555a' : 'rgba(236,231,218,.3)'}" stroke-width="1.6" fill="none"/><text x="${x + 14}" y="${y - 2}" style="fill:${got ? 'var(--gold-hi)' : 'var(--silver-2)'};font-size:9px;letter-spacing:.1em">${name.toUpperCase()}</text></g>`; }).join('')}
            ${(() => { const [x, y] = pathPts[Math.min(50, W)]; return `<circle cx="${x}" cy="${y}" r="10" fill="url(#gFire)"/><path d="M${x} ${y - 5}l5 5-5 5-5-5z" fill="#f4e4b4"/>`; })()}
          </svg></div>
          <p class="world-note">${ico('mountain')}<span>You stand at <b style="color:var(--gold-hi);font-weight:400">${st[1]}</b>.${nx ? ` ${nx[0] - W} more workout${nx[0] - W === 1 ? '' : 's'} to ${nx[1].toLowerCase()}.` : ' The whole mountain is yours.'}</span></p>
        </section>
        <section class="panel c-5"><div class="panel-h"><h3>Today's training</h3><span class="kicker">${Z.fmtDate(new Date()).split(',')[0]}</span></div>
          <div class="seg" id="rtSeg">${g.routines.map((x) => `<button data-v="${x.id}">${esc(x.name)}</button>`).join('')}</div>
          <form id="setForm" style="margin-top:12px"><div class="ex-row"><label class="field fixed"><select name="ex">${rt.ex.map((e) => `<option>${esc(e)}</option>`).join('')}<option value="__other">Other…</option></select><span>Exercise</span></label><label class="field"><input name="w" type="number" min="0" max="500" step=".5" placeholder=" " required><span>kg</span></label><label class="field"><input name="r" type="number" min="1" max="100" placeholder=" " required><span>Reps</span></label>${btn('Log set', 'type="submit"', 'small solid', 'plus')}</div></form>
          <div class="setlist">${log && log.sets.length ? log.sets.map((s, i) => `<div class="item" data-i="${i}"><span>${esc(s.ex)}</span><span class="num">${s.w} kg</span><span class="num">× ${s.r}</span><span class="acts"><button data-sdel>${ico('x')}</button></span></div>`).join('') : empty('weight', 'Nothing lifted yet today', 'Choose a routine and log your first set.')}</div>
          ${log && log.sets.length ? `<p class="small num" style="margin:12px 0 0">Volume today: ${Math.round(log.sets.reduce((a, s) => a + s.w * s.r, 0)).toLocaleString()} kg</p>` : ''}
          <div class="row" style="margin-top:16px">${btn('Edit routine', 'data-editrt', 'small ghost', 'edit')}${btn('New routine', 'data-newrt', 'small ghost', 'plus')}</div>
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Personal records</h3><span class="kicker">Estimated max</span></div>
          ${Object.keys(prs).length ? Object.entries(prs).sort((a, b) => b[1].e - a[1].e).slice(0, 7).map(([ex, p]) => `<div class="pr"><b>${esc(ex)}</b><span class="num">${Math.round(p.e)} kg</span><span class="small num" style="grid-column:1/3">${p.w} kg × ${p.r} · ${shortD(p.date)}</span></div>`).join('') : empty('spark', 'No records yet', 'Your best lifts will be recorded automatically.')}
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Bodyweight</h3><span class="kicker">${wts.length ? wts[wts.length - 1].kg + ' kg' : 'kg'}</span></div>
          ${wts.length > 1 ? lineChart(wts.map((w) => ({ l: w.date.slice(5), v: w.kg })), { w: 360, h: 160, fmt: (v) => v }) : '<p class="small">Log your weight on two days to draw a line.</p>'}
          <form class="addline" id="wForm"><label class="field"><input type="number" min="20" max="300" step=".1" placeholder=" " id="wIn" required><span>Today's weight in kg</span></label>${btn('Log', 'type="submit"', 'small', 'plus')}</form>
          ${g.goal.weight ? `<p class="small" style="margin:12px 0 0">Goal: <span class="num" style="color:var(--gold-hi)">${g.goal.weight} kg</span>${wts.length ? ` · ${Math.abs(wts[wts.length - 1].kg - g.goal.weight).toFixed(1)} kg to go` : ''}</p>` : ''}
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Goals</h3><span class="kicker">This week</span></div>
          ${ring(wkN / Math.max(1, g.goal.sessions), `${wkN}<small style="font-size:.4em"> / ${g.goal.sessions}</small>`, 'training days')}
          <div class="row" style="margin-top:16px"><label class="field"><input type="number" min="1" max="7" placeholder=" " id="gS" value="${g.goal.sessions}"><span>Days per week</span></label><label class="field"><input type="number" min="20" max="300" step=".5" placeholder=" " id="gW" value="${g.goal.weight || ''}"><span>Target kg</span></label></div>
        </section>
        <section class="panel c-12"><div class="panel-h"><h3>History</h3><span class="kicker">Recent climbs</span></div>
          <div class="list">${hist.length ? hist.map((l) => { const r = g.routines.find((x) => x.id === l.routine); return `<div class="item"><i class="dot" style="--c:var(--crimson-hi)"></i><span><span class="txt">${esc(r ? r.name : 'Workout')}</span> <span class="meta">· ${l.sets.length} sets · ${new Set(l.sets.map((s) => s.ex)).size} exercises</span></span><span class="num meta">${shortD(l.date)} · ${Math.round(l.sets.reduce((a, s) => a + s.w * s.r, 0)).toLocaleString()} kg</span></div>`; }).join('') : empty('mountain', 'The path is untrodden', 'Your workouts will be listed here.')}</div>
        </section>
      </div>`, (r) => {
      animRings(r); Z.phone && Z.phone.bind(r);
      Z.seg($('#rtSeg', r), rt.id, (v) => { mountain._r = v; rerender(); });
      const exSel = $('[name=ex]', r); exSel.onchange = () => { if (exSel.value !== '__other') return; exSel.selectedIndex = 0; Z.modal(`<span class="kicker"><i class="lz"></i>${esc(rt.name)}</span><h3 class="h2" style="margin:14px 0 8px">Another exercise</h3><form id="exf"><label class="field"><input name="n" placeholder=" " required maxlength="40"><span>Exercise name</span></label><div class="modal-actions">${btn('Cancel', 'type="button" data-close', 'small ghost')}${btn('Add', 'type="submit"', 'small solid')}</div></form>`, (box) => { $('#exf', box).onsubmit = (e) => { e.preventDefault(); const n = new FormData(e.target).get('n').trim(); if (!n) return; rt.ex.push(n); Z.save(); Z.closeModal(); rerender(); const x = $('[name=ex]', root()); x && (x.value = n); }; }); };
      $('#setForm', r).onsubmit = (e) => { e.preventDefault(); const fd = new FormData(e.target); if (fd.get('ex') === '__other') return; if (!log) { log = { id: Z.uid(), date: tk, routine: rt.id, sets: [] }; g.logs.push(log); } const set = { ex: fd.get('ex'), w: +fd.get('w'), r: +fd.get('r') }; const prev = prs[set.ex]; log.sets.push(set); Z.save(); if (prev && e1rm(set.w, set.r) > prev.e) { Z.sfx('achieve'); Z.toast('A new record', `${set.ex}: ${set.w} kg × ${set.r}.`, 'spark'); } else Z.sfx('drop'); rerender(); setTimeout(() => { const f = $('[name=w]', root()); f && f.focus(); }, 30); };
      $$('[data-sdel]', r).forEach((b) => (b.onclick = () => { log.sets.splice(+b.closest('.item').dataset.i, 1); Z.save(); Z.sfx('undo'); rerender(); }));
      $('#wForm', r).onsubmit = (e) => { e.preventDefault(); const kg = +$('#wIn', r).value; g.weights = g.weights.filter((w) => w.date !== tk); g.weights.push({ date: tk, kg }); Z.save(); Z.sfx('done'); rerender(); };
      $('#gS', r).onchange = (e) => { g.goal.sessions = Z.clamp(+e.target.value || 3, 1, 7); Z.save(); rerender(); };
      $('#gW', r).onchange = (e) => { g.goal.weight = +e.target.value || null; Z.save(); rerender(); };
      const rtModal = (x) => { const isNew = !x; x = x || { id: Z.uid(), name: '', ex: [] }; Z.modal(`<span class="kicker"><i class="lz"></i>Routine</span><h3 class="h2" style="margin:14px 0 8px">${isNew ? 'A new routine' : esc(x.name)}</h3><form id="rf"><label class="field"><input name="name" placeholder=" " required maxlength="30" value="${esc(x.name)}"><span>Name</span></label><label class="field"><textarea name="ex" placeholder=" ">${esc(x.ex.join('\n'))}</textarea><span>Exercises, one per line</span></label><div class="modal-actions">${isNew || S.gym.routines.length < 2 ? '' : btn('Remove', 'type="button" data-del', 'small danger', 'trash')}${btn('Cancel', 'type="button" data-close', 'small ghost')}${btn('Save', 'type="submit"', 'small solid')}</div></form>`, (box) => { $('#rf', box).onsubmit = (e) => { e.preventDefault(); const fd = new FormData(e.target); x.name = fd.get('name').trim(); x.ex = fd.get('ex').split('\n').map((s) => s.trim()).filter(Boolean); if (!x.ex.length) x.ex = ['Exercise']; if (isNew) g.routines.push(x); mountain._r = x.id; Z.save(); Z.closeModal(); rerender(); }; const d = $('[data-del]', box); d && (d.onclick = () => { g.routines = g.routines.filter((y) => y.id !== x.id); mountain._r = g.routines[0].id; Z.save(); Z.closeModal(); rerender(); }); }); };
      $('[data-editrt]', r).onclick = () => rtModal(rt); $('[data-newrt]', r).onclick = () => rtModal();
    });
  }

  /* ——— POND (reflection) ——— */
  const MOODS = [['Storm', 'M5 15.5a4 4 0 0 1 .8-7.9 5.5 5.5 0 0 1 10.6 1.4 3.3 3.3 0 0 1 .6 6.5H5zM11 16l-2 4h3l-1.5 3'], ['Rain', 'M5 13.5a4 4 0 0 1 .8-7.9 5.5 5.5 0 0 1 10.6 1.4 3.3 3.3 0 0 1 .6 6.5H5zM8 17l-1 2.5M12 17l-1 2.5M16 17l-1 2.5'], ['Mist', 'M3 9h12M6 12.5h15M3 16h13M7 19.5h10'], ['Clear', 'M19 14.6A7.8 7.8 0 1 1 9.4 4.5a6.3 6.3 0 0 0 9.6 10.1z'], ['Radiant', 'M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8']];
  function pond() {
    const tk = today(), e = S.reflect.entries[tk] || { mood: 0, text: '', wins: '', challenges: '' }; pond._mood = pond._mood || e.mood;
    const wk = weekKeys(), habits = S.reflect.habits;
    const hist = Object.entries(S.reflect.entries).sort((a, b) => b[0].localeCompare(a[0])).slice(0, 20);
    const moodLine = Array.from({ length: 14 }, (_, i) => { const k = Z.dkey(Z.addDays(new Date(), i - 13)); const x = S.reflect.entries[k]; return x && x.mood ? { l: k.slice(5), v: x.mood } : null; }).filter(Boolean);
    const strip = Array.from({ length: 35 }, (_, i) => { const k = Z.dkey(Z.addDays(new Date(), i - 34)); const x = S.reflect.entries[k]; return `<i data-l="${x && x.mood ? Math.max(1, x.mood - 1) : 0}" title="${k}${x && x.mood ? ' · ' + MOODS[x.mood - 1][0] : ''}"></i>`; }).join('');
    mount(`${head('池', 'The pond', 'Still water for an honest look back.', 'A few lines each evening. The water keeps them, and your habits ripple across the week.', '')}
      <div class="grid g-12">
        <section class="panel c-7"><div class="panel-h"><h3>Tonight's reflection</h3><span class="kicker">${Z.fmtDate(new Date())}</span></div>
          <div class="moods" id="moods">${MOODS.map(([n, d], i) => `<button class="mood ${pond._mood === i + 1 ? 'on' : ''}" data-m="${i + 1}"><svg viewBox="0 0 24 24" class="ico" style="stroke-width:1.2"><path d="${d}"/></svg><span>${n}</span></button>`).join('')}</div>
          <form id="refForm"><label class="field"><textarea name="text" placeholder=" " maxlength="3000">${esc(e.text)}</textarea><span>How was today, truly?</span></label>
            <div class="row"><label class="field"><input name="wins" placeholder=" " maxlength="200" value="${esc(e.wins)}"><span>What went well</span></label><label class="field"><input name="challenges" placeholder=" " maxlength="200" value="${esc(e.challenges)}"><span>What was hard</span></label></div>
            <div class="modal-actions" style="margin-top:20px">${btn(S.reflect.entries[tk] ? 'Update reflection' : 'Let it settle', 'type="submit"', 'small solid', 'pond')}</div></form>
        </section>
        <section class="panel c-5"><div class="panel-h"><h3>Habits</h3><span class="kicker">This week</span></div>
          ${habits.length ? `<div class="days-h"><span></span>${Z.DAYS.map((d) => `<span>${d[0]}</span>`).join('')}<span></span></div><div class="habits">${habits.map((h) => `<div class="habit" data-h="${h.id}"><span class="nm">${esc(h.name)}</span>${wk.map((k) => `<button class="hd ${h.days[k] ? 'on' : ''} ${k === tk ? 't' : ''}" data-k="${k}" ${k > tk ? 'disabled style="opacity:.3"' : ''} aria-label="${k}"></button>`).join('')}<span class="st num" data-tip="Current streak">${streak((k) => h.days[k])}</span></div>`).join('')}</div>` : empty('repeat', 'No habits yet', 'Name one small thing you want to do every day.')}
          <form class="addline" id="habAdd"><label class="field"><input placeholder=" " maxlength="40" id="habIn" required><span>A new habit</span></label>${btn('Add', 'type="submit"', 'small', 'plus')}</form>
          ${habits.length ? `<p class="small" style="margin:12px 0 0">${Z.fine ? 'Right-click' : 'Hold'} a habit name to remove it.</p>` : ''}
        </section>
        <section class="panel c-5"><div class="panel-h"><h3>The water's memory</h3><span class="kicker">35 days</span></div>
          <div class="heat" style="--cols:7">${strip}</div>
          <div style="margin-top:20px">${moodLine.length > 1 ? lineChart(moodLine, { w: 360, h: 150, min: 1, max: 5, fmt: (v) => (MOODS[Math.round(v) - 1] || [''])[0] }) : '<p class="small">Reflect on two days and your mood line will appear.</p>'}</div>
        </section>
        <section class="panel c-7"><div class="panel-h"><h3>Past reflections</h3><span class="kicker">${Object.keys(S.reflect.entries).length} kept</span></div>
          <div class="history">${hist.length ? hist.map(([k, x]) => `<article class="entry"><div class="d"><span>${Z.fmtDate(Z.parse(k))}</span><span>${x.mood ? MOODS[x.mood - 1][0] : ''}</span></div>${x.text ? `<p>${esc(x.text)}</p>` : ''}${x.wins ? `<p><b>Well</b>${esc(x.wins)}</p>` : ''}${x.challenges ? `<p><b>Hard</b>${esc(x.challenges)}</p>` : ''}</article>`).join('') : empty('pond', 'The water is still', 'Your reflections will gather here, newest first.')}</div>
        </section>
      </div>`, (r) => {
      $$('.mood', r).forEach((b) => (b.onclick = () => { pond._mood = +b.dataset.m; $$('.mood', r).forEach((x) => x.classList.toggle('on', x === b)); Z.audio.lantern(+b.dataset.m + 1); Z.world.ripple(); }));
      $('#refForm', r).onsubmit = (ev) => { ev.preventDefault(); const fd = new FormData(ev.target); if (!pond._mood && !fd.get('text').trim()) { Z.toast('Say a little more', 'Pick a mood or write a line first.', 'info'); return; } S.reflect.entries[tk] = { mood: pond._mood || 0, text: fd.get('text').trim(), wins: fd.get('wins').trim(), challenges: fd.get('challenges').trim(), at: Date.now() }; Z.save(); Z.sfx('chime'); Z.world.ripple(innerWidth / 2, innerHeight * 0.85, true); Z.toast('It has settled', 'Tonight is kept in the water.', 'pond'); rerender(); };
      $('#habAdd', r).onsubmit = (e) => { e.preventDefault(); S.reflect.habits.push({ id: Z.uid(), name: $('#habIn', r).value.trim(), days: {} }); Z.save(); Z.sfx('done'); rerender(); };
      $$('.habit', r).forEach((row) => {
        const h = habits.find((x) => x.id === row.dataset.h);
        $$('.hd', row).forEach((b) => (b.onclick = () => { if (h.days[b.dataset.k]) { delete h.days[b.dataset.k]; Z.sfx('undo'); } else { h.days[b.dataset.k] = true; Z.audio.lantern(wk.indexOf(b.dataset.k)); } Z.save(); rerender(); }));
        const rm = async (e) => { e.preventDefault(); if (await Z.confirm('Remove “' + h.name + '”?', 'Its history will be lost.', 'Remove')) { S.reflect.habits = habits.filter((x) => x.id !== h.id); Z.save(); rerender(); } };
        $('.nm', row).addEventListener('contextmenu', rm); let lp; $('.nm', row).addEventListener('pointerdown', (e) => { lp = setTimeout(() => rm(e), 650); }); $('.nm', row).addEventListener('pointerup', () => clearTimeout(lp));
      });
    });
  }

  /* ——— WARD (focus) ——— */
  const ENVS = { moon: ['Moonlit lake', 'Still water, a slow stream', 'stream'], wind: ['Mountain pass', 'Wind through the cedars', 'wind'], rain: ['Rain on the shrine', 'Soft rain on cypress roofs', 'rain'], temple: ['Temple at night', 'A far bell every so often', 'temple'], silence: ['Silence', 'Nothing but the score', 'none'] };
  const DIST = ['Phone', 'Social media', 'Noise', 'Wandering thoughts', 'Hunger or tiredness', 'Someone else'];
  let wardTick;
  function wardLeft() { const f = S.focusRun; if (!f) return 0; const el = (Date.now() - f.start - f.pausedMs) / 1000; return Math.max(0, f.mins * 60 - el); }
  function ward() {
    const f = S.focusRun, fs = S.sessions.filter((s) => s.kind === 'focus'), totalM = fs.reduce((a, s) => a + s.mins, 0);
    const avgLeaves = fs.length ? fs.reduce((a, s) => a + (s.leaves || 0), 0) / fs.length : 0;
    const dCount = {}; S.ward.leaves.forEach((l) => l.src && (dCount[l.src] = (dCount[l.src] || 0) + 1)); const top = Object.entries(dCount).sort((a, b) => b[1] - a[1])[0];
    const R = 150, C = 2 * Math.PI * R;
    const last10 = fs.slice(-10).map((s, i) => ({ l: '#' + (fs.length - Math.min(10, fs.length) + i + 1), v: s.leaves || 0 }));
    document.body.classList.toggle('ward-on', !!f);
    mount(`${head('結界', 'The ward', 'A barrier around your attention.', 'Begin a session and a sacred barrier rises. Leave ' + (Z.app ? 'the app' : 'this tab') + ' and the barrier notices.', '')}
      <div class="grid g-12">
        ${Z.phone ? Z.phone.remote() : ''}
        <section class="panel c-7"><div class="ward-stage">
          <div class="ward-ring" id="wRing"><svg viewBox="0 0 340 340">
            <circle cx="170" cy="170" r="${R}" fill="none" stroke="rgba(236,231,218,.06)" stroke-width="2"/>
            <circle id="wBar" cx="170" cy="170" r="${R}" fill="none" stroke="url(#gGoldV)" stroke-width="2" stroke-linecap="round" stroke-dasharray="${C}" stroke-dashoffset="${f ? C * (wardLeft() / (f.mins * 60)) : C}" transform="rotate(-90 170 170)" style="transition:stroke-dashoffset 1s linear"/>
            <circle class="barrier" cx="170" cy="170" r="164" stroke-dasharray="3 9"/>
            <g class="shide"><circle class="rope" cx="170" cy="170" r="166"/><circle class="rope2" cx="170" cy="170" r="166"/>${Array.from({ length: 8 }, (_, i) => { const a = (i / 8) * 360 + 22.5; return `<path class="paper" transform="rotate(${a} 170 170)" d="M166 10h8l-1 8h-9l-2 9h9l-1 8h-9l-2 9h8l-1 8h-9z"/><path transform="rotate(${a} 170 170)" d="M164 8h12" stroke="#c9b98f" stroke-width="2"/>`; }).join('')}</g>
          </svg><div class="mid"><b id="wT">${f ? fmtT(wardLeft()) : fmtT(S.ward.mins * 60)}</b><span id="wS">${f ? (f.paused ? 'Paused' : 'The ward holds') : 'Ready'}</span></div></div>
          ${f ? `<div class="row" style="justify-content:center">${f.paused ? btn('Resume', 'data-wres', 'small', 'play') : btn('Pause', 'data-wpause', 'small', 'pause')}${btn('End early', 'data-wend', 'small ghost', 'stop')}</div><p class="small" style="margin:0">Left the ${Z.app ? 'app' : 'tab'} <span class="num" style="color:${f.leaves ? 'var(--crimson-hi)' : 'var(--jade-hi)'}" id="wL">${f.leaves}</span> time${f.leaves === 1 ? '' : 's'} so far.</p>`
            : `<div class="seg" id="wMins">${[15, 25, 45, 60, 90].map((m) => `<button data-v="${m}">${m}</button>`).join('')}</div>${btn('Raise the ward', 'data-wstart', 'solid', 'ward')}`}
        </div></section>
        <section class="panel c-5"><div class="panel-h"><h3>Environment</h3><span class="kicker">Sound and scene</span></div>
          <div class="env-pick">${Object.entries(ENVS).map(([k, [n, d]]) => `<button class="env ${S.ward.env === k ? 'on' : ''}" data-e="${k}"><b>${n}</b><small>${d}</small></button>`).join('')}</div>
          <div class="sep" style="margin:24px 0 16px"><i></i></div>
          <div class="panel-h" style="margin-bottom:8px"><h3>What pulled you away?</h3></div>
          <div class="row" style="gap:8px">${DIST.map((d) => `<button class="chip" data-d="${d}">${d}</button>`).join('')}</div>
          <p class="small" style="margin:12px 0 0">Tap one whenever it happens. Naming a distraction is the first step to guarding against it.</p>
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>Session record</h3><span class="kicker">${ico('ward')}</span></div>
          <div class="stats"><div class="stat"><b class="num" data-count="${fs.length}">0</b><span>Wards held</span></div><div class="stat"><b class="num" data-count="${(totalM / 60).toFixed(1)}" data-dec="1">0</b><span>Focus hours</span></div><div class="stat"><b class="num" data-count="${avgLeaves.toFixed(1)}" data-dec="1">0</b><span>Leaves per ward</span></div><div class="stat"><b class="num" data-count="${S.ward.leaves.filter((l) => l.src).length}">0</b><span>Distractions named</span></div></div>
          ${top ? `<p class="small" style="margin:16px 0 0">Your most common distraction: <b style="color:var(--gold-hi);font-weight:400">${esc(top[0])}</b>.</p>` : ''}
        </section>
        <section class="panel c-4"><div class="panel-h"><h3>${Z.app ? 'Times away' : 'Tab leaves'}</h3><span class="kicker">Last ten wards</span></div>${last10.length ? barChart(last10, { w: 360, h: 150 }) : '<p class="small">Complete a ward to see how often you stepped away.</p>'}</section>
        <section class="panel c-4"><div class="panel-h"><h3>An honest note</h3><span class="kicker">${ico('info')}</span></div>
          <p class="small" style="margin:0 0 12px;line-height:1.7">${Z.app ? 'A phone does not let one app close another. This ward can only see when you leave it, and it counts that faithfully.' : 'Browsers do not let a website block other sites or apps. This ward can only see when you leave this tab, and it counts that faithfully.'} For real blocking, the desktop Zenko closes distracting tabs and windows during lock-in.</p>
          ${Z.mobile ? '' : '<a class="link small" href="https://github.com/AnimatedAFK/Zenko/releases/latest/download/Zenko.exe" data-dl>Download Zenko for Windows</a>'}</section>
      </div>`, (r) => {
      Z.phone && Z.phone.bind(r);
      if (!f) Z.seg($('#wMins', r), S.ward.mins, (v) => { S.ward.mins = +v; Z.save(true); $('#wT', r).textContent = fmtT(v * 60); });
      const st = $('[data-wstart]', r); st && (st.onclick = () => { S.focusRun = { start: Date.now(), mins: S.ward.mins, pausedMs: 0, leaves: 0, away: 0, paused: null }; Z.save(true); Z.sfx('gate'); Z.world.setFocus(true); Z.audio.scene('focus'); rerender(); });
      const pa = $('[data-wpause]', r); pa && (pa.onclick = () => { S.focusRun.paused = Date.now(); Z.save(true); Z.sfx('tap'); rerender(); });
      const re = $('[data-wres]', r); re && (re.onclick = () => { S.focusRun.pausedMs += Date.now() - S.focusRun.paused; S.focusRun.paused = null; Z.save(true); Z.sfx('tap'); rerender(); });
      const en = $('[data-wend]', r); en && (en.onclick = async () => { if (await Z.confirm('Lower the ward early?', 'Time so far is still recorded as focus.', 'End session')) finishWard(true); });
      $$('.env', r).forEach((b) => (b.onclick = () => { S.ward.env = b.dataset.e; Z.save(true); Z.audio.setAmbient(ENVS[b.dataset.e][2]); $$('.env', r).forEach((x) => x.classList.toggle('on', x === b)); Z.sfx('tick'); if (!S.settings.sound) Z.toast('Sound is off', 'Turn on sound to hear this environment.', 'volume'); }));
      $$('[data-d]', r).forEach((b) => (b.onclick = () => { S.ward.leaves.push({ t: Date.now(), src: b.dataset.d }); Z.save(true); b.classList.add('on'); setTimeout(() => b.classList.remove('on'), 900); Z.sfx('warn'); Z.toast('Noted', `${b.dataset.d}. Breathe, then return.`, 'info'); }));
    });
    clearInterval(wardTick);
    if (f) { Z.world.setFocus(true); wardTick = setInterval(() => { const el = $('#wT'); if (!S.focusRun) return clearInterval(wardTick); if (S.focusRun.paused) return; const left = wardLeft(); if (el) { el.textContent = fmtT(left); const b = $('#wBar'); b && (b.style.strokeDashoffset = 2 * Math.PI * 150 * (left / (S.focusRun.mins * 60))); } if (left <= 0) finishWard(false); }, 1000); }
    else Z.world.setFocus(false);
  }
  function finishWard(early) {
    const f = S.focusRun; if (!f) return; clearInterval(wardTick);
    const mins = Math.round(((f.paused || Date.now()) - f.start - f.pausedMs) / 60000);
    S.focusRun = null; Z.world.setFocus(false); document.body.classList.remove('ward-on');
    if (mins >= 1) { S.sessions.push({ id: Z.uid(), kind: 'focus', start: f.start, mins: Math.min(mins, f.mins), leaves: f.leaves }); }
    S.ward.sessions++; Z.save();
    Z.sfx('end'); Z.toast(early ? 'The ward is lowered' : 'The ward held', `${Z.dur(Math.min(mins, f.mins))} of focus${f.leaves ? `, with ${f.leaves} step${f.leaves === 1 ? '' : 's'} away` : ', without leaving once'}.`, 'ward');
    if (document.hidden) Z.notify('Zenko · the ward held', `${Z.dur(mins)} of focus.`);
    if (current === 'ward') rerender();
  }
  // leaving the tab during a ward is counted honestly
  document.addEventListener('visibilitychange', () => {
    const f = S.focusRun; if (!f || f.paused) return;
    if (document.hidden) { f.leftAt = Date.now(); Z.save(true); }
    else if (f.leftAt) { const away = Math.round((Date.now() - f.leftAt) / 1000); f.leftAt = null; if (away >= 2) { f.leaves++; f.away += away; S.ward.leaves.push({ t: Date.now(), away }); Z.save(true); if (wardLeft() <= 0) return finishWard(false); setTimeout(() => { Z.sfx('crack'); const ring = $('#wRing'); ring && (ring.classList.remove('crack'), void ring.offsetWidth, ring.classList.add('crack')); const l = $('#wL'); l && (l.textContent = f.leaves, l.style.color = 'var(--crimson-hi)'); Z.toast('The ward trembled', `You were away for ${away < 60 ? away + ' seconds' : Z.dur(away / 60)}. It still holds.`, 'ward'); }, 150); } }
  });

  /* ——— ARCHIVE ——— */
  function archive() {
    const bs = badgeState(), got = bs.filter((b) => b.got).length;
    const toriiSvg = `<svg viewBox="0 0 64 56" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M4 9c10 4 46 4 56 0M10 16h44M17 12l-2 40M47 12l2 40M12 26h40M32 12v4"/></svg>`;
    const stars = bs.map((b, i) => { const a = i * 2.39996, rr = 30 + Math.sqrt(i + 1) * 34; return { x: 300 + Math.cos(a) * rr * 1.6, y: 160 + Math.sin(a) * rr * 0.75, got: b.got, name: b.name }; });
    const lines = stars.filter((s) => s.got).map((s, i, arr) => (i ? `<line x1="${arr[i - 1].x}" y1="${arr[i - 1].y}" x2="${s.x}" y2="${s.y}" stroke="rgba(244,228,180,.35)" stroke-width=".8" class="cl" style="animation-delay:${i * 0.15}s"/>` : '')).join('');
    mount(`${head('鳥居', 'The archive', 'A thousand gates, one for every promise kept.', 'At Fushimi Inari people give a gate in thanks. Here, each milestone raises one of its own. Every gate is earned from real progress.', '')}
      <div class="grid g-12">
        <section class="panel c-8"><div class="panel-h"><h3>The celestial record</h3><span class="kicker">${S.sample ? 'Preview from sample data' : got + ' of ' + bs.length + ' gates raised'}</span></div>
          <svg viewBox="0 0 600 320" class="chart" style="max-height:340px"><style>.cl{stroke-dasharray:400;stroke-dashoffset:400;animation:draw 2s var(--e-out) forwards}</style>${lines}${stars.map((s, i) => `<g><circle cx="${s.x}" cy="${s.y}" r="${s.got ? 3.2 : 1.6}" fill="${s.got ? '#f4e4b4' : 'rgba(236,231,218,.35)'}" style="${s.got ? 'filter:drop-shadow(0 0 6px #f4e4b4)' : ''}"><title>${esc(s.name)}</title>${s.got ? `<animate attributeName="opacity" values="1;.55;1" dur="${3 + (i % 4)}s" repeatCount="indefinite"/>` : ''}</circle>${s.got ? `<text x="${s.x + 8}" y="${s.y + 3}" style="font-size:8px;letter-spacing:.12em;fill:rgba(244,228,180,.7)">${esc(s.name.toUpperCase())}</text>` : ''}</g>`).join('')}</svg>
          ${!got ? `<p class="small" style="margin:8px 0 0;text-align:center">The sky is waiting. Your first gate will put the first star in it.</p>` : ''}
        </section>
        <section class="panel c-4">${ring(got / bs.length, `${got}<small style="font-size:.4em"> / ${bs.length}</small>`, 'gates raised')}
          <div class="sep" style="margin:20px 0"><i></i></div>
          <div class="stats"><div class="stat"><b class="num" data-count="${(S.sessions.filter((s) => s.kind === 'study').reduce((a, s) => a + s.mins, 0) / 60).toFixed(1)}" data-dec="1">0</b><span>Hours of study</span></div><div class="stat"><b class="num" data-count="${workouts().length}">0</b><span>Workouts</span></div><div class="stat"><b class="num" data-count="${Object.keys(S.reflect.entries).length}">0</b><span>Reflections</span></div><div class="stat"><b class="num" data-count="${Object.values(S.objectives).flat().filter((o) => o.done).length}">0</b><span>Lanterns lit</span></div></div>
          ${S.sample ? '<p class="small" style="margin:16px 0 0">Sample data is loaded. Gates are only raised by your own entries.</p>' : ''}
        </section>
        <section class="panel c-12"><div class="panel-h"><h3>The gates</h3><span class="kicker">${got} raised</span></div>
          <div class="torii-wall">${bs.map((b, i) => `<div class="badge ${b.got && !S.sample ? 'got' : ''}" style="animation-delay:${i * 40}ms">${toriiSvg}<b>${esc(b.name)}</b><small>${esc(b.desc)}</small>${b.got && !S.sample ? `<small class="num" style="color:var(--gold)">${S.badges[b.id] ? new Date(S.badges[b.id]).toLocaleDateString() : ''}</small>` : `<div class="pgb"><i style="width:${(b.v / b.goal) * 100}%"></i></div><small class="num">${b.v} / ${b.goal}</small>`}</div>`).join('')}</div>
        </section>
      </div>`, animRings);
  }

  /* ——— sample week (clearly labelled, removable, never awards gates) ——— */
  function freshData() { return { v: 1, created: Date.now(), blocks: [], objectives: {}, subjects: [], sessions: [], books: [], notes: [], goals: [], intent: {}, timer: null, focusRun: null, gym: { routines: [], logs: [], weights: [], goal: { weight: null, sessions: 3 } }, reflect: { entries: {}, habits: [] }, ward: { leaves: [], env: 'moon', mins: 25, sessions: 0 }, badges: {} }; }
  function sample() {
    S.sample = true; const R = Math.random, d0 = new Date();
    S.subjects = [['Mathematics', 5, 0], ['Biology', 4, 2], ['Chemistry', 4, 3], ['Literature', 3, 4], ['French', 2, 1]].map(([name, goal, c]) => ({ id: Z.uid(), name, goal, color: SUBJ_COLORS[c] }));
    const ws = Z.dkey(Z.weekStart());
    S.blocks = [['Mathematics', 'study', 16 * 60, 60, 'weekdays'], ['Training', 'training', 18 * 60, 75, 'none'], ['Reading', 'rest', 21 * 60 + 30, 30, 'daily'], ['Biology revision', 'study', 17 * 60 + 15, 45, 'weekly'], ['Deep work', 'focus', 10 * 60, 90, 'weekly'], ['Dinner with family', 'life', 19 * 60 + 30, 60, 'daily']].map(([title, cat, start, dur, repeat], i) => ({ id: Z.uid(), title, cat, start, dur, repeat, date: repeat === 'weekly' ? Z.dkey(Z.addDays(Z.weekStart(), i % 2 ? 1 : 3)) : repeat === 'none' ? Z.dkey(d0) : ws, done: {} }));
    for (let i = 13; i >= 0; i--) { const d = Z.addDays(d0, -i); const k = Z.dkey(d); S.blocks.forEach((b) => { if (i > 0 && R() < 0.7 && Z.blocksOn(d).includes(b)) { b.done[k] = true; } }); const n = R() < 0.2 ? 0 : 1 + Math.floor(R() * 3); for (let j = 0; j < n; j++) { const s = S.subjects[Math.floor(R() * S.subjects.length)]; S.sessions.push({ id: Z.uid(), kind: 'study', subj: s.id, start: d.setHours(15 + j * 2, 0, 0, 0), mins: 25 + Math.floor(R() * 5) * 10 }); } if (R() < 0.5) S.sessions.push({ id: Z.uid(), kind: 'focus', start: d.setHours(10, 0, 0, 0), mins: 25, leaves: Math.floor(R() * 3) }); }
    S.objectives[Z.dkey(d0)] = ['Finish the calculus problem set', 'Read chapter 4 of Biology', 'Twenty minutes of French vocabulary', 'Stretch before bed'].map((text, i) => ({ id: Z.uid(), text, done: i < 2 }));
    S.books = [['Calculus, volume one', 0, 420, 186], ['Campbell Biology', 1, 1200, 340], ['Le Petit Prince', 4, 96, 96]].map(([title, si, pages, read]) => ({ id: Z.uid(), title, subj: S.subjects[si].id, pages, read }));
    S.notes = [{ id: Z.uid(), subj: S.subjects[0].id, title: 'Integration by parts', body: '∫u dv = uv − ∫v du\nChoose u by LIATE: log, inverse trig, algebraic, trig, exponential.', updated: Date.now() - 864e5 }];
    S.goals = [{ id: Z.uid(), text: 'Chemistry mock exam', date: Z.dkey(Z.addDays(d0, 9)), done: false }, { id: Z.uid(), text: 'Literature essay draft', date: Z.dkey(Z.addDays(d0, 4)), done: false }];
    S.gym.routines = []; mountain._r = null; S.gym.logs = []; S.gym.weights = [];
    const rts = [{ id: 'push', name: 'Push', ex: ['Bench press', 'Overhead press', 'Incline dumbbell press', 'Triceps dip'] }, { id: 'pull', name: 'Pull', ex: ['Deadlift', 'Pull-up', 'Barbell row', 'Biceps curl'] }, { id: 'legs', name: 'Legs', ex: ['Back squat', 'Romanian deadlift', 'Lunge', 'Calf raise'] }]; S.gym.routines = rts;
    const base = { 'Bench press': 60, 'Overhead press': 37.5, 'Deadlift': 100, 'Barbell row': 55, 'Back squat': 80, 'Romanian deadlift': 70 };
    let n = 0; for (let i = 27; i >= 1; i -= 2) { const d = Z.dkey(Z.addDays(d0, -i)); const rt = rts[n++ % 3]; const sets = []; rt.ex.slice(0, 3).forEach((ex) => { const b = base[ex] || 20; for (let s = 0; s < 3; s++) sets.push({ ex, w: b + Math.floor((27 - i) / 6) * 2.5, r: 8 - s }); }); S.gym.logs.push({ id: Z.uid(), date: d, routine: rt.id, sets }); }
    for (let i = 27; i >= 0; i -= 3) S.gym.weights.push({ date: Z.dkey(Z.addDays(d0, -i)), kg: +(71.8 - (27 - i) * 0.05 + (R() - 0.5) * 0.6).toFixed(1) });
    S.gym.goal = { weight: 70, sessions: 4 };
    const texts = ['A slow start, but the afternoon was good.', 'Finished the problem set. Tired.', 'Too much time on my phone tonight.', 'Long run and an early night.', 'Good conversation at dinner.'];
    for (let i = 9; i >= 1; i--) S.reflect.entries[Z.dkey(Z.addDays(d0, -i))] = { mood: 2 + Math.floor(R() * 4), text: texts[i % 5], wins: i % 2 ? 'Kept my study block' : '', challenges: i % 3 ? '' : 'Getting started', at: Date.now() };
    S.reflect.habits = ['Read 20 pages', 'No phone after 22:00', 'Stretch'].map((name) => { const days = {}; for (let i = 0; i < 12; i++) if (R() < 0.75) days[Z.dkey(Z.addDays(d0, -i))] = true; return { id: Z.uid(), name, days }; });
    Z.save();
  }

  /* ——— entry point ——— */
  const R = { sanctuary, path, library, mountain, pond, ward, archive };
  Z.hallNow = () => current;
  Z.renderHall = (name, keepScroll) => { quiet = !!keepScroll && name === current && !!root().firstChild; current = name; const y = scrollY; try { (R[name] || sanctuary)(); } finally { quiet = false; } if (keepScroll) scrollTo(0, y); Z.syncWorld && Z.syncWorld(); };
})();
