//! The painter: turns layers of SDF shapes into a soft-shaded, outlined, anti-aliased RGBA image.
//! Look: anime cel shading (two soft tones + a deep tone), fur clumps from the tuft field, fine strand lines,
//! a cool moonlit rim light and a thin coloured line art.

use crate::math::*;
use crate::sdf::*;

pub type Col = [f32; 3];

pub fn hex(h: u32) -> Col {
    [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}
#[inline]
pub fn cmix(a: Col, b: Col, t: f32) -> Col {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// A material: lit colour, shadow colour, deep colour and line colour.
#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub lit: Col,
    pub shade: Col,
    pub deep: Col,
    pub line: Col,
    /// optional gradient towards a second material along the prim's t parameter: (start t, end t, other)
    pub grad: Option<(f32, f32, u8)>,
}

pub struct Palette {
    pub mats: Vec<Mat>,
}

#[derive(Clone, Debug)]
pub enum Fill {
    Solid(Col),
    /// vertical gradient from y0 (c0) to y1 (c1)
    VGrad { y0: f32, y1: f32, c0: Col, c1: Col },
    /// radial gradient around c, radius r
    Radial { c: V2, r: f32, c0: Col, c1: Col },
}
impl Fill {
    #[inline]
    fn at(&self, p: V2) -> Col {
        match self {
            Fill::Solid(c) => *c,
            Fill::VGrad { y0, y1, c0, c1 } => cmix(*c0, *c1, clamp01((p.y - y0) / (y1 - y0))),
            Fill::Radial { c, r, c0, c1 } => cmix(*c0, *c1, clamp01((p - *c).len() / r)),
        }
    }
}

/// Paint on top of a layer: a shape, optionally clipped, with soft edges; `shaded` decals get the layer's light.
#[derive(Clone, Debug)]
pub struct Decal {
    pub shape: Group,
    pub clip: Option<Group>,
    pub fill: Fill,
    pub alpha: f32,
    /// edge softness in units (0 = crisp anti-aliased)
    pub soft: f32,
    pub line: Option<(Col, f32)>,
    pub shaded: bool,
    /// clip to the layer's own silhouette
    pub inside: bool,
}

impl Decal {
    pub fn new(mut shape: Group, fill: Fill) -> Self {
        shape.prepare();
        Decal { shape, clip: None, fill, alpha: 1.0, soft: 0.0, line: None, shaded: false, inside: true }
    }
    pub fn clip(mut self, mut g: Group) -> Self {
        g.prepare();
        self.clip = Some(g);
        self
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.alpha = a;
        self
    }
    pub fn soft(mut self, s: f32) -> Self {
        self.soft = s;
        self
    }
    pub fn line(mut self, c: Col, w: f32) -> Self {
        self.line = Some((c, w));
        self
    }
    pub fn shaded(mut self) -> Self {
        self.shaded = true;
        self
    }
    pub fn free(mut self) -> Self {
        self.inside = false;
        self
    }
}

pub struct Layer {
    pub g: Group,
    /// bulge radius for the fake 3D normal (bigger = rounder, softer shading)
    pub bulge: f32,
    /// line width in units (0 = no outline)
    pub line_w: f32,
    pub pre: Vec<Decal>,
    pub post: Vec<Decal>,
    /// soft contact shadow cast on what is already drawn: (offset, radius, strength)
    pub cast: Option<(V2, f32, f32)>,
    /// fur strand lines strength (0..1)
    pub strands: f32,
    pub opacity: f32,
}

impl Layer {
    pub fn new(mut g: Group) -> Self {
        g.prepare();
        Layer { g, bulge: 16.0, line_w: 1.3, pre: vec![], post: vec![], cast: None, strands: 0.55, opacity: 1.0 }
    }
}

/// premultiplied RGBA, f32
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 4]>,
    /// pixels per unit
    pub scale: f32,
    /// model -> canvas: p_canvas_units = (p - pivot) * squash + pivot + offset; `flip` mirrors around stage centre
    pub xf: Xf,
}

#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub pivot: V2,
    pub sx: f32,
    pub sy: f32,
    pub off: V2,
    pub flip_w: Option<f32>,
}
impl Default for Xf {
    fn default() -> Self {
        Xf { pivot: v(0.0, 0.0), sx: 1.0, sy: 1.0, off: v(0.0, 0.0), flip_w: None }
    }
}
impl Xf {
    /// canvas units -> model units
    #[inline]
    fn inv(&self, q: V2) -> V2 {
        let mut q = q;
        if let Some(w) = self.flip_w {
            q.x = w - q.x;
        }
        let q = q - self.off - self.pivot;
        v(q.x / self.sx, q.y / self.sy) + self.pivot
    }
    pub fn fwd(&self, p: V2) -> V2 {
        let q = p - self.pivot;
        let mut r = v(q.x * self.sx, q.y * self.sy) + self.pivot + self.off;
        if let Some(w) = self.flip_w {
            r.x = w - r.x;
        }
        r
    }
}

