/* ZENKO world: a moonlit celestial realm in layers.
   Sky: WebGL fragment shader (stars, moon with real phase, lit clouds, time of day).
   Land: procedurally painted silhouette layers (2D canvas), pre-rendered once per size, composited with parallax every frame.
   FX: petals, gold dust, foxfire, waterfalls, glitter, ripples, shooting stars. The world reads the sanctuary's real data. */
(function () {
  'use strict';
  const Z = window.Z, S = Z.S;
  const W0 = 1920, H0 = 1080, HZ = 770; // scene units, horizon
  const skyCv = Z.$('#sky'), cv = Z.$('#world'), fxCv = Z.$('#fx');
  const c = cv.getContext('2d'), fx = fxCv.getContext('2d');
  let vw = 0, vh = 0, dpr = 1, sc = 1, ox = 0, oy = 0; // scene->screen: x*sc+ox
  const layers = {}; let mx = 0, my = 0, pmx = 0, pmy = 0, t0 = performance.now(), last = t0, hourOverride = null;
  const cam = { x: 0, y: 0, z: 0, dim: 0 }, camT = { x: 0, y: 0, z: 0, dim: 0 };
  const state = { lit: 0, windows: 0.35, bloom: 0.5, hall: 'home', focus: false, scrollK: 0 };
  const W = (Z.world = { state, cam, camT });

  /* ——— seeded random so the world is the same every visit ——— */
  let seed = 7; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const rs = (s) => { seed = s; };

  /* ——— palette by hour ——— */
  const KEYS = [
    // hour, horizon, zenith, fog, light(moon/sun tint), glow strength (lanterns), star amount
    [0, [26, 33, 72], [5, 6, 13], [34, 42, 82], [236, 231, 218], 1, 1],
    [4.5, [40, 44, 86], [8, 10, 24], [46, 52, 92], [236, 231, 218], 1, 0.9],
    [6, [196, 128, 108], [30, 38, 82], [120, 96, 110], [255, 214, 170], 0.55, 0.25],
    [8, [176, 160, 140], [36, 48, 92], [112, 112, 132], [255, 236, 200], 0.2, 0.05],
    [15.5, [186, 168, 140], [34, 46, 90], [118, 114, 130], [255, 236, 200], 0.2, 0.05],
    [18, [190, 98, 66], [26, 30, 70], [110, 72, 80], [255, 190, 140], 0.6, 0.3],
    [19.5, [62, 44, 84], [10, 12, 30], [52, 46, 86], [236, 231, 218], 0.9, 0.75],
    [24, [26, 33, 72], [5, 6, 13], [34, 42, 82], [236, 231, 218], 1, 1]
  ];
  function pal(h) {
    let i = 0; while (i < KEYS.length - 2 && KEYS[i + 1][0] <= h) i++;
    const a = KEYS[i], b = KEYS[i + 1], k = (h - a[0]) / (b[0] - a[0]);
    const mix = (x, y) => x.map((v, j) => v + (y[j] - v) * k);
    return { hz: mix(a[1], b[1]), zen: mix(a[2], b[2]), fog: mix(a[3], b[3]), light: mix(a[4], b[4]), glow: a[5] + (b[5] - a[5]) * k, stars: a[6] + (b[6] - a[6]) * k };
  }
  const hourNow = () => { if (hourOverride != null) return hourOverride; const d = new Date(); return d.getHours() + d.getMinutes() / 60; };
  W.hour = hourNow;
  W.setHour = (h) => { hourOverride = h; };
  const rgba = (a, al) => `rgba(${a[0] | 0},${a[1] | 0},${a[2] | 0},${al})`;
  W.hourName = (h) => h < 4.5 ? 'Ushimitsu · deep night' : h < 6 ? 'Akatsuki · before dawn' : h < 8 ? 'Asa · morning light' : h < 11 ? 'Hiru-mae · forenoon' : h < 15.5 ? 'Hiru · high day' : h < 18 ? 'Yūgata · evening' : h < 19.5 ? 'Tasogare · dusk' : 'Yoru · night';

  /* ——— WebGL sky ——— */
  let gl, prog, uni = {}, skyScale = 0.5;
  const FS = `precision mediump float;
uniform vec2 R;uniform float T;uniform vec3 HZ;uniform vec3 ZEN;uniform vec3 LT;uniform vec2 MOON;uniform float MR;uniform float PH;uniform float ST;uniform float DAY;uniform vec2 CAM;uniform float DIM;uniform float HY;
float h21(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n2(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float v=0.,a=.5;mat2 m=mat2(1.6,1.2,-1.2,1.6);for(int i=0;i<5;i++){v+=a*n2(p);p=m*p;a*=.5;}return v;}
void main(){vec2 fc=gl_FragCoord.xy;vec2 uv=fc/R;float asp=R.x/R.y;vec2 p=vec2(uv.x*asp,uv.y);
 float hy=HY; float yy=clamp((uv.y-hy)/(1.-hy),0.,1.);
 vec3 col=mix(HZ,ZEN,pow(yy,.62));
 // milky band
 vec2 q=p+CAM*.04; float band=exp(-pow((q.y-.25-q.x*.35)*3.2,2.));float mw=fbm(q*3.+vec2(T*.002,0.));
 col+=vec3(.16,.16,.26)*band*mw*ST*.55+vec3(.25,.2,.1)*band*pow(mw,3.)*ST*.4;
 // stars
 vec2 sp=(q+vec2(0.,T*.0015))*vec2(260.,260.);vec2 si=floor(sp);float sh=h21(si);vec2 sf=fract(sp)-.5;
 float star=step(.988-band*.01,sh)*smoothstep(.09,0.,length(sf+vec2(h21(si+3.)-.5,h21(si+7.)-.5)*.6));
 float tw=.55+.45*sin(T*(1.+sh*3.)+sh*40.);col+=vec3(1.,.95,.86)*star*tw*ST*smoothstep(0.,.25,yy)*(1.-DIM*.4);
 vec2 sp2=q*vec2(90.);vec2 si2=floor(sp2);float sh2=h21(si2+11.);float st2=step(.996,sh2)*smoothstep(.12,0.,length(fract(sp2)-.5));col+=vec3(1.,.9,.75)*st2*(.7+.3*sin(T*2.+sh2*9.))*ST*smoothstep(0.,.3,yy);
 // moon or sun
 vec2 m=vec2(MOON.x*asp,MOON.y);vec2 d=p-m;float r=length(d);
 float halo=exp(-r*7.)*.32+exp(-r*2.2)*.12;col+=LT/255.*halo*(DAY>.5?1.4:1.)*(1.-DIM*.5);
 if(r<MR){vec2 dn=d/MR;float z=sqrt(max(0.,1.-dot(dn,dn)));float maria=fbm(dn*3.2+4.)*.55+fbm(dn*9.)*.25;
  vec3 mc=mix(vec3(1.,.98,.92),vec3(.74,.72,.68),smoothstep(.45,.8,maria));mc*=.55+.45*z;
  float ph=PH; float k=cos(6.2831*ph); float lit; float side=(ph<.5)?dn.x:-dn.x;
  float term=k*sqrt(max(0.,1.-dn.y*dn.y)); lit=smoothstep(-.04,.04,side-term*(ph<.5?1.:1.));
  if(DAY>.5){mc=vec3(1.,.93,.78);lit=1.;}
  vec3 dark=mix(ZEN,vec3(.09,.1,.16),.6)+mc*.13;float limb=smoothstep(MR*.9,MR,r)*.25;dark+=LT/255.*limb;float edge=smoothstep(MR,MR*.965,r);col=mix(col,mix(dark,mc,lit),edge);}
 // clouds: two drifting sheets, lit on the moon side
 vec2 cp=vec2(p.x*1.4+T*.006+CAM.x*.06,p.y*3.2+CAM.y*.05);float cd=fbm(cp*1.3)*smoothstep(1.,.2,yy)*1.25;cd=smoothstep(.48,.95,cd);
 vec2 cp2=vec2(p.x*2.2-T*.004+CAM.x*.09,p.y*5.+2.);float cd2=smoothstep(.55,1.,fbm(cp2)*smoothstep(.9,.05,yy)*1.3);
 float lightc=exp(-r*2.4);vec3 cc=mix(HZ*.55+ZEN*.2,LT/255.*.9,lightc*.85+.08);
 col=mix(col,cc,cd*.55);col=mix(col,cc*1.05+vec3(.03),cd2*.4);
 // horizon haze
 col+=HZ*exp(-yy*9.)*.35;
 col*=1.-DIM*.45;
 // dither
 col+=(h21(fc+T)-.5)/255.;
 gl_FragColor=vec4(col,1.);}`;
  function initGL() {
    try { gl = skyCv.getContext('webgl', { antialias: false, alpha: false, powerPreference: 'low-power' }); } catch (e) { gl = null; }
    if (!gl) return false;
    const sh = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) { console.warn(gl.getShaderInfoLog(x)); return null; } return x; };
    const vs = sh(gl.VERTEX_SHADER, 'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}'), fs = sh(gl.FRAGMENT_SHADER, FS);
    if (!vs || !fs) { gl = null; return false; }
    prog = gl.createProgram(); gl.attachShader(prog, vs); gl.attachShader(prog, fs); gl.linkProgram(prog); gl.useProgram(prog);
    const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, 'a'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    ['R', 'T', 'HZ', 'ZEN', 'LT', 'MOON', 'MR', 'PH', 'ST', 'DAY', 'CAM', 'DIM', 'HY'].forEach((n) => (uni[n] = gl.getUniformLocation(prog, n)));
    return true;
  }
  function skyFallback(P) { // 2D gradient sky when WebGL is unavailable
    const g2 = skyCv.getContext('2d'); if (!g2) return; const g = g2.createLinearGradient(0, 0, 0, skyCv.height);
    g.addColorStop(0, rgba(P.zen, 1)); g.addColorStop(0.7, rgba(P.hz, 1)); g2.fillStyle = g; g2.fillRect(0, 0, skyCv.width, skyCv.height);
  }

  /* ——— painting helpers (scene units) ——— */
  function ridge(x0, x1, base, amp, rough, step = 6) { // midpoint-ish ridge as points
    const pts = []; let y = base; const n = Math.ceil((x1 - x0) / step);
    let v = 0; for (let i = 0; i <= n; i++) { v += (rnd() - 0.5) * rough; v *= 0.96; y = base + Math.sin(i * 0.013 + amp) * amp * 0.5 + Math.sin(i * 0.041) * amp * 0.25 + v; pts.push([x0 + i * step, y]); }
    return pts;
  }
  function fillRidge(g, pts, bottom, fill, rim, rimW = 1.2) {
    g.beginPath(); g.moveTo(pts[0][0], bottom); pts.forEach((p) => g.lineTo(p[0], p[1])); g.lineTo(pts[pts.length - 1][0], bottom); g.closePath(); g.fillStyle = fill; g.fill();
    if (rim) { g.beginPath(); pts.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1]))); g.strokeStyle = rim; g.lineWidth = rimW; g.stroke(); }
  }
  function vgrad(g, y0, y1, stops) { const gr = g.createLinearGradient(0, y0, 0, y1); stops.forEach(([o, col]) => gr.addColorStop(o, col)); return gr; }
  function roof(g, cx, y, w, rise, up, fill, rim) {
    g.beginPath(); g.moveTo(cx - w / 2, y - up);
    g.quadraticCurveTo(cx - w * 0.36, y + rise * 0.05, cx - w * 0.3, y); g.lineTo(cx + w * 0.3, y); g.quadraticCurveTo(cx + w * 0.36, y + rise * 0.05, cx + w / 2, y - up);
    g.quadraticCurveTo(cx + w * 0.3, y - rise * 0.3, cx + w * 0.2, y - rise); g.lineTo(cx - w * 0.2, y - rise); g.quadraticCurveTo(cx - w * 0.3, y - rise * 0.3, cx - w / 2, y - up); g.closePath();
    g.fillStyle = fill; g.fill();
    if (rim) { g.beginPath(); g.moveTo(cx - w / 2, y - up); g.quadraticCurveTo(cx - w * 0.3, y - rise * 0.3, cx - w * 0.2, y - rise); g.lineTo(cx + w * 0.2, y - rise); g.strokeStyle = rim; g.lineWidth = 1.2; g.stroke(); }
  }
  const lightsList = []; // positions of warm windows (for glow pass) [x,y,r,layerName,kind]
  function windows(g, x, y, w, h, n, layer) { const gap = w / n; for (let i = 0; i < n; i++) { const wx = x + gap * i + gap * 0.28, ww = gap * 0.44; const wg = g.createLinearGradient(0, y, 0, y + h); wg.addColorStop(0, 'rgba(214,160,86,.95)'); wg.addColorStop(1, 'rgba(150,96,44,.9)'); g.fillStyle = wg; g.fillRect(wx, y, ww, h); g.fillStyle = 'rgba(40,22,10,.6)'; g.fillRect(wx + ww / 2 - 0.5, y, 1, h); g.fillRect(wx, y + h * 0.48, ww, 1); lightsList.push([wx + ww / 2, y + h / 2, Math.max(w / n, h) * 1.4, layer, 'win']); } }
  function pagoda(g, cx, by, w, tiers, th, ink, rim, layer) {
    let y = by;
    g.fillStyle = ink; g.fillRect(cx - w * 0.42, y - 10, w * 0.84, 10); y -= 10;
    for (let i = 0; i < tiers; i++) {
      const tw = w * (1 - i * 0.1), bw = tw * 0.52, bh = th * (i === 0 ? 1.1 : 0.72);
      g.fillStyle = ink; g.fillRect(cx - bw / 2, y - bh, bw, bh);
      if (i < tiers) windows(g, cx - bw * 0.36, y - bh * 0.78, bw * 0.72, bh * 0.42, i === 0 ? 4 : 3, layer);
      y -= bh; roof(g, cx, y + th * 0.08, tw, th * 0.42, th * 0.22, ink, rim); y -= th * 0.36;
    }
    g.strokeStyle = ink; g.lineWidth = 3; g.beginPath(); g.moveTo(cx, y); g.lineTo(cx, y - th * 1.3); g.stroke();
    for (let k = 0; k < 6; k++) { g.beginPath(); g.ellipse(cx, y - 6 - k * th * 0.15, 5 - k * 0.4, 1.6, 0, 0, 7); g.fillStyle = ink; g.fill(); }
    g.strokeStyle = rim; g.lineWidth = 1; g.beginPath(); g.moveTo(cx + 1.5, y); g.lineTo(cx + 1.5, y - th * 1.3); g.stroke();
  }
  function hall(g, cx, by, w, h, ink, rim, layer, win = 5) {
    g.fillStyle = ink; g.fillRect(cx - w * 0.5, by - 8, w, 8); // platform
    g.fillRect(cx - w * 0.4, by - 8 - h, w * 0.8, h);
    windows(g, cx - w * 0.34, by - 8 - h * 0.78, w * 0.68, h * 0.5, win, layer);
    for (let i = 0; i <= win; i++) { g.fillStyle = ink; g.fillRect(cx - w * 0.36 + (w * 0.72 / win) * i - 2, by - 8 - h, 4, h); }
    roof(g, cx, by - 8 - h + 4, w * 1.08, h * 0.95, h * 0.3, ink, rim);
    roof(g, cx, by - 8 - h - h * 0.55, w * 0.55, h * 0.45, h * 0.15, ink, rim);
  }
  function cedar(g, x, by, h, ink) {
    g.fillStyle = ink; g.fillRect(x - h * 0.012, by - h * 0.3, h * 0.024, h * 0.3);
    g.beginPath(); g.moveTo(x, by - h); const tiers = 9;
    for (let i = 0; i <= tiers; i++) { const k = i / tiers, yy = by - h + h * 0.88 * k, ww = h * (0.04 + 0.16 * k); g.lineTo(x + ww * (0.85 + rnd() * 0.3), yy + h * 0.035); g.lineTo(x + ww * 0.45, yy + h * 0.02); }
    for (let i = tiers; i >= 0; i--) { const k = i / tiers, yy = by - h + h * 0.88 * k, ww = h * (0.04 + 0.16 * k); g.lineTo(x - ww * 0.45, yy + h * 0.02); g.lineTo(x - ww * (0.85 + rnd() * 0.3), yy + h * 0.035); }
    g.closePath(); g.fill();
  }
  function pine(g, x, by, s, ink, rim) {
    g.strokeStyle = ink; g.lineWidth = s * 0.07; g.lineCap = 'round'; g.beginPath(); g.moveTo(x, by); g.bezierCurveTo(x - s * 0.25, by - s * 0.4, x + s * 0.35, by - s * 0.6, x + s * 0.05, by - s); g.stroke();
    const pads = [[-0.45, -0.55, 0.42], [0.42, -0.72, 0.38], [0.02, -1.02, 0.34], [-0.2, -0.82, 0.3]];
    pads.forEach(([dx, dy, r]) => { g.beginPath(); g.ellipse(x + dx * s, by + dy * s, r * s, r * s * 0.32, 0, 0, 7); g.fillStyle = ink; g.fill(); if (rim) { g.beginPath(); g.ellipse(x + dx * s, by + dy * s - 1, r * s * 0.9, r * s * 0.28, 0, Math.PI * 1.05, Math.PI * 1.75); g.strokeStyle = rim; g.lineWidth = 1; g.stroke(); } });
  }
  function toro(g, x, by, s, ink, rim, layer, idx) {
    g.fillStyle = ink;
    g.fillRect(x - s * 0.32, by - s * 0.12, s * 0.64, s * 0.12); g.fillRect(x - s * 0.09, by - s * 0.62, s * 0.18, s * 0.5); g.fillRect(x - s * 0.26, by - s * 0.7, s * 0.52, s * 0.08);
    g.fillRect(x - s * 0.2, by - s * 0.98, s * 0.4, s * 0.28);
    g.beginPath(); g.moveTo(x - s * 0.42, by - s * 0.98); g.quadraticCurveTo(x, by - s * 1.32, x + s * 0.42, by - s * 0.98); g.closePath(); g.fill();
    g.beginPath(); g.arc(x, by - s * 1.26, s * 0.06, 0, 7); g.fill();
    g.fillStyle = '#1d1a20'; g.fillRect(x - s * 0.1, by - s * 0.92, s * 0.2, s * 0.16); // dark window (lit later in glow pass)
    lightsList.push([x, by - s * 0.84, s * 1.6, layer, 'lamp', idx, s]);
    if (rim) { g.strokeStyle = rim; g.lineWidth = 1; g.beginPath(); g.moveTo(x - s * 0.42, by - s * 0.98); g.quadraticCurveTo(x - s * 0.2, by - s * 1.2, x, by - s * 1.2); g.stroke(); }
  }
  function torii(g, cx, by, h, rimC) {
    const w = h * 1.05, red = vgrad(g, by - h, by, [[0, '#6a2629'], [0.4, '#4a1a1e'], [1, '#1a0d14']]);
    const pl = cx - w * 0.33, pr = cx + w * 0.33, pw = h * 0.07, top = by - h * 0.86;
    g.fillStyle = red;
    // pillars, slightly leaning in (kiyo-style taper)
    g.beginPath(); g.moveTo(pl - pw * 0.5, top); g.lineTo(pl + pw * 0.5, top); g.lineTo(pl + pw * 0.62 - h * 0.012, by); g.lineTo(pl - pw * 0.62 - h * 0.012, by); g.fill();
    g.beginPath(); g.moveTo(pr - pw * 0.5, top); g.lineTo(pr + pw * 0.5, top); g.lineTo(pr + pw * 0.62 + h * 0.012, by); g.lineTo(pr - pw * 0.62 + h * 0.012, by); g.fill();
    g.fillStyle = 'rgba(10,6,12,.35)'; g.fillRect(pl + pw * 0.05, top, pw * 0.6, h * 0.86); g.fillRect(pr + pw * 0.05, top, pw * 0.6, h * 0.86); g.fillStyle = red;
    // nuki
    g.fillRect(cx - w * 0.43, by - h * 0.66, w * 0.86, h * 0.055);
    // gakuzuka + plaque
    g.fillRect(cx - h * 0.025, by - h * 0.84, h * 0.05, h * 0.18); g.fillStyle = '#17121a'; g.fillRect(cx - h * 0.05, by - h * 0.8, h * 0.1, h * 0.11); g.strokeStyle = 'rgba(212,177,106,.6)'; g.lineWidth = 1; g.strokeRect(cx - h * 0.05 + 2, by - h * 0.8 + 2, h * 0.1 - 4, h * 0.11 - 4);
    // shimaki + kasagi with upswept ends
    g.fillStyle = red; g.beginPath(); g.moveTo(cx - w * 0.5, by - h * 0.84); g.quadraticCurveTo(cx, by - h * 0.8, cx + w * 0.5, by - h * 0.84); g.lineTo(cx + w * 0.49, by - h * 0.9); g.quadraticCurveTo(cx, by - h * 0.86, cx - w * 0.49, by - h * 0.9); g.fill();
    g.fillStyle = '#16121a'; g.beginPath(); g.moveTo(cx - w * 0.6, by - h * 1.0); g.quadraticCurveTo(cx - w * 0.3, by - h * 0.9, cx, by - h * 0.905); g.quadraticCurveTo(cx + w * 0.3, by - h * 0.9, cx + w * 0.6, by - h * 1.0);
    g.lineTo(cx + w * 0.58, by - h * 0.95); g.quadraticCurveTo(cx + w * 0.3, by - h * 0.86, cx, by - h * 0.865); g.quadraticCurveTo(cx - w * 0.3, by - h * 0.86, cx - w * 0.58, by - h * 0.95); g.fill();
    g.strokeStyle = rimC; g.lineWidth = 1.4; g.beginPath(); g.moveTo(cx - w * 0.6, by - h * 1.0); g.quadraticCurveTo(cx - w * 0.3, by - h * 0.9, cx, by - h * 0.905); g.quadraticCurveTo(cx + w * 0.3, by - h * 0.9, cx + w * 0.6, by - h * 1.0); g.stroke();
    g.beginPath(); g.moveTo(pl - pw * 0.5, top); g.lineTo(pl - pw * 0.62 - h * 0.012, by); g.moveTo(pr - pw * 0.5, top); g.lineTo(pr - pw * 0.62 + h * 0.012, by); g.strokeStyle = 'rgba(236,200,170,.28)'; g.stroke();
    return { x0: cx - w * 0.6, x1: cx + w * 0.6, y0: by - h, y1: by };
  }
  function island(g, cx, ty, w, depth, ink, rim) {
    g.beginPath(); g.moveTo(cx - w / 2, ty);
    const n = 22; for (let i = 0; i <= n; i++) { const k = i / n, x = cx - w / 2 + w * k, sag = Math.pow(Math.sin(Math.PI * k), 0.7) * depth * (0.55 + rnd() * 0.45), jag = (rnd() - 0.5) * depth * 0.12; g.lineTo(x, ty + 6 + sag * (0.25 + 0.75 * Math.pow(Math.sin(Math.PI * k), 2)) + jag); }
    g.lineTo(cx + w / 2, ty); g.closePath();
    const gr = vgrad(g, ty, ty + depth, [[0, ink], [1, 'rgba(20,22,40,0.85)']]); g.fillStyle = gr; g.fill();
    // strata lines catching moonlight
    g.strokeStyle = rim; g.lineWidth = 1; for (let k = 0; k < 6; k++) { const yy = ty + 10 + k * depth * 0.1; g.globalAlpha = 0.35 - k * 0.05; g.beginPath(); g.moveTo(cx - w * (0.45 - k * 0.06), yy); g.quadraticCurveTo(cx, yy + 6, cx + w * (0.2 - k * 0.03), yy - 2); g.stroke(); }
    g.globalAlpha = 1;
    // hanging roots
    g.strokeStyle = ink; for (let k = 0; k < 10; k++) { const x = cx - w * 0.35 + rnd() * w * 0.7; g.lineWidth = 0.8 + rnd(); g.beginPath(); g.moveTo(x, ty + depth * 0.3); g.bezierCurveTo(x + 6, ty + depth * 0.5, x - 6, ty + depth * 0.7, x + (rnd() - 0.5) * 12, ty + depth * (0.6 + rnd() * 0.5)); g.stroke(); }
    // top surface rim
    g.beginPath(); g.moveTo(cx - w / 2, ty); g.quadraticCurveTo(cx, ty - 10, cx + w / 2, ty); g.lineTo(cx + w / 2, ty + 4); g.quadraticCurveTo(cx, ty - 4, cx - w / 2, ty + 4); g.fillStyle = ink; g.fill();
    g.strokeStyle = rim; g.lineWidth = 1.2; g.beginPath(); g.moveTo(cx - w / 2, ty); g.quadraticCurveTo(cx, ty - 10, cx + w / 2, ty); g.stroke();
  }
  function cloudStrip(g, w, h, alpha) {
    for (let i = 0; i < 70; i++) { const x = rnd() * w, y = h * (0.35 + rnd() * 0.4), r = 40 + rnd() * 140; const gr = g.createRadialGradient(x, y, 0, x, y, r); gr.addColorStop(0, `rgba(255,255,255,${alpha * (0.5 + rnd() * 0.5)})`); gr.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = gr; g.beginPath(); g.ellipse(x, y, r * 2.2, r * 0.5, 0, 0, 7); g.fill(); }
  }
  function sakura(g, x, y, len, ang, depth, blossoms) {
    const ex = x + Math.cos(ang) * len, ey = y + Math.sin(ang) * len;
    g.strokeStyle = '#120d12'; g.lineWidth = Math.max(1, depth * 3.2); g.lineCap = 'round';
    g.beginPath(); g.moveTo(x, y); g.quadraticCurveTo((x + ex) / 2 + (rnd() - 0.5) * len * 0.3, (y + ey) / 2 + (rnd() - 0.5) * len * 0.3, ex, ey); g.stroke();
    if (depth > 0.6) { const n = 2 + (rnd() < 0.4 ? 1 : 0); for (let i = 0; i < n; i++) sakura(g, ex, ey, len * (0.62 + rnd() * 0.2), ang + (rnd() - 0.5) * 1.3, depth * 0.72, blossoms); }
    else { for (let i = 0; i < 9; i++) blossoms.push([ex + (rnd() - 0.5) * 50, ey + (rnd() - 0.5) * 40, 4 + rnd() * 6]); }
  }
  function blossom(g, x, y, r, a) {
    for (let p = 0; p < 5; p++) { const an = a + p * 1.2566; g.beginPath(); g.ellipse(x + Math.cos(an) * r * 0.55, y + Math.sin(an) * r * 0.55, r * 0.55, r * 0.36, an, 0, 7); g.fill(); }
  }

  /* ——— build layers ——— */
  function mk(w, h) { const k = document.createElement('canvas'); k.width = Math.ceil(w); k.height = Math.ceil(h); const g = k.getContext('2d'); return [k, g]; }
  function build() {
    lightsList.length = 0;
    const R = sc * dpr * 1.12; // render a little larger than needed for camera zoom
    const make = (name, depth, draw, ext = { x0: -200, y0: 0, x1: W0 + 200, y1: H0 + 360 }) => {
      const [k, g] = mk((ext.x1 - ext.x0) * R, (ext.y1 - ext.y0) * R); g.scale(R, R); g.translate(-ext.x0, -ext.y0);
      rs(name.length * 977 + 13); draw(g);
      layers[name] = { k, depth, ext, R, bob: 0 };
    };
    const ink1 = '#1a2040', ink2 = '#121731', ink3 = '#0c1024', ink4 = '#080a17', rim = 'rgba(214,220,240,.22)';
    // far: sacred mountain + ranges
    make('far', 0.08, (g) => {
      const pts = ridge(-200, W0 + 200, 640, 60, 7, 8); fillRidge(g, pts, H0 + 360, vgrad(g, 520, HZ, [[0, '#262c52'], [1, '#2a3160']]), 'rgba(220,226,245,.12)');
      // the mountain: concave slopes, snow catching moonlight
      const px = 1130, py = 300, bw = 620;
      g.beginPath(); g.moveTo(px - bw, HZ); g.bezierCurveTo(px - bw * 0.55, HZ - 90, px - bw * 0.2, py + 120, px - 46, py + 8); g.lineTo(px - 22, py); g.lineTo(px + 6, py + 6); g.lineTo(px + 30, py - 2); g.lineTo(px + 50, py + 10); g.bezierCurveTo(px + bw * 0.22, py + 130, px + bw * 0.6, HZ - 90, px + bw, HZ); g.closePath();
      g.fillStyle = vgrad(g, py, HZ, [[0, '#2e3561'], [1, '#232a52']]); g.fill();
      g.save(); g.clip();
      g.fillStyle = 'rgba(226,230,244,.55)'; g.beginPath(); g.moveTo(px - 120, py + 150); for (let i = 0; i <= 16; i++) { const x = px - 120 + i * 15.5, y = py + 120 + (i % 2 ? 40 + rnd() * 50 : 10 + rnd() * 20); g.lineTo(x, y); } g.lineTo(px + 140, py - 20); g.lineTo(px - 140, py - 20); g.closePath(); g.fill();
      g.strokeStyle = 'rgba(240,242,250,.18)'; g.lineWidth = 1; for (let i = 0; i < 18; i++) { const x = px - 90 + i * 11; g.beginPath(); g.moveTo(x, py + 40 + rnd() * 30); g.lineTo(x + (x - px) * 0.9, py + 200 + rnd() * 120); g.stroke(); }
      g.restore();
      const p2 = ridge(-200, W0 + 200, 700, 40, 9, 7); fillRidge(g, p2, H0 + 360, vgrad(g, 640, HZ, [[0, ink1], [1, '#1d2347']]), rim, 1);
    });
    // mid: ridge forest
    make('mid', 0.2, (g) => {
      const pts = ridge(-200, W0 + 200, 735, 26, 6, 6); fillRidge(g, pts, H0 + 360, ink2, 'rgba(210,218,240,.16)');
      pts.forEach((p, i) => { if (i % 3 === 0 && rnd() < 0.8) cedar(g, p[0] + rnd() * 4, p[1] + 6, 26 + rnd() * 40, ink2); });
    });
    // islands, each on its own canvas so they can float independently
    const isl = (name, cx, ty, w, depth, draw, d = 0.32) => make(name, d, (g) => { island(g, cx, ty, w, depth, ink2, 'rgba(214,220,240,.28)'); draw && draw(g); }, { x0: cx - w * 0.75, y0: ty - 420, x1: cx + w * 0.75, y1: ty + depth + 30 });
    isl('isA', 1360, 420, 560, 300, (g) => {
      pine(g, 1140, 420, 70, ink2, rim); pine(g, 1590, 420, 60, ink2, rim);
      hall(g, 1220, 418, 150, 38, ink2, rim, 'isA', 4); hall(g, 1500, 418, 140, 34, ink2, rim, 'isA', 4);
      pagoda(g, 1360, 418, 120, 5, 48, ink2, rim, 'isA');
      g.fillStyle = ink2; for (let s = 0; s < 6; s++) g.fillRect(1320 - s * 4, 418 + s * 3, 80 + s * 8, 3);
    }, 0.34);
    isl('isB', 330, 200, 200, 140, (g) => { hall(g, 330, 198, 84, 22, ink2, rim, 'isB', 3); pine(g, 396, 198, 40, ink2, rim); }, 0.27);
    isl('isC', 1790, 560, 170, 120, (g) => { toro(g, 1760, 558, 26, ink2, rim, 'isC', -1); pine(g, 1820, 558, 40, ink2, rim); }, 0.4);
    // mist strip (scrolls)
    { const [k, g] = mk(2048, 256); rs(99); cloudStrip(g, 2048, 256, 0.16); layers.mist = { k }; }
    // near shore with the lantern road (7 lamps = today's objectives)
    make('near', 0.62, (g) => {
      const pts = []; for (let x = -200; x <= 900; x += 8) { const k = (x + 200) / 1100; pts.push([x, 760 + Math.pow(k, 1.6) * 110 + Math.sin(x * 0.02) * 6 - (1 - k) * 220]); }
      g.beginPath(); g.moveTo(-200, H0 + 360); pts.forEach((p) => g.lineTo(p[0], p[1])); g.lineTo(900, H0 + 360); g.closePath(); g.fillStyle = ink3; g.fill();
      g.strokeStyle = 'rgba(214,220,240,.2)'; g.lineWidth = 1.2; g.beginPath(); pts.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1]))); g.stroke();
      for (let i = 0; i < 9; i++) { const x = -150 + i * 46 + rnd() * 20; cedar(g, x, 640 + i * 18, 300 + rnd() * 160, ink3); }
      // stone path up the hill
      g.fillStyle = 'rgba(160,170,200,.07)'; for (let i = 0; i < 18; i++) { const k = i / 17; const x = 820 - k * 600, y = 860 - k * 190; g.beginPath(); g.ellipse(x, y, 26 - k * 12, 6 - k * 3, -0.2, 0, 7); g.fill(); }
      for (let i = 0; i < 7; i++) { const k = i / 6; toro(g, 860 - k * 600 + (i % 2 ? 40 : -40) * (1 - k * 0.5), 872 - k * 200, 44 - k * 22, ink3, rim, 'near', i); }
      // right shore rocks
      g.fillStyle = ink3; g.beginPath(); g.moveTo(1700, H0 + 360); g.lineTo(1700, 880); g.quadraticCurveTo(1800, 820, 1900, 840); g.quadraticCurveTo(2050, 800, 2120, 860); g.lineTo(2120, H0 + 360); g.fill();
      cedar(g, 1860, 860, 280, ink3); cedar(g, 1960, 870, 360, ink3); cedar(g, 2060, 860, 300, ink3);
    });
    // torii in the water
    make('gate', 0.78, (g) => { layers._gateBox = torii(g, 1420, 950, 360, 'rgba(240,226,200,.55)'); }, { x0: 1100, y0: 520, x1: 1740, y1: 980 });
    // reeds
    make('reeds', 0.9, (g) => {
      g.strokeStyle = '#06070f'; g.lineCap = 'round'; for (let i = 0; i < 80; i++) { const x = 980 + rnd() * 700, by = 1000 + rnd() * 50, h = 40 + rnd() * 90; g.lineWidth = 1 + rnd() * 1.4; g.beginPath(); g.moveTo(x, by); g.quadraticCurveTo(x + (rnd() - 0.3) * 20, by - h * 0.6, x + (rnd() - 0.2) * 30, by - h); g.stroke(); }
    }, { x0: 900, y0: 860, x1: 1800, y1: 1120 });
    // sakura branch from top right (sways)
    make('branch', 1.1, (g) => {
      const bl = []; sakura(g, 2120, -60, 260, Math.PI * 0.82, 1, bl); sakura(g, 2140, 120, 200, Math.PI * 0.95, 0.9, bl);
      bl.forEach(([x, y, r]) => { g.fillStyle = `rgba(${236 + rnd() * 19 | 0},${196 + rnd() * 30 | 0},${206 + rnd() * 25 | 0},${0.75 + rnd() * 0.25})`; blossom(g, x, y, r, rnd() * 6); g.fillStyle = 'rgba(160,60,80,.7)'; g.beginPath(); g.arc(x, y, r * 0.18, 0, 7); g.fill(); });
    }, { x0: 1300, y0: -200, x1: 2200, y1: 500 });
    buildReflection();
  }
  function buildReflection() { // mirrored silhouettes for the water, at half resolution
    const R = sc * dpr * 0.5, h = (HZ - 200) * R, w = (W0 + 400) * R; const [k, g] = mk(w, h);
    g.scale(R, -R); g.translate(200, -HZ);
    ['far', 'mid', 'isA', 'isB', 'isC'].forEach((n) => { const L = layers[n]; g.drawImage(L.k, L.ext.x0, L.ext.y0, L.k.width / L.R, L.k.height / L.R); });
    const L = layers.gate; g.drawImage(L.k, L.ext.x0, L.ext.y0 - 360, L.k.width / L.R, L.k.height / L.R); // torii mirrored about its own waterline
    layers.refl = { k, R };
  }

  /* ——— particles ——— */
  const P = { petals: [], dust: [], wisps: [], snow: [], ripples: [], stars: [] };
  function seedParticles() {
    const q = S.settings.perf === 'full' ? 1 : S.settings.perf === 'balanced' ? 0.5 : 0.2;
    P.petals = Array.from({ length: Math.round(46 * q) }, () => newPetal(true));
    P.dust = Array.from({ length: Math.round(70 * q) }, () => ({ x: Math.random() * vw, y: Math.random() * vh, z: Math.random(), vx: (Math.random() - 0.5) * 0.1, vy: -0.05 - Math.random() * 0.12, ph: Math.random() * 6 }));
    P.wisps = Array.from({ length: Math.round(10 * q) + 2 }, (_, i) => ({ sx: 200 + Math.random() * 900, sy: 620 + Math.random() * 260, ph: Math.random() * 6, sp: 0.2 + Math.random() * 0.3, r: 3 + Math.random() * 4 }));
    P.snow = Array.from({ length: Math.round(80 * q) }, () => ({ x: Math.random() * vw, y: Math.random() * vh, z: 0.3 + Math.random() * 0.7 }));
  }
  function newPetal(any) { return { x: Math.random() * vw * 1.2, y: any ? Math.random() * vh : -20, z: 0.3 + Math.random() * 0.9, rot: Math.random() * 6, spin: (Math.random() - 0.5) * 0.04, flip: Math.random() * 6, fs: 0.02 + Math.random() * 0.03, vx: -0.3 - Math.random() * 0.5, vy: 0.35 + Math.random() * 0.45 }; }
  W.ripple = (x, y, big) => P.ripples.push({ x: x == null ? vw * (0.3 + Math.random() * 0.4) : x, y: y == null ? vh * 0.9 : y, r: 0, a: big ? 0.6 : 0.35, big });
  W.shoot = () => P.stars.push({ x: vw * (0.3 + Math.random() * 0.6), y: vh * Math.random() * 0.3, vx: -9 - Math.random() * 6, vy: 4 + Math.random() * 3, life: 1 });

  /* ——— presets per hall ——— */
  const CAMS = { home: [0, 0, 0, 0], sanctuary: [60, -40, 0.06, 0.35], path: [-240, 30, 0.12, 0.42], library: [300, -190, 0.26, 0.46], mountain: [-80, -250, 0.1, 0.42], pond: [120, 230, 0.06, 0.38], ward: [380, 40, 0.22, 0.5], archive: [0, -460, 0.04, 0.3], settings: [0, 0, 0, 0.3] };
  W.go = (hall) => { state.hall = hall; const p = CAMS[hall] || CAMS.home; camT.x = p[0]; camT.y = p[1]; camT.z = p[2]; camT.dim = p[3]; };

  /* ——— resize ——— */
  function resize() {
    if (!innerWidth || !innerHeight) return;
    vw = innerWidth; vh = innerHeight; const perf = S.settings.perf;
    dpr = Math.min(devicePixelRatio || 1, perf === 'full' ? 1.5 : 1);
    [cv, fxCv].forEach((k) => { k.width = vw * dpr; k.height = vh * dpr; });
    skyScale = perf === 'full' ? 0.5 : 0.34; skyCv.width = Math.max(2, vw * skyScale); skyCv.height = Math.max(2, vh * skyScale);
    sc = Math.max(vw / W0, vh / H0); if (vw / vh < 1) sc = vh / H0 * 1.0; // portrait: fit height, crop sides toward torii
    ox = (vw - W0 * sc) / 2; oy = vh - H0 * sc; if (vw / vh < 1) ox = vw * 0.5 - 1350 * sc;
    build(); seedParticles();
  }

  /* ——— frame ——— */
  let running = true, frame = 0;
  function draw(now) {
    if (!running) return;
    requestAnimationFrame(draw);
    if (S.settings.perf === 'balanced' && now - last < 30) return; // balanced: half the frames, the same calm motion, half the battery
    const still = Z.reduced(); const dt = Math.min(50, now - last); last = now; frame++;
    if (!vw || (still && frame % 30 !== 1 && !W._dirty)) return; // still mode: a quiet repaint twice a second
    W._dirty = false;
    const t = (now - t0) / 1000, hr = hourNow(), PL = pal(hr), day = hr > 7 && hr < 17 ? 1 : 0;
    // camera easing + mouse parallax (spring-damped)
    const ke = still ? 1 : 1 - Math.pow(0.0016, dt / 1000);
    cam.x += (camT.x - cam.x) * ke * 0.9; cam.y += (camT.y - cam.y) * ke * 0.9; cam.z += (camT.z - cam.z) * ke * 0.9; cam.dim += (camT.dim - cam.dim) * ke;
    pmx += (mx - pmx) * 0.05; pmy += (my - pmy) * 0.05;
    const drift = still ? 0 : Math.sin(t * 0.07) * 14, sY = state.scrollK * 160;
    // moon position (scene)
    const moonX = day ? 1660 : 1620, moonY = day ? 170 : 205;
    const camOff = (d) => [(-cam.x * d - pmx * 26 * d - drift * d), (-cam.y * d - pmy * 16 * d + sY * d)];
    // sky
    const mo = camOff(0.04), msx = (moonX - W0 / 2) * (1 + cam.z * 0.2) + W0 / 2 + mo[0], msy = (moonY - H0 / 2) * (1 + cam.z * 0.2) + H0 / 2 + mo[1];
    if (!isFinite(pmx + pmy)) { pmx = pmy = mx = my = 0; }
    const hzY = HZ * sc + oy + camOff(0.1)[1] * sc;
    if (gl) {
      gl.viewport(0, 0, skyCv.width, skyCv.height);
      gl.uniform2f(uni.R, skyCv.width, skyCv.height); gl.uniform1f(uni.T, t);
      gl.uniform3f(uni.HZ, PL.hz[0] / 255, PL.hz[1] / 255, PL.hz[2] / 255); gl.uniform3f(uni.ZEN, PL.zen[0] / 255, PL.zen[1] / 255, PL.zen[2] / 255); gl.uniform3fv(uni.LT, PL.light);
      gl.uniform2f(uni.MOON, (msx * sc + ox) / vw, 1 - (msy * sc + oy) / vh); gl.uniform1f(uni.MR, (day ? 38 : 64) * sc / vh);
      gl.uniform1f(uni.PH, Z.moon().p); gl.uniform1f(uni.ST, PL.stars); gl.uniform1f(uni.DAY, day); gl.uniform2f(uni.CAM, cam.x / 400 + pmx * 0.3, cam.y / 400); gl.uniform1f(uni.DIM, cam.dim); gl.uniform1f(uni.HY, 1 - hzY / vh);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    } else skyFallback(PL);
    // land
    c.setTransform(dpr, 0, 0, dpr, 0, 0); c.clearRect(0, 0, vw, vh);
    const zoom = (d) => 1 + cam.z * d;
    const put = (L, d, extraY = 0, extraX = 0) => {
      const z = zoom(d), [dx, dy] = camOff(d); const e = L.ext;
      const x = ((e.x0 - W0 / 2) * z + W0 / 2 + dx + extraX) * sc + ox, y = ((e.y0 - H0 * 0.62) * z + H0 * 0.62 + dy + extraY) * sc + oy;
      c.drawImage(L.k, x, y, (L.k.width / L.R) * z * sc, (L.k.height / L.R) * z * sc);
      return { x, y, z };
    };
    const fogBand = (a, top, bot) => { const g = c.createLinearGradient(0, top, 0, bot); g.addColorStop(0, rgba(PL.fog, 0)); g.addColorStop(1, rgba(PL.fog, a)); c.fillStyle = g; c.fillRect(0, top, vw, bot - top); };
    put(layers.far, layers.far.depth);
    fogBand(0.55, hzY - 220 * sc, hzY + 10);
    // water (below horizon): base + reflection + glitter
    const wTop = hzY; const wg = c.createLinearGradient(0, wTop, 0, vh); wg.addColorStop(0, rgba(PL.hz.map((v) => v * 0.55), 1)); wg.addColorStop(0.25, rgba(PL.zen.map((v) => v * 1.4 + 6), 1)); wg.addColorStop(1, '#04050a'); c.fillStyle = wg; c.fillRect(0, wTop, vw, vh - wTop + 2);
    put(layers.mid, layers.mid.depth);
    fogBand(0.35, hzY - 120 * sc, hzY + 4);
    if (layers.refl) { const Rf = layers.refl, rw = Rf.k.width / Rf.R * sc, rh = Rf.k.height / Rf.R * sc, [rdx] = camOff(0.3); const strips = still ? 1 : 36; c.globalAlpha = 0.42; for (let i = 0; i < strips; i++) { const sy = (i / strips) * Rf.k.height, sh = Rf.k.height / strips, wob = still ? 0 : Math.sin(t * 1.3 + i * 0.7) * (1 + i * 0.12) * sc * 2; c.drawImage(Rf.k, 0, sy, Rf.k.width, sh + 1, ox - 200 * sc + rdx * sc + wob, wTop + (i / strips) * rh, rw, rh / strips + 1); } c.globalAlpha = 1; }
    // moon glitter path
    if (!day || hr > 5) { const gx = msx * sc + ox; c.save(); c.globalCompositeOperation = 'lighter'; for (let i = 0; i < (still ? 20 : 60); i++) { const k = i / 60, yy = wTop + 6 + Math.pow(k, 1.4) * (vh - wTop), sp = 10 + k * 140 * sc * 1.6, jx = Math.sin(i * 12.9898 + Math.floor(t * 3 + i) * 3.1) * sp, a = (0.25 + 0.35 * Math.abs(Math.sin(t * 2.2 + i * 1.7))) * (1 - k * 0.6) * (day ? 0.4 : 1); c.fillStyle = rgba(PL.light, a); c.fillRect(gx + jx - (6 + k * 26) / 2, yy, 6 + k * 26, 1 + k * 1.5); } c.restore(); }
    // islands float
    const bob = (n, ph, amp) => { const L = layers[n]; put(L, L.depth, still ? 0 : Math.sin(t * 0.35 + ph) * amp); };
    bob('isB', 1, 6); bob('isC', 4, 5);
    // waterfalls from the great island (animated streams) behind it, then the island
    const A = layers.isA, ay = still ? 0 : Math.sin(t * 0.3) * 7, ad = camOff(A.depth), az = zoom(A.depth);
    const sx = (x) => ((x - W0 / 2) * az + W0 / 2 + ad[0]) * sc + ox, sy = (y) => ((y - H0 * 0.62) * az + H0 * 0.62 + ad[1] + ay) * sc + oy;
    c.save(); c.globalCompositeOperation = 'lighter';
    [[1132, 0.9], [1596, 0.7], [1380, 0.55]].forEach(([fx0, wv], j) => { const x = sx(fx0), y0 = sy(440), y1 = sy(760); const gr = c.createLinearGradient(0, y0, 0, y1); gr.addColorStop(0, `rgba(220,228,250,${0.42 * wv})`); gr.addColorStop(1, 'rgba(220,228,250,0)'); c.fillStyle = gr; const ww = (10 + j * 2) * sc * az; c.fillRect(x - ww / 2, y0, ww, y1 - y0); c.fillStyle = `rgba(240,244,255,${0.22 * wv})`; for (let s = 0; s < 6; s++) { const yy = y0 + (((t * 80 * sc + s * 53 * sc + j * 30) % (y1 - y0))); c.fillRect(x - ww * 0.3 + Math.sin(s) * 2, yy, 1.4, 22 * sc); } });
    c.restore();
    put(A, A.depth, ay);
    // mist strips drifting (in front of islands)
    if (layers.mist) { const M = layers.mist.k, mw = vw * 1.6, mh = 240 * sc * 1.4; const off = still ? 0 : (t * 8) % mw; c.globalAlpha = 0.35 + PL.stars * 0.15; c.drawImage(M, -off, hzY - mh * 0.75 + camOff(0.45)[1] * sc, mw, mh); c.drawImage(M, mw - off, hzY - mh * 0.75 + camOff(0.45)[1] * sc, mw, mh); c.globalAlpha = 1; }
    fogBand(0.22, hzY - 60 * sc, hzY + 30 * sc);
    const nr = put(layers.near, layers.near.depth);
    const gb = put(layers.gate, layers.gate.depth);
    // torii reflection in water
    c.save(); c.globalAlpha = 0.28; const G = layers.gate; const gw = G.k.width / G.R * gb.z * sc, gh = G.k.height / G.R * gb.z * sc; const gyw = gb.y + (950 - G.ext.y0) * gb.z * sc; c.translate(0, gyw * 2); c.scale(1, -1); c.drawImage(G.k, gb.x + (still ? 0 : Math.sin(t) * 1.5), gb.y, gw, gh); c.restore();
    W._gate = { x0: gb.x + (layers._gateBox.x0 - G.ext.x0) * gb.z * sc, x1: gb.x + (layers._gateBox.x1 - G.ext.x0) * gb.z * sc, y0: gb.y + (layers._gateBox.y0 - G.ext.y0) * gb.z * sc, y1: gyw };
    if (W._gateHot) { c.save(); c.globalCompositeOperation = 'lighter'; const gx = (W._gate.x0 + W._gate.x1) / 2, gy = (W._gate.y0 + W._gate.y1) / 2; const rg = c.createRadialGradient(gx, gy, 0, gx, gy, (W._gate.x1 - W._gate.x0) * 0.7); rg.addColorStop(0, 'rgba(244,200,150,.16)'); rg.addColorStop(1, 'rgba(244,200,150,0)'); c.fillStyle = rg; c.fillRect(gx - 600, gy - 600, 1200, 1200); c.restore(); }
    // warm lights: windows (study), lanterns (objectives)
    c.save(); c.globalCompositeOperation = 'lighter';
    lightsList.forEach((L) => {
      const lay = layers[L[3]]; if (!lay) return; const d = lay.depth, z = zoom(d), [dx, dy] = camOff(d); let extra = 0;
      if (L[3] === 'isA') extra = ay; else if (L[3] === 'isB') extra = still ? 0 : Math.sin(t * 0.35 + 1) * 6; else if (L[3] === 'isC') extra = still ? 0 : Math.sin(t * 0.35 + 4) * 5;
      const x = ((L[0] - W0 / 2) * z + W0 / 2 + dx) * sc + ox, y = ((L[1] - H0 * 0.62) * z + H0 * 0.62 + dy + extra) * sc + oy;
      let a;
      if (L[4] === 'lamp') { const on = L[5] < 0 || L[5] < state.lit; a = on ? (0.75 + 0.25 * Math.sin(t * 7 + L[0])) * (0.6 + PL.glow * 0.6) : 0; if (on) { c.fillStyle = `rgba(255,214,140,${a})`; c.fillRect(x - L[6] * 0.1 * sc * z, y - L[6] * 0.08 * sc * z, L[6] * 0.2 * sc * z, L[6] * 0.16 * sc * z); } }
      else a = (state.windows * 0.9 + 0.1) * (0.45 + PL.glow * 0.5) * (0.85 + 0.15 * Math.sin(t * 0.8 + L[0]));
      if (a > 0.01) { const r = L[2] * sc * z * (L[4] === 'lamp' ? 1.6 : 1); const rg = c.createRadialGradient(x, y, 0, x, y, r); rg.addColorStop(0, `rgba(255,200,120,${0.45 * a})`); rg.addColorStop(1, 'rgba(255,170,90,0)'); c.fillStyle = rg; c.fillRect(x - r, y - r, r * 2, r * 2); }
    });
    c.restore();
    put(layers.reeds, layers.reeds.depth, 0, still ? 0 : Math.sin(t * 0.9) * 2);
    // sakura branch sways in the wind
    { const L = layers.branch, d = L.depth, [dx, dy] = camOff(d), z = zoom(d); const ax = ((2120 - W0 / 2) * z + W0 / 2 + dx) * sc + ox, ay2 = ((-60 - H0 * 0.62) * z + H0 * 0.62 + dy) * sc + oy; const sw = still ? 0 : Math.sin(t * 0.8) * 0.012 + Math.sin(t * 2.1) * 0.004; c.save(); c.translate(ax, ay2); c.rotate(sw); c.translate(-ax, -ay2); put(L, d, -cam.y * 0.4); c.restore(); }
    // dim for the sanctuary (keeps panels readable)
    if (cam.dim > 0.01) { c.fillStyle = `rgba(5,6,11,${cam.dim})`; c.fillRect(0, 0, vw, vh); }
    drawFx(t, dt, still, PL, hzY);
  }

  function drawFx(t, dt, still, PL, hzY) {
    fx.setTransform(dpr, 0, 0, dpr, 0, 0); fx.clearRect(0, 0, vw, vh);
    const k = dt / 16.7, hall = state.hall, calm = state.focus ? 0.25 : 1;
    // gold dust (bokeh at depth)
    fx.globalCompositeOperation = 'lighter';
    P.dust.forEach((p) => { if (!still) { p.x += (p.vx + Math.sin(t * 0.3 + p.ph) * 0.08) * k * calm; p.y += p.vy * k * calm; if (p.y < -10) { p.y = vh + 10; p.x = Math.random() * vw; } } const r = 0.8 + p.z * p.z * 4, a = (0.25 + 0.35 * Math.sin(t + p.ph)) * (p.z > 0.85 ? 0.35 : 0.8); const x = p.x - pmx * 20 * p.z, y = p.y - pmy * 12 * p.z; const g = fx.createRadialGradient(x, y, 0, x, y, r * 3); g.addColorStop(0, `rgba(255,228,170,${a})`); g.addColorStop(1, 'rgba(255,228,170,0)'); fx.fillStyle = g; fx.fillRect(x - r * 3, y - r * 3, r * 6, r * 6); });
    // foxfire wisps near the lantern road (pale, cool, a little eerie)
    P.wisps.forEach((w, i) => { const tt = t * w.sp + w.ph; const x = (w.sx + Math.sin(tt) * 60 + Math.sin(tt * 2.3) * 14 - cam.x * 0.62) * sc + ox - pmx * 18, y = (w.sy + Math.cos(tt * 0.8) * 30 - cam.y * 0.62) * sc + oy; const a = (0.35 + 0.3 * Math.sin(tt * 3)) * (0.5 + PL.glow * 0.5); const r = w.r * sc * 6; const g = fx.createRadialGradient(x, y, 0, x, y, r); g.addColorStop(0, `rgba(200,230,255,${a})`); g.addColorStop(0.25, `rgba(140,190,255,${a * 0.35})`); g.addColorStop(1, 'rgba(120,170,255,0)'); fx.fillStyle = g; fx.fillRect(x - r, y - r, r * 2, r * 2); });
    fx.globalCompositeOperation = 'source-over';
    // petals: 3D tumble (width flips), wind gusts
    const wind = Math.sin(t * 0.21) * 0.6 + Math.sin(t * 0.07) * 0.4, pAmt = hall === 'mountain' ? 0.3 : hall === 'ward' && state.focus ? 0.15 : 1;
    P.petals.forEach((p, i) => {
      if (i > P.petals.length * pAmt) return;
      if (!still) { p.x += (p.vx + wind * 0.8) * k * p.z * calm; p.y += p.vy * k * p.z * calm; p.rot += p.spin * k; p.flip += p.fs * k; if (p.y > vh + 20 || p.x < -40) Object.assign(p, newPetal(false), { x: Math.random() * vw * 1.3 }); }
      const s = 3 + p.z * 5, fw = Math.abs(Math.cos(p.flip)); fx.save(); fx.translate(p.x - pmx * 30 * p.z, p.y - pmy * 16 * p.z); fx.rotate(p.rot); fx.scale(fw * 0.9 + 0.1, 1);
      fx.fillStyle = `rgba(${242 - p.z * 10 | 0},${200 + fw * 20 | 0},${210 + fw * 15 | 0},${0.5 + p.z * 0.4})`; fx.beginPath(); fx.moveTo(0, -s); fx.bezierCurveTo(s * 0.9, -s * 0.6, s * 0.7, s * 0.7, 0, s); fx.bezierCurveTo(-s * 0.7, s * 0.7, -s * 0.9, -s * 0.6, 0, -s); fx.fill(); fx.restore();
    });
    // mountain: snow + wind streaks
    if (hall === 'mountain') { fx.fillStyle = 'rgba(236,240,250,.7)'; P.snow.forEach((s) => { if (!still) { s.x += (-1.2 - wind) * s.z * k; s.y += 0.8 * s.z * k; if (s.y > vh) s.y = -5; if (s.x < -5) s.x = vw + 5; } fx.globalAlpha = s.z * 0.8; fx.beginPath(); fx.arc(s.x, s.y, s.z * 1.6, 0, 7); fx.fill(); }); fx.globalAlpha = 1; }
    // pond ripples
    if (hall === 'pond' && !still && Math.random() < 0.012) W.ripple(vw * (0.15 + Math.random() * 0.7), hzY + (vh - hzY) * (0.3 + Math.random() * 0.6));
    P.ripples = P.ripples.filter((r) => { r.r += (r.big ? 1.6 : 0.9) * k; r.a *= 0.985; fx.strokeStyle = `rgba(220,226,245,${r.a})`; fx.lineWidth = 1; for (let j = 0; j < 3; j++) { const rr = r.r - j * 14; if (rr > 0) { fx.beginPath(); fx.ellipse(r.x, r.y, rr * 2.2, rr * 0.5, 0, 0, 7); fx.stroke(); } } return r.a > 0.02; });
    // shooting stars (archive more often, home rarely)
    if (!still && Math.random() < (hall === 'archive' ? 0.006 : 0.0012) * PL.stars) W.shoot();
    P.stars = P.stars.filter((s) => { s.x += s.vx * k; s.y += s.vy * k; s.life -= 0.012 * k; const g = fx.createLinearGradient(s.x, s.y, s.x - s.vx * 12, s.y - s.vy * 12); g.addColorStop(0, `rgba(255,245,220,${s.life})`); g.addColorStop(1, 'rgba(255,245,220,0)'); fx.strokeStyle = g; fx.lineWidth = 1.4; fx.beginPath(); fx.moveTo(s.x, s.y); fx.lineTo(s.x - s.vx * 12, s.y - s.vy * 12); fx.stroke(); return s.life > 0; });
  }

  /* ——— input ——— */
  addEventListener('pointermove', (e) => {
    mx = e.clientX / vw - 0.5; my = e.clientY / vh - 0.5;
    if (W._gate && state.hall === 'home') { const g = W._gate, hot = e.clientX > g.x0 && e.clientX < g.x1 && e.clientY > g.y0 && e.clientY < g.y1 && !e.target.closest('a,button,.panel,.hero-copy>*'); if (hot !== W._gateHot) { W._gateHot = hot; document.body.style.cursor = hot ? 'pointer' : ''; if (hot) Z.sfx('hover'); } }
  }, { passive: true });
  addEventListener('click', (e) => { if (W._gateHot && state.hall === 'home' && scrollY < innerHeight * 0.5) { Z.sfx('gate'); location.hash = '#/sanctuary'; W._gateHot = false; document.body.style.cursor = ''; } });
  if (window.DeviceOrientationEvent && !Z.fine) addEventListener('deviceorientation', (e) => { if (e.gamma == null) return; mx = Z.clamp(e.gamma / 40, -0.5, 0.5); my = Z.clamp((e.beta - 45) / 60, -0.5, 0.5); }, { passive: true });
  let rT; addEventListener('resize', () => { clearTimeout(rT); rT = setTimeout(() => { if (Z.mobile && innerWidth === vw && Math.abs(innerHeight - vh) < 420) return; resize(); }, 160); });
  document.addEventListener('visibilitychange', () => { const was = running; running = !document.hidden; if (running && !was) { last = performance.now(); requestAnimationFrame(draw); } });

  W.init = () => { if (!initGL()) skyCv.getContext('2d'); resize(); requestAnimationFrame(draw); };
  W.rebuild = resize;
  W.setLit = (n) => { state.lit = n; W._dirty = true; };
  W.setWindows = (f) => { state.windows = Z.clamp(f, 0, 1); W._dirty = true; };
  W.setScroll = (k) => { state.scrollK = k; };
  W.setFocus = (on) => { state.focus = on; };
  W.dirty = () => { W._dirty = true; };
})();
