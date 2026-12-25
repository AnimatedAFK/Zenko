//! The painted world (Dec 2026): one Japanese landscape in layers, night-leaning like a Kawase Hasui woodblock print
//! (graded skies, ridges fading into mist, warm windows). Every hub tab is a place in it; the focus scene and the
//! wallpaper use the shrine at full strength. Platform free: tiny-skia paints each layer once into its own picture,
//! `World::compose` stacks them with a camera offset (each layer moves by offset * depth).

use std::sync::Arc;
use tiny_skia::{Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point,
                RadialGradient, Rect, SpreadMode, Stroke, Transform};

pub type Rgb = [u8; 3];

/// what the world looks like now
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// local time, 0.0..24.0
    pub hour: f64,
    pub month: u32,
    /// "rain", "snow", "storm", "cloud", "fog" or ""
    pub weather: String,
    /// 0..=4: how festive (finished exams)
    pub festive: u8,
    /// the theme's night colour, mixed in a little
    pub tint: Rgb,
    /// the sun or moon as its own layer; the focus scene leaves it out and moves its own across the sky
    pub moon: bool,
}

impl Default for Scene {
    fn default() -> Scene {
        Scene { hour: 21.0, month: 12, weather: String::new(), festive: 0, tint: [11, 15, 35], moon: true }
    }
}

/// the picture's size and where its horizon lies (px from the top)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub w: usize,
    pub h: usize,
    /// extra picture on every side, so a shifted layer never shows its edge
    pub margin: usize,
    pub horizon: f32,
    /// where the place's main thing stands, as a share of the width
    pub focus: f32,
    /// blue first (a Windows bitmap) instead of red first
    pub bgr: bool,
}

impl View {
    /// a hub tab: a high horizon, so the place shows in the page's heading and the ground runs down behind the cards
    pub fn tab(w: usize, h: usize, heading: f32, bgr: bool) -> View {
        View { w, h, margin: 26, horizon: heading, focus: 0.76, bgr }
    }
    /// the whole screen (focus scene, wallpaper, opening)
    pub fn full(w: usize, h: usize, bgr: bool) -> View {
        View { w, h, margin: 40, horizon: h as f32 * 0.6, focus: 0.5, bgr }
    }
}

/// one painted layer: premultiplied colour, only the rows it uses
#[derive(Debug)]
pub struct Layer {
    pub name: &'static str,
    pub px: Vec<u8>,
    pub w: usize,
    pub h: usize,
    /// the first row in the picture (margin included)
    pub top: usize,
    pub depth: f32,
    /// each row's first and last+1 painted column
    span: Vec<(u32, u32)>,
    opaque: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub color: Rgb,
    /// the depth of the layer it hangs in
    pub depth: f32,
}

#[derive(Clone, Debug)]
pub struct World {
    pub place: String,
    pub view: View,
    pub layers: Vec<Arc<Layer>>,
    /// (x, y, r) in the view, the sun by day
    pub moon: (f32, f32, f32),
    pub lights: Vec<Light>,
    /// the water's (top, bottom) rows, when the place has some
    pub water: Option<(f32, f32)>,
    pub scene: Scene,
    /// a flat stretch to stand on (x0, x1, y): the full view of "home" has one for Zenko
    pub ground: Option<(f32, f32, f32)>,
}

/// every place: the hub page it belongs to and what it is
pub const PLACES: [(&str, &str); 16] = [
    ("home", "the shrine by its pond"), ("timetable", "the bell tower"), ("deadlines", "the lantern path to the pass"),
    ("reminders", "the wish tree"), ("notebook", "the library in the bamboo"), ("daily", "the tea house"),
    ("exercise", "the waterfall"), ("garden", "the moonlit garden"), ("map", "the coast"), ("screen", "the village roofs"),
    ("chat", "the hot spring"), ("square", "the festival street"), ("notes", "the writer's hut"), ("you", "the mirror lake"),
    ("customize", "the maple bridge"), ("settings", "the watermill"),
];

// ---- colour ---------------------------------------------------------------------------------------------------------

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    [f(0), f(1), f(2)]
}

const fn hx(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// (hour, sky top, sky middle, sky at the horizon, ambient light on things, how dark it is 0..1)
const SKIES: [(f64, Rgb, Rgb, Rgb, Rgb, f32); 10] = [
    (0.0, hx(0x060a1c), hx(0x101d42), hx(0x2b4274), hx(0x4a5c92), 1.0),
    (4.5, hx(0x080d24), hx(0x18244e), hx(0x40507f), hx(0x54649a), 1.0),
    (6.2, hx(0x1d2a5a), hx(0x6a4d79), hx(0xd98e6d), hx(0xb08c92), 0.55),
    (8.0, hx(0x1c4a7c), hx(0x3f7ba3), hx(0xa9bfb6), hx(0xc9cfc8), 0.05),
    (12.5, hx(0x17477d), hx(0x2f77a6), hx(0x8fbcc4), hx(0xd6d8cc), 0.0),
    (16.2, hx(0x1b3f74), hx(0x54729a), hx(0xd3ab80), hx(0xd0b898), 0.1),
    (17.8, hx(0x1a1c48), hx(0x74385c), hx(0xe07a48), hx(0x9d7480), 0.65),
    (19.3, hx(0x0a0f2a), hx(0x24254f), hx(0x6b4a6c), hx(0x5e6496), 0.95),
    (20.6, hx(0x070c22), hx(0x14214a), hx(0x35457a), hx(0x4e5f98), 1.0),
    (24.0, hx(0x060a1c), hx(0x101d42), hx(0x2b4274), hx(0x4a5c92), 1.0),
];

#[derive(Clone, Debug)]
pub struct Pal {
    pub top: Rgb,
    pub mid: Rgb,
    pub hor: Rgb,
    amb: Rgb,
    /// 0 day .. 1 night
    pub dark: f32,
    pub snow: bool,
    pub season: &'static str,
    pub festive: u8,
    pub hour: f64,
}

pub const WARM: Rgb = hx(0xffc873);
const SHU: Rgb = hx(0xc8402f);

impl Pal {
    pub fn of(s: &Scene) -> Pal {
        let h = s.hour.rem_euclid(24.0);
        let i = SKIES.windows(2).position(|w| h >= w[0].0 && h <= w[1].0).unwrap_or(0);
        let (a, b) = (SKIES[i], SKIES[i + 1]);
        let k = ((h - a.0) / (b.0 - a.0)) as f32;
        let grey = match s.weather.as_str() {
            "rain" | "storm" => 0.5,
            "snow" | "fog" => 0.38,
            "cloud" => 0.25,
            _ => 0.0,
        };
        let g = |c: Rgb| {
            let l = (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) * 0.86;
            mix(mix(c, [l as u8, (l * 1.03) as u8, (l * 1.12).min(255.0) as u8], grey), s.tint, 0.14)
        };
        let season = crate::hubside::season_of(s.month);
        Pal { top: g(mix(a.1, b.1, k)), mid: g(mix(a.2, b.2, k)), hor: g(mix(a.3, b.3, k)), amb: g(mix(a.4, b.4, k)),
              dark: a.5 + (b.5 - a.5) * k, snow: season == "winter" || s.weather == "snow", season, festive: s.festive.min(4),
              hour: h }
    }
    /// a thing's own colour in this light
    pub fn lit(&self, c: Rgb) -> Rgb {
        let f = |i: usize| (c[i] as f32 * self.amb[i] as f32 / 255.0 * 0.92 + self.amb[i] as f32 * 0.03).min(255.0) as u8;
        [f(0), f(1), f(2)]
    }
    /// a ridge `d` away (0 near .. 1 far): ink that fades into the sky at the horizon
    pub fn far(&self, d: f32) -> Rgb {
        mix(self.lit(hx(0x2c4250)), self.hor, 0.12 + 0.62 * d)
    }
    fn leaf(&self) -> Rgb {
        self.lit(match self.season {
            "spring" => hx(0xf0b3c8),
            "summer" => hx(0x5d9a5e),
            "autumn" => hx(0xd8562c),
            _ => hx(0xe8eef6),
        })
    }
    fn green(&self) -> Rgb {
        self.lit(if self.season == "winter" { hx(0x3d5f5a) } else { hx(0x3f6e4d) })
    }
    fn ground(&self) -> Rgb {
        self.lit(match self.season {
            "winter" => hx(0xb9c6d8),
            "autumn" => hx(0x6d5a3e),
            "spring" => hx(0x58704c),
            _ => hx(0x456445),
        })
    }
    /// shrine vermilion: it keeps some of its own colour even at night
    fn shu(&self) -> Rgb {
        mix(self.lit(SHU), SHU, 0.42)
    }
    fn white(&self) -> Rgb {
        mix(self.lit(hx(0xf4f8ff)), hx(0xf4f8ff), 0.20)
    }
}

// ---- brushes --------------------------------------------------------------------------------------------------------

/// a small repeatable random source, so a place always looks the same
struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }
    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// a layer being painted; coordinates are the view's (the margin is added by the transform)
struct Cv<'a> {
    pm: Pixmap,
    p: &'a Pal,
    tr: Transform,
    /// a hundredth of the horizon's height
    u: f32,
    w: f32,
    h: f32,
    lights: Vec<Light>,
    depth: f32,
}

