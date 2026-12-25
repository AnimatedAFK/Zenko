/* ZENKO audio: every sound is synthesised here. Generative score in six scenes + ambient beds + UI library. */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S;
  let ctx, master, comp, musicBus, sfxBus, ambBus, verb, verbIn, started = false, sched, ambNodes = [], appTrack, appSrc;
  const scenes = {}; let cur = null, curName = '', bar = 0, nextT = 0;
  const A = (Z.audio = { ready: () => started });

  /* ——— graph ——— */
  function impulse(sec, decay) {
    const sr = ctx.sampleRate, n = sr * sec, b = ctx.createBuffer(2, n, sr);
    for (let ch = 0; ch < 2; ch++) { const d = b.getChannelData(ch); let lp = 0; for (let i = 0; i < n; i++) { const t = i / n; lp += (Math.random() * 2 - 1 - lp) * (0.9 - 0.75 * t); d[i] = lp * Math.pow(1 - t, decay); } }
    return b;
  }
  function init() {
    if (ctx) return;
    const AC = window.AudioContext || window.webkitAudioContext; if (!AC) return;
    ctx = new AC();
    master = ctx.createGain(); master.gain.value = 0;
    comp = ctx.createDynamicsCompressor(); comp.threshold.value = -14; comp.ratio.value = 3; comp.attack.value = 0.01; comp.release.value = 0.4;
    master.connect(comp).connect(ctx.destination);
    verb = ctx.createConvolver(); verb.buffer = impulse(4.6, 2.6); verbIn = ctx.createGain(); verbIn.gain.value = 1; const vOut = ctx.createGain(); vOut.gain.value = 0.55;
    verbIn.connect(verb).connect(vOut).connect(master);
    musicBus = ctx.createGain(); sfxBus = ctx.createGain(); ambBus = ctx.createGain();
    [musicBus, sfxBus, ambBus].forEach((b) => b.connect(master));
    A.setVolumes();
  }
  A.setVolumes = () => { if (!ctx) return; const t = ctx.currentTime; musicBus.gain.setTargetAtTime(S.settings.music * 0.9, t, 0.2); sfxBus.gain.setTargetAtTime(S.settings.sfx * 0.8, t, 0.1); ambBus.gain.setTargetAtTime(S.settings.music * 0.6, t, 0.3); if (appTrack) appTrack.volume = 1; };

  /* a phone in your pocket is quiet */
  document.addEventListener('visibilitychange', () => { if (!Z.mobile || !ctx) return; if (document.hidden) { ctx.suspend(); appTrack && appTrack.pause(); } else if (S.settings.sound) { ctx.resume(); if (appTrack && curName === 'app') appTrack.play().catch(() => {}); } });

  /* start must be called from a user gesture */
  A.start = () => {
    init(); if (!ctx) return;
    ctx.resume(); started = true;
    master.gain.cancelScheduledValues(ctx.currentTime); master.gain.setTargetAtTime(S.settings.sound ? 1 : 0, ctx.currentTime, 0.4);
    if (!sched) { nextT = ctx.currentTime + 0.1; sched = setInterval(tick, 90); }
    A.setAmbient(S.settings.ambient);
  };
  A.setOn = (on) => {
    S.settings.sound = on; Z.save(true);
    if (on) A.start(); else if (ctx) master.gain.setTargetAtTime(0, ctx.currentTime, 0.25);
    if (appTrack) on && curName === 'app' ? appTrack.play().catch(() => {}) : appTrack.pause();
    document.body.classList.toggle('sound-on', on);
  };

  /* ——— helpers ——— */
  const mtof = (m) => 440 * Math.pow(2, (m - 69) / 12);
  const env = (g, t, a, peak, d, sus, r, end) => { g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(peak, t + a); g.gain.setTargetAtTime(sus, t + a, d); g.gain.setTargetAtTime(0.0001, end, r); };
  const out = (node, bus, wet = 0.3, pan = 0) => { let n = node; if (pan && ctx.createStereoPanner) { const p = ctx.createStereoPanner(); p.pan.value = pan; n.connect(p); n = p; } n.connect(bus); if (wet) { const w = ctx.createGain(); w.gain.value = wet; n.connect(w).connect(verbIn); } };
  let noiseBuf;
  const noise = () => { if (!noiseBuf) { noiseBuf = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate); const d = noiseBuf.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; } const s = ctx.createBufferSource(); s.buffer = noiseBuf; s.loop = true; return s; };

  /* ——— instruments ——— */
  // koto: Karplus–Strong rendered once per pitch
  const ksCache = new Map();
  function ksBuf(f, sec = 3.2, bright = 0.5) {
    const key = Math.round(f * 10) + ':' + bright; if (ksCache.has(key)) return ksCache.get(key);
    const sr = ctx.sampleRate, n = Math.floor(sr * sec), L = Math.max(2, Math.round(sr / f)), b = ctx.createBuffer(1, n, sr), d = b.getChannelData(0), line = new Float32Array(L);
    let prev = 0; for (let i = 0; i < L; i++) { const r = Math.random() * 2 - 1; prev = prev + (r - prev) * bright; line[i] = prev; }
    const decay = 0.9965 - Math.min(0.006, f / 200000);
    for (let i = 0, k = 0; i < n; i++) { const a = line[k], nb = line[(k + 1) % L]; d[i] = a; line[k] = decay * 0.5 * (a + nb); k = (k + 1) % L; }
    ksCache.set(key, b); return b;
  }
  function koto(m, t, vel = 0.5, bus = musicBus, pan = 0, bend = 0) {
    const s = ctx.createBufferSource(); s.buffer = ksBuf(mtof(m), 3.2, 0.45 + vel * 0.3);
    if (bend) { s.playbackRate.setValueAtTime(1, t + 0.18); s.playbackRate.linearRampToValueAtTime(Math.pow(2, bend / 12), t + 0.42); }
    const g = ctx.createGain(); g.gain.value = vel * 0.9; const lp = ctx.createBiquadFilter(); lp.frequency.value = 2400 + vel * 3000;
    s.connect(lp).connect(g); out(g, bus, 0.35, pan); s.start(t); s.stop(t + 3.2);
  }
  // shakuhachi: breathy sine with meri bend, delayed vibrato and breath chiff
  function flute(m, t, dur, vel = 0.5, bus = musicBus, pan = 0) {
    const f = mtof(m), end = t + dur;
    const o = ctx.createOscillator(); o.type = 'sine'; o.frequency.setValueAtTime(f * 0.972, t); o.frequency.exponentialRampToValueAtTime(f, t + 0.18);
    const o2 = ctx.createOscillator(); o2.type = 'triangle'; o2.frequency.setValueAtTime(f * 2 * 0.972, t); o2.frequency.exponentialRampToValueAtTime(f * 2, t + 0.18);
    const vib = ctx.createOscillator(); vib.frequency.value = 4.8 + Math.random(); const vd = ctx.createGain(); vd.gain.setValueAtTime(0, t); vd.gain.linearRampToValueAtTime(f * 0.012, t + Math.min(dur * 0.6, 1.6));
    vib.connect(vd); vd.connect(o.frequency); vd.connect(o2.frequency);
    const g2 = ctx.createGain(); g2.gain.value = 0.12; o2.connect(g2);
    const n = noise(); const bp = ctx.createBiquadFilter(); bp.type = 'bandpass'; bp.frequency.value = f * 1.5; bp.Q.value = 2.2; const ng = ctx.createGain();
    ng.gain.setValueAtTime(0.0001, t); ng.gain.linearRampToValueAtTime(0.5 * vel, t + 0.05); ng.gain.setTargetAtTime(0.09 * vel, t + 0.06, 0.12); ng.gain.setTargetAtTime(0.0001, end, 0.15);
    n.connect(bp).connect(ng);
    const lp = ctx.createBiquadFilter(); lp.frequency.value = f * 5; const g = ctx.createGain();
    env(g, t, 0.22, vel * 0.42, 0.6, vel * 0.32, 0.22, end);
    o.connect(lp); g2.connect(lp); lp.connect(g); ng.connect(g);
    out(g, bus, 0.55, pan);
    [o, o2, vib, n].forEach((x) => { x.start(t); x.stop(end + 1.2); });
  }
  // temple bell: inharmonic partials, long decay, slow beating
  function bell(m, t, vel = 0.5, bus = musicBus, len = 7, pan = 0) {
    const f = mtof(m); const ratios = [0.5, 1, 1.183, 1.506, 2, 2.514, 2.662, 3.011, 4.166]; const amps = [0.5, 1, 0.55, 0.4, 0.45, 0.25, 0.2, 0.15, 0.08];
    const g = ctx.createGain(); g.gain.value = vel * 0.14; out(g, bus, 0.6, pan);
    ratios.forEach((r, i) => { const o = ctx.createOscillator(); o.frequency.value = f * r * (1 + (i % 2 ? 0.0015 : -0.001)); const e = ctx.createGain(); const L = len / (1 + i * 0.45); e.gain.setValueAtTime(0.0001, t); e.gain.linearRampToValueAtTime(amps[i], t + 0.004); e.gain.exponentialRampToValueAtTime(0.0001, t + L); o.connect(e).connect(g); o.start(t); o.stop(t + L + 0.1); });
  }
  // suzu: cluster of tiny bright bells
  function suzu(t, vel = 0.4, bus = sfxBus, count = 5) {
    for (let k = 0; k < count; k++) { const tt = t + k * 0.045 + Math.random() * 0.03; const f = 3200 + Math.random() * 1800; [1, 2.76, 5.4].forEach((r, i) => { const o = ctx.createOscillator(); o.frequency.value = f * r; const e = ctx.createGain(); e.gain.setValueAtTime(0.0001, tt); e.gain.linearRampToValueAtTime(vel * 0.05 / (i + 1), tt + 0.002); e.gain.exponentialRampToValueAtTime(0.0001, tt + 0.5 / (i + 1)); o.connect(e); out(e, bus, 0.5, Math.random() * 0.6 - 0.3); o.start(tt); o.stop(tt + 0.6); }); }
  }
  // string pad: detuned saws through a breathing low-pass
  function pad(ms, t, dur, vel = 0.3, bus = musicBus, bright = 900) {
    const g = ctx.createGain(); env(g, t, Math.min(3, dur * 0.4), vel * 0.08, 1, vel * 0.065, 1.2, t + dur);
    const lp = ctx.createBiquadFilter(); lp.frequency.value = bright; lp.Q.value = 0.4;
    const lfo = ctx.createOscillator(); lfo.frequency.value = 0.07 + Math.random() * 0.05; const ld = ctx.createGain(); ld.gain.value = bright * 0.35; lfo.connect(ld).connect(lp.frequency);
    lp.connect(g); out(g, bus, 0.5);
    ms.forEach((m) => [-7, 0, 6].forEach((c) => { const o = ctx.createOscillator(); o.type = 'sawtooth'; o.frequency.value = mtof(m); o.detune.value = c + Math.random() * 3; o.connect(lp); o.start(t); o.stop(t + dur + 5); }));
    lfo.start(t); lfo.stop(t + dur + 5);
  }
  function drone(m, t, dur, vel = 0.3, bus = musicBus) {
    const g = ctx.createGain(); env(g, t, 4, vel * 0.12, 2, vel * 0.1, 2, t + dur); out(g, bus, 0.4);
    [[m, 'sine', 1], [m + 7, 'sine', 0.35], [m + 12, 'triangle', 0.12]].forEach(([n, ty, a]) => { const o = ctx.createOscillator(); o.type = ty; o.frequency.value = mtof(n); const e = ctx.createGain(); e.gain.value = a; o.connect(e).connect(g); o.start(t); o.stop(t + dur + 8); });
  }
  function taiko(t, vel = 0.6, bus = musicBus, pitch = 1) {
    const o = ctx.createOscillator(); o.frequency.setValueAtTime(130 * pitch, t); o.frequency.exponentialRampToValueAtTime(48 * pitch, t + 0.25);
    const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vel * 0.9, t + 0.005); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.9);
    const n = noise(); const bp = ctx.createBiquadFilter(); bp.type = 'lowpass'; bp.frequency.value = 900; const ng = ctx.createGain(); ng.gain.setValueAtTime(vel * 0.35, t); ng.gain.exponentialRampToValueAtTime(0.0001, t + 0.12);
    o.connect(g); n.connect(bp).connect(ng).connect(g); out(g, bus, 0.25); o.start(t); o.stop(t + 1); n.start(t); n.stop(t + 0.2);
  }
  function woodclick(t, f = 1100, vel = 0.4, bus = sfxBus) {
    const o = ctx.createOscillator(); o.type = 'triangle'; o.frequency.setValueAtTime(f, t); o.frequency.exponentialRampToValueAtTime(f * 0.7, t + 0.05);
    const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vel * 0.3, t + 0.002); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.07);
    const n = noise(); const bp = ctx.createBiquadFilter(); bp.type = 'bandpass'; bp.frequency.value = f * 2.4; bp.Q.value = 3; const ng = ctx.createGain(); ng.gain.setValueAtTime(vel * 0.2, t); ng.gain.exponentialRampToValueAtTime(0.0001, t + 0.03);
    o.connect(g); n.connect(bp).connect(ng).connect(g); out(g, bus, 0.12); o.start(t); o.stop(t + 0.1); n.start(t); n.stop(t + 0.05);
  }
  function swish(t, up = true, vel = 0.3, len = 0.35, bus = sfxBus) {
    const n = noise(); const bp = ctx.createBiquadFilter(); bp.type = 'bandpass'; bp.Q.value = 1.4;
    bp.frequency.setValueAtTime(up ? 500 : 3200, t); bp.frequency.exponentialRampToValueAtTime(up ? 3200 : 500, t + len);
    const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vel * 0.35, t + len * 0.4); g.gain.exponentialRampToValueAtTime(0.0001, t + len);
    n.connect(bp).connect(g); out(g, bus, 0.2); n.start(t); n.stop(t + len + 0.05);
  }

  /* ——— UI sound library ——— */
  const YO = [0, 2, 5, 7, 9]; // yo scale degrees
  const lastAt = {};
  const lib = {
    tap: (t) => woodclick(t, 1250, 0.35),
    tick: (t) => woodclick(t, 2200, 0.22),
    hover: (t) => { const o = ctx.createOscillator(); o.frequency.value = 2600 + Math.random() * 200; const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(0.012, t + 0.01); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.25); o.connect(g); out(g, sfxBus, 0.6); o.start(t); o.stop(t + 0.3); },
    open: (t) => { swish(t, true, 0.28, 0.32); koto(74, t + 0.08, 0.18, sfxBus, 0.2); },
    close: (t) => swish(t, false, 0.22, 0.26),
    soft: (t) => koto(81, t, 0.22, sfxBus),
    chime: (t) => { koto(79, t, 0.25, sfxBus, -0.2); koto(86, t + 0.09, 0.22, sfxBus, 0.2); suzu(t + 0.05, 0.25, sfxBus, 3); },
    bell: (t) => bell(72, t, 0.6, sfxBus, 4),
    gong: (t) => { bell(55, t, 0.9, sfxBus, 9); swish(t, true, 0.12, 1.2); },
    gate: (t) => { swish(t, true, 0.35, 0.6); bell(60, t + 0.25, 0.7, sfxBus, 6); suzu(t + 0.3, 0.3, sfxBus, 6); },
    done: (t) => { koto(74, t, 0.45, sfxBus, -0.15); koto(81, t + 0.11, 0.42, sfxBus, 0.15); },
    undo: (t) => { koto(76, t, 0.3, sfxBus); koto(69, t + 0.1, 0.28, sfxBus); },
    drop: (t) => { woodclick(t, 700, 0.5); woodclick(t + 0.05, 950, 0.25); },
    warn: (t) => { koto(63, t, 0.45, sfxBus); koto(58, t + 0.16, 0.42, sfxBus); },
    crack: (t) => { taiko(t, 0.6, sfxBus, 1.3); swish(t, false, 0.4, 0.5); },
    lantern: (t, i = 0) => { const deg = YO[i % 5] + 12 * Math.floor(i / 5); koto(62 + deg, t, 0.5, sfxBus, (i / 6 - 0.5) * 0.8); suzu(t + 0.02, 0.12, sfxBus, 2); },
    achieve: (t) => { [62, 67, 69, 74, 79, 81, 86].forEach((m, i) => koto(m, t + i * 0.085, 0.42, sfxBus, (i / 6 - 0.5) * 0.9)); bell(62, t + 0.55, 0.7, sfxBus, 8); pad([62, 69, 74, 78], t + 0.3, 3, 0.9, sfxBus, 1600); suzu(t + 0.6, 0.35, sfxBus, 8); },
    start: (t) => { bell(57, t, 0.8, sfxBus, 7); flute(69, t + 0.4, 1.6, 0.35, sfxBus); },
    end: (t) => { bell(62, t, 0.8, sfxBus, 8); koto(74, t + 0.3, 0.4, sfxBus); koto(81, t + 0.5, 0.35, sfxBus); koto(86, t + 0.7, 0.3, sfxBus); }
  };
  Z.sfx = (name, arg) => {
    if (!started || !S.settings.sound || !ctx || !lib[name]) return;
    const now = performance.now(); if (lastAt[name] && now - lastAt[name] < (name === 'hover' ? 90 : 40)) return; lastAt[name] = now;
    lib[name](ctx.currentTime + 0.01, arg);
  };

  /* ——— generative score ———
     Each scene writes one bar at a time. A slow random walk ("tide") shapes density so the music breathes and never loops. */
  const IN = [0, 1, 5, 7, 8]; // miyako-bushi (in scale)
  const pick = (a) => a[Math.floor(Math.random() * a.length)];
  const deg = (root, scale, d) => root + scale[((d % scale.length) + scale.length) % scale.length] + 12 * Math.floor(d / scale.length);
  let tide = 0.5, motif = null;
  function phrase(root, scale, t, beat, bus, lo = 7, hi = 12, vel = 0.5) {
    // a motif is kept and varied, like a player returning to an idea
    if (!motif || Math.random() < 0.3) { let d = lo + Math.floor(Math.random() * (hi - lo)); motif = []; const n = 2 + Math.floor(Math.random() * 3); for (let i = 0; i < n; i++) { motif.push([d, pick([1, 1.5, 2, 3])]); d += pick([-2, -1, -1, 1, 1, 2]); d = Z.clamp(d, lo, hi); } }
    let tt = t + beat * pick([0, 0.5, 1]);
    motif.forEach(([d, len], i) => { const dd = Math.random() < 0.25 && i ? d + pick([-1, 1]) : d; flute(deg(root, scale, dd), tt, beat * len * 0.98, vel * (0.8 + Math.random() * 0.3), bus, -0.15); tt += beat * len; });
  }
  scenes.sanctuary = { bpm: 58, label: 'Sanctuary', note: 'Shakuhachi, koto and strings in the miyako-bushi scale', bar(i, t, b, bus) {
    const root = 50, chords = [[0, 7, 12, 15], [-4, 3, 8, 12], [-7, 0, 5, 8], [-2, 5, 10, 13]];
    if (i % 4 === 0) { pad(chords[(i / 4) % 4].map((c) => root + c + 12), t, b * 16 + 1, 0.55 + tide * 0.3, bus); drone(root - 12, t, b * 16, 0.6, bus); }
    for (let k = 0; k < 4; k++) if (Math.random() < 0.18 + tide * 0.3) koto(deg(root, IN, pick([5, 6, 7, 8, 9, 10])), t + b * k + (Math.random() < 0.3 ? b / 2 : 0), 0.22 + Math.random() * 0.2, bus, Math.random() * 0.8 - 0.4, Math.random() < 0.1 ? 1 : 0);
    if (i % 2 === 1 && Math.random() < 0.35 + tide * 0.4) phrase(root, IN, t, b, bus, 8, 13, 0.5);
    if (i % 8 === 6) bell(root + 12, t + b * 2, 0.4, bus, 9, 0.3);
  } };
  scenes.study = { bpm: 52, label: 'Library', note: 'Quiet koto patterns that stay out of your way', bar(i, t, b, bus) {
    const root = 52, sc = YO, prog = [[0, 7, 12, 16], [-3, 4, 9, 12], [-5, 2, 7, 11], [-7, 0, 5, 9]];
    if (i % 4 === 0) pad(prog[(i / 4) % 4].map((c) => root + c + 12), t, b * 16 + 1, 0.42, bus, 700);
    const base = [0, 2, 4, 3, 5, 4, 2, 1]; const off = (i % 4) * 1;
    for (let k = 0; k < 8; k++) if (Math.random() < 0.55 + tide * 0.25) koto(deg(root, sc, base[k] + off + 5), t + k * b / 2, 0.16 + (k % 4 === 0 ? 0.08 : 0), bus, (k / 7 - 0.5) * 0.7);
    if (i % 8 === 7 && Math.random() < 0.5) phrase(root, sc, t, b, bus, 9, 12, 0.32);
  } };
  scenes.focus = { bpm: 48, label: 'Ward', note: 'A held drone and a bell that marks the minutes', bar(i, t, b, bus) {
    const root = 45;
    if (i % 4 === 0) { drone(root, t, b * 16 + 2, 0.8, bus); pad([root + 12, root + 19, root + 24], t, b * 16 + 1, 0.35, bus, 520); }
    if (i % 4 === 2) bell(root + 24, t + b, 0.32, bus, 10, Math.random() * 0.6 - 0.3);
    if (Math.random() < 0.15) koto(deg(root, IN, pick([10, 11, 12, 14])), t + b * pick([0, 1, 2, 3]), 0.12, bus, Math.random() - 0.5);
  } };
  scenes.gym = { bpm: 84, label: 'Mountain', note: 'Taiko, low strings and calling flute', bar(i, t, b, bus) {
    const root = 45, chords = [[0, 7, 12], [-2, 5, 10], [-4, 3, 8], [-5, 2, 7]];
    if (i % 2 === 0) pad(chords[(i / 2) % 4].map((c) => root + c), t, b * 8 + 0.5, 0.75, bus, 1200);
    taiko(t, 0.55, bus); taiko(t + b * 2, 0.4, bus); if (i % 2) { taiko(t + b * 3, 0.3, bus, 1.2); taiko(t + b * 3.5, 0.35, bus, 1.2); }
    for (let k = 0; k < 8; k++) if (k % 2 === 0 || Math.random() < 0.3) koto(deg(root, IN, [0, 3, 2, 3, 1, 3, 2, 4][k] + 5), t + k * b / 2, 0.2, bus, -0.3);
    if (i % 4 === 3) phrase(root, IN, t, b, bus, 9, 13, 0.55);
  } };
  scenes.pond = { bpm: 50, label: 'Pond', note: 'Water-clear koto harmonics and wind chimes', bar(i, t, b, bus) {
    const root = 53, sc = YO;
    if (i % 4 === 0) pad([root + 12, root + 19, root + 24, root + 28], t, b * 16 + 1, 0.4, bus, 650);
    for (let k = 0; k < 4; k++) if (Math.random() < 0.4 + tide * 0.2) { const d = pick([8, 9, 10, 11, 12, 13]); koto(deg(root, sc, d), t + b * k + Math.random() * 0.12, 0.2, bus, Math.random() * 1.2 - 0.6); if (Math.random() < 0.4) koto(deg(root, sc, d + 5), t + b * k + 0.18, 0.1, bus); }
    if (Math.random() < 0.18) suzu(t + b * 2, 0.18, bus, 4);
    if (i % 6 === 5) phrase(root, sc, t, b, bus, 7, 11, 0.36);
  } };
  scenes.archive = { bpm: 46, label: 'Archive', note: 'High strings, bells and starlight', bar(i, t, b, bus) {
    const root = 50;
    if (i % 4 === 0) { pad([root + 24, root + 31, root + 36, root + 39], t, b * 16 + 1, 0.4, bus, 2200); drone(root - 12, t, b * 16, 0.45, bus); }
    for (let k = 0; k < 4; k++) if (Math.random() < 0.35) koto(deg(root, IN, pick([12, 13, 14, 15, 16])), t + b * k, 0.14, bus, Math.random() - 0.5);
    if (i % 4 === 1) bell(root + 24, t + b * 1.5, 0.28, bus, 9, 0.4);
  } };
  A.scenes = scenes;

  function sceneBus(name) {
    const s = scenes[name]; if (!s.bus) { s.bus = ctx.createGain(); s.bus.gain.value = 0; s.bus.connect(musicBus); }
    return s.bus;
  }
  A.scene = (name) => {
    let want = S.settings.track === 'auto' ? name : S.settings.track;
    if (want === curName) return; const was = curName; curName = want;
    if (!ctx) return;
    const t = ctx.currentTime;
    if (was && scenes[was]) scenes[was].bus.gain.setTargetAtTime(0, t, 1.2);
    if (was === 'app' && appTrack) { const a = appTrack; Z.tween(1500, (k) => (a.volume = 1 - k)).then(() => a.pause()); }
    if (want === 'app') { playApp(); cur = null; return; }
    if (want === 'none') { cur = null; return; }
    cur = scenes[want]; if (!cur) return; sceneBus(want).gain.setTargetAtTime(1, t + 0.3, 1.4); bar = 0; nextT = Math.max(nextT, t + 0.15);
  };
  A.current = () => curName;
  function playApp() {
    if (!appTrack) { appTrack = new Audio('audio/zenko_bgm.mp3'); appTrack.loop = true; appTrack.crossOrigin = 'anonymous'; try { appSrc = ctx.createMediaElementSource(appTrack); appSrc.connect(musicBus); } catch (e) {} }
    appTrack.volume = 1; if (S.settings.sound) appTrack.play().catch(() => {});
  }
  function tick() {
    if (!ctx || !cur || !S.settings.sound) { if (ctx) nextT = ctx.currentTime + 0.1; return; }
    tide = Z.clamp(tide + (Math.random() - 0.5) * 0.06, 0.1, 0.95);
    while (nextT < ctx.currentTime + 0.5) {
      const b = 60 / cur.bpm; try { cur.bar(bar, nextT, b, cur.bus); } catch (e) { console.warn(e); }
      nextT += b * 4; bar++;
    }
  }

  /* ——— ambient beds ——— */
  A.ambients = { none: 'Silence', wind: 'Mountain wind', stream: 'Shrine stream', rain: 'Night rain', insects: 'Autumn insects', temple: 'Distant temple' };
  A.setAmbient = (kind) => {
    S.settings.ambient = kind; Z.save(true);
    if (!ctx) return; const t = ctx.currentTime;
    ambNodes.forEach((n) => { try { n.g.gain.setTargetAtTime(0, t, 0.8); setTimeout(() => n.stop(), 4000); } catch (e) {} }); ambNodes = [];
    if (kind === 'none') return;
    const g = ctx.createGain(); g.gain.value = 0; g.gain.setTargetAtTime(1, t, 1.5); g.connect(ambBus);
    const srcs = []; const add = (n) => { srcs.push(n); return n; };
    const bed = (type, f, q, vol, modRate, modDepth) => { const n = add(noise()); const fl = ctx.createBiquadFilter(); fl.type = type; fl.frequency.value = f; fl.Q.value = q; const v = ctx.createGain(); v.gain.value = vol; n.connect(fl).connect(v).connect(g); if (modRate) { const l = add(ctx.createOscillator()); l.frequency.value = modRate; const ld = ctx.createGain(); ld.gain.value = modDepth; l.connect(ld).connect(fl.frequency); const l2 = add(ctx.createOscillator()); l2.frequency.value = modRate * 0.63; const ld2 = ctx.createGain(); ld2.gain.value = vol * 0.6; l2.connect(ld2).connect(v.gain); } };
    if (kind === 'wind' || kind === 'temple') { bed('bandpass', 420, 0.8, 0.22, 0.05, 260); bed('bandpass', 1100, 2, 0.05, 0.08, 500); }
    if (kind === 'stream') { bed('bandpass', 900, 0.6, 0.12, 3.1, 300); bed('bandpass', 2400, 1.4, 0.06, 5.3, 900); bed('highpass', 5000, 0.5, 0.015, 0, 0); }
    if (kind === 'rain') { bed('highpass', 1800, 0.4, 0.08, 0, 0); bed('lowpass', 600, 0.3, 0.12, 0.1, 100); }
    if (kind === 'insects') { bed('bandpass', 380, 0.6, 0.05, 0.04, 100); const o = add(ctx.createOscillator()); o.frequency.value = 4600; const am = ctx.createGain(); am.gain.value = 0; const l = add(ctx.createOscillator()); l.type = 'square'; l.frequency.value = 18; const ld = ctx.createGain(); ld.gain.value = 0.006; const l2 = add(ctx.createOscillator()); l2.frequency.value = 0.4; const l2d = ctx.createGain(); l2d.gain.value = 0.006; l.connect(ld).connect(am.gain); l2.connect(l2d).connect(am.gain); o.connect(am).connect(g); }
    srcs.forEach((s) => s.start());
    const handle = { g, stop: () => srcs.forEach((s) => { try { s.stop(); } catch (e) {} }) };
    if (kind === 'temple') { const iv = setInterval(() => { if (S.settings.sound && ctx) bell(43 + pick([0, 5, 7]), ctx.currentTime + 0.1, 0.35, ambBus, 12, Math.random() - 0.5); }, 19000); const st = handle.stop; handle.stop = () => { clearInterval(iv); st(); }; }
    if (kind === 'rain') { const iv = setInterval(() => { if (S.settings.sound && ctx) for (let k = 0; k < 3; k++) woodclick(ctx.currentTime + Math.random() * 0.4, 2500 + Math.random() * 3000, 0.05, ambBus); }, 300); const st = handle.stop; handle.stop = () => { clearInterval(iv); st(); }; }
    ambNodes.push(handle);
  };
  A.preview = (name) => { if (!started) A.start(); Z.sfx(name); };
  A.lantern = (i) => Z.sfx('lantern', i);
})();
