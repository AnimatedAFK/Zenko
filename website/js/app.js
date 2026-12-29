/* ZENKO app shell: entrance, router, navigation, settings, home interactions. */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S, A = Z.audio, W = Z.world, $ = Z.$, $$ = Z.$$;
  const HALLS = [
    ['sanctuary', 'Sanctuary', 'shrine', '本殿', 'sanctuary'],
    ['path', 'Path', 'path', '道', 'sanctuary'],
    ['library', 'Library', 'book', '書', 'study'],
    ['mountain', 'Mountain', 'mountain', '山', 'gym'],
    ['pond', 'Pond', 'pond', '池', 'pond'],
    ['ward', 'Ward', 'ward', '結界', 'focus'],
    ['archive', 'Archive', 'torii', '鳥居', 'archive']
  ];
  Z.HALLS = HALLS;

  /* ——— entrance ——— */
  function intro() {
    const el = $('#intro');
    if (Z.app) { // an app opens where you left off, without the entrance
      el.remove(); document.body.classList.remove('locked'); $('#nav').classList.add('show');
      if (!/^#\/[a-z]+$/.test(location.hash)) history.replaceState(null, '', '#/sanctuary');
      const b = $('.brand'); b.setAttribute('href', '#/sanctuary'); b.setAttribute('aria-label', 'Sanctuary'); route(); return;
    }
    const finish = () => { if (el.classList.contains('done')) return; el.classList.add('done'); document.body.classList.remove('locked'); $('#nav').classList.add('show'); Z.reveal(); setTimeout(() => el.remove(), 1400); route(); heroIn(); };
    const dust = introDust();
    if (S.settings.skipIntro) { $('#introChoice').querySelector('p').textContent = 'Welcome back.'; }
    const begin = (sound) => {
      A.setOn(sound); A.start(); A.scene('sanctuary');
      $('#introChoice').classList.add('gone');
      if (S.settings.skipIntro || Z.reduced()) { finish(); return; }
      el.classList.add('playing'); dust.converge();
      const st = $('#introStage');
      $$('.intro-torii path', st).forEach((p) => p.style.setProperty('--len', p.getTotalLength()));
      setTimeout(() => { st.classList.add('play'); Z.sfx('start'); }, 500);
      setTimeout(() => { $('.intro-torii', st).style.cssText = 'opacity:0;transition:opacity 1.2s'; $('.intro-mark', st).classList.add('show'); Z.sfx('gong'); }, 3000);
      setTimeout(() => $('.intro-orn', st).classList.add('show'), 3900);
      setTimeout(finish, 5800);
    };
    $('#enterSound').onclick = () => begin(true);
    $('#enterSilent').onclick = () => begin(false);
    $('#skipIntro').onclick = (e) => { if (e.target.closest('label')) return; finish(); };
    $('#skipAlways').checked = S.settings.skipIntro;
    $('#skipAlways').onchange = (e) => { S.settings.skipIntro = e.target.checked; Z.save(true); };
  }
  function introDust() {
    const cv = $('#introDust'), g = cv.getContext('2d'); let w, h, run = true, conv = 0;
    const fit = () => { w = cv.width = innerWidth; h = cv.height = innerHeight; }; fit(); addEventListener('resize', fit);
    const ps = Array.from({ length: 140 }, () => ({ x: Math.random(), y: Math.random(), z: Math.random(), a: 0, ph: Math.random() * 6 }));
    const t0 = performance.now();
    const loop = (now) => {
      if (!run) return; const t = (now - t0) / 1000; g.clearRect(0, 0, w, h);
      const mg = g.createRadialGradient(w / 2, h * 0.46, 0, w / 2, h * 0.46, Math.max(w, h) * 0.6); mg.addColorStop(0, `rgba(40,46,90,${0.25 * conv})`); mg.addColorStop(1, 'rgba(0,0,0,0)'); g.fillStyle = mg; g.fillRect(0, 0, w, h);
      ps.forEach((p) => { p.a = Math.min(1, p.a + 0.006); const cx = w / 2, cy = h * 0.46; let x = p.x * w, y = p.y * h - t * 6 * p.z; y = ((y % h) + h) % h; x += (cx - x) * conv * 0.25 * p.z; y += (cy - y) * conv * 0.25 * p.z; const r = 0.6 + p.z * 1.8, a = p.a * (0.4 + 0.6 * Math.sin(t * 1.4 + p.ph)) * 0.8; g.fillStyle = `rgba(244,220,160,${a})`; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); });
      requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
    return { converge: () => Z.tween(4000, (k) => (conv = k)), stop: () => (run = false) };
  }

  /* ——— navigation ——— */
  function navLinks(mode) {
    const box = $('#navlinks');
    const items = mode === 'home'
      ? [['#tale', 'The tale', 'scroll'], ['#halls', 'Halls', 'crest'], ['#desk', 'Desktop', 'windows'], ['#browser', 'Browser', 'globe'], ['#setup', 'Set up', 'download'], ['#phone', 'Phone', 'phone'], ['#/sanctuary', 'Sanctuary', 'torii']]
      : HALLS.map((h) => ['#/' + h[0], h[1], h[2]]);
    const sig = mode + items.length; if (box.dataset.sig !== sig) {
      box.dataset.sig = sig;
      box.innerHTML = '<i class="nav-ind" id="navInd"></i>' + items.map(([href, lb, ic]) => `<a href="${href}" aria-label="${lb}" data-sfx="tick" ${href.startsWith('#/') ? '' : 'data-scroll'}>${Z.ico(ic)}<span class="lbl">${lb}</span></a>`).join('');
      box.style.animation = 'none'; box.offsetWidth; box.style.animation = 'hallIn 700ms var(--e-out) both';
    }
  }
  function placeInd(href) {
    const box = $('#navlinks'), ind = $('#navInd'); if (!ind) return;
    const a = $$('a', box).find((x) => x.getAttribute('href') === href);
    $$('a', box).forEach((x) => x.classList.toggle('on', x === a));
    if (!a) { ind.style.opacity = 0; return; }
    ind.style.opacity = 1; ind.style.width = a.offsetWidth + 'px'; ind.style.transform = `translateX(${a.offsetLeft}px)`;
  }

  /* ——— router with the gate transition ——— */
  let curView = null, curHall = null, busy = false;
  function gate(kanji, label) {
    return new Promise((res) => {
      const g = $('#gate'); if (Z.reduced() || Z.app) return res(() => {}); // in the app, tabs answer at once
      $('#gateK').innerHTML = `${kanji}<small>${label}</small>`; g.classList.add('shut'); Z.sfx('close');
      setTimeout(() => res(() => { g.classList.remove('shut'); Z.sfx('open'); }), 700);
    });
  }
  async function route() {
    const h = location.hash || '#/';
    if (h === '#/settings') { openDrawer(); history.replaceState(null, '', curView === 'sanct' ? '#/' + (curHall || 'sanctuary') : '#/'); return; }
    if (!h.startsWith('#/')) return;
    const name = h.slice(2) || '';
    const hall = HALLS.find((x) => x[0] === name);
    if (!hall && Z.app) { location.hash = '#/sanctuary'; return; }
    if (busy) return; busy = true;
    if (hall) {
      if (curView !== 'sanct' || curHall !== hall[0]) {
        const open = curView ? await gate(hall[3], hall[1]) : () => {};
        $('#home').hidden = true; $('#sanct').hidden = false; curView = 'sanct'; curHall = hall[0];
        navLinks('sanct'); scrollTo(0, 0);
        Z.renderHall && Z.renderHall(hall[0]);
        W.go(hall[0]); A.scene(hall[4]);
        requestAnimationFrame(() => placeInd('#/' + hall[0]));
        if (Z.app && !Z.reduced()) $('#halls-root').animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 260, easing: 'cubic-bezier(.16,1,.3,1)' });
        open();
      }
    } else {
      if (curView !== 'home') {
        const open = curView ? await gate('善狐', 'Zenko Shrine') : () => {};
        $('#sanct').hidden = true; $('#home').hidden = false; curView = 'home'; curHall = null; navLinks('home'); W.go('home'); A.scene('sanctuary'); scrollTo(0, 0); Z.reveal(); requestAnimationFrame(() => placeInd(null)); open();
      }
      if (['setup', 'browser', 'phone', 'desk'].includes(name)) { const t = $('#' + name); requestAnimationFrame(() => t.scrollIntoView()); } // zenkoshrine.vercel.app/#/setup
    }
    busy = false;
    if ((location.hash || '#/') !== h) route(); // tapped somewhere else during the gate
  }
  addEventListener('hashchange', route);
  document.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-scroll]'); if (a) { e.preventDefault(); const go = () => { const t = $(a.getAttribute('href')); t && t.scrollIntoView({ behavior: Z.reduced() ? 'auto' : 'smooth' }); }; if (curView !== 'home') { location.hash = '#/'; setTimeout(go, 900); } else go(); }
    const s = e.target.closest('[data-sfx]'); if (s) Z.sfx(s.dataset.sfx);
    if (e.target.closest('[data-dlb]')) Z.toast('Your download has begun', 'ZenkoBrowser.exe comes from the official GitHub release. Open it to start browsing.', 'download');
    if (e.target.closest('[data-dl]')) Z.toast('Your download has begun', 'Zenko.exe comes from the official GitHub release. Run it once and she installs herself.', 'download');
  });
  /* zenko:// opens the desktop app (registered by Zenko 23.1+ when it runs) */
  Z.openApp = async (where = 'open') => {
    if (Z.sync && Z.sync.linked() && await Z.sync.open(where)) { Z.sfx('gate'); return Z.toast('Zenko is coming', 'She is opening on your desktop.', 'windows'); }
    let left = false; const blur = () => (left = true);
    addEventListener('blur', blur); document.addEventListener('visibilitychange', blur);
    Z.sfx('gate'); location.href = 'zenko://open/' + where;
    setTimeout(() => { removeEventListener('blur', blur); document.removeEventListener('visibilitychange', blur); if (!left) Z.modal(`<span class="kicker"><i class="lz"></i>The desktop app</span><h3 class="h2" style="margin:14px 0 10px">Zenko did not answer.</h3><p class="small" style="margin:0;line-height:1.7">This button opens Zenko on your PC. It works once Zenko is installed and has been opened at least once (version zenko23.1 or newer). If your browser asked whether to open Zenko, choose Open.</p><div class="modal-actions">${'<button class="btn small ghost" data-close><span class="shine"></span><span>Close</span></button>'}<a class="btn small solid" href="https://github.com/AnimatedAFK/Zenko/releases/latest/download/Zenko.exe" data-dl data-close><span class="shine"></span><span>${Z.ico('download')}Download Zenko</span></a></div>`); }, 1800);
  };
  document.addEventListener('click', (e) => { const b = e.target.closest('[data-app]'); if (b) { e.preventDefault(); Z.openApp(b.dataset.app || 'open'); } });
  document.addEventListener('pointerover', (e) => { if (e.target.closest && e.target.closest('.btn,.navlinks a,.iconbtn,.node')) Z.sfx('hover'); });
  // first gesture wakes audio for visitors who skipped the entrance
  addEventListener('pointerdown', () => { if (S.settings.sound && !A.ready()) { A.start(); A.scene(curView === 'sanct' ? (HALLS.find((h) => h[0] === curHall) || HALLS[0])[4] : 'sanctuary'); } }, { once: true });

  /* ——— settings drawer ——— */
  Z.closeDrawer = () => { const d = $('#settings'); if (!d.classList.contains('open')) return; d.classList.remove('open'); $('#drawerScrim').classList.remove('open'); d.setAttribute('aria-hidden', 'true'); Z.sfx('close'); };
  function openDrawer() { renderSettings(); const d = $('#settings'); d.classList.add('open'); $('#drawerScrim').classList.add('open'); d.setAttribute('aria-hidden', 'false'); Z.sfx('open'); }
  $('#drawerScrim').onclick = Z.closeDrawer;
  $('#settingsBtn').onclick = openDrawer;
  $('#soundBtn').onclick = () => { const on = !S.settings.sound; A.setOn(on); if (on) { A.start(); A.scene(curView === 'sanct' ? (HALLS.find((h) => h[0] === curHall) || HALLS[0])[4] : 'sanctuary'); Z.sfx('chime'); } $('#soundBtn').dataset.tip = on ? 'Sound on' : 'Sound off'; };
  function renderSettings() {
    const st = S.settings, sc = A.scenes;
    const tracks = [['auto', 'Follow the hall', 'Each hall plays its own score'], ...Object.keys(sc).map((k) => [k, sc[k].label, sc[k].note]), ['app', 'The desktop theme', 'The track Zenko plays on Windows'], ['none', 'No music', 'Ambience and interface only']];
    $('#settings').innerHTML = `<div class="drawer-h"><div><span class="kicker"><i class="lz"></i>Settings</span><h3 class="h2" style="margin-top:12px">Your sanctuary</h3></div><button class="iconbtn" data-x aria-label="Close">${Z.ico('x')}</button></div>
    <div class="drawer-b">
      <h4>Sound</h4>
      <label class="toggle"><span>Sound and music</span><input type="checkbox" id="stSound" ${st.sound ? 'checked' : ''}><span class="sw"><i></i></span></label>
      <div class="range" style="margin-top:8px"><label><span>Music</span><span class="num" id="vM">${Math.round(st.music * 100)}</span></label><input type="range" min="0" max="1" step=".01" value="${st.music}" id="stMusic"></div>
      <div class="range" style="margin-top:12px"><label><span>Interface sounds</span><span class="num" id="vS">${Math.round(st.sfx * 100)}</span></label><input type="range" min="0" max="1" step=".01" value="${st.sfx}" id="stSfx"></div>
      <h4>Music</h4><div class="opt-list" id="stTracks">${tracks.map(([k, b, s]) => `<button class="opt ${st.track === k ? 'on' : ''}" data-k="${k}"><i class="lz"></i><span><b>${b}</b><small>${s}</small></span></button>`).join('')}</div>
      <h4>Ambience</h4><div class="opt-list" id="stAmb">${Object.entries(A.ambients).map(([k, b]) => `<button class="opt ${st.ambient === k ? 'on' : ''}" data-k="${k}"><i class="lz"></i><span><b>${b}</b></span></button>`).join('')}</div>
      <h4>Motion and performance</h4>
      <div class="seg" id="stPerf"><button data-v="full">Full</button><button data-v="balanced">Balanced</button><button data-v="still">Still</button></div>
      <p class="small" style="margin:12px 0 0">Full renders the whole world. Balanced halves the particles and resolution. Still keeps the world as a quiet painting${matchMedia('(prefers-reduced-motion: reduce)').matches ? '. Your system asks for reduced motion, so movement is already minimal' : ''}.</p>
      ${Z.fine ? `<label class="toggle"><span>Light ring around the cursor</span><input type="checkbox" id="stCursor" ${st.cursor ? 'checked' : ''}><span class="sw"><i></i></span></label>` : ''}
      ${Z.app ? '' : `<label class="toggle"><span>Skip the entrance</span><input type="checkbox" id="stSkip" ${st.skipIntro ? 'checked' : ''}><span class="sw"><i></i></span></label>`}
      <h4>You</h4>
      <label class="field"><input id="stName" placeholder=" " value="${Z.esc(S.name)}" maxlength="40"><span>Your name, for greetings</span></label>
      ${Z.native ? '' : `<label class="toggle"><span>Reminders for timetable blocks</span><input type="checkbox" id="stNotify" ${st.notify ? 'checked' : ''}><span class="sw"><i></i></span></label>`}
      ${Z.mobile ? Z.phone.settings() : `<h4>Zenko on this PC</h4>
      <div class="sync-box"><span data-sync>${Z.sync.chip()}</span>
      <p class="small" style="margin:12px 0 0;line-height:1.7">${Z.sync.linked() ? 'Timetable, upcoming deadlines and emas, study time, check-ins and body weight are shared with Zenko live. Everything else here is kept in Zenko too, so every browser on this PC shows the same sanctuary.' : 'With Zenko open on this PC (zenko24 or newer), link them once and everything moves both ways, live. The page talks to Zenko directly on your computer; nothing is uploaded.'}</p></div>`}
      <h4>Your data</h4>
      <p class="small" style="margin:0 0 12px">${Z.relay.paired() ? 'Kept on this phone and in Zenko.' : Z.mobile ? 'Everything stays on this phone.' : Z.sync.linked() ? 'Kept in this browser and in Zenko.' : 'Everything stays in this browser.'} Export a copy to move it or keep it safe.</p>
      <div class="row"><button class="btn small ghost" id="stExport"><span class="shine"></span><span>${Z.ico('export')}Export</span></button><label class="btn small ghost"><span class="shine"></span><span>Import</span><input type="file" accept="application/json" id="stImport" hidden></label><button class="btn small danger" id="stReset"><span class="shine"></span><span>Erase</span></button></div>
    </div>`;
    const d = $('#settings');
    $('[data-x]', d).onclick = Z.closeDrawer;
    $('#stSound', d).onchange = (e) => { A.setOn(e.target.checked); if (e.target.checked) { A.start(); A.scene(curView === 'sanct' ? (HALLS.find((h) => h[0] === curHall) || HALLS[0])[4] : 'sanctuary'); Z.sfx('chime'); } };
    const rng = (id, key, out) => { const r = $(id, d); const upd = () => { r.style.setProperty('--v', r.value * 100 + '%'); $(out, d).textContent = Math.round(r.value * 100); }; upd(); r.oninput = () => { st[key] = +r.value; upd(); A.setVolumes(); Z.save(true); }; r.onchange = () => Z.sfx(key === 'sfx' ? 'chime' : 'tick'); };
    rng('#stMusic', 'music', '#vM'); rng('#stSfx', 'sfx', '#vS');
    $$('#stTracks .opt', d).forEach((b) => (b.onclick = () => { st.track = b.dataset.k; Z.save(true); $$('#stTracks .opt', d).forEach((x) => x.classList.toggle('on', x === b)); const cur = A.current(); const hall = curView === 'sanct' ? (HALLS.find((h) => h[0] === curHall) || HALLS[0])[4] : 'sanctuary'; A.scene('__'); A.scene(hall); Z.sfx('tick'); if (!st.sound) Z.toast('Sound is off', 'Turn on sound to hear your choice.', 'volume'); }));
    $$('#stAmb .opt', d).forEach((b) => (b.onclick = () => { A.setAmbient(b.dataset.k); $$('#stAmb .opt', d).forEach((x) => x.classList.toggle('on', x === b)); Z.sfx('tick'); }));
    Z.seg($('#stPerf', d), st.perf, (v) => { st.perf = v; Z.save(true); Z.applyPerf(); W.rebuild(); Z.setCursor && Z.setCursor(st.cursor && v !== 'still'); });
    if ($('#stCursor', d)) $('#stCursor', d).onchange = (e) => { st.cursor = e.target.checked; Z.save(true); Z.setCursor(e.target.checked); };
    if ($('#stSkip', d)) $('#stSkip', d).onchange = (e) => { st.skipIntro = e.target.checked; Z.save(true); };
    $('#stName', d).oninput = (e) => { S.name = e.target.value.trim(); Z.save(); };
    if ($('#stNotify', d)) $('#stNotify', d).onchange = async (e) => {
      if (e.target.checked) { if (!('Notification' in window)) { Z.toast('Not supported', 'This browser has no notifications.', 'info'); e.target.checked = false; return; } const p = await Notification.requestPermission(); if (p !== 'granted') { e.target.checked = false; Z.toast('Reminders blocked', 'Allow notifications for this site in your browser to use them.', 'info'); return; } }
      st.notify = e.target.checked; Z.save(true); if (st.notify) Z.toast('Reminders on', 'While this tab is open, Zenko will ring five minutes before each block.', 'bell');
    };
    $('#stExport', d).onclick = () => { Z.exportData(); Z.toast('Exported', 'A copy of your sanctuary was saved as JSON.', 'export'); };
    $('#stImport', d).onchange = (e) => { const f = e.target.files[0]; if (!f) return; Z.importData(f).then(() => location.reload()).catch(() => Z.toast('That file did not open', 'Choose a JSON file exported from Zenko.', 'info')); };
    $('#stReset', d).onclick = async () => { if (await Z.confirm('Erase your sanctuary?', 'Every block, session, log and reflection in this browser will be removed. This cannot be undone.', 'Erase everything')) Z.resetAll(); };
    if (Z.mobile) Z.phone.bindSettings(d);
    Z.bindPointer(d);
  }

  /* ——— home: hero, dial, moon phase ——— */
  function heroIn() { const h = $('.hero h1'); h && h.classList.add('in'); const m = $('.hero-mark'); if (m && !Z.reduced()) m.animate([{ opacity: 0, filter: 'blur(12px)', transform: 'translateY(12px)' }, { opacity: 1, filter: 'blur(0)', transform: 'none' }], { duration: 1600, easing: 'cubic-bezier(.16,1,.3,1)' }); }
  function dial() {
    const el = $('#dial'); const R = 40;
    el.innerHTML = `<svg viewBox="-44 -44 88 88"><circle r="${R}" fill="rgba(10,12,22,.55)" stroke="rgba(212,177,106,.35)"/><circle r="${R - 7}" fill="none" stroke="rgba(212,177,106,.12)" stroke-dasharray="1 4"/>${Array.from({ length: 24 }, (_, i) => { const a = (i / 24) * Math.PI * 2 - Math.PI / 2, r1 = i % 6 ? R - 4 : R - 8; return `<line x1="${Math.cos(a) * r1}" y1="${Math.sin(a) * r1}" x2="${Math.cos(a) * R}" y2="${Math.sin(a) * R}" stroke="rgba(212,177,106,${i % 6 ? 0.3 : 0.8})"/>`; }).join('')}<g id="dialHand"><line x1="0" y1="0" x2="0" y2="${-R + 12}" stroke="url(#gGold)" stroke-width="1.4"/><circle cy="${-R + 12}" r="4.5" fill="#f4e4b4"/></g><circle r="3" fill="#d4b16a"/></svg>`;
    const hand = $('#dialHand'); let drag = false, back;
    const show = (h) => { hand.setAttribute('transform', `rotate(${(h / 24) * 360})`); $('#dialTime').textContent = Z.hm(h * 60); $('#dialName').textContent = W.hourName(h); el.setAttribute('aria-valuenow', h.toFixed(1)); };
    const fromEv = (e) => { const r = el.getBoundingClientRect(); const a = Math.atan2(e.clientY - (r.top + r.height / 2), e.clientX - (r.left + r.width / 2)) + Math.PI / 2; return ((a / (Math.PI * 2)) * 24 + 24) % 24; };
    el.addEventListener('pointerdown', (e) => { drag = true; el.setPointerCapture(e.pointerId); clearTimeout(back); W.setHour(fromEv(e)); Z.sfx('tick'); });
    el.addEventListener('pointermove', (e) => { if (!drag) return; const h = fromEv(e); if (Math.floor(h) !== Math.floor(W.hour())) Z.sfx('tick'); W.setHour(h); W.dirty(); });
    el.addEventListener('pointerup', () => { drag = false; back = setTimeout(() => { const from = W.hour(), d = new Date(), to = d.getHours() + d.getMinutes() / 60; let diff = to - from; if (diff > 12) diff -= 24; if (diff < -12) diff += 24; Z.tween(2400, (k) => W.setHour((from + diff * k + 24) % 24), Z.ease.io).then(() => W.setHour(null)); }, 6000); });
    el.addEventListener('keydown', (e) => { if (e.key === 'ArrowRight' || e.key === 'ArrowUp') { W.setHour((W.hour() + 0.5) % 24); Z.sfx('tick'); } if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') { W.setHour((W.hour() + 23.5) % 24); Z.sfx('tick'); } if (e.key === 'Escape' || e.key === 'Home') W.setHour(null); });
    const loop = () => { show(W.hour()); setTimeout(loop, drag ? 50 : 500); }; loop();
    setInterval(() => { if (drag) show(W.hour()); }, 40);
    const m = Z.moon(); $('#phaseName').textContent = m.name; $('#phaseIllum').textContent = Math.round(m.illum * 100) + '% lit'; Z.drawPhase($('#phaseCv'), m.p, 88);
  }

  /* ——— the tale (pinned, scroll-driven) ——— */
  function tale() {
    const sec = $('#tale'), chaps = $$('.chap', sec), scenesEl = $$('#taleArt .scene'), prog = $('#taleProg');
    // ring ticks + the thousand gates scene
    $('#ringTicks').innerHTML = Array.from({ length: 60 }, (_, i) => { const a = (i / 60) * Math.PI * 2; const r1 = i % 5 ? 190 : 184; return `<line x1="${200 + Math.cos(a) * r1}" y1="${200 + Math.sin(a) * r1}" x2="${200 + Math.cos(a) * 196}" y2="${200 + Math.sin(a) * 196}" stroke="rgba(212,177,106,${i % 5 ? 0.18 : 0.5})"/>`; }).join('');
    $('#senbon').innerHTML = Array.from({ length: 9 }, (_, i) => { const s = Math.pow(0.8, i), w = 260 * s, h = 230 * s, cx = 200, by = 340 - (1 - s) * 150, x0 = cx - w / 2, x1 = cx + w / 2; return `<path class="ln" style="--len:900;transition-delay:${i * 0.12}s" d="M${x0 - w * 0.08} ${by - h}Q${cx} ${by - h + h * 0.09} ${x1 + w * 0.08} ${by - h}M${x0} ${by - h * 0.82}H${x1}M${x0 + w * 0.08} ${by - h * 0.97}L${x0 + w * 0.06} ${by}M${x1 - w * 0.08} ${by - h * 0.97}L${x1 - w * 0.06} ${by}"/>`; }).join('') + '<path class="ln" d="M40 340H360"/>';
    $$('#taleArt .ln').forEach((p) => { if (!p.style.getPropertyValue('--len')) { try { p.style.setProperty('--len', Math.ceil(p.getTotalLength ? p.getTotalLength() : 1200)); } catch (e) {} } });
    prog.innerHTML = chaps.map((_, i) => `<button aria-label="Chapter ${i + 1}" data-i="${i}"></button>`).join('');
    let cur = -1;
    const set = (i) => { if (i === cur) return; cur = i; chaps.forEach((c, j) => { c.classList.toggle('on', j === i); c.classList.toggle('past', j < i); }); scenesEl.forEach((s, j) => s.classList.toggle('on', j === i)); $$('button', prog).forEach((b, j) => b.classList.toggle('on', j === i)); Z.sfx('lantern', i * 2); };
    prog.onclick = (e) => { const b = e.target.closest('button'); if (!b) return; const r = sec.getBoundingClientRect(); scrollTo({ top: scrollY + r.top + ((+b.dataset.i + 0.5) / chaps.length) * (sec.offsetHeight - innerHeight), behavior: 'smooth' }); };
    const onScroll = () => {
      const r = sec.getBoundingClientRect(), span = sec.offsetHeight - innerHeight, k = Z.clamp(-r.top / span, 0, 0.999);
      if (r.top < innerHeight && r.bottom > 0) set(Math.floor(k * chaps.length));
      W.setScroll(Z.clamp(scrollY / innerHeight, 0, 1.5));
    };
    addEventListener('scroll', onScroll, { passive: true }); onScroll(); set(0);
  }

  /* ——— the six halls mandala ——— */
  function mandala() {
    const list = HALLS.slice(1), info = $('#hallInfo');
    const text = {
      path: ['Your day as a path.', 'A timetable you can drag, stretch and repeat. Blocks become lanterns along the shore when you complete them.', ['Day and week views', 'Drag to move, pull to resize', 'Daily, weekday and weekly repeats', 'Reminders and time analytics']],
      library: ['Where the mind is refined.', 'Subjects, study books, notes and a study timer, with weekly goals that light the windows of the palace.', ['Study sessions per subject', 'Books with reading progress', 'Notes with autosave', 'Weekly goals and statistics']],
      mountain: ['Physical mastery as an ascent.', 'Routines, sets, repetitions and weight. Every workout is a step up the sacred mountain.', ['Routines and exercise logs', 'Personal records', 'Bodyweight chart', 'Weekly goal']],
      pond: ['Still water for reflection.', 'A nightly check-in for mood, wins and challenges, with habits that ripple across the week.', ['Mood and journal', 'Habit tracker with streaks', 'Wins and challenges', 'A history you can scroll back through']],
      ward: ['A barrier around your attention.', 'Focus sessions inside a sacred ward. Leave the tab and the barrier notices. Honest by design.', ['Focus timer with environments', 'Tab-leave tracking', 'Distraction log', 'Session statistics']],
      archive: ['A thousand gates, one for each promise kept.', 'Milestones raise vermilion gates in your archive, drawn from your real progress across every hall.', ['Achievements across all halls', 'Progress toward the next gate', 'Shooting stars, on occasion', 'Nothing is ever faked']]
    };
    const C = 300, R = 210;
    const nodes = list.map((h, i) => { const a = (i / list.length) * Math.PI * 2 - Math.PI / 2; return [h, C + Math.cos(a) * R, C + Math.sin(a) * R]; });
    $('#mandala').innerHTML = `<svg viewBox="0 0 600 600" role="list">
      <g class="rot"><circle class="orbit" cx="300" cy="300" r="270" stroke-dasharray="2 10"/>${Array.from({ length: 12 }, (_, i) => { const a = (i / 12) * Math.PI * 2; return `<path d="M${300 + Math.cos(a) * 262} ${300 + Math.sin(a) * 262}l5 5-5 5-5-5z" transform="rotate(${(a * 180) / Math.PI + 45} ${300 + Math.cos(a) * 262} ${300 + Math.sin(a) * 267})" fill="rgba(212,177,106,.4)"/>`; }).join('')}</g>
      <g class="rot rev"><circle class="orbit" cx="300" cy="300" r="${R}"/><circle class="orbit" cx="300" cy="300" r="150" stroke-dasharray="1 6"/></g>
      <g class="spokes">${nodes.map(([, x, y]) => `<line x1="300" y1="300" x2="${x}" y2="${y}"/>`).join('')}</g>
      <polygon points="${nodes.map(([, x, y]) => `${x},${y}`).join(' ')}" fill="none" stroke="rgba(212,177,106,.14)"/>
      <g class="core"><circle cx="300" cy="300" r="74" fill="#0b0d18" stroke="rgba(212,177,106,.5)"/><circle cx="300" cy="300" r="66" fill="none" stroke="rgba(212,177,106,.2)"/><use href="#seal" x="262" y="262" width="76" height="76"/></g>
      ${nodes.map(([h, x, y]) => `<g class="node" role="listitem" tabindex="0" data-h="${h[0]}" aria-label="${h[1]}"><circle class="halo" cx="${x}" cy="${y}" r="70"/><circle class="bg" cx="${x}" cy="${y}" r="38"/><svg class="ic" x="${x - 14}" y="${y - 22}" width="28" height="28" viewBox="0 0 24 24"><use href="#i-${h[2]}" fill="none" stroke="currentColor" stroke-width="1.3"/></svg><text class="lb" x="${x}" y="${y + 20}" text-anchor="middle">${h[1]}</text></g>`).join('')}
    </svg>`;
    info.innerHTML = list.map((h) => { const t = text[h[0]]; return `<div class="hall-card" data-h="${h[0]}"><span class="kanji">${h[3]}</span><span class="kicker"><i class="lz"></i>The ${h[1]}</span><h3 class="h2">${t[0]}</h3><p class="lede" style="font-size:1rem">${t[1]}</p><ul>${t[2].map((x) => `<li>${x}</li>`).join('')}</ul><div><a class="btn small mag" href="#/${h[0]}" data-sfx="gate"><span class="shine"></span><span>Enter the ${h[1]}</span></a></div></div>`; }).join('');
    let auto, idx = 0;
    const pick = (name, sound) => { $$('.node', $('#mandala')).forEach((n) => n.classList.toggle('on', n.dataset.h === name)); $$('.hall-card', info).forEach((c) => c.classList.toggle('on', c.dataset.h === name)); if (sound) Z.sfx('lantern', list.findIndex((h) => h[0] === name) + 2); Z.bindPointer(info); };
    $$('.node', $('#mandala')).forEach((n) => { n.addEventListener('pointerenter', () => { clearInterval(auto); pick(n.dataset.h, true); }); n.addEventListener('focus', () => pick(n.dataset.h)); n.addEventListener('click', () => (location.hash = '#/' + n.dataset.h)); n.addEventListener('keydown', (e) => { if (e.key === 'Enter') location.hash = '#/' + n.dataset.h; }); });
    pick(list[0][0]);
    auto = setInterval(() => { if (curView !== 'home') return; const r = $('#halls').getBoundingClientRect(); if (r.top > innerHeight || r.bottom < 0) return; idx = (idx + 1) % list.length; pick(list[idx][0]); }, 5200);
  }

  /* ——— lantern road demo ——— */
  function road() {
    const el = $('#lanternRoad'), n = 7; const pts = Array.from({ length: n }, (_, i) => { const k = i / (n - 1); return [70 + k * 860, 230 - Math.sin(k * Math.PI) * 60 + (i % 2 ? 8 : -4)]; });
    const lamp = (x, y, i) => `<g class="lr-lamp" data-i="${i}" tabindex="0" role="button" aria-label="Lantern ${i + 1}" transform="translate(${x} ${y}) scale(1.5)"><circle class="glow" cx="0" cy="-34" r="54" fill="url(#gFire)"/><rect class="body" x="-13" y="-2" width="26" height="6"/><rect class="body" x="-4" y="-22" width="8" height="20"/><rect class="body" x="-10" y="-25" width="20" height="3"/><rect class="body" x="-9" y="-44" width="18" height="19"/><path class="flame" d="M0 -42c4 4 5 7 5 9a5 5 0 0 1-10 0c0-2 1-5 5-9z"/><path class="body" d="M-17 -44q17-15 34 0z"/><circle class="body" cx="0" cy="-53" r="2.5"/></g>`;
    el.innerHTML = `<svg viewBox="0 0 1000 260" preserveAspectRatio="xMidYMid meet"><path d="M0 250Q500 210 1000 250" fill="none" stroke="rgba(212,177,106,.1)"/><path d="M${pts.map((p) => p.join(' ')).join('L')}" fill="none" stroke="rgba(212,177,106,.18)" stroke-dasharray="2 8"/><path id="roadLit" d="M${pts.map((p) => p.join(' ')).join('L')}" fill="none" stroke="url(#gGold)" stroke-width="1.2" stroke-dasharray="2000" stroke-dashoffset="2000" style="transition:stroke-dashoffset 1.2s cubic-bezier(.16,1,.3,1)"/>${pts.map(([x, y], i) => lamp(x, y, i)).join('')}</svg>`;
    const lit = new Set();
    const upd = () => { const c = lit.size; Z.count($('#lrCap .num'), c, { dur: 500 }); const path = $('#roadLit'); const L = path.getTotalLength(); const maxI = Math.max(-1, ...[...lit]); path.style.strokeDasharray = L; path.style.strokeDashoffset = maxI < 0 ? L : L * (1 - maxI / (n - 1)); W.setLit(Math.max(c, todayDone())); if (c === n) { Z.sfx('achieve'); Z.toast('The road is lit', 'Seven of seven. In your sanctuary, these are your real objectives.', 'flame'); W.shoot(); } };
    $$('.lr-lamp', el).forEach((g) => { const go = () => { const i = +g.dataset.i; if (lit.has(i)) { lit.delete(i); g.classList.remove('lit'); Z.sfx('undo'); } else { lit.add(i); g.classList.add('lit'); Z.audio.lantern(i); } upd(); }; g.addEventListener('click', go); g.addEventListener('keydown', (e) => e.key === 'Enter' && go()); });
  }
  function todayDone() { const o = S.objectives[Z.dkey()] || []; return o.filter((x) => x.done).length; }
  Z.syncWorld = () => {
    W.setLit(Math.min(7, todayDone()));
    const ws = Z.weekStudyMins ? Z.weekStudyMins() : 0, goal = (S.subjects.reduce((a, s) => a + (+s.goal || 0), 0) || 10) * 60; W.setWindows(0.2 + 0.8 * Math.min(1, ws / goal));
  };

  /* ——— the stone fox: setup steps you can tick, kept in this browser ——— */
  function wake() {
    const box = $('#setup'), KEY = 'zenko.wake.v1', all = $$('[data-lit]', box), names = { mind: 'mind', eyes: 'eyes', voice: 'voice', ears: 'ears', bond: 'bond' };
    let lit = []; try { lit = JSON.parse(localStorage.getItem(KEY) || '[]').filter((k) => names[k]); } catch (e) { lit = []; }
    const draw = () => {
      all.forEach((c) => { const on = lit.includes(c.dataset.lit); c.checked = on; c.closest('.rite').classList.toggle('on', on); $(`.sense[data-k="${c.dataset.lit}"]`, box).classList.toggle('on', on); });
      $('#wakeGilt').style.opacity = lit.length / all.length;
      $('#wakeCap').textContent = !lit.length ? 'Still stone. Nothing is lit yet.' : lit.length === all.length ? 'She is fully awake.' : `${lit.length} of ${all.length} lit.`;
    };
    all.forEach((c) => (c.onchange = () => {
      lit = lit.filter((k) => k !== c.dataset.lit); if (c.checked) lit.push(c.dataset.lit);
      try { localStorage.setItem(KEY, JSON.stringify(lit)); } catch (e) { /* only the ticks are lost */ }
      Z.sfx(c.checked ? (lit.length === all.length ? 'achieve' : 'chime') : 'undo'); draw();
      if (lit.length === all.length) Z.toast('The stone fox is awake', 'Every sense is lit. She is ready when you are.', 'flame');
    }));
    const rites = $$('.rite', box);
    const aim = () => rites.forEach((d) => $(`.sense[data-k="${d.dataset.k}"]`, box).classList.toggle('aimed', d.open));
    rites.forEach((d) => d.addEventListener('toggle', () => { if (d.open) rites.forEach((x) => { if (x !== d) x.open = false; }); aim(); }));
    $$('.sense', box).forEach((g) => (g.onclick = () => { const d = rites.find((x) => x.dataset.k === g.dataset.k); d.open = true; $('summary', d).focus({ preventScroll: true }); }));
    $$('[data-copy]', box).forEach((b) => (b.onclick = async () => {
      const code = b.previousElementSibling;
      try { await navigator.clipboard.writeText(b.dataset.copy); b.textContent = 'Copied'; Z.sfx('tick'); } catch (e) { getSelection().selectAllChildren(code); b.textContent = 'Press Ctrl+C'; }
      setTimeout(() => (b.textContent = 'Copy'), 2200);
    }));
    draw(); aim();
  }
  /* the browser's releases are pre-releases, so GitHub has no "latest" address for them: ask which one is newest */
  async function newestBrowser() {
    try {
      const r = await fetch('https://api.github.com/repos/AnimatedAFK/Zenko/releases?per_page=40'); if (!r.ok) return;
      const num = (t) => t.replace('browser-v', '').split('.').map(Number), newer = (a, b) => { for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0); return false; };
      let best = null;
      (await r.json()).forEach((x) => { if (x.draft || !/^browser-v[\d.]+$/.test(x.tag_name)) return; const f = x.assets.find((a) => a.name === 'ZenkoBrowser.exe'); if (f && (!best || newer(num(x.tag_name), best.v))) best = { v: num(x.tag_name), f }; });
      if (!best) return;
      $$('[data-dlb]').forEach((a) => (a.href = best.f.browser_download_url));
      $('#brInfo').textContent = `Version ${best.v.join('.')}, ${(best.f.size / 1048576).toFixed(1)} MB, for Windows 10 or 11. Free, one small file, and it keeps itself up to date.`;
    } catch (e) { /* offline or GitHub is busy: the address in the page still works */ }
  }

  /* ——— boot ——— */
  Z.applyPerf(); document.body.classList.toggle('sound-on', S.settings.sound);
  W.init(); Z.cursor(); Z.edges(); Z.bindPointer(); if (!Z.app) { dial(); tale(); mandala(); road(); wake(); newestBrowser(); } Z.syncWorld();
  if (Z.ios && $('#iosHow')) { $('#iosHow').open = true; $$('#phone [data-apk],#apkInfo').forEach((x) => (x.style.display = 'none')); } Z.onChange(Z.syncWorld);
  addEventListener('resize', () => placeInd(curView === 'sanct' ? '#/' + curHall : null));
  intro();
  // notifications for timetable blocks while open
  setInterval(() => { if (!S.settings.notify || !Z.canNotify() || !Z.blocksOn) return; const now = new Date(), m = now.getHours() * 60 + now.getMinutes(); Z.blocksOn(now).forEach((b) => { const key = Z.dkey() + b.id; if (b.start - m === 5 && !sessionStorage.getItem(key)) { sessionStorage.setItem(key, 1); Z.notify('Zenko · ' + b.title, `Begins at ${Z.hm(b.start)}.`); Z.sfx('bell'); } }); }, 20000);
})();