fn rgba(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn poly(pts: &[(f32, f32)]) -> Option<Path> {
    let mut b = PathBuilder::new();
    let (first, rest) = pts.split_first()?;
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    b.close();
    b.finish()
}

fn curve(f: impl FnOnce(&mut PathBuilder)) -> Option<Path> {
    let mut b = PathBuilder::new();
    f(&mut b);
    b.finish()
}

impl<'a> Cv<'a> {
    fn new(v: &View, p: &'a Pal, depth: f32) -> Cv<'a> {
        let m = v.margin;
        Cv { pm: Pixmap::new((v.w + 2 * m) as u32, (v.h + 2 * m) as u32).unwrap(), p, u: v.horizon / 100.0, w: v.w as f32,
             tr: Transform::from_translate(m as f32, m as f32), h: v.h as f32, lights: vec![], depth }
    }
    fn fill(&mut self, path: Option<Path>, c: Rgb, a: f32) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color(rgba(c, a));
        paint.anti_alias = true;
        self.pm.fill_path(&path, &paint, FillRule::Winding, self.tr, None);
    }
    /// filled from colour (c0, a0) at y0 down to (c1, a1) at y1: the printmaker's bokashi
    fn grade(&mut self, path: Option<Path>, y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) {
        let Some(path) = path else { return };
        let stops = vec![GradientStop::new(0.0, rgba(c0, a0)), GradientStop::new(1.0, rgba(c1, a1))];
        let Some(sh) = LinearGradient::new(Point::from_xy(0.0, y0), Point::from_xy(0.0, y1.max(y0 + 0.5)), stops, SpreadMode::Pad,
                                           Transform::identity()) else { return };
        let mut paint = Paint::default();
        paint.shader = sh;
        paint.anti_alias = true;
        self.pm.fill_path(&path, &paint, FillRule::Winding, self.tr, None);
    }
    fn stroke(&mut self, path: Option<Path>, c: Rgb, a: f32, width: f32) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color(rgba(c, a));
        paint.anti_alias = true;
        let st = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.pm.stroke_path(&path, &paint, &st, self.tr, None);
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32, width: f32) {
        self.stroke(curve(|b| { b.move_to(x0, y0); b.line_to(x1, y1) }), c, a, width);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        self.fill(Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)).map(PathBuilder::from_rect), c, a);
    }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb, a: f32) {
        self.fill(Rect::from_ltrb(x - rx, y - ry, x + rx.max(0.05), y + ry.max(0.05)).and_then(PathBuilder::from_oval), c, a);
    }
    fn glow(&mut self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        let stops = vec![GradientStop::new(0.0, rgba(c, a)), GradientStop::new(0.35, rgba(c, a * 0.38)), GradientStop::new(1.0, rgba(c, 0.0))];
        let Some(sh) = RadialGradient::new(Point::from_xy(x, y), Point::from_xy(x, y), r, stops, SpreadMode::Pad, Transform::identity())
            else { return };
        let mut paint = Paint::default();
        paint.shader = sh;
        let path = PathBuilder::from_circle(x, y, r);
        if let Some(path) = path {
            self.pm.fill_path(&path, &paint, FillRule::Winding, self.tr, None);
        }
    }
    /// a lamp: its halo (strong at night, faint by day), remembered for whoever animates it
    fn lamp(&mut self, x: f32, y: f32, r: f32, c: Rgb) {
        self.glow(x, y, r, c, 0.16 + 0.42 * self.p.dark);
        self.lights.push(Light { x, y, r, color: c, depth: self.depth });
    }

    // ---- land

    /// a mountain ridge across the whole picture, crest at about `y`, fading into mist below
    #[allow(clippy::too_many_arguments)]
    fn ridge(&mut self, y: f32, amp: f32, wave: f32, seed: u32, d: f32, cap: bool, fade: f32, shift: f32) {
        let mut r = Rng(seed);
        let ph: Vec<f32> = (0..7).map(|_| r.r(0.0, 6.28)).collect();
        let (x0, x1) = (-60.0, self.w + 60.0);
        let n = ((x1 - x0) / 5.0) as usize;
        let crest: Vec<(f32, f32)> = (0..=n).map(|i| {
            let x = x0 + (x1 - x0) * i as f32 / n as f32;
            let t = (x + shift) / wave;
            // sharp-ish peaks: folded sines, then finer cuts
            let big = 1.0 - (t + ph[0]).sin().abs();
            let v = 0.62 * big + 0.20 * (1.0 - (t * 2.3 + ph[1]).sin().abs()) + 0.10 * (t * 5.1 + ph[2]).sin()
                + 0.05 * (t * 11.0 + ph[3]).sin() + 0.03 * (t * 23.0 + ph[4]).sin();
            (x, y - amp * v)
        }).collect();
        let c = self.p.far(d);
        let mut pts = crest.clone();
        pts.push((x1, y + fade));
        pts.push((x0, y + fade));
        let mist = mix(c, self.p.hor, 0.55);
        self.grade(poly(&pts), y - amp, c, 1.0, y + fade, mist, 0.0);
        if cap && self.p.snow {
            // snow lies on the crest and runs down the gullies
            let w = mix(self.p.white(), self.p.hor, d * 0.5);
            let mut low = vec![];
            for (i, q) in crest.iter().enumerate().rev() {
                let hi = ((y - q.1) / amp - 0.42).max(0.0);
                low.push((q.0, q.1 + hi * amp * (0.35 + 0.45 * ((i * 7919 % 13) as f32 / 13.0))));
            }
            let mut p2 = crest.clone();
            p2.extend(low);
            self.fill(poly(&p2), w, 0.8);
        }
    }

    /// a lone cone like Mount Fuji, snow on top
    fn fuji(&mut self, x: f32, y: f32, half: f32, tall: f32, d: f32) {
        let c = self.p.far(d);
        let side = |s: f32| (x + s * half, y, x + s * half * 0.38, y - tall * 0.42, x + s * half * 0.10, y - tall);
        let (l, r) = (side(-1.0), side(1.0));
        let path = curve(|b| {
            b.move_to(l.0, l.1);
            b.quad_to(l.2, l.3, l.4, l.5);
            b.line_to(r.4, r.5);
            b.quad_to(r.2, r.3, r.0, r.1);
            b.close();
        });
        self.grade(path, y - tall, c, 1.0, y, mix(c, self.p.hor, 0.6), 0.0);
        let w = mix(self.p.white(), self.p.hor, 0.12);
        let mut pts = vec![(l.4, l.5), (x, l.5 + tall * 0.012), (r.4, r.5)];
        for (i, k) in [0.30f32, 0.24, 0.06, 0.0, -0.08, -0.20, -0.29].iter().enumerate() {
            let dn = if i % 2 == 0 { 0.36 } else { 0.24 };
            pts.push((x + half * k, y - tall * (1.0 - dn)));
        }
        self.fill(poly(&pts), w, 0.92);
    }

    /// a bank of mist: long soft lens shapes
    fn mist(&mut self, y: f32, thick: f32, a: f32, seed: u32) {
        let mut r = Rng(seed);
        let c = mix(self.p.hor, self.p.white(), 0.25);
        for _ in 0..7 {
            let (x, yy) = (r.r(0.0, self.w), y + r.r(-0.5, 0.5) * thick);
            let (rx, ry) = (r.r(0.18, 0.42) * self.w, thick * r.r(0.25, 0.6));
            let stops = vec![GradientStop::new(0.0, rgba(c, a)), GradientStop::new(1.0, rgba(c, 0.0))];
            let t = Transform::from_scale(1.0, ry / rx).post_translate(x, yy);
            let Some(sh) = RadialGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, 0.0), rx, stops, SpreadMode::Pad, t)
                else { continue };
            let mut paint = Paint::default();
            paint.shader = sh;
            if let Some(re) = Rect::from_ltrb(x - rx, yy - ry, x + rx, yy + ry) {
                self.pm.fill_path(&PathBuilder::from_rect(re), &paint, FillRule::Winding, self.tr, None);
            }
        }
    }

    /// the ground from `y` to the bottom, with tufts or snow humps
    fn land(&mut self, y: f32, c: Rgb, seed: u32) {
        let (w, h) = (self.w, self.h);
        let mut r = Rng(seed);
        let ph = r.r(0.0, 6.0);
        let mut pts: Vec<(f32, f32)> = (0..=60).map(|i| {
            let x = -40.0 + (w + 80.0) * i as f32 / 60.0;
            (x, y + self.u * 2.2 * ((x / (self.u * 60.0) + ph).sin() + 0.4 * (x / (self.u * 21.0)).sin()))
        }).collect();
        pts.extend([(w + 40.0, h + 60.0), (-40.0, h + 60.0)]);
        let deep = mix(c, self.p.top, 0.72);
        self.grade(poly(&pts), y, c, 1.0, y + (h - y) * 0.8, deep, 1.0);
        for _ in 0..90 {
            let k = r.f();
            let (x, yy) = (r.r(-20.0, w + 20.0), y + self.u * 4.0 + (h - y) * k * k);
            let s = self.u * (1.2 + 5.0 * k);
            if self.p.snow {
                self.oval(x, yy, s * 4.0, s * 0.45, mix(c, self.p.white(), 0.5), 0.22 * (1.0 - k));
            } else {
                for j in -1..=1 {
                    self.line(x, yy, x + j as f32 * s * 0.5, yy - s * 1.3, mix(c, self.p.green(), 0.7), 0.4 * (1.0 - 0.6 * k), 1.0);
                }
            }
        }
    }

    /// water from `y` to `y1`: the sky's colours upside down with long bright lines
    fn water(&mut self, y: f32, y1: f32, seed: u32) {
        let (w, p) = (self.w, self.p.clone());
        let r = Rect::from_ltrb(-60.0, y, w + 60.0, y1 + 60.0).map(PathBuilder::from_rect);
        self.grade(r, y, mix(p.hor, p.mid, 0.35), 1.0, y + (y1 - y) * 0.7, mix(p.top, p.mid, 0.35), 1.0);
        self.ripples(y, y1, seed, 1.0);
    }
    fn ripples(&mut self, y: f32, y1: f32, seed: u32, a: f32) {
        let mut r = Rng(seed);
        let c = mix(self.p.hor, self.p.white(), 0.35);
        for _ in 0..150 {
            let k = r.f().powf(1.6);
            let yy = y + 2.0 + (y1 - y) * k;
            let len = self.u * (4.0 + 34.0 * k) * r.r(0.5, 1.5);
            let x = r.r(-30.0, self.w + 30.0);
            self.stroke(curve(|b| { b.move_to(x - len, yy); b.quad_to(x, yy - 1.0 - k * 2.0, x + len, yy) }), c,
                        a * 0.26 * (1.0 - 0.7 * k), 1.0 + k);
        }
    }

    // ---- plants

    fn cedar(&mut self, x: f32, base: f32, tall: f32, c: Rgb) {
        let w = tall * 0.19;
        self.rect(x - tall * 0.012, base - tall * 0.12, tall * 0.024, tall * 0.12, mix(c, [20, 14, 12], 0.5), 1.0);
        let n = 7;
        let mut r = Rng((x * 13.0) as i32 as u32 ^ (tall * 7.0) as u32);
        let mut pts = vec![(x, base - tall)];
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let y = base - tall + tall * 0.94 * k;
            let ww = w * k.powf(0.8) * r.r(0.85, 1.1);
            pts.push((x + ww, y));
            pts.push((x + ww * 0.5, y - tall * 0.02));
        }
        let mut left: Vec<(f32, f32)> = vec![];
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let y = base - tall + tall * 0.94 * k;
            let ww = w * k.powf(0.8) * r.r(0.85, 1.1);
            left.push((x - ww, y));
            left.push((x - ww * 0.5, y - tall * 0.02));
        }
        left.reverse();
        // (each step's inner corner comes after its tip going up)
        pts.extend(left);
        self.grade(poly(&pts), base - tall, mix(c, self.p.hor, 0.12), 1.0, base, mix(c, self.p.top, 0.35), 1.0);
        if self.p.snow {
            for i in 1..n {
                let k = i as f32 / n as f32;
                let y = base - tall + tall * 0.94 * k;
                let ww = w * k.powf(0.8);
                for s in [-1.0, 1.0] {
                    self.fill(poly(&[(x, y - tall * 0.10), (x + s * ww * 0.95, y - tall * 0.006), (x + s * ww * 0.45, y - tall * 0.03)]),
                              self.p.white(), 0.62);
                }
            }
        }
    }

    fn forest(&mut self, y: f32, from: f32, to: f32, tall: f32, step: f32, c: Rgb, seed: u32) {
        let mut r = Rng(seed);
        let mut x = from;
        while x < to {
            let t = tall * r.r(0.6, 1.15);
            self.cedar(x, y + r.r(-0.03, 0.05) * tall, t, mix(c, self.p.hor, r.r(0.0, 0.18)));
            x += step * r.r(0.5, 1.4);
        }
    }

    /// a Japanese pine: a leaning trunk and flat cushions of needles
    fn pine(&mut self, x: f32, base: f32, tall: f32, lean: f32) {
        let bark = self.p.lit(hx(0x4a342a));
        let top = (x + lean * tall, base - tall);
        let mid = (x - lean * tall * 0.35, base - tall * 0.5);
        self.stroke(curve(|b| { b.move_to(x, base); b.quad_to(mid.0, mid.1, top.0, top.1) }), bark, 1.0, tall * 0.06);
        let g = self.p.green();
        let pads = [(0.95, 0.0, 0.30), (0.78, -0.30, 0.30), (0.72, 0.34, 0.27), (0.52, -0.38, 0.25), (0.48, 0.30, 0.30)];
        for (k, off, r) in pads {
            let t: f32 = k;
            let bx = (1.0 - t) * (1.0 - t) * x + 2.0 * t * (1.0 - t) * mid.0 + t * t * top.0;
            let by = base - tall * t;
            let (cx, cy, rr) = (bx + off * tall, by - tall * 0.04, r * tall);
            self.line(bx, by + tall * 0.05, cx, cy + rr * 0.12, bark, 1.0, tall * 0.025);
            for j in 0..5 {
                let kx = cx + (j as f32 - 2.0) * rr * 0.38;
                let ry = rr * (0.30 - 0.05 * (j as f32 - 2.0).abs());
                self.oval(kx, cy + rr * 0.05, rr * 0.34, ry, mix(g, self.p.top, 0.4), 1.0);
                self.oval(kx, cy - ry * 0.25, rr * 0.30, ry * 0.72, g, 1.0);
                if self.p.snow {
                    self.oval(kx, cy - ry * 0.62, rr * 0.27, ry * 0.36, self.p.white(), 0.85);
                }
            }
        }
    }

    /// a cherry (spring), maple (autumn), leafy (summer) or bare snowy tree
    fn tree(&mut self, x: f32, base: f32, tall: f32, seed: u32) {
        let mut r = Rng(seed);
        let bark = self.p.lit(hx(0x3f2d2a));
        let mut tips = vec![];
        let mut st = vec![(x, base, -1.57f32, tall * 0.34, tall * 0.055, 0)];
        while let Some((x0, y0, an, len, wd, lv)) = st.pop() {
            let an2 = an + r.r(-0.16, 0.16);
            let (x1, y1) = (x0 + an2.cos() * len, y0 + an2.sin() * len);
            self.stroke(curve(|b| {
                b.move_to(x0, y0);
                b.quad_to((x0 + x1) / 2.0 + len * 0.08, (y0 + y1) / 2.0, x1, y1)
            }), bark, 1.0, wd.max(0.8));
            if self.p.snow && lv > 0 {
                self.line(x0, y0 - wd * 0.5, x1, y1 - wd * 0.5, self.p.white(), 0.75, (wd * 0.4).max(0.7));
            }
            if lv >= 2 {
                tips.push((x1, y1));
            }
            if lv < 4 {
                let n = if lv == 0 { 3 } else { 2 };
                for i in 0..n {
                    let sp = if n == 3 { (i as f32 - 1.0) * 0.62 } else { (i as f32 - 0.5) * 0.95 };
                    st.push((x1, y1, an2 + sp + r.r(-0.15, 0.15), len * r.r(0.66, 0.84), wd * 0.62, lv + 1));
                }
            }
        }
        let c = self.p.leaf();
        let (lo, hi) = (mix(c, self.p.top, 0.35), mix(c, self.p.white(), 0.3));
        let snow = self.p.season == "winter";
        for pass in 0..3 {
            for &(tx, ty) in &tips {
                let n = if snow { 1 } else { 5 };
                for _ in 0..n {
                    let (dx, dy) = (r.r(-0.09, 0.09) * tall, r.r(-0.07, 0.07) * tall - pass as f32 * tall * 0.012);
                    let s = if snow { tall * 0.009 } else { tall * r.r(0.014, 0.034) };
                    self.oval(tx + dx, ty + dy, s, s * 0.85, [lo, c, hi][pass], if snow { 0.7 } else { 0.8 });
                }
            }
        }
    }

    fn bamboo(&mut self, x: f32, base: f32, tall: f32, wd: f32, seed: u32, d: f32) {
        let mut r = Rng(seed);
        let g = mix(self.p.lit(hx(0x6f9a5a)), self.p.hor, d);
        let bend = r.r(-0.05, 0.05) * tall;
        let at = |k: f32| (x + bend * k * k, base - tall * k);
        self.stroke(curve(|b| { b.move_to(x, base); b.quad_to(x, base - tall * 0.5, at(1.0).0, at(1.0).1) }), g, 1.0, wd);
        self.stroke(curve(|b| { b.move_to(x - wd * 0.25, base); b.quad_to(x - wd * 0.25, base - tall * 0.5, at(1.0).0, at(1.0).1) }),
                    mix(g, self.p.white(), 0.35), 0.6, wd * 0.22);
        let n = 9;
        for i in 1..n {
            let (jx, jy) = at(i as f32 / n as f32);
            self.line(jx - wd * 0.6, jy, jx + wd * 0.6, jy, mix(g, self.p.top, 0.5), 1.0, (wd * 0.18).max(0.8));
        }
        for _ in 0..9 {
            let (jx, jy) = at(r.r(0.45, 1.0));
            for _ in 0..3 {
                let (a, l) = (r.r(0.1, 1.1) + if r.f() < 0.5 { 0.0 } else { 1.9 }, tall * r.r(0.05, 0.10));
                let (ex, ey) = (jx + a.cos() * l * 1.3, jy + a.sin() * l * 0.7);
                self.fill(curve(|b| {
                    b.move_to(jx, jy);
                    b.quad_to((jx + ex) / 2.0, (jy + ey) / 2.0 - l * 0.16, ex, ey);
                    b.quad_to((jx + ex) / 2.0, (jy + ey) / 2.0 + l * 0.08, jx, jy);
                }), mix(g, self.p.green(), r.f()), 0.95);
            }
        }
    }

    // ---- buildings

    /// a tiled roof with lifted eaves: ridge `half * top` wide at y - tall, eaves at y
    fn roof(&mut self, x: f32, y: f32, half: f32, tall: f32, top: f32, c: Rgb) {
        let rx = half * top;
        let shape = |b: &mut PathBuilder, dy: f32, k: f32| {
            b.move_to(x - rx, y - tall + dy);
            b.quad_to(x - rx - (half - rx) * 0.38, y - tall * 0.22, x - half * k, y - tall * 0.16 + dy);
            b.line_to(x - half * k * 0.94, y + tall * 0.02);
            b.quad_to(x, y + tall * 0.10, x + half * k * 0.94, y + tall * 0.02);
            b.line_to(x + half * k, y - tall * 0.16 + dy);
            b.quad_to(x + rx + (half - rx) * 0.38, y - tall * 0.22, x + rx, y - tall + dy);
            b.close();
        };
        self.grade(curve(|b| shape(b, 0.0, 1.0)), y - tall, mix(c, self.p.hor, 0.22), 1.0, y, mix(c, self.p.top, 0.45), 1.0);
        let n = (half / (self.u * 2.4)).clamp(5.0, 26.0) as i32;
        for i in -n..=n {
            let k = i as f32 / n as f32;
            self.stroke(curve(|b| {
                b.move_to(x + rx * k, y - tall * 0.97);
                b.quad_to(x + (rx + (half - rx) * 0.38) * k, y - tall * 0.24, x + half * 0.95 * k, y);
            }), mix(c, self.p.top, 0.6), 0.55, (self.u * 0.35).max(0.6));
        }
        if self.p.snow {
            let w = self.p.white();
            self.grade(curve(|b| {
                b.move_to(x - rx, y - tall * 1.05);
                b.quad_to(x - rx - (half - rx) * 0.36, y - tall * 0.34, x - half * 0.97, y - tall * 0.24);
                let n = 7;
                for i in 0..n {
                    let (a, e) = (-0.97 + 1.94 * i as f32 / n as f32, -0.97 + 1.94 * (i + 1) as f32 / n as f32);
                    let dip = [0.02, -0.10, 0.0, -0.06, 0.03, -0.09, -0.01][i];
                    let up = if i + 1 == n { -0.24 } else { -0.30 };
                    b.quad_to(x + half * (a + e) / 2.0, y + tall * dip, x + half * e, y + tall * up);
                }
                b.quad_to(x + rx + (half - rx) * 0.36, y - tall * 0.34, x + rx, y - tall * 1.05);
                b.close();
            }), y - tall, w, 0.95, y - tall * 0.1, mix(w, c, 0.45), 0.9);
        }
        // the ridge beam and its end tiles
        self.rect(x - rx * 1.06, y - tall * 1.08, rx * 2.12, tall * 0.13, mix(c, self.p.top, 0.4), 1.0);
        for s in [-1.0, 1.0] {
            self.oval(x + s * rx * 1.06, y - tall * 1.03, tall * 0.09, tall * 0.11, mix(c, self.p.white(), 0.12), 1.0);
        }
    }

    /// a wall of lit paper screens: `n` panes between dark posts
    #[allow(clippy::too_many_arguments)]
    fn shoji(&mut self, x: f32, y: f32, w: f32, h: f32, n: i32, wood: Rgb, on: f32) {
        self.rect(x, y, w, h, wood, 1.0);
        let pw = w / n as f32;
        let paper = mix(self.p.lit(hx(0xd9cdb4)), WARM, 0.25 + 0.65 * self.p.dark * on);
        for i in 0..n {
            let (px, pad) = (x + i as f32 * pw, pw * 0.09);
            self.grade(Rect::from_xywh(px + pad, y + h * 0.08, pw - 2.0 * pad, h * 0.70).map(PathBuilder::from_rect), y,
                       paper, 1.0, y + h, mix(paper, hx(0xd9743a), 0.35 * self.p.dark), 1.0);
            for j in 1..3 {
                let yy = y + h * (0.08 + 0.70 * j as f32 / 3.0);
                self.line(px + pad, yy, px + pw - pad, yy, wood, 0.8, (self.u * 0.28).max(0.6));
            }
            self.line(px + pw * 0.5, y + h * 0.08, px + pw * 0.5, y + h * 0.78, wood, 0.8, (self.u * 0.28).max(0.6));
        }
        if on > 0.0 {
            self.lamp(x + w / 2.0, y + h * 0.5, w * 0.75, WARM);
        }
    }

    fn hall(&mut self, x: f32, base: f32, half: f32, tall: f32, wall: Rgb, tile: Rgb) {
        let wood = self.p.lit(wall);
        let wy = base - tall * 0.48;
        self.rect(x - half * 1.02, base - tall * 0.06, half * 2.04, tall * 0.06, self.p.lit(hx(0x70665c)), 1.0);
        self.shoji(x - half * 0.78, wy, half * 1.56, tall * 0.43, 6, wood, 1.0);
        for k in [-0.78, -0.26, 0.26, 0.78] {
            self.rect(x + half * k - half * 0.025, wy, half * 0.05, tall * 0.43, mix(wood, self.p.top, 0.25), 1.0);
        }
        self.roof(x, wy + tall * 0.02, half * 1.18, tall * 0.50, 0.42, self.p.lit(tile));
    }

    fn torii(&mut self, x: f32, base: f32, tall: f32) {
        let c = self.p.shu();
        let (hi, lo) = (mix(c, self.p.white(), 0.18), mix(c, self.p.top, 0.4));
        let hw = tall * 0.44;
        for s in [-1.0f32, 1.0] {
            let (bx, tx) = (x + s * hw, x + s * hw * 0.86);
            let t = tall * 0.045;
            self.fill(poly(&[(bx - t, base), (tx - t * 0.8, base - tall * 0.9), (tx + t * 0.8, base - tall * 0.9), (bx + t, base)]), c, 1.0);
            self.line(bx - t * 0.45, base, tx - t * 0.4, base - tall * 0.88, hi, 0.6, t * 0.35);
            self.rect(bx - t * 1.25, base - tall * 0.08, t * 2.5, tall * 0.08, self.p.lit(hx(0x2a2326)), 1.0);
        }
        self.rect(x - hw * 1.05, base - tall * 0.70, hw * 2.1, tall * 0.065, c, 1.0);
        self.rect(x - tall * 0.035, base - tall * 0.86, tall * 0.07, tall * 0.17, self.p.lit(hx(0x2a2326)), 1.0);
        let beam = |b: &mut PathBuilder, y: f32, th: f32, w: f32| {
            b.move_to(x - w, y - tall * 0.05);
            b.quad_to(x, y + tall * 0.035, x + w, y - tall * 0.05);
            b.line_to(x + w * 0.985, y + th - tall * 0.045);
            b.quad_to(x, y + th + tall * 0.035, x - w * 0.985, y + th - tall * 0.045);
            b.close();
        };
        self.fill(curve(|b| beam(b, base - tall * 0.93, tall * 0.07, hw * 1.36)), c, 1.0);
        self.fill(curve(|b| beam(b, base - tall * 0.985, tall * 0.06, hw * 1.46)), self.p.lit(hx(0x2a2326)), 1.0);
        self.stroke(curve(|b| {
            b.move_to(x - hw * 1.3, base - tall * 0.86);
            b.quad_to(x, base - tall * 0.78, x + hw * 1.3, base - tall * 0.86);
        }), lo, 0.7, tall * 0.012);
        if self.p.snow {
            self.stroke(curve(|b| {
                b.move_to(x - hw * 1.42, base - tall * 1.045);
                b.quad_to(x, base - tall * 0.965, x + hw * 1.42, base - tall * 1.045);
            }), self.p.white(), 0.95, tall * 0.035);
        }
    }

    /// a stone lantern with its fire
    fn stone(&mut self, x: f32, base: f32, tall: f32) {
        let c = self.p.lit(hx(0x8c8f96));
        let d = mix(c, self.p.top, 0.45);
        let w = tall * 0.22;
        self.rect(x - w, base - tall * 0.08, w * 2.0, tall * 0.08, d, 1.0);
        self.rect(x - w * 0.36, base - tall * 0.52, w * 0.72, tall * 0.46, c, 1.0);
        self.rect(x - w * 0.8, base - tall * 0.58, w * 1.6, tall * 0.07, c, 1.0);
        self.rect(x - w * 0.62, base - tall * 0.78, w * 1.24, tall * 0.21, d, 1.0);
        self.rect(x - w * 0.36, base - tall * 0.75, w * 0.72, tall * 0.15, mix(self.p.lit(hx(0x6a5c48)), WARM, 0.2 + 0.8 * self.p.dark), 1.0);
        self.fill(poly(&[(x - w * 1.35, base - tall * 0.77), (x - w * 0.3, base - tall * 0.93), (x + w * 0.3, base - tall * 0.93),
                         (x + w * 1.35, base - tall * 0.77)]), c, 1.0);
        if self.p.snow {
            self.fill(poly(&[(x - w * 1.3, base - tall * 0.79), (x - w * 0.35, base - tall * 0.97), (x + w * 0.35, base - tall * 0.97),
                             (x + w * 1.3, base - tall * 0.79)]), self.p.white(), 0.92);
        }
        self.oval(x, base - tall * 0.97, w * 0.22, tall * 0.045, c, 1.0);
        self.lamp(x, base - tall * 0.68, tall * 0.95, WARM);
    }

    /// a paper lantern hanging from (x, y)
    fn lantern(&mut self, x: f32, y: f32, r: f32, c: Rgb) {
        let body = mix(self.p.lit(c), c, 0.35 + 0.6 * self.p.dark);
        self.line(x, y - r * 0.5, x, y, self.p.lit(hx(0x2a2022)), 1.0, 1.0);
        self.oval(x, y + r * 1.15, r * 0.86, r * 1.12, body, 1.0);
        self.glow(x, y + r * 1.2, r * 0.9, hx(0xffe2a0), 0.25 + 0.6 * self.p.dark);
        for k in [0.55, 0.85, 1.15, 1.45, 1.75] {
            let hw = r * 0.86 * (1.0 - ((k - 1.15f32) / 1.12).powi(2)).max(0.0).sqrt();
            self.line(x - hw, y + r * k, x + hw, y + r * k, mix(body, [40, 8, 6], 0.55), 0.45, (r * 0.07).max(0.5));
        }
        let cap = self.p.lit(hx(0x241a1c));
        self.rect(x - r * 0.42, y - r * 0.05, r * 0.84, r * 0.22, cap, 1.0);
        self.rect(x - r * 0.42, y + r * 2.14, r * 0.84, r * 0.2, cap, 1.0);
        self.lamp(x, y + r * 1.15, r * 4.2, mix(c, WARM, 0.55));
    }

    /// a rope sagging from (x0, y0) to (x1, y1) with `n` lanterns
    #[allow(clippy::too_many_arguments)]
    fn string(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, sag: f32, n: i32, r: f32) {
        self.stroke(curve(|b| { b.move_to(x0, y0); b.quad_to((x0 + x1) / 2.0, (y0 + y1) / 2.0 + sag * 2.0, x1, y1) }),
                    self.p.lit(hx(0x3a2a26)), 0.9, 1.2);
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let (x, y) = ((1.0 - t) * x0 + t * x1, (1.0 - t).powi(2) * y0 + 2.0 * t * (1.0 - t) * ((y0 + y1) / 2.0 + sag * 2.0) + t * t * y1);
            self.lantern(x, y + r * 0.4, r, [hx(0xe2492f), hx(0xf3e3c0), hx(0xe88a2c)][i as usize % 3]);
        }
    }

    fn rock(&mut self, x: f32, y: f32, w: f32, h: f32, seed: u32) {
        let mut r = Rng(seed);
        let c = self.p.lit(hx(0x6c7078));
        let n = 9;
        let pts: Vec<(f32, f32)> = (0..=n).map(|i| {
            let a = 3.1416 * (1.0 + i as f32 / n as f32);
            (x + a.cos() * w * r.r(0.88, 1.08), y + a.sin() * h * r.r(0.8, 1.1))
        }).collect();
        self.grade(poly(&pts), y - h, mix(c, self.p.white(), 0.12), 1.0, y, mix(c, self.p.top, 0.6), 1.0);
        if self.p.snow {
            let top: Vec<(f32, f32)> = pts.iter().map(|q| (x + (q.0 - x) * 0.86, y - h * 0.32 + (q.1 - y) * 0.76)).collect();
            self.fill(poly(&top), self.p.white(), 0.85);
        }
    }

    fn steam(&mut self, x: f32, y: f32, tall: f32, seed: u32) {
        let mut r = Rng(seed);
        for i in 0..14 {
            let k = i as f32 / 14.0;
            self.glow(x + r.r(-0.4, 0.4) * tall * (0.5 + k), y - tall * k, tall * r.r(0.16, 0.34), mix(self.p.white(), self.p.hor, 0.3),
                      0.20 * (1.0 - k));
        }
    }
}

