//! The opening scene (Dec 2026): the first time Zenko's window opens after a launch, mist parts over the valley, you
//! glide through a torii gate to the shrine, and her name is painted in one brushstroke with her seal beside it.
//! Then the window's page comes up through it. Platform free: every frame goes into a plain pixel buffer.

use crate::world::{self, Scene, View, World, blend_row, mix};
use tiny_skia::{BlendMode, Color, FillRule, GradientStop, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Point, RadialGradient,
                Rect, SpreadMode, Stroke, Transform};

/// how long it all takes (s), and when the page starts to come through
pub const LEN: f64 = 3.9;
pub const FADE: f64 = 3.3;
const INK: (f64, f64) = (1.55, 2.75);

pub struct Opening {
    v: View,
    world: World,
    /// a soft puff of mist (premultiplied, in the buffer's colour order)
    puff: Vec<u8>,
    pw: usize,
    ph: usize,
    mist: [u8; 3],
    ink: Pixmap,
    /// the name's stroke: (x, y, width) along it, and how much of it is painted
    path: Vec<(f32, f32, f32)>,
    done: usize,
    box_: (usize, usize),
    shu: [u8; 3],
}

/// "Zenko" written without lifting the brush: x to the right, y up (0 the line the letters stand on)
const NAME: [(f32, f32); 62] = [
    (0.02, 1.62), (0.22, 1.82), (0.60, 1.74), (1.02, 1.84), (0.80, 1.30), (0.42, 0.62), (0.08, 0.06), (0.40, 0.12), (0.82, 0.02), (1.12, 0.14),
    (1.40, 0.46), (1.68, 0.84), (1.60, 1.08), (1.42, 1.00), (1.32, 0.62), (1.40, 0.18), (1.62, 0.02), (1.90, 0.22),
    (2.06, 0.66), (2.14, 0.98), (2.12, 0.50), (2.08, 0.06), (2.16, 0.54), (2.38, 0.94), (2.58, 0.92), (2.62, 0.50), (2.64, 0.12), (2.80, 0.04),
    (3.00, 0.42), (3.20, 1.20), (3.34, 1.92), (3.22, 2.08), (3.12, 1.72), (3.10, 0.90), (3.08, 0.06), (3.14, 0.50), (3.38, 0.94), (3.58, 0.92),
    (3.52, 0.66), (3.26, 0.52), (3.42, 0.34), (3.62, 0.08), (3.80, 0.06),
    (4.00, 0.36), (4.18, 0.82), (4.42, 1.04), (4.24, 1.02), (4.06, 0.66), (4.10, 0.20), (4.34, 0.02), (4.62, 0.20), (4.72, 0.62), (4.60, 0.98), (4.42, 1.02),
    (4.40, 0.86), (4.66, 0.80), (4.98, 0.92), (5.30, 0.98), (5.62, 0.90), (5.92, 0.78), (6.16, 0.72), (6.34, 0.72),
];

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// the stroke as close points with the brush's width: heavy coming down, light going up, tapering at both ends
fn strokes(x: f32, y: f32, s: f32) -> Vec<(f32, f32, f32)> {
    let p = &NAME;
    let at = |i: i32| p[i.clamp(0, p.len() as i32 - 1) as usize];
    let mut raw = vec![];
    for i in 0..p.len() as i32 - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..14 {
            let t = k as f32 / 14.0;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            raw.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    let n = raw.len();
    let mut w = 0.12f32;
    (0..n).map(|i| {
        let q = raw[(i + 1).min(n - 1)];
        let (dx, dy) = (q.0 - raw[i].0, q.1 - raw[i].1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        let down = (-dy / l).max(0.0);
        let want = 0.060 + 0.115 * down + 0.03 * (dx / l).abs();
        w += (want - w) * 0.16;
        let k = i as f32 / n as f32;
        let end = (k / 0.015).min(1.0).min(((1.0 - k) / 0.10).powf(0.8)).max(0.10);
        // the letters lean a little
        (x + (raw[i].0 + raw[i].1 * 0.16) * s, y - raw[i].1 * s, w * end * s)
    }).collect()
}

impl Opening {
    pub fn new(w: usize, h: usize, scene: &Scene, bgr: bool) -> Opening {
        let v = View::full(w, h, bgr);
        let world = world::paint("home", &v, scene);
        let pal = world::Pal::of(scene);
        let mist = mix(pal.hor, [236, 240, 250], 0.42);
        let (pw, ph) = (w * 7 / 10, h * 6 / 10);
        let mut pm = Pixmap::new(pw.max(1) as u32, ph.max(1) as u32).unwrap();
        let (cx, cy) = (pw as f32 / 2.0, ph as f32 / 2.0);
        for (dx, dy, k, a) in [(0.0, 0.0, 1.0, 0.62), (-0.42, 0.14, 0.55, 0.42), (0.40, -0.10, 0.58, 0.40), (0.10, 0.30, 0.6, 0.30)] {
            let (r, x, y) = (cx * k, cx + dx * cx, cy + dy * cy);
            let c = |a: f32| Color::from_rgba8(mist[0], mist[1], mist[2], (a * 255.0) as u8);
            let t = Transform::from_scale(1.0, cy / cx).post_translate(x, y);
            let stops = vec![GradientStop::new(0.0, c(a)), GradientStop::new(0.5, c(a * 0.45)), GradientStop::new(1.0, c(0.0))];
            if let Some(sh) = RadialGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, 0.0), r.max(1.0), stops, SpreadMode::Pad, t) {
                let mut p = Paint::default();
                p.shader = sh;
                pm.fill_rect(Rect::from_xywh(0.0, 0.0, pw as f32, ph as f32).unwrap(), &p, Transform::identity(), None);
            }
        }
        let mut puff = pm.take();
        if bgr {
            puff.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        }
        // the name across the middle, a little above it
        let s = (w as f32 * 0.52 / 6.4).min(h as f32 * 0.15);
        let path = strokes((w as f32 - 6.4 * s) / 2.0, h as f32 * 0.52, s);
        let y0 = (h as f32 * 0.52 - 2.6 * s).max(0.0) as usize;
        let y1 = ((h as f32 * 0.52 + 0.9 * s) as usize).min(h);
        Opening { v, world, puff, pw, ph, mist, ink: Pixmap::new(w as u32, h as u32).unwrap(), path, done: 0, box_: (y0, y1), shu: [200, 58, 44] }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.v.w, self.v.h)
    }

    fn put(&self, buf: &mut [u8], stride: usize, src: &[u8], sw: usize, sh: usize, x: i32, y: i32, alpha: u32) {
        if alpha == 0 {
            return;
        }
        for r in 0..sh as i32 {
            let yy = y + r;
            if yy < 0 || yy >= self.v.h as i32 {
                continue;
            }
            let (a, b) = ((-x).max(0), (self.v.w as i32 - x).min(sw as i32));
            if b <= a {
                return;
            }
            let o = yy as usize * stride + (x + a) as usize * 4;
            let i = (r as usize * sw + a as usize) * 4;
            let n = (b - a) as usize * 4;
            blend_row(&mut buf[o..o + n], &src[i..i + n], alpha);
        }
    }

    /// the brush moves on to `upto` points
    fn brush(&mut self, upto: usize) {
        let upto = upto.min(self.path.len());
        let mut p = Paint::default();
        p.anti_alias = true;
        let bgr = self.v.bgr;
        let col = |c: [u8; 3], a: u8| if bgr { Color::from_rgba8(c[2], c[1], c[0], a) } else { Color::from_rgba8(c[0], c[1], c[2], a) };
        for i in self.done.max(1)..upto {
            let (a, b) = (self.path[i - 1], self.path[i]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            let Some(path) = pb.finish() else { continue };
            p.blend_mode = BlendMode::SourceOver;
            p.set_color(col([250, 243, 226], 255));
            let st = Stroke { width: b.2.max(0.8), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            self.ink.stroke_path(&path, &p, &st, Transform::identity(), None);
            // where the brush runs dry its hairs leave gaps: more of them towards the end of the name
            let k = i as f32 / self.path.len() as f32;
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(1e-3);
            let dry = ((k - 0.72) / 0.28).max(0.0) + 0.6 * ((i as f32 * 0.021).sin() * 3.0 - 2.2).max(0.0);
            if dry > 0.0 {
                p.blend_mode = BlendMode::DestinationOut;
                for j in 0..6 {
                    let off = ((j as f32 + 0.5) / 6.0 - 0.5) * b.2 * 0.92;
                    let gap = ((i as f32 * (0.05 + 0.011 * j as f32) + j as f32 * 1.7).sin() * 0.5 + 0.5) * dry;
                    if gap < 0.28 {
                        continue;
                    }
                    let (ox, oy) = (-dy / l * off, dx / l * off);
                    let mut pb = PathBuilder::new();
                    pb.move_to(a.0 + ox, a.1 + oy);
                    pb.line_to(b.0 + ox, b.1 + oy);
                    p.set_color(Color::from_rgba8(0, 0, 0, (gap.min(0.9) * 235.0) as u8));
                    if let Some(path) = pb.finish() {
                        self.ink.stroke_path(&path, &p, &Stroke { width: (b.2 * 0.06).max(0.6), ..Stroke::default() }, Transform::identity(), None);
                    }
                }
            }
        }
        self.done = self.done.max(upto);
    }

    /// her seal: a vermilion square with a fox's face cut out of it
    fn seal(&self, buf: &mut [u8], stride: usize, k: f64) {
        let s = (self.v.h as f32 * 0.075).max(30.0);
        let zoom = 1.0 + 0.45 * (1.0 - smooth(k)) as f32;
        let end = self.path[self.path.len() - 1];
        let (cx, cy) = (end.0 - s * 0.2, end.1 - s * 1.35);
        let n = (s * 2.2) as u32;
        let Some(mut pm) = Pixmap::new(n, n) else { return };
        let c = n as f32 / 2.0;
        let t = Transform::from_scale(zoom, zoom).post_rotate(-4.0).post_translate(c, c);
        let col = |c: [u8; 3]| if self.v.bgr { Color::from_rgba8(c[2], c[1], c[0], 255) } else { Color::from_rgba8(c[0], c[1], c[2], 255) };
        let h = s / 2.0;
        let mut p = Paint::default();
        p.anti_alias = true;
        p.set_color(col(self.shu));
        let mut pb = PathBuilder::new();
        let r = h * 0.22;
        pb.move_to(-h + r, -h);
        pb.line_to(h - r, -h * 0.97);
        pb.quad_to(h, -h, h, -h + r);
        pb.line_to(h * 0.97, h - r);
        pb.quad_to(h, h, h - r, h);
        pb.line_to(-h + r, h * 0.98);
        pb.quad_to(-h, h, -h, h - r);
        pb.line_to(-h * 0.98, -h + r);
        pb.quad_to(-h, -h, -h + r, -h);
        pb.close();
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, &p, FillRule::Winding, t, None);
        }
        p.set_color(col([252, 244, 230]));
        let f = |pts: &[(f32, f32)], pm: &mut Pixmap, p: &Paint| {
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0 * h, pts[0].1 * h);
            pts[1..].iter().for_each(|q| pb.line_to(q.0 * h, q.1 * h));
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, p, FillRule::Winding, t, None);
            }
        };
        f(&[(-0.62, -0.72), (-0.22, -0.30), (0.22, -0.30), (0.62, -0.72), (0.66, 0.02), (0.30, 0.46), (0.0, 0.70), (-0.30, 0.46), (-0.66, 0.02)], &mut pm, &p);
        p.set_color(col(self.shu));
        f(&[(-0.50, -0.02), (-0.18, 0.14), (-0.42, 0.16)], &mut pm, &p);
        f(&[(0.50, -0.02), (0.18, 0.14), (0.42, 0.16)], &mut pm, &p);
        f(&[(-0.09, 0.44), (0.09, 0.44), (0.0, 0.56)], &mut pm, &p);
        f(&[(0.0, -0.26), (0.07, -0.10), (0.0, 0.04), (-0.07, -0.10)], &mut pm, &p);
        self.put(buf, stride, pm.data(), n as usize, n as usize, (cx - c) as i32, (cy - c) as i32, (smooth(k * 2.0) * 255.0) as u32);
    }

    /// the frame at `t` seconds into `buf`; `page` (its pixels, bytes a row) is the window it opens onto and comes
    /// through from FADE on. False once it is over.
    pub fn frame(&mut self, t: f64, buf: &mut [u8], stride: usize, page: (&[u8], usize)) -> bool {
        let (w, h) = (self.v.w, self.v.h);
        if t >= LEN {
            return false;
        }
        // the valley, the camera sinking to the water
        let lift = 22.0 * (1.0 - smooth(t / 2.6)) as f32;
        crate::stage::bands(buf, stride, h, |y0, y1, part| {
            for l in &self.world.layers {
                l.blend_rows(part, stride, self.v, (0.0, lift * l.depth), 255, y0, y1);
            }
        });
        // the gate comes up and passes on both sides
        let g = ((t - 0.25) / 1.85).clamp(0.0, 1.0);
        if t < 2.15 {
            let k = (0.30 + 3.1 * g.powf(2.6)) as f32;
            let pal = &self.world;
            let (layer, _) = world::gate(&self.v, w as f32 / 2.0, self.v.horizon + h as f32 * 0.10 * k, h as f32 * k, pal);
            let a = (smooth((t - 0.2) / 0.5) * 255.0) as u32;
            layer.blend(buf, stride, self.v, (0.0, 0.0), a);
        }
        // the mist: a white-out that thins, and banks rolling away to both sides
        let fog = 1.0 - smooth(t / 1.1);
        if fog > 0.0 {
            let (a, m) = ((fog * 256.0) as u32, if self.v.bgr { [self.mist[2], self.mist[1], self.mist[0]] } else { self.mist });
            for y in 0..h {
                for d in buf[y * stride..y * stride + w * 4].chunks_exact_mut(4) {
                    for c in 0..3 {
                        d[c] = ((d[c] as u32 * (256 - a) + m[c] as u32 * a) >> 8) as u8;
                    }
                }
            }
        }
        let out = smooth((t - 0.15) / 2.2);
        let ma = ((1.0 - smooth((t - 0.9) / 1.5)) * 255.0) as u32;
        for (i, (sx, sy)) in [(-0.10, 0.10), (0.42, 0.02), (0.05, 0.38), (0.50, 0.42), (-0.16, 0.60), (0.34, 0.66)].into_iter().enumerate() {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let x = (sx + side * out * (0.55 + 0.12 * i as f64)) * w as f64;
            let y = (sy - 0.04 * out) * h as f64;
            self.put(buf, stride, &self.puff, self.pw, self.ph, x as i32, y as i32, ma);
        }
        // the name
        if t > INK.0 {
            let k = smooth((t - INK.0) / (INK.1 - INK.0)) * 0.35 + ((t - INK.0) / (INK.1 - INK.0)).clamp(0.0, 1.0) * 0.65;
            self.brush((self.path.len() as f64 * k) as usize);
            let (y0, y1) = self.box_;
            for y in y0..y1 {
                blend_row(&mut buf[y * stride..y * stride + w * 4], &self.ink.data()[y * w * 4..(y + 1) * w * 4], 255);
            }
        }
        if t > INK.1 {
            self.seal(buf, stride, (t - INK.1) / 0.28);
        }
        // the page comes through
        let f = (smooth((t - FADE) / (LEN - FADE)) * 256.0) as u32;
        if f > 0 {
            for y in 0..h {
                let s = &page.0[y * page.1..y * page.1 + w * 4];
                for (d, s) in buf[y * stride..y * stride + w * 4].chunks_exact_mut(4).zip(s.chunks_exact(4)) {
                    for c in 0..3 {
                        d[c] = ((d[c] as u32 * (256 - f) + s[c] as u32 * f) >> 8) as u8;
                    }
                }
            }
        }
        true
    }
}