const LIGHT: [f32; 3] = [-0.48, -0.62, 0.62];

impl Canvas {
    pub fn new(w: usize, h: usize, scale: f32) -> Self {
        Canvas { w, h, px: vec![[0.0; 4]; w * h], scale, xf: Xf::default() }
    }

    pub fn clear(&mut self) {
        for p in &mut self.px {
            *p = [0.0; 4];
        }
    }

    /// pixel rectangle covering a model-space box
    fn rect(&self, lo: V2, hi: V2, pad: f32) -> (usize, usize, usize, usize) {
        let mut a = v(1e9, 1e9);
        let mut b = v(-1e9, -1e9);
        for c in [lo, hi, v(lo.x, hi.y), v(hi.x, lo.y)] {
            let q = self.xf.fwd(c) * self.scale;
            a = v(a.x.min(q.x), a.y.min(q.y));
            b = v(b.x.max(q.x), b.y.max(q.y));
        }
        let p = pad * self.scale;
        let x0 = (a.x - p).floor().max(0.0) as usize;
        let y0 = (a.y - p).floor().max(0.0) as usize;
        let x1 = ((b.x + p).ceil().max(0.0) as usize).min(self.w);
        let y1 = ((b.y + p).ceil().max(0.0) as usize).min(self.h);
        (x0, y0, x1, y1)
    }

    /// soft ellipse shadow on the ground
    pub fn ground_shadow(&mut self, c: V2, rx: f32, ry: f32, a: f32) {
        let (x0, y0, x1, y1) = self.rect(c - v(rx * 1.6, ry * 1.6), c + v(rx * 1.6, ry * 1.6), 2.0);
        for y in y0..y1 {
            for x in x0..x1 {
                let q = self.xf.inv(v((x as f32 + 0.5) / self.scale, (y as f32 + 0.5) / self.scale));
                let d = v((q.x - c.x) / rx, (q.y - c.y) / ry).len();
                let s = (1.0 - smoothstep(0.2, 1.25, d)) * a;
                if s > 0.0 {
                    let px = &mut self.px[y * self.w + x];
                    let col = [0.02, 0.03, 0.08];
                    for i in 0..3 {
                        px[i] = px[i] * (1.0 - s) + col[i] * s;
                    }
                    px[3] = px[3] * (1.0 - s) + s;
                }
            }
        }
    }

    pub fn draw(&mut self, layer: &Layer, pal: &Palette) {
        self.draw_all(std::slice::from_ref(layer), pal);
    }