// ---- places ---------------------------------------------------------------------------------------------------------

/// what a place needs behind it: the middle distance and the ground
fn middle(c: &mut Cv, place: &str, y: f32) -> bool {
    let (w, u) = (c.w, c.u);
    let g = mix(c.p.green(), c.p.hor, 0.30);
    let gr = c.p.ground();
    let h = c.h;
    match place {
        "home" | "you" | "chat" | "customize" | "settings" => {
            c.forest(y + u * 2.0, -20.0, w + 20.0, u * 22.0, u * 7.0, g, 11);
            c.mist(y + u, u * 10.0, 0.5, 5);
            c.water(y + u * 3.0, h, 21);
            true
        }
        "map" => {
            // the sea: swells, islands and white sails
            c.water(y - u * 4.0, h, 8);
            for (k, s) in [(0.36, 9.0), (0.50, 5.0), (0.93, 13.0)] {
                let (x, s) = (w * k, u * s);
                c.fill(curve(|b| { b.move_to(x - s * 2.4, y - u * 3.6); b.quad_to(x - s * 0.4, y - u * 3.6 - s * 2.4, x + s * 2.4, y - u * 3.6); b.close() }),
                       c.p.far(0.45), 1.0);
            }
            true
        }
        "exercise" => {
            c.forest(y + u * 4.0, -20.0, w * 0.52, u * 34.0, u * 8.0, g, 31);
            c.forest(y + u * 4.0, w * 0.92, w + 30.0, u * 44.0, u * 8.0, g, 32);
            c.water(y + u * 6.0, h, 33);
            true
        }
        "screen" | "square" => {
            c.forest(y + u * 1.0, -20.0, w + 20.0, u * 14.0, u * 6.0, g, 41);
            c.land(y, mix(gr, c.p.lit(hx(0x5d5148)), 0.4), 42);
            false
        }
        "notebook" | "notes" | "garden" => {
            let mut r = Rng(51);
            for i in 0..34 {
                let x = -20.0 + (w + 40.0) * (i as f32 + r.f()) / 34.0;
                c.bamboo(x, y + u * 5.0, u * r.r(85.0, 125.0), u * r.r(1.2, 2.0), 52 + i, 0.45);
            }
            c.mist(y - u * 8.0, u * 26.0, 0.42, 54);
            c.land(y + u * 2.0, gr, 55);
            false
        }
        _ => {
            c.forest(y + u * 3.0, -20.0, w + 20.0, u * 24.0, u * 7.5, g, 61);
            c.mist(y + u * 1.0, u * 9.0, 0.45, 62);
            c.land(y + u * 2.0, gr, 63);
            false
        }
    }
}

/// the place's own thing
fn near(c: &mut Cv, place: &str, f: f32, y: f32) {
    let (w, h, u) = (c.w, c.h, c.u);
    let x = w * f;
    let p = c.p.clone();
    let tile = hx(0x3c4454);
    match place {
        "home" => {
            // an island with the shrine, its torii standing in the pond
            c.fill(curve(|b| { b.move_to(x - u * 82.0, y + u * 9.0); b.quad_to(x + u * 10.0, y - u * 10.0, x + u * 112.0, y + u * 9.0); b.close() }),
                   p.ground(), 1.0);
            c.forest(y + u * 1.0, x + u * 40.0, x + u * 96.0, u * 46.0, u * 10.0, p.green(), 71);
            c.hall(x + u * 14.0, y + u * 3.0, u * 27.0, u * 48.0, hx(0x7a3226), tile);
            c.pine(x - u * 28.0, y + u * 4.0, u * 40.0, -0.10);
            c.stone(x - u * 40.0, y + u * 7.0, u * 15.0);
            c.stone(x + u * 47.0, y + u * 7.0, u * 15.0);
            c.torii(x - u * 62.0, y + u * 13.0, u * 44.0);
        }
        "timetable" => {
            // the bell tower: open posts, the great bronze bell and its striking beam
            c.fill(curve(|b| { b.move_to(x - u * 90.0, y + u * 12.0); b.quad_to(x, y - u * 12.0, x + u * 100.0, y + u * 12.0); b.close() }), p.ground(), 1.0);
            let (b0, top) = (y + u * 2.0, y - u * 52.0);
            c.fill(poly(&[(x - u * 30.0, b0 + u * 5.0), (x - u * 26.0, b0 - u * 9.0), (x + u * 26.0, b0 - u * 9.0), (x + u * 30.0, b0 + u * 5.0)]),
                   p.lit(hx(0x7d7a74)), 1.0);
            let wood = p.lit(hx(0x6e3a26));
            for s in [-1.0, -0.45, 0.45, 1.0] {
                c.fill(poly(&[(x + s * u * 23.0 - u * 1.4, b0 - u * 9.0), (x + s * u * 19.0 - u * 1.2, top), (x + s * u * 19.0 + u * 1.2, top),
                              (x + s * u * 23.0 + u * 1.4, b0 - u * 9.0)]), wood, 1.0);
            }
            c.rect(x - u * 23.0, b0 - u * 18.0, u * 46.0, u * 1.8, wood, 1.0);
            c.rect(x - u * 21.0, top, u * 42.0, u * 3.0, wood, 1.0);
            let br = p.lit(hx(0x6f8a72));
            c.grade(curve(|b| {
                b.move_to(x - u * 8.6, top + u * 28.0);
                b.quad_to(x - u * 7.6, top + u * 6.0, x - u * 4.0, top + u * 5.0);
                b.line_to(x + u * 4.0, top + u * 5.0);
                b.quad_to(x + u * 7.6, top + u * 6.0, x + u * 8.6, top + u * 28.0);
                b.close();
            }), top, mix(br, p.white(), 0.2), 1.0, top + u * 28.0, mix(br, p.top, 0.5), 1.0);
            for k in [12.0, 20.0, 24.0] {
                c.line(x - u * 7.6, top + u * k, x + u * 7.6, top + u * k, mix(br, p.top, 0.6), 0.9, u * 0.5);
            }
            c.line(x + u * 12.0, top + u * 21.0, x + u * 34.0, top + u * 20.0, p.lit(hx(0x9a6a40)), 1.0, u * 2.2);
            c.roof(x, top + u * 2.0, u * 40.0, u * 30.0, 0.36, p.lit(tile));
            c.lantern(x - u * 26.0, top + u * 5.0, u * 3.2, hx(0xe2492f));
            c.lantern(x + u * 26.0, top + u * 5.0, u * 3.2, hx(0xe2492f));
            c.tree(x + u * 66.0, y + u * 5.0, u * 58.0, 72);
            c.pine(x - u * 62.0, y + u * 6.0, u * 44.0, 0.14);
        }
        "deadlines" => {
            // the lantern path climbing to the gate on the pass
            c.grade(curve(|b| { b.move_to(x - u * 190.0, y + u * 30.0); b.cubic_to(x - u * 90.0, y + u * 2.0, x - u * 26.0, y - u * 6.0, x, y - u * 44.0);
                               b.cubic_to(x + u * 26.0, y - u * 6.0, x + u * 90.0, y + u * 2.0, x + u * 190.0, y + u * 30.0); b.close() }),
                   y - u * 4.0, mix(p.ground(), p.top, 0.25), 1.0, y + u * 29.0, p.ground(), 0.0);
            let path = p.lit(hx(0xb7a88a));
            c.grade(curve(|b| {
                b.move_to(x - u * 1.5, y - u * 43.0);
                b.quad_to(x + u * 18.0, y - u * 24.0, x - u * 14.0, y - u * 12.0);
                b.quad_to(x - u * 46.0, y + u * 2.0, x - u * 8.0, y + u * 28.0);
                b.line_to(x + u * 22.0, y + u * 28.0);
                b.quad_to(x - u * 26.0, y + u * 2.0, x - u * 4.0, y - u * 11.0);
                b.quad_to(x + u * 27.0, y - u * 26.0, x + u * 1.5, y - u * 43.0);
                b.close();
            }), y, path, 0.9, y + u * 27.0, path, 0.0);
            for (dx, dy, s) in [(9.0, -34.0, 7.0), (18.0, -26.0, 8.5), (-2.0, -17.0, 9.5), (-26.0, -7.0, 11.0), (-42.0, 4.0, 13.0), (4.0, 4.0, 13.0)] {
                c.stone(x + u * dx, y + u * dy, u * s);
            }
            c.torii(x, y - u * 42.0, u * 25.0);
            c.forest(y + u * 6.0, x + u * 34.0, x + u * 96.0, u * 38.0, u * 10.0, p.green(), 73);
            c.forest(y + u * 10.0, x - u * 100.0, x - u * 58.0, u * 34.0, u * 11.0, p.green(), 74);
        }
        "reminders" => {
            // the wish tree and its rack of plaques
            c.tree(x + u * 28.0, y + u * 6.0, u * 74.0, 75);
            let wood = p.lit(hx(0x7a3a28));
            let (rx, ry) = (x - u * 34.0, y + u * 5.0);
            for s in [-1.0, 1.0] {
                c.rect(rx + s * u * 26.0 - u * 1.3, ry - u * 36.0, u * 2.6, u * 36.0, wood, 1.0);
            }
            for k in [26.0, 14.0] {
                c.rect(rx - u * 27.0, ry - u * k - u * 1.0, u * 54.0, u * 1.4, wood, 1.0);
                for i in 0..7 {
                    let ex = rx - u * 21.5 + i as f32 * u * 7.2;
                    let ey = ry - u * k + u * (1.6 + 0.6 * ((i * 5 % 3) as f32));
                    let c0 = p.lit([hx(0xd9b079), hx(0xe2c08f), hx(0xcf9f66)][i as usize % 3]);
                    c.fill(poly(&[(ex, ey - u * 1.0), (ex + u * 2.8, ey + u * 1.0), (ex + u * 2.8, ey + u * 6.4), (ex - u * 2.8, ey + u * 6.4),
                                  (ex - u * 2.8, ey + u * 1.0)]), c0, 1.0);
                    c.oval(ex, ey + u * 3.6, u * 1.0, u * 1.0, p.shu(), 0.8);
                }
            }
            c.roof(rx, ry - u * 34.0, u * 34.0, u * 11.0, 0.72, p.lit(tile));
            c.stone(x - u * 72.0, y + u * 9.0, u * 18.0);
            c.lantern(x + u * 8.0, y - u * 34.0, u * 3.4, hx(0xe2492f));
            c.lantern(x + u * 46.0, y - u * 38.0, u * 3.4, hx(0xf3e3c0));
        }
        "notebook" => {
            c.hall(x, y + u * 6.0, u * 34.0, u * 58.0, hx(0x5a4436), tile);
            c.roof(x, y - u * 44.0, u * 22.0, u * 20.0, 0.4, p.lit(tile));
            c.stone(x - u * 52.0, y + u * 9.0, u * 18.0);
            for (i, dx) in [-84.0f32, -72.0, 60.0, 70.0, 84.0].iter().enumerate() {
                c.bamboo(x + u * dx, y + u * 12.0, u * 118.0, u * 2.8, 80 + i as u32, 0.0);
            }
        }
        "daily" => {
            // the tea house: a deep thatched roof, open screens, a wind bell and a cherry by the door
            let (hx0, by) = (x + u * 6.0, y + u * 6.0);
            c.rect(hx0 - u * 38.0, by - u * 6.0, u * 80.0, u * 2.4, p.lit(hx(0x9a7450)), 1.0);
            for k in [-34.0, -12.0, 12.0, 34.0] {
                c.rect(hx0 + u * k, by - u * 4.0, u * 1.8, u * 6.0, p.lit(hx(0x5a4436)), 1.0);
            }
            c.shoji(hx0 - u * 30.0, by - u * 30.0, u * 62.0, u * 24.0, 7, p.lit(hx(0x5a4436)), 1.0);
            c.roof(hx0, by - u * 27.0, u * 46.0, u * 34.0, 0.44, p.lit(hx(0x7a6448)));
            c.lantern(hx0 - u * 38.0, by - u * 25.0, u * 3.4, hx(0xf3e3c0));
            c.tree(x - u * 60.0, y + u * 6.0, u * 62.0, 76);
            c.stone(x + u * 62.0, y + u * 9.0, u * 16.0);
            c.pine(x + u * 82.0, y + u * 6.0, u * 48.0, -0.12);
        }
        "exercise" => {
            // the falls between two cliffs
            let rock = p.lit(hx(0x565e6a));
            for (s, seed) in [(-1.0f32, 5u32), (1.0, 6)] {
                let mut r = Rng(seed);
                let mut pts = vec![(x + s * u * 9.0, y + u * 10.0), (x + s * u * 8.0, y - u * 92.0)];
                for i in 0..=8 {
                    let k = i as f32 / 8.0;
                    pts.push((x + s * u * (14.0 + 64.0 * k), y - u * (100.0 - 104.0 * k * k) + r.r(-5.0, 5.0) * u));
                }
                pts.push((x + s * u * 84.0, y + u * 10.0));
                c.grade(poly(&pts), y - u * 100.0, mix(rock, p.hor, 0.25), 1.0, y + u * 10.0, mix(rock, p.top, 0.55), 1.0);
                for _ in 0..26 {
                    let (rx, ry) = (x + s * u * r.r(11.0, 40.0), y - u * r.r(0.0, 74.0));
                    c.line(rx, ry, rx + s * u * r.r(2.0, 8.0), ry + u * r.r(2.0, 9.0), mix(rock, p.top, 0.6), 0.5, u * 0.5);
                }
            }
            let ww = p.white();
            c.grade(Rect::from_xywh(x - u * 10.0, y - u * 92.0, u * 20.0, u * 101.0).map(PathBuilder::from_rect), y - u * 92.0,
                    mix(ww, p.mid, 0.25), 1.0, y + u * 9.0, ww, 1.0);
            let mut r = Rng(9);
            for _ in 0..40 {
                let fx = x + u * r.r(-9.6, 9.6);
                let y0 = y - u * r.r(20.0, 92.0);
                c.line(fx, y0, fx, y0 + u * r.r(12.0, 50.0), mix(ww, p.mid, 0.55), 0.5, u * r.r(0.3, 0.9));
            }
            for i in 0..9 {
                c.glow(x + u * (i as f32 - 4.0) * 5.0, y + u * 9.0, u * 13.0, ww, 0.5);
            }
            c.rock(x - u * 26.0, y + u * 14.0, u * 13.0, u * 9.0, 3);
            c.rock(x + u * 24.0, y + u * 15.0, u * 16.0, u * 10.0, 4);
            c.pine(x - u * 40.0, y - u * 34.0, u * 34.0, 0.24);
            c.pine(x + u * 42.0, y - u * 38.0, u * 36.0, -0.22);
            // a rope with paper streamers across the falls
            c.stroke(curve(|b| { b.move_to(x - u * 15.0, y - u * 66.0); b.quad_to(x, y - u * 58.0, x + u * 15.0, y - u * 66.0) }),
                     p.lit(hx(0xd8c08a)), 1.0, u * 1.6);
            for k in [-8.0, 0.0, 8.0] {
                c.fill(poly(&[(x + u * (k - 1.2), y - u * 61.5), (x + u * (k + 1.2), y - u * 61.5), (x + u * (k + 2.0), y - u * 55.0), (x + u * k, y - u * 53.0)]),
                       ww, 1.0);
            }
        }
        "garden" => {
            // raked gravel, stones and a round moon gate
            c.rect(-40.0, y - u * 26.0, w + 80.0, u * 30.0, p.lit(hx(0xc9c0ae)), 1.0);
            c.rect(-40.0, y - u * 31.0, w + 80.0, u * 6.0, p.lit(tile), 1.0);
            if p.snow {
                c.rect(-40.0, y - u * 33.0, w + 80.0, u * 3.4, p.white(), 0.9);
            }
            c.oval(x, y - u * 14.0, u * 24.0, u * 24.0, p.lit(hx(0x7a5a3c)), 1.0);
            c.oval(x, y - u * 14.0, u * 21.5, u * 21.5, mix(p.hor, p.mid, 0.35), 1.0);
            c.rect(x - u * 24.0, y + u * 4.0, u * 48.0, u * 8.0, p.ground(), 1.0);
            c.bamboo(x - u * 9.0, y + u * 4.0, u * 32.0, u * 1.2, 5, 0.3);
            c.bamboo(x + u * 8.0, y + u * 4.0, u * 28.0, u * 1.2, 9, 0.3);
            let sand = p.lit(hx(0xd6d0c2));
            for i in 0..26 {
                let k = i as f32 / 26.0;
                let yy = y + u * 8.0 + (h - y) * k * k;
                c.stroke(curve(|b| { b.move_to(-40.0, yy); b.cubic_to(w * 0.3, yy + u * 8.0 * k, w * 0.6, yy - u * 8.0 * k, w + 40.0, yy) }), sand,
                         0.35, 1.0 + 2.0 * k);
            }
            c.rock(x - u * 48.0, y + u * 12.0, u * 13.0, u * 14.0, 6);
            c.rock(x - u * 64.0, y + u * 14.0, u * 9.0, u * 7.0, 7);
            c.stone(x + u * 44.0, y + u * 10.0, u * 21.0);
            c.pine(x + u * 74.0, y + u * 8.0, u * 58.0, -0.18);
        }
        "map" => {
            // a headland with a lantern lighthouse, sails and the great wave's claws
            c.grade(curve(|b| { b.move_to(x - u * 10.0, y + u * 8.0); b.quad_to(x + u * 14.0, y - u * 34.0, x + u * 60.0, y - u * 32.0);
                                b.line_to(w + 60.0, y - u * 38.0); b.line_to(w + 60.0, y + u * 20.0); b.close() }),
                    y - u * 36.0, p.ground(), 1.0, y + u * 12.0, mix(p.lit(hx(0x565e6a)), p.top, 0.3), 1.0);
            let lx = x + u * 42.0;
            c.fill(poly(&[(lx - u * 7.0, y - u * 28.0), (lx - u * 4.4, y - u * 58.0), (lx + u * 4.4, y - u * 58.0), (lx + u * 7.0, y - u * 28.0)]),
                   p.lit(hx(0xcfc7b6)), 1.0);
            c.rect(lx - u * 4.2, y - u * 66.0, u * 8.4, u * 8.0, mix(p.lit(hx(0x9a8a60)), WARM, 0.3 + 0.7 * p.dark), 1.0);
            c.roof(lx, y - u * 65.0, u * 10.0, u * 9.0, 0.2, p.lit(tile));
            c.lamp(lx, y - u * 62.0, u * 34.0, WARM);
            c.pine(x + u * 72.0, y - u * 32.0, u * 40.0, -0.26);
            for (dx, dy, s) in [(-46.0, 2.0, 1.0), (-84.0, -2.0, 0.6), (-118.0, 5.0, 0.8)] {
                let (sx, sy, s) = (x + u * dx, y + u * dy, u * s);
                c.fill(curve(|b| { b.move_to(sx - s * 13.0, sy); b.quad_to(sx, sy + s * 7.0, sx + s * 13.0, sy - s * 1.0); b.close() }), p.lit(hx(0x6a4632)), 1.0);
                c.fill(curve(|b| { b.move_to(sx - s * 7.0, sy - s * 26.0); b.line_to(sx + s * 7.0, sy - s * 26.0); b.quad_to(sx + s * 11.0, sy - s * 12.0, sx + s * 8.0, sy - s * 3.0);
                                   b.line_to(sx - s * 7.0, sy - s * 3.0); b.close() }), p.lit(hx(0xf0e6d2)), 1.0);
                for k in [-2.4, 2.4] {
                    c.line(sx + s * k, sy - s * 26.0, sx + s * k * 1.2, sy - s * 3.0, p.lit(hx(0xb8a88c)), 0.8, s * 0.6);
                }
                c.line(sx, sy - s * 29.0, sx, sy, p.lit(hx(0x4a342a)), 1.0, s * 0.8);
            }
        }
        "screen" => {
            // the village: roofs in rows, windows lit one by one, a pagoda over them
            let px = x + u * 26.0;
            for i in 0..5 {
                let k = i as f32;
                let (hw, yy) = (u * (19.0 - 2.4 * k), y - u * (4.0 + 15.5 * k));
                c.shoji(px - hw * 0.62, yy - u * 9.0, hw * 1.24, u * 10.0, 3, p.lit(hx(0x7a3226)), if i < 3 { 0.8 } else { 0.0 });
                c.roof(px, yy - u * 7.0, hw * 1.25, u * 8.5, 0.5, p.lit(tile));
            }
            c.line(px, y - u * 84.0, px, y - u * 97.0, p.lit(hx(0xb08a48)), 1.0, u * 1.0);
            let mut r = Rng(12);
            for row in 0..2 {
                let mut hx1 = -20.0;
                while hx1 < w + 40.0 {
                    let hw = u * r.r(13.0, 20.0);
                    let by = y + u * (5.0 + 12.0 * row as f32);
                    if (hx1 - px).abs() > u * 22.0 || row == 1 {
                        c.shoji(hx1 - hw * 0.8, by - u * 11.0, hw * 1.6, u * 11.0, 4, p.lit(hx(0x4f3c34)), if r.f() < 0.72 { 1.0 } else { 0.0 });
                        c.roof(hx1, by - u * 9.0, hw * 1.08, u * r.r(11.0, 15.0), 0.6, p.lit(tile));
                    }
                    hx1 += hw * r.r(2.0, 2.5);
                }
            }
        }
        "chat" => {
            // the hot spring: round rocks, steam, a bath house
            c.hall(x + u * 34.0, y + u * 2.0, u * 26.0, u * 44.0, hx(0x5a4436), tile);
            c.pine(x + u * 78.0, y + u * 4.0, u * 46.0, -0.16);
            c.tree(x - u * 66.0, y + u * 4.0, u * 50.0, 77);
            let mut r = Rng(13);
            for i in 0..12 {
                c.rock(x - u * 74.0 + i as f32 * u * 12.0, y + u * r.r(7.0, 11.0), u * r.r(7.0, 11.0), u * r.r(6.0, 12.0), 90 + i);
            }
            c.stone(x - u * 30.0, y + u * 3.0, u * 17.0);
            for (dx, s) in [(-52.0, 1), (-18.0, 2), (12.0, 3)] {
                c.steam(x + u * dx, y + u * 10.0, u * 48.0, s);
            }
        }
        "square" => {
            // the festival street: stalls under strings of lanterns, a drum tower
            let tx = x + u * 4.0;
            let wood = p.lit(hx(0x8a3a28));
            for s in [-1.0, 1.0] {
                c.fill(poly(&[(tx + s * u * 14.0 - u, y + u * 4.0), (tx + s * u * 9.0 - u, y - u * 52.0), (tx + s * u * 9.0 + u, y - u * 52.0),
                              (tx + s * u * 14.0 + u, y + u * 4.0)]), wood, 1.0);
            }
            for k in [18.0, 34.0] {
                c.rect(tx - u * 13.0, y - u * k, u * 26.0, u * 8.0, p.lit(if k > 20.0 { hx(0xe8e0d0) } else { SHU }), 1.0);
            }
            c.roof(tx, y - u * 50.0, u * 17.0, u * 14.0, 0.3, p.lit(tile));
            let mut r = Rng(15);
            let mut sx = -10.0;
            while sx < w + 30.0 {
                if (sx - tx).abs() > u * 22.0 {
                    let hw = u * 14.0;
                    c.rect(sx - hw, y - u * 16.0, hw * 2.0, u * 21.0, mix(p.lit(hx(0x6a4632)), WARM, 0.15 + 0.45 * p.dark), 1.0);
                    c.rect(sx - hw, y - u * 3.0, hw * 2.0, u * 8.0, p.lit(hx(0x6a4632)), 1.0);
                    let col = [SHU, hx(0x2f5f8a), hx(0xd89a34), hx(0x3f7a5a)][(r.f() * 4.0) as usize % 4];
                    for i in 0..6 {
                        let a = sx - hw * 1.12 + hw * 2.24 * i as f32 / 6.0;
                        let c1 = p.lit(if i % 2 == 0 { col } else { hx(0xefe6d6) });
                        c.fill(poly(&[(a + hw * 0.06, y - u * 24.0), (a + hw * 0.36, y - u * 24.0), (a + hw * 0.374, y - u * 13.0), (a, y - u * 13.0)]),
                               mix(c1, WARM, 0.2 * p.dark), 1.0);
                    }
                    c.lamp(sx, y - u * 8.0, u * 18.0, WARM);
                }
                sx += u * 34.0;
            }
            for (a, b, n) in [(-0.02, 0.36, 9), (0.36, 0.70, 8), (0.72, 1.02, 7)] {
                c.string(w * a, y - u * 48.0, w * b, y - u * 48.0, u * 9.0, n, u * 2.8);
            }
        }
        "notes" => {
            let by = y + u * 7.0;
            c.rect(x - u * 24.0, by - u * 30.0, u * 48.0, u * 30.0, p.lit(hx(0xb39a74)), 1.0);
            c.shoji(x - u * 17.0, by - u * 26.0, u * 34.0, u * 22.0, 3, p.lit(hx(0x4f3c34)), 1.0);
            // the writer at the desk, a shadow on the paper
            let sh = p.lit(hx(0x2a1c1a));
            c.oval(x + u * 3.0, by - u * 17.5, u * 2.6, u * 3.0, sh, 0.75);
            c.fill(curve(|b| { b.move_to(x - u * 3.0, by - u * 8.8); b.quad_to(x + u * 0.0, by - u * 16.0, x + u * 4.0, by - u * 15.0);
                               b.quad_to(x + u * 9.0, by - u * 13.0, x + u * 10.0, by - u * 8.8); b.close() }), sh, 0.75);
            c.roof(x, by - u * 26.0, u * 38.0, u * 34.0, 0.32, p.lit(hx(0x7a6448)));
            c.stone(x - u * 40.0, y + u * 10.0, u * 17.0);
            for (i, dx) in [-78.0f32, -66.0, 50.0, 62.0, 78.0, 90.0].iter().enumerate() {
                c.bamboo(x + u * dx, y + u * 12.0, u * 120.0, u * 2.6, 95 + i as u32, 0.0);
            }
        }
        "you" => {
            // the mirror lake: a small island, one pine, one light
            c.fill(curve(|b| { b.move_to(x - u * 46.0, y + u * 9.0); b.quad_to(x, y - u * 8.0, x + u * 46.0, y + u * 9.0); b.close() }), p.ground(), 1.0);
            c.pine(x - u * 4.0, y + u * 2.0, u * 62.0, 0.16);
            c.stone(x + u * 24.0, y + u * 5.0, u * 17.0);
            let (bx, by) = (x - u * 92.0, y + u * 11.0);
            c.fill(curve(|b| { b.move_to(bx - u * 18.0, by - u * 3.0); b.quad_to(bx, by + u * 6.0, bx + u * 18.0, by - u * 3.0); b.quad_to(bx, by + u * 1.0, bx - u * 18.0, by - u * 3.0); b.close() }),
                   p.lit(hx(0x5a3c2c)), 1.0);
            c.lantern(bx + u * 13.0, by - u * 13.0, u * 2.6, hx(0xf3e3c0));
        }
        "customize" => {
            // the red arched bridge under the season's trees
            let red = p.shu();
            let (l, r, top) = (x - u * 58.0, x + u * 58.0, y - u * 20.0);
            for s in [-1.0, 1.0] {
                let bx = x + s * u * 70.0;
                c.fill(curve(|b| { b.move_to(bx - u * 40.0, y + u * 14.0); b.quad_to(bx, y - u * 8.0, bx + u * 40.0, y + u * 14.0); b.close() }), p.ground(), 1.0);
            }
            c.tree(x - u * 78.0, y + u * 4.0, u * 72.0, 78);
            c.tree(x + u * 80.0, y + u * 4.0, u * 80.0, 79);
            let arch = |b: &mut PathBuilder, dy: f32| { b.move_to(l, y + u * 5.0 + dy); b.quad_to(x, top * 2.0 - y + dy, r, y + u * 5.0 + dy) };
            c.stroke(curve(|b| arch(b, 0.0)), mix(red, p.top, 0.35), 1.0, u * 4.4);
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let bx = l + (r - l) * t;
                let by = (1.0 - t).powi(2) * (y + u * 5.0) + 2.0 * t * (1.0 - t) * (top * 2.0 - y) + t * t * (y + u * 5.0);
                c.rect(bx - u * 0.8, by - u * 13.0, u * 1.6, u * 13.0, red, 1.0);
                if i % 4 == 0 {
                    c.oval(bx, by - u * 14.2, u * 1.6, u * 2.0, p.lit(hx(0xd8b04a)), 1.0);
                }
                if i > 1 && i < 11 && i % 3 == 0 {
                    c.rect(bx - u * 1.0, by, u * 2.0, (y + u * 14.0 - by).max(1.0), mix(red, p.top, 0.45), 1.0);
                }
            }
            c.stroke(curve(|b| arch(b, -u * 11.0)), red, 1.0, u * 1.8);
            c.stroke(curve(|b| arch(b, -u * 6.0)), red, 1.0, u * 1.0);
            if p.snow {
                c.stroke(curve(|b| arch(b, -u * 12.2)), p.white(), 0.9, u * 1.2);
            }
            c.stone(x - u * 66.0, y + u * 9.0, u * 16.0);
            c.stone(x + u * 66.0, y + u * 9.0, u * 16.0);
        }
        _ => {
            // the watermill and its wheel
            c.fill(curve(|b| { b.move_to(x - u * 10.0, y + u * 12.0); b.quad_to(x + u * 50.0, y - u * 8.0, w + 60.0, y + u * 6.0); b.line_to(w + 60.0, y + u * 16.0); b.close() }),
                   p.ground(), 1.0);
            c.hall(x + u * 32.0, y + u * 5.0, u * 27.0, u * 54.0, hx(0x5a4436), hx(0x7a6448));
            let (wx, wy, r) = (x - u * 10.0, y - u * 12.0, u * 25.0);
            let wood = p.lit(hx(0x7a5638));
            for rr in [r, r * 0.80] {
                c.stroke(PathBuilder::from_circle(wx, wy, rr), wood, 1.0, u * 1.8);
            }
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.0 + 0.12;
                c.line(wx, wy, wx + a.cos() * r * 0.8, wy + a.sin() * r * 0.8, mix(wood, p.top, 0.2), 1.0, u * 1.2);
                c.line(wx + a.cos() * r * 0.78, wy + a.sin() * r * 0.78, wx + a.cos() * r * 1.06, wy + a.sin() * r * 1.06, wood, 1.0, u * 2.6);
            }
            c.oval(wx, wy, u * 3.4, u * 3.4, mix(wood, p.top, 0.4), 1.0);
            c.rect(wx - u * 62.0, y - u * 41.0, u * 58.0, u * 2.6, wood, 1.0);
            for k in [-58.0, -34.0] {
                c.rect(wx + u * k, y - u * 40.0, u * 1.8, u * 52.0, mix(wood, p.top, 0.3), 1.0);
            }
            c.grade(Rect::from_xywh(wx - u * 4.0, y - u * 41.0, u * 3.4, u * 50.0).map(PathBuilder::from_rect), y - u * 41.0, p.white(), 0.9,
                    y + u * 9.0, p.white(), 0.45);
            c.glow(wx, y + u * 12.0, u * 18.0, p.white(), 0.45);
            c.pine(x + u * 80.0, y + u * 4.0, u * 52.0, -0.14);
        }
    }
}