    /// Draw every layer (back to front). Rows are split into bands shared out over threads once per frame;
    /// each band draws all layers in order, so there is no per-layer thread start-up.
    pub fn draw_all(&mut self, layers: &[Layer], pal: &Palette) {
        let scale = self.scale;
        let xf = self.xf;
        let w = self.w;
        struct Info {
            r: (usize, usize, usize, usize),
            so: (i32, i32),
        }
        let infos: Vec<Option<Info>> = layers
            .iter()
            .map(|l| {
                if l.g.prims.is_empty() {
                    return None;
                }
                let (lo, hi) = l.g.bbox();
                let (x0, y0, x1, y1) = self.rect(lo, hi, l.line_w + 2.0);
                if x1 <= x0 || y1 <= y0 {
                    return None;
                }
                let so = match l.cast {
                    Some((off, _, _)) => {
                        let a = xf.fwd(lo) * scale;
                        let b = xf.fwd(lo - off) * scale;
                        ((a.x - b.x).round() as i32, (a.y - b.y).round() as i32)
                    }
                    None => (0, 0),
                };
                // the shadow reaches beyond the shape by its offset + radius
                let (x0, y0, x1, y1) = if let Some((off, rr, _)) = l.cast {
                    self.rect(lo, hi + off.mulv(v(1.0, 1.0)), l.line_w + 2.0 + rr + off.len())
                } else {
                    (x0, y0, x1, y1)
                };
                Some(Info { r: (x0, y0, x1, y1), so })
            })
            .collect();
        let pux = 1.0 / (scale * xf.sx.abs().max(0.01));
        let puy = 1.0 / (scale * xf.sy.abs().max(0.01));
        let ppu = 1.0 / pux.max(puy);
        let band_h = 6usize;
        let nthreads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        let mut buckets: Vec<Vec<(usize, &mut [[f32; 4]])>> = (0..nthreads).map(|_| vec![]).collect();
        for (bi, band) in self.px.chunks_mut(w * band_h).enumerate() {
            buckets[bi % nthreads].push((bi * band_h, band));
        }
        let infos = &infos;
        std::thread::scope(|s| {
            for bucket in buckets {
                s.spawn(move || {
                    let mut field: Vec<Hit> = vec![];
                    for (ya, band) in bucket {
                        let bh = band.len() / w;
                        let yb = ya + bh; // exclusive
                        for (li, layer) in layers.iter().enumerate() {
                            let Some(info) = &infos[li] else { continue };
                            let (x0, y0, x1, y1) = info.r;
                            let ys = ya.max(y0);
                            let ye = yb.min(y1);
                            if ys >= ye {
                                continue;
                            }
                            let (sox, soy) = info.so;
                            // field rect: pixels [fx0, fx1] x [fy0, fy1] incl. +1 for gradients and the shadow offset
                            let fx0 = x0 as i32 - sox.max(0);
                            let fx1 = x1 as i32 + 1 + (-sox).max(0);
                            let fy0 = ys as i32 - soy.max(0);
                            let fy1 = ye as i32 + 1 + (-soy).max(0);
                            let fw = (fx1 - fx0 + 1) as usize;
                            let fh = (fy1 - fy0 + 1) as usize;
                            field.clear();
                            field.reserve(fw * fh);
                            for y in fy0..=fy1 {
                                for x in fx0..=fx1 {
                                    let q = xf.inv(v((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale));
                                    field.push(layer.g.hit(q));
                                }
                            }
                            let at = |x: i32, y: i32| (y - fy0) as usize * fw + (x - fx0) as usize;
                            for y in ys..ye {
                                let row = &mut band[(y - ya) * w..(y - ya + 1) * w];
                                for x in x0..x1 {
                                    let (xi, yi) = (x as i32, y as i32);
                                    let i = at(xi, yi);
                                    let h = field[i];
                                    let gx = (field[i + 1].d - h.d) / pux;
                                    let gy = (field[i + fw].d - h.d) / puy;
                                    let sd = if layer.cast.is_some() { Some(field[at(xi - sox, yi - soy)].d) } else { None };
                                    let q = xf.inv(v((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale));
                                    shade_px(&mut row[x], q, h, gx, gy, sd, layer, pal, ppu);
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    /// premultiplied -> straight RGBA8
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            let a = p[3].clamp(0.0, 1.0);
            if a <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            for i in 0..3 {
                out.push(((p[i] / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
            out.push((a * 255.0 + 0.5) as u8);
        }
        out
    }
}

#[inline]
fn over(dst: &mut [f32; 4], c: Col, a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.min(1.0);
    for i in 0..3 {
        dst[i] = c[i] * a + dst[i] * (1.0 - a);
    }
    dst[3] = a + dst[3] * (1.0 - a);
}

#[inline]
fn cover(d: f32, px: f32, soft: f32) -> f32 {
    let w = px + soft;
    clamp01(0.5 - d / w)
}

fn mat_cols(pal: &Palette, h: &Hit) -> (Col, Col, Col, Col) {
    let m = pal.mats[h.mat as usize];
    if let Some((t0, t1, other)) = m.grad {
        let o = pal.mats[other as usize];
        let k = smoothstep(t0, t1, h.t);
        return (cmix(m.lit, o.lit, k), cmix(m.shade, o.shade, k), cmix(m.deep, o.deep, k), cmix(m.line, o.line, k));
    }
    (m.lit, m.shade, m.deep, m.line)
}

#[allow(clippy::too_many_arguments)]
fn shade_px(dst: &mut [f32; 4], p: V2, h: Hit, gx: f32, gy: f32, sd: Option<f32>, layer: &Layer, pal: &Palette, ppu: f32) {
    let pxu = 1.0 / ppu; // one pixel in units
    let d = h.d;
    if d > layer.line_w + 2.0 * pxu && layer.cast.is_none() {
        return;
    }
    // contact shadow onto what is below
    if let (Some((_, r, k)), Some(sd)) = (layer.cast, sd) {
        if sd < r && d > -pxu {
            let s = (1.0 - smoothstep(-r * 0.3, r, sd)) * k * clamp01(0.5 + d / pxu);
            if s > 0.0 && dst[3] > 0.0 {
                let tint = [0.50, 0.53, 0.74];
                for i in 0..3 {
                    dst[i] *= mix(1.0, tint[i], s);
                }
            }
        }
    }
    let lw = layer.line_w;
    let outer = d - lw * 0.5;
    let cov = cover(outer, pxu, 0.0) * layer.opacity;
    if cov <= 0.0 {
        return;
    }
    let (mut lit, mut shade, deep, line) = mat_cols(pal, &h);

    // normal from an inflated height field
    let r = layer.bulge;
    let inw = (-d).max(0.0);
    let q = clamp01(inw / r);
    // height h(q) = sqrt(1-(1-q)^2); dh/dd = -(1-q)/sqrt(...) / r
    let hq = (1.0 - (1.0 - q) * (1.0 - q)).max(1e-4).sqrt();
    let slope = if q < 1.0 { (1.0 - q) / hq } else { 0.0 };
    let n = {
        let nx = gx * slope;
        let ny = gy * slope;
        let l = (nx * nx + ny * ny + 1.0).sqrt();
        [nx / l, ny / l, 1.0 / l]
    };
    let ll = {
        let l = (LIGHT[0] * LIGHT[0] + LIGHT[1] * LIGHT[1] + LIGHT[2] * LIGHT[2]).sqrt();
        [LIGHT[0] / l, LIGHT[1] / l, LIGHT[2] / l]
    };
    let lam = n[0] * ll[0] + n[1] * ll[1] + n[2] * ll[2];

    // pre decals (painted, then lit)
    let mut decal_line: Option<(Col, f32)> = None;
    for dc in &layer.pre {
        let (a, la) = decal_cov(dc, p, pxu, d);
        if a > 0.0 {
            let c = dc.fill.at(p);
            lit = cmix(lit, c, a);
            shade = cmix(shade, mul(c, [0.86, 0.80, 0.90]), a);
        }
        if let (Some((lc, _)), true) = (dc.line, la > 0.0) {
            decal_line = Some((lc, la));
        }
    }

    // anime soft cel: lit / shade / deep
    let tone = smoothstep(0.40, 0.56, lam);
    let deep_k = 1.0 - smoothstep(-0.05, 0.18, lam);
    let mut col = cmix(shade, lit, tone);
    col = cmix(col, deep, deep_k * 0.55);

    // fur strands: thin darker lines at tuft valleys, near the edge, following the tufts
    if layer.strands > 0.0 && !h.u.is_nan() {
        let idx = h.u.floor();
        let f = h.u - idx;
        let reach = 2.5 + 5.0 * hash1(idx * 3.1 + 1.7);
        let depth = clamp01(1.0 - inw / reach);
        let lw_u = (0.05 + 0.35 * pxu / 6.0).min(0.14);
        let line_k = 1.0 - smoothstep(0.0, lw_u, f);
        let s = line_k * depth * depth * layer.strands * (0.35 + 0.65 * (1.0 - tone));
        col = cmix(col, shade, s * 0.8);
        // soft clump highlight on the lit side of each tuft
        let hl = smoothstep(0.45, 0.8, f) * (1.0 - smoothstep(0.8, 1.0, f)) * depth * tone * 0.18;
        col = cmix(col, [1.0, 1.0, 1.0], hl);
    }

    // rim light (cool moon) on edges facing away from the key light
    let rim = (1.0 - smoothstep(0.0, 3.2, inw)) * clamp01(-(n[0] * ll[0] + n[1] * ll[1]) * 2.2) * 0.55;
    col = cmix(col, [0.80, 0.88, 1.0], rim * (1.0 - tone * 0.4));

    // post decals (eyes etc.), unlit
    for dc in &layer.post {
        let (a, la) = decal_cov(dc, p, pxu, d);
        if a > 0.0 {
            let c = dc.fill.at(p);
            let c = if dc.shaded { cmix(mul(c, [0.82, 0.80, 0.92]), c, 0.35 + 0.65 * tone) } else { c };
            col = cmix(col, c, a);
        }
        if let Some((lc, _)) = dc.line {
            if la > 0.0 {
                col = cmix(col, lc, la);
            }
        }
    }
    if let Some((lc, la)) = decal_line {
        col = cmix(col, lc, la);
    }

    // outline
    if lw > 0.0 {
        let la = clamp01((lw * 0.5 - (d.abs())) / pxu + 0.5);
        let inner_fade = 1.0;
        col = cmix(col, line, la * inner_fade);
    }
    over(dst, col, cov);
}

#[inline]
fn mul(a: Col, b: Col) -> Col {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

/// (fill alpha, line alpha) of a decal at p
#[inline]
fn decal_cov(dc: &Decal, p: V2, pxu: f32, layer_d: f32) -> (f32, f32) {
    let (lo, hi) = dc.shape.bbox();
    let m = dc.soft + 2.0 + dc.line.map(|l| l.1).unwrap_or(0.0);
    if p.x < lo.x - m || p.y < lo.y - m || p.x > hi.x + m || p.y > hi.y + m {
        return (0.0, 0.0);
    }
    let mut d = dc.shape.d(p);
    if let Some(c) = &dc.clip {
        d = d.max(c.d(p));
    }
    if dc.inside {
        d = d.max(layer_d);
    }
    let a = cover(d, pxu, dc.soft) * dc.alpha;
    let la = match dc.line {
        Some((_, w)) => clamp01((w * 0.5 - (d + w * 0.5).abs()) / pxu + 0.5) * dc.alpha,
        None => 0.0,
    };
    (a, la)
}