/// what hangs close to the eye: a branch of the season in the corner, and the festival's dressing
fn front(c: &mut Cv, place: &str, tab: bool) {
    let (w, h, u) = (c.w, c.h, c.u);
    let p = c.p.clone();
    // the branch reaches in from the top right
    let bark = p.lit(hx(0x33241f));
    let s = u * if tab { 1.0 } else { 0.62 };
    if !matches!(place, "square" | "notebook" | "notes" | "garden" | "exercise") {
        let mut r = Rng(place.len() as u32 * 77 + 5);
        for (a0, len) in [(2.80f32, 88.0f32), (2.45, 60.0), (3.02, 66.0)] {
            let (x0, y0) = (w + 30.0, -s * 8.0);
            let (x1, y1) = (x0 + a0.cos() * len * s, y0 + a0.sin() * len * s);
            c.stroke(curve(|b| { b.move_to(x0, y0); b.quad_to((x0 + x1) / 2.0, y0 + s * 2.0, x1, y1) }), bark, 1.0, s * 1.8);
            for i in 0..34 {
                let t = r.r(0.12, 1.0);
                let (bx, by) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t * t);
                let (ox, oy) = (bx + s * r.r(-7.0, 7.0), by + s * r.r(-5.0, 7.0));
                match p.season {
                    "winter" => {
                        // pine needles under snow
                        for k in 0..5 {
                            let a = 0.5 + k as f32 * 0.5;
                            c.line(ox, oy, ox + a.cos() * s * 5.0, oy + a.sin() * s * 4.0, mix(p.green(), p.top, 0.35), 0.9, s * 0.45);
                        }
                        if i % 2 == 0 {
                            c.oval(ox, oy - s * 0.6, s * 3.2, s * 1.1, p.white(), 0.85);
                        }
                    }
                    "spring" => {
                        for k in 0..5 {
                            let a = k as f32 * 1.2566;
                            c.oval(ox + a.cos() * s * 1.2, oy + a.sin() * s * 1.2, s * 1.0, s * 1.0, p.leaf(), 0.95);
                        }
                        c.oval(ox, oy, s * 0.5, s * 0.5, p.lit(hx(0xd8607a)), 1.0);
                    }
                    _ => {
                        for k in 0..5 {
                            let a = -0.4 + k as f32 * 0.95;
                            let l = s * 3.4;
                            c.fill(poly(&[(ox, oy), (ox + (a - 0.22).cos() * l * 0.5, oy + (a - 0.22).sin() * l * 0.5), (ox + a.cos() * l, oy + a.sin() * l),
                                          (ox + (a + 0.22).cos() * l * 0.5, oy + (a + 0.22).sin() * l * 0.5)]),
                                   mix(p.leaf(), p.lit(hx(0xe8a030)), r.f() * 0.5), 0.95);
                        }
                    }
                }
            }
        }
    }
    // grasses and stones along the bottom edge
    let mut r = Rng(place.len() as u32 + 3);
    for i in 0..70 {
        let x = r.r(-30.0, w + 30.0);
        let edge = ((x / w - 0.5).abs() * 2.0).powi(2);
        let t = u * (4.0 + 22.0 * edge) * r.r(0.4, 1.0);
        let c0 = mix(p.green(), p.top, 0.55);
        c.stroke(curve(|b| { b.move_to(x, h + 40.0); b.quad_to(x, h - t * 0.5, x + r.r(-0.4, 0.4) * t, h - t) }), c0, 0.9, 1.6);
        if i % 9 == 0 {
            c.rock(x, h + u * 3.0, u * r.r(6.0, 14.0), u * r.r(5.0, 10.0), 200 + i);
        }
    }
    festive(c, tab);
}

/// each step of the festival adds to the last: 1 a string of lanterns, 2 a second one and streamers, 3 confetti and
/// banners, 4 fireworks (kites by day)
fn festive(c: &mut Cv, tab: bool) {
    let (w, u, n) = (c.w, c.u * if tab { 1.0 } else { 0.6 }, c.p.festive);
    if n >= 1 {
        c.string(w * 0.40, -u * 6.0, w * 0.72, -u * 6.0, u * 8.0, 7, u * 3.4);
    }
    if n >= 2 {
        c.string(w * 0.70, -u * 6.0, w * 1.03, -u * 6.0, u * 10.0, 7, u * 3.4);
    }
    if n >= 3 {
        let mut r = Rng(303);
        for _ in 0..70 {
            let (x, y) = (r.r(w * 0.3, w), r.r(0.0, c.u * 100.0));
            let col = [hx(0xe2492f), hx(0xf2c94c), hx(0xf4efe4), hx(0x6fb6c8)][(r.f() * 4.0) as usize % 4];
            let (a, s) = (r.r(0.0, 6.28), u * r.r(0.7, 1.5));
            c.fill(poly(&[(x, y), (x + a.cos() * s * 2.0, y + a.sin() * s * 2.0), (x + a.cos() * s * 2.0 - a.sin() * s, y + a.sin() * s * 2.0 + a.cos() * s),
                          (x - a.sin() * s, y + a.cos() * s)]), mix(c.p.lit(col), col, 0.5), 0.85);
        }
    }
}

/// fireworks behind the mountains (the festival's last step, once it is dark)
fn fireworks(c: &mut Cv) {
    let (w, u) = (c.w, c.u);
    for (k, yy, s, col) in [(0.46, 30.0, 26.0, hx(0xffb347)), (0.60, 20.0, 19.0, hx(0xff6f61)), (0.90, 26.0, 22.0, hx(0x8fd8ff))] {
        let (x, y) = (w * k, u * yy);
        c.glow(x, y, u * s * 1.3, col, 0.35);
        for ring in [1.0f32, 0.66, 0.36] {
            let n = (30.0 * ring) as i32 + 6;
            for i in 0..n {
                let a = i as f32 * std::f32::consts::TAU / n as f32 + ring;
                let (r0, r1) = (u * s * ring * 0.62, u * s * ring);
                c.line(x + a.cos() * r0, y + a.sin() * r0, x + a.cos() * r1, y + a.sin() * r1 + u * 1.5 * ring, mix(col, [255, 250, 230], 0.35),
                       0.75, (u * 0.45).max(0.8));
                c.oval(x + a.cos() * r1, y + a.sin() * r1 + u * 1.5 * ring, u * 0.7, u * 0.7, [255, 246, 220], 0.95);
            }
        }
    }
}

// ---- the picture ----------------------------------------------------------------------------------------------------

/// where the sun or moon stands: it crosses the sky from left to right, high at noon and midnight
pub fn sky_light(hour: f64, v: &View) -> (f32, f32, f32) {
    let t = if (6.0..18.0).contains(&hour) { (hour - 6.0) / 12.0 } else { ((hour - 18.0).rem_euclid(24.0)) / 12.0 } as f32;
    // (behind a tab it keeps to the right, clear of the heading's words)
    let x = v.w as f32 * if v.horizon < v.h as f32 * 0.45 { 0.60 + 0.31 * t } else { 0.40 + 0.50 * t };
    let y = v.horizon * (0.88 - 0.62 * (t * std::f32::consts::PI).sin());
    (x, y, v.horizon * 0.105)
}

fn bake(c: Cv, name: &'static str, bgr: bool) -> (Layer, Vec<Light>) {
    let (w, h) = (c.pm.width() as usize, c.pm.height() as usize);
    let mut px = c.pm.take();
    let row_used = |y: usize, px: &[u8]| {
        let row = &px[y * w * 4..(y + 1) * w * 4];
        let a = row.chunks_exact(4).position(|p| p[3] != 0)?;
        let b = w - row.chunks_exact(4).rev().position(|p| p[3] != 0)?;
        Some((a as u32, b as u32))
    };
    let mut span: Vec<(u32, u32)> = (0..h).map(|y| row_used(y, &px).unwrap_or((0, 0))).collect();
    let top = span.iter().position(|s| s.1 > 0).unwrap_or(0);
    let bot = h - span.iter().rev().position(|s| s.1 > 0).unwrap_or(h - top);
    px.truncate(bot * w * 4);
    px.drain(..top * w * 4);
    span.truncate(bot);
    span.drain(..top);
    if bgr {
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    }
    px.shrink_to_fit();
    let opaque = name == "sky";
    (Layer { name, px, w, h: bot - top, top, depth: c.depth, span, opaque }, c.lights)
}

/// the sky every place shares: colours, stars, clouds (and the festival's fireworks). Paint it once per scene and size.
pub fn paint_sky(v: &View, s: &Scene) -> Arc<Layer> {
    let p = Pal::of(s);
    let mut c = Cv::new(v, &p, 0.0);
    let (w, h, u, hz) = (c.w, c.h, c.u, v.horizon);
    let m = v.margin as f32;
    let all = |y0: f32, y1: f32| Rect::from_ltrb(-m, y0, w + m, y1).map(PathBuilder::from_rect);
    c.grade(all(-m, hz * 0.52), 0.0, p.top, 1.0, hz * 0.5, p.mid, 1.0);
    c.grade(all(hz * 0.5, h + m), hz * 0.5, p.mid, 1.0, hz * 0.98, p.hor, 1.0);
    let mut r = Rng(2027);
    let wet = matches!(s.weather.as_str(), "rain" | "storm");
    if p.dark > 0.4 && !wet {
        for _ in 0..(150.0 * (p.dark - 0.4) / 0.6) as i32 {
            let (x, y) = (r.r(0.0, w), r.f().powf(1.5) * hz * 0.72);
            let sz = r.r(0.4, 1.25) * (u / 1.5).clamp(0.8, 1.8);
            c.oval(x, y, sz, sz, [255, 246, 226], r.r(0.25, 0.95) * (1.0 - y / hz));
        }
    }
    // long flat clouds, the way prints cut them
    let cl = mix(p.hor, p.white(), 0.3);
    let n = if matches!(s.weather.as_str(), "" | "clear") { 5 } else { 13 };
    for _ in 0..n {
        let (x, y, l) = (r.r(0.05, 1.0) * w, r.r(0.16, 0.66) * hz, u * r.r(26.0, 60.0));
        for (dx, dy, k) in [(0.0, 0.0, 1.0), (0.35, -2.6, 0.55), (-0.3, 2.4, 0.62)] {
            let (cx, cy, hl) = (x + l * dx, y + u * dy, l * k);
            c.fill(curve(|b| { b.move_to(cx - hl, cy); b.quad_to(cx, cy - u * 3.0, cx + hl, cy); b.quad_to(cx, cy + u * 1.6, cx - hl, cy); b.close() }), cl, 0.24);
        }
    }
    if p.festive >= 4 && p.dark > 0.5 {
        fireworks(&mut c);
    }
    Arc::new(bake(c, "sky", v.bgr).0)
}

/// the sun or moon and its halo
fn paint_moon(v: &View, p: &Pal) -> Layer {
    let mut c = Cv::new(v, p, 0.04);
    let (mx, my, mr) = sky_light(p.hour, v);
    let day = (6.0..18.0).contains(&p.hour);
    let disc = if day { mix(hx(0xfff0c8), hx(0xff9a5a), p.dark * 1.4) } else { hx(0xf6ecd2) };
    c.glow(mx, my, mr * 5.0, disc, 0.34);
    c.oval(mx, my, mr, mr, disc, 1.0);
    if !day {
        for (dx, dy, k) in [(-0.3, -0.2, 0.26), (0.25, 0.1, 0.2), (-0.05, 0.42, 0.16), (0.38, -0.36, 0.12)] {
            c.oval(mx + mr * dx, my + mr * dy, mr * k, mr * k * 0.9, hx(0xd9cba8), 0.45);
        }
    }
    bake(c, "moon", v.bgr).0
}

/// where a place lies in the valley (0, 1, 2 ..): the mountains behind it are seen from there
fn spot(place: &str) -> f32 {
    PLACES.iter().position(|p| p.0 == place).unwrap_or(0) as f32
}

/// a place on top of the shared sky
pub fn paint_place(place: &str, v: &View, s: &Scene, sky: &Arc<Layer>) -> World {
    let p = Pal::of(s);
    let tab = v.horizon < v.h as f32 * 0.45;
    let hz = v.horizon;
    let n = spot(place);
    let mut layers = vec![sky.clone()];
    if s.moon && !matches!(s.weather.as_str(), "rain" | "storm") {
        layers.push(Arc::new(paint_moon(v, &p)));
    }
    // each place stands somewhere else, so its thing and the mountains behind it are never quite where the last were
    let f = if tab { v.focus + [0.0, -0.10, -0.05, 0.04, -0.02, 0.02, -0.04][n as usize % 7] } else { v.focus };
    let mut c = Cv::new(v, &p, 0.12);
    let (w, u) = (c.w, c.u);
    // Fuji shows from about half the valley, further along each time
    let fx = [0.47, 0.42, 0.38, 0.45, -1.0, 0.50, -1.0, -1.0, 0.43, 0.52, 0.40, -1.0, -1.0, 0.46, 0.41, 0.49][n as usize % 16];
    if fx > 0.0 {
        c.fuji(w * fx, hz + u * 6.0, u * 92.0, u * 62.0, 0.82);
    }
    let tall = if fx > 0.0 { 26.0 } else { 52.0 };
    c.ridge(hz - u * 6.0, u * tall, u * (74.0 + tall * 0.6), 17, 0.86, true, u * 22.0, n * u * 61.0);
    c.mist(hz - u * 4.0, u * 12.0, 0.5, 18 + n as u32);
    layers.push(Arc::new(bake(c, "far", v.bgr).0));
    let mut c = Cv::new(v, &p, 0.26);
    c.ridge(hz + u * 3.0, u * 25.0, u * 52.0, 29, 0.5, true, u * 20.0, n * u * 97.0);
    c.mist(hz + u * 1.0, u * 10.0, 0.5, 19 + n as u32);
    layers.push(Arc::new(bake(c, "hills", v.bgr).0));
    let mut mid = Cv::new(v, &p, 0.45);
    let wet = middle(&mut mid, place, hz);
    let mut nr = Cv::new(v, &p, 0.72);
    near(&mut nr, place, f, hz);
    let water_y = hz + u * if place == "map" { -4.0 } else { 3.0 };
    if wet {
        // the water (in the middle layer) holds the place upside down, broken by the ripples
        reflect(&nr.pm, &mut mid.pm, (hz + u * 9.0) as i32 + v.margin as i32, u);
        mid.ripples(water_y + 2.0, v.h as f32, 77, 0.7);
    }
    let mut ground = None;
    if place == "home" && !tab {
        ground = Some(landing(&mut nr, hz));
    }
    let mut fr = Cv::new(v, &p, 1.0);
    front(&mut fr, place, tab);
    let mut lights = vec![];
    for (c, n) in [(mid, "mid"), (nr, "near"), (fr, "front")] {
        let (l, li) = bake(c, n, v.bgr);
        layers.push(Arc::new(l));
        lights.extend(li);
    }
    World { place: place.into(), view: *v, scene: s.clone(), layers, moon: sky_light(p.hour, v), lights, water: wet.then_some((water_y, v.h as f32)), ground }
}

/// one big torii on its own layer, standing at (x, base): the gate the opening scene glides through
pub fn gate(v: &View, x: f32, base: f32, tall: f32, wd: &World) -> (Layer, Vec<Light>) {
    let p = Pal::of(&wd.scene);
    let mut c = Cv::new(v, &p, 1.0);
    c.torii(x, base, tall);
    bake(c, "gate", v.bgr)
}

/// the stone landing on this side of the pond, flat on top: (x0, x1, y)
fn landing(c: &mut Cv, hz: f32) -> (f32, f32, f32) {
    let (w, h, u) = (c.w, c.h, c.u);
    let p = c.p.clone();
    let (x0, x1, y) = (w * 0.56, w * 0.86, hz + (h - hz) * 0.56);
    let st = p.lit(hx(0x7a7c84));
    c.fill(curve(|b| {
        b.move_to(x0 - u * 10.0, y + u * 11.0);
        b.quad_to(x0 - u * 4.0, y - u * 0.6, x0 + u * 6.0, y);
        b.line_to(x1 + u * 4.0, y);
        b.quad_to(w + 30.0, y - u * 2.0, w + 80.0, y - u * 5.0);
        b.line_to(w + 80.0, h + 60.0);
        b.line_to(x0 + u * 14.0, h + 60.0);
        b.quad_to(x0 - u * 4.0, y + u * 24.0, x0 - u * 10.0, y + u * 11.0);
        b.close();
    }), mix(p.ground(), p.top, 0.45), 1.0);
    // the slabs
    let n = 6;
    for i in 0..n {
        let (a, b) = (x0 + (x1 - x0) * i as f32 / n as f32, x0 + (x1 - x0) * (i + 1) as f32 / n as f32);
        c.grade(poly(&[(a + u * 0.4, y), (b - u * 0.4, y), (b + u * 0.6, y + u * 6.0), (a + u * 1.2, y + u * 6.0)]), y, mix(st, p.white(), 0.18), 1.0,
                y + u * 6.0, mix(st, p.top, 0.4), 1.0);
    }
    if p.snow {
        c.rect(x0, y - u * 0.5, x1 - x0, u * 1.2, p.white(), 0.85);
    }
    c.rock(x0 - u * 2.0, y + u * 5.0, u * 9.0, u * 8.0, 401);
    c.stone(x1 + u * 6.0, y + u * 1.5, u * 22.0);
    (x0, x1, y)
}

/// what keeps a page easy to read: dark behind the heading's words on the left, and the theme's paper laid thinly over
/// everything below the heading, more of it the brighter the day
pub fn paint_veil(v: &View, s: &Scene, paper: Rgb) -> Layer {
    let p = Pal::of(s);
    let mut c = Cv::new(v, &p, 0.0);
    let (w, h, hz, m) = (c.w, c.h, v.horizon, v.margin as f32);
    let day = 1.0 - p.dark;
    let stops = vec![GradientStop::new(0.0, rgba(paper, 0.74 + 0.10 * day)), GradientStop::new(0.58, rgba(paper, 0.62 + 0.16 * day)),
                     GradientStop::new(0.80, rgba(paper, 0.28 + 0.10 * day)),
                     GradientStop::new(1.0, rgba(paper, 0.0))];
    if let (Some(sh), Some(r)) = (LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(w * 0.80, 0.0), stops, SpreadMode::Pad,
                                                      Transform::identity()), Rect::from_ltrb(-m, -m, w * 0.80, hz)) {
        let mut paint = Paint::default();
        paint.shader = sh;
        c.pm.fill_path(&PathBuilder::from_rect(r), &paint, FillRule::Winding, c.tr, None);
    }
    let a = 0.34 + 0.42 * day;
    let bottom = Rect::from_ltrb(-m, hz, w + m, h + m).map(PathBuilder::from_rect);
    c.grade(bottom, hz, paper, a * 0.72, hz + 46.0, paper, a);
    bake(c, "veil", v.bgr).0
}

/// a whole world in one go
pub fn paint(place: &str, v: &View, s: &Scene) -> World {
    paint_place(place, v, s, &paint_sky(v, s))
}

/// `src` mirrored under the row `line` into `dst`, fading and wavering with depth
fn reflect(src: &Pixmap, dst: &mut Pixmap, line: i32, u: f32) {
    let (w, h) = (src.width() as i32, src.height() as i32);
    let (s, d) = (src.data(), dst.data_mut());
    for k in 0..(h - line).min(line) {
        let y = line + k;
        let sy = line - k;
        let a = 0.55 * (1.0 - k as f32 / (u * 95.0)).max(0.0);
        if a <= 0.0 {
            break;
        }
        let dx = ((k as f32 / (u * 1.1)).sin() * (0.6 + k as f32 / (u * 26.0)) * 1.4) as i32;
        let a = (a * 256.0) as u32;
        for x in 0..w {
            let sx = (x + dx).clamp(0, w - 1);
            let i = ((sy * w + sx) * 4) as usize;
            let sa = s[i + 3] as u32 * a / 256;
            if sa == 0 {
                continue;
            }
            let o = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                d[o + c] = (s[i + c] as u32 * a / 256 + d[o + c] as u32 * (255 - sa) / 255).min(255) as u8;
            }
        }
    }
}

impl World {
    /// stack the layers into `buf` (`stride` bytes a row, the view's size, four bytes a pixel): the camera at
    /// (cx, cy) px moves each layer by that times its depth
    pub fn compose(&self, buf: &mut [u8], stride: usize, cx: f32, cy: f32) {
        for l in &self.layers {
            l.blend(buf, stride, self.view, (cx * l.depth, cy * l.depth), 255);
        }
    }
}

impl Layer {
    /// over `buf`, moved by `off` px and faded to `alpha`; what falls outside is cut. An opaque layer moved further
    /// than its margin repeats its edge.
    pub fn blend(&self, buf: &mut [u8], stride: usize, v: View, off: (f32, f32), alpha: u32) {
        self.blend_rows(buf, stride, v, off, alpha, 0, v.h);
    }

    /// blend, only the view's rows y0..y1 (`buf` starts at row y0)
    #[allow(clippy::too_many_arguments)]
    pub fn blend_rows(&self, buf: &mut [u8], stride: usize, v: View, off: (f32, f32), alpha: u32, y0: usize, y1: usize) {
        if alpha == 0 {
            return;
        }
        let m = v.margin as i32;
        let (ox, oy) = (off.0.round() as i32, off.1.round() as i32);
        for y in y0 as i32..y1 as i32 {
            // the layer's row and the column that lands at x = 0
            let mut sy = y + m - oy - self.top as i32;
            if self.opaque {
                sy = sy.clamp(0, self.h as i32 - 1);
            }
            if sy < 0 || sy >= self.h as i32 {
                continue;
            }
            let (a, b) = self.span[sy as usize];
            let sx0 = m - ox;
            let x0 = (a as i32 - sx0).max(0);
            let x1 = (b as i32 - sx0).min(v.w as i32);
            if x1 <= x0 {
                continue;
            }
            let src = &self.px[(sy as usize * self.w + (sx0 + x0) as usize) * 4..(sy as usize * self.w + (sx0 + x1) as usize) * 4];
            let dst = &mut buf[(y as usize - y0) * stride + x0 as usize * 4..(y as usize - y0) * stride + x1 as usize * 4];
            if self.opaque && alpha >= 255 {
                dst.copy_from_slice(src);
                continue;
            }
            blend_row(dst, src, alpha);
        }
    }
}

/// premultiplied `src` over `dst`, `alpha` 0..=255
pub fn blend_row(dst: &mut [u8], src: &[u8], alpha: u32) {
    let k = alpha + (alpha >> 7);
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let inv = 256 - ((s[3] as u32 * k) >> 8) * 257 / 256;
        for c in 0..3 {
            d[c] = ((s[c] as u32 * k + d[c] as u32 * inv) >> 8).min(255) as u8;
        }
        d[3] = 255;
    }
}

/// how festive the world is: one step for the first finished exam, all four once every one is done.
/// `exams` are (the day it was, finished)
pub fn festive_of(done: usize, total: usize) -> u8 {
    if done == 0 || total == 0 {
        return 0;
    }
    if done >= total {
        return 4;
    }
    1 + (done * 3 / total).min(2) as u8
}
