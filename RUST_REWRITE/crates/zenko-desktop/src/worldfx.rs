//! (Rust) Everything that moves in the painted shrine: rain, snow, petals, leaves, fireflies, mist, twinkling and
//! falling stars, the moon, rippling reflections, flickering lanterns, and Zenko with her little fire. Shared by the
//! full-screen focus scene (scenewin.rs) and the living wallpaper (wallwin.rs). Platform-free: `Stage::draw` paints
//! one frame into its own BGRA buffer, and every effect is a plain function of the time, so any frame rate (or a
//! still) looks right and tests can ask for any moment.
use crate::framefox::{clip_ix, clips};
use crate::world::{self, Scene, View};
use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont};
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub type Px = [u8; 4];

/// One painted picture of the shrine, flattened, with the masks the effects need.
pub struct Painted {
    pub w: usize,
    pub h: usize,
    /// BGRA, opaque
    pub base: Vec<Px>,
    /// how much of the open sky shows at each pixel (the moon and the stars stay behind the mountains)
    pub sky: Vec<u8>,
    /// how much open water shows at each pixel
    pub wet: Vec<u8>,
    /// what lies far back (255) rather than up close (0): mist drifts behind the shrine, not over it
    pub back: Vec<u8>,
    /// the water's top and bottom rows
    pub water: Option<(i32, i32)>,
    /// x, y, radius, colour (RGB)
    pub lights: Vec<(f32, f32, f32, [u8; 3])>,
    /// where the moon rests, and its radius
    pub moon: (f32, f32, f32),
    /// the flat patch where Zenko sleeps and walks: x0, x1, y of the ground line
    pub ground: (f32, f32, f32),
}

/// One layer of the painting for `Painted::flatten`: premultiplied BGRA, `w` pixels wide.
pub struct Sheet<'a> {
    pub px: &'a [u8],
    pub w: usize,
    pub h: usize,
    /// where its top left corner lands on the picture
    pub x: i32,
    pub y: i32,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Sky,
    Far,
    /// water from this row of the picture down
    Water(i32),
    Near,
}

impl Painted {
    /// the shrine by its pond, painted full screen (world.rs) and flattened for the effects
    pub fn shrine(w: usize, h: usize, scene: &Scene) -> Painted {
        let v = View::full(w, h, true);
        let wd = world::paint("home", &v, scene);
        let m = v.margin as i32;
        let top = wd.water.map_or(h as i32, |q| q.0.ceil() as i32);
        let sheets: Vec<Sheet> = wd.layers.iter().map(|l| Sheet {
            px: &l.px, w: l.w, h: l.h, x: -m, y: l.top as i32 - m,
            kind: match l.name {
                "sky" | "moon" => Kind::Sky,
                "mid" => Kind::Water(top),
                "near" | "front" => Kind::Near,
                _ => Kind::Far,
            },
        }).collect();
        let mut p = Painted::flatten(w, h, &sheets);
        p.water = wd.water.map(|q| (q.0.ceil() as i32, (q.1 as i32).min(h as i32)));
        p.moon = wd.moon;
        p.lights = wd.lights.iter().map(|l| (l.x, l.y, l.r, l.color)).collect();
        if let Some(g) = wd.ground {
            p.ground = g;
        }
        p
    }

    pub fn flatten(w: usize, h: usize, sheets: &[Sheet]) -> Painted {
        let mut base = vec![[0u8, 0, 0, 255]; w * h];
        let mut sky = vec![0u8; w * h];
        let mut wet = vec![0u8; w * h];
        let mut back = vec![255u8; w * h];
        for s in sheets {
            for sy in 0..s.h {
                let y = sy as i32 + s.y;
                if y < 0 || y >= h as i32 {
                    continue;
                }
                for x in 0..w {
                    let sx = x as i32 - s.x;
                    if sx < 0 || sx >= s.w as i32 {
                        continue;
                    }
                    let p = &s.px[(sy * s.w + sx as usize) * 4..][..4];
                    let a = p[3] as u32;
                    if a == 0 {
                        continue;
                    }
                    let i = y as usize * w + x;
                    let k = 255 - a;
                    let d = &mut base[i];
                    d[0] = (p[0] as u32 + (d[0] as u32 * k + 127) / 255).min(255) as u8;
                    d[1] = (p[1] as u32 + (d[1] as u32 * k + 127) / 255).min(255) as u8;
                    d[2] = (p[2] as u32 + (d[2] as u32 * k + 127) / 255).min(255) as u8;
                    let hide = |v: u8| ((v as u32 * k + 127) / 255) as u8;
                    sky[i] = if s.kind == Kind::Sky { (a + hide(sky[i]) as u32).min(255) as u8 } else { hide(sky[i]) };
                    match s.kind {
                        Kind::Water(from) if y >= from => {
                            wet[i] = (a + hide(wet[i]) as u32).min(255) as u8;
                            sky[i] = 0;
                        }
                        Kind::Near => {
                            wet[i] = hide(wet[i]);
                            back[i] = hide(back[i]);
                        }
                        _ => {}
                    }
                }
            }
        }
        Painted { w, h, base, sky, wet, back, water: None, lights: vec![], moon: (w as f32 * 0.7, h as f32 * 0.2, h as f32 * 0.04),
                  ground: (w as f32 * 0.55, w as f32 * 0.8, h as f32 * 0.88) }
    }
}

impl Painted {
    /// darken the painting towards its edges, like a film frame (`a` = 0 to 1)
    pub fn vignette(&mut self, a: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        for (y, row) in self.base.chunks_mut(self.w).enumerate() {
            let dy = (y as f32 / h - 0.5) * 1.9;
            for (x, p) in row.iter_mut().enumerate() {
                let dx = (x as f32 / w - 0.5) * 1.75;
                let k = 1.0 - smooth(((dx * dx + dy * dy).sqrt() - 0.55) / 0.85) * 0.84 * a;
                for q in &mut p[..3] {
                    *q = (*q as f32 * k + 0.5) as u8;
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weather {
    Clear,
    Rain,
    Snow,
    Petals,
    Leaves,
    Fireflies,
}

impl Weather {
    /// Companion::wx_kind's names. Fireflies only come out in the dark.
    pub fn of(kind: &str, hour: f64) -> Weather {
        match kind {
            "rain" => Weather::Rain,
            "snow" => Weather::Snow,
            "petals" => Weather::Petals,
            "leaves" => Weather::Leaves,
            "fireflies" if night(hour) > 0.4 => Weather::Fireflies,
            _ => Weather::Clear,
        }
    }
}

/// 0 in daylight, 1 at night, sliding through dawn (5 to 7) and dusk (17:30 to 19:30)
pub fn night(hour: f64) -> f32 {
    let h = hour.rem_euclid(24.0);
    let d = if h < 12.0 { (7.0 - h) / 2.0 } else { (h - 17.5) / 2.0 };
    smooth(d as f32)
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoxAt {
    pub clip: &'static str,
    /// seconds into the clip
    pub t: f64,
    /// plays once and holds its last frame
    pub once: bool,
    /// the clip's anchor (her centre) on the picture
    pub x: f32,
    pub flip: bool,
    pub alpha: f32,
}

/// What one frame shows.
#[derive(Clone, Debug)]
pub struct Shot {
    /// seconds, any start
    pub t: f64,
    pub hour: f64,
    pub weather: Weather,
    /// centre of the moon in pixels, and its age in days (14.8 is full); None on a day sky
    pub moon: Option<(f32, f32, f32)>,
    pub moon_dim: f32,
    pub fox: Option<FoxAt>,
    /// the fire's strength and how far the paper umbrella has faded in, 0 to 1
    pub fire: f32,
    pub umbrella: f32,
    /// where foxfire is swirling (she's stepping into or out of the painting), and how strong
    pub foxfire: f32,
}

/// Where the moon stands after a share `p` (0 to 1) of the session: it rises on the left, sets on the right.
pub fn moon_arc(w: usize, h: usize, p: f64) -> (f32, f32) {
    let p = p.clamp(0.0, 1.0) as f32;
    (w as f32 * (0.14 + 0.72 * p), h as f32 * (0.33 - 0.21 * (std::f32::consts::PI * p).sin()))
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// a fixed "random" number from 0 to 1 for effect piece `a`, property `b`
fn rnd(a: u32, b: u32) -> f32 {
    (hash(a, b) & 0xff_ffff) as f32 / 0xff_ffff as f32
}

fn vnoise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - xi), smooth(y - yi));
    let (a, b) = (xi as i32 as u32, yi as i32 as u32);
    let g = |dx: u32, dy: u32| rnd(a.wrapping_add(dx), b.wrapping_add(dy).wrapping_add(0x5000));
    let top = g(0, 0) + (g(1, 0) - g(0, 0)) * fx;
    let bot = g(0, 1) + (g(1, 1) - g(0, 1)) * fx;
    top + (bot - top) * fy
}

#[inline(always)]
fn mix(p: &mut Px, c: [i32; 3], a: i32) {
    for k in 0..3 {
        let v = p[k] as i32;
        p[k] = (v + (((c[k] - v) * a) >> 8)) as u8;
    }
}

/// light added on top without ever burning out
#[inline(always)]
fn screen(p: &mut Px, c: [i32; 3], a: i32) {
    for k in 0..3 {
        let v = p[k] as i32;
        p[k] = (v + (((255 - v) * ((c[k] * a) >> 8)) >> 8)) as u8;
    }
}

/// RGB to the buffer's BGR order
const fn c(r: i32, g: i32, b: i32) -> [i32; 3] {
    [b, g, r]
}

/// a line of text as a coverage mask
pub struct Label {
    pub w: usize,
    pub h: usize,
    a: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Face {
    Display,
    Sans,
}

impl Label {
    pub fn new(text: &str, px: f32, face: Face) -> Label {
        static DISPLAY: &[u8] = include_bytes!("../../../assets/fonts/zenko-display.ttf");
        static SANS: &[u8] = include_bytes!("../../../assets/fonts/zenko-sans.ttf");
        static MARU: &[u8] = include_bytes!("../../../assets/fonts/ZenMaruGothic-Regular.ttf");
        let own = FontRef::try_from_slice(if face == Face::Display { DISPLAY } else { SANS });
        let (Ok(own), Ok(maru)) = (own, FontRef::try_from_slice(MARU)) else { return Label { w: 0, h: 0, a: vec![] } };
        let sc = PxScale::from(px);
        let base = own.as_scaled(sc).ascent();
        let (mut x, mut glyphs) = (1.0f32, vec![]);
        for ch in text.chars().filter(|c| !c.is_control()) {
            // what the website face lacks comes from Zen Maru Gothic; what neither has is left out
            let f = if own.glyph_id(ch).0 != 0 || ch == ' ' { &own } else { &maru };
            let id = f.glyph_id(ch);
            if id.0 == 0 && ch != ' ' {
                continue;
            }
            if let Some(o) = f.outline_glyph(id.with_scale_and_position(sc, ab_glyph::point(x, base))) {
                glyphs.push(o);
            }
            x += f.as_scaled(sc).h_advance(id);
        }
        let (w, h) = (x.ceil() as usize + 2, (px * 1.35).ceil() as usize);
        let mut a = vec![0u8; w * h];
        for o in glyphs {
            let b = o.px_bounds();
            o.draw(|gx, gy, v| {
                let (px, py) = (gx as i32 + b.min.x as i32, gy as i32 + b.min.y as i32);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let d = &mut a[py as usize * w + px as usize];
                    *d = (*d).max((v * 255.0) as u8);
                }
            });
        }
        Label { w, h, a }
    }
}

/// The painting plus everything that moves over it.
pub struct Stage {
    pub p: Painted,
    pub frame: Vec<Px>,
    /// a soft strip of mist that wraps around: width, height, alpha
    mist: (usize, usize, Vec<u8>),
    umbrella: Option<Pixmap>,
    hearth: Option<Pixmap>,
    u: f32,
}

impl Stage {
    pub fn new(p: Painted) -> Stage {
        let (w, h) = (p.w, p.h);
        let u = h as f32 / 1080.0;
        let (mw, mh) = (w * 3 / 2, (h as f32 * 0.13) as usize);
        let mut mist = vec![0u8; mw * mh];
        for y in 0..mh {
            let v = y as f32 / mh.max(1) as f32;
            let edge = (std::f32::consts::PI * v).sin().powi(2);
            for x in 0..mw {
                // two copies of the noise faded into each other, so the strip has no seam
                let q = x as f32 / mw as f32;
                let at = |x: f32| {
                    0.65 * vnoise(x / (230.0 * u), v * 2.2) + 0.35 * vnoise(x / (80.0 * u) + 40.0, v * 5.0 + 9.0)
                };
                let n = at(x as f32) * (1.0 - q) + at(x as f32 - mw as f32) * q;
                mist[y * mw + x] = (smooth((n - 0.30) / 0.45) * edge * 255.0) as u8;
            }
        }
        let frame = p.base.clone();
        Stage { p, frame, mist: (mw, mh, mist), umbrella: None, hearth: None, u }
    }

    /// the same place painted again (another hour, other weather), at the same size
    pub fn repaint(&mut self, p: Painted) {
        if (p.w, p.h) == (self.p.w, self.p.h) {
            self.p = p;
        } else {
            *self = Stage::new(p);
        }
    }

    /// how many screen pixels one of her art pixels takes
    pub fn zoom(&self) -> i32 {
        ((self.u * 2.1).round() as i32).max(if self.p.h >= 700 { 2 } else { 1 })
    }

    /// where she sleeps, and where the fire burns beside her
    pub fn bed(&self) -> (f32, f32) {
        let (x0, x1, _) = self.p.ground;
        let mid = (x0 + x1) / 2.0;
        let z = self.zoom() as f32;
        (mid - 14.0 * z, mid + 72.0 * z)
    }

    pub fn draw(&mut self, s: &Shot) -> &[Px] {
        self.frame.copy_from_slice(&self.p.base);
        let dark = night(s.hour);
        if dark > 0.0 && !matches!(s.weather, Weather::Rain | Weather::Snow) {
            self.stars(s.t, dark);
        }
        if let Some(m) = s.moon {
            self.moon(m, s.moon_dim);
        }
        self.water(s, dark);
        self.lanterns(s.t, dark);
        let thick = if matches!(s.weather, Weather::Rain | Weather::Snow) { 0.42 } else { 0.24 };
        self.mist(s.t, 0.46, 9.0, thick, dark);
        self.mist(s.t + 400.0, 0.545, -14.0, thick * 0.8, dark);
        self.hearth(s, dark);
        match s.weather {
            Weather::Rain => self.rain(s),
            Weather::Snow => self.snow(s.t),
            Weather::Petals => self.flutter(s.t, dark, &[(246, 196, 208), (252, 222, 228), (236, 168, 188)], 46),
            Weather::Leaves => self.flutter(s.t, dark, &[(206, 84, 42), (222, 142, 52), (170, 52, 38)], 30),
            Weather::Fireflies => self.fireflies(s.t),
            Weather::Clear => {}
        }
        &self.frame
    }

    /// `f(dx, dy, pixel index)` for every pixel of a box, cut to the picture
    fn boxed(w: usize, h: usize, x0: f32, y0: f32, x1: f32, y1: f32, mut f: impl FnMut(f32, f32, usize)) {
        let (ax, ay) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (bx, by) = (x1.ceil().clamp(0.0, w as f32) as usize, y1.ceil().clamp(0.0, h as f32) as usize);
        for y in ay..by {
            for x in ax..bx {
                f(x as f32 + 0.5, y as f32 + 0.5, y * w + x);
            }
        }
    }

    fn glow(&mut self, x: f32, y: f32, r: f32, col: [i32; 3], a: f32) {
        let (w, h) = (self.p.w, self.p.h);
        let (k, a) = (1.0 / (r * r), (a * 256.0).min(256.0));
        let fr = &mut self.frame;
        Self::boxed(w, h, x - r, y - r, x + r, y + r, |px, py, i| {
            let d = 1.0 - ((px - x) * (px - x) + (py - y) * (py - y)) * k;
            if d > 0.0 {
                screen(&mut fr[i], col, (d * d * a) as i32);
            }
        });
    }

    fn stars(&mut self, t: f64, dark: f32) {
        let (w, h) = (self.p.w as f32, self.p.h as f32);
        for i in 0..46u32 {
            let (x, y) = (rnd(i, 1) * w, rnd(i, 2).powf(1.4) * h * 0.45);
            let tw = 0.5 + 0.5 * ((t as f32 * (0.5 + 1.6 * rnd(i, 3))) + rnd(i, 4) * 6.28).sin();
            let ix = y as usize * self.p.w + x as usize;
            let vis = self.p.sky.get(ix).copied().unwrap_or(0) as f32 / 255.0;
            if vis > 0.6 {
                let r = (1.2 + 1.5 * rnd(i, 5).powi(3)) * self.u.max(0.6);
                self.glow(x, y, r * 2.2, c(226, 232, 255), dark * vis * (0.25 + 0.75 * tw));
            }
        }
        // a falling star about once a minute and a half
        let (n, part) = ((t / 47.0).floor(), (t.rem_euclid(47.0)) as f32);
        let n = n as i64 as u32;
        if part < 0.9 && rnd(n, 50) < 0.55 {
            let k = part / 0.9;
            let (x0, y0) = ((0.2 + 0.6 * rnd(n, 51)) * w, (0.05 + 0.12 * rnd(n, 52)) * h);
            for j in 0..26 {
                let b = k - j as f32 * 0.008;
                let (x, y) = (x0 + b * w * 0.16, y0 + b * h * 0.09);
                let ix = (y.max(0.0) as usize * self.p.w + x.max(0.0) as usize).min(self.p.sky.len() - 1);
                if b > 0.0 && self.p.sky[ix] > 150 {
                    let a = (1.0 - j as f32 / 26.0) * (std::f32::consts::PI * k).sin() * dark;
                    self.glow(x, y, 3.2 * self.u, c(236, 240, 255), a * 0.8);
                }
            }
        }
    }

    fn moon(&mut self, (x, y, age): (f32, f32, f32), dim: f32) {
        let (w, h, r) = (self.p.w, self.p.h, self.p.moon.2.max(6.0));
        let sky = &self.p.sky;
        let fr = &mut self.frame;
        // the halo
        let gr = r * 4.6;
        let k = 1.0 / (gr * gr);
        Self::boxed(w, h, x - gr, y - gr, x + gr, y + gr, |px, py, i| {
            let d = 1.0 - ((px - x).powi(2) + (py - y).powi(2)) * k;
            if d > 0.0 {
                // mostly behind the mountains, a little of it spills over them
                let v = 0.22 + 0.78 * sky[i] as f32 / 255.0;
                screen(&mut fr[i], c(186, 196, 224), (d * d * d * v * dim * 118.0) as i32);
            }
        });
        // the disc: the lit part between the limb and the terminator, with its grey seas
        let phase = (age / 29.530_59 * std::f32::consts::TAU).cos();
        let waxing = age < 14.765;
        Self::boxed(w, h, x - r - 1.0, y - r - 1.0, x + r + 1.0, y + r + 1.0, |px, py, i| {
            let (dx, dy) = ((px - x) / r, (py - y) / r);
            let d = (dx * dx + dy * dy).sqrt();
            let edge = ((1.0 - d) * r + 0.5).clamp(0.0, 1.0);
            if edge <= 0.0 || sky[i] == 0 {
                return;
            }
            let side = if waxing { dx } else { -dx };
            let half = (1.0 - dy * dy).max(0.0).sqrt();
            let lit = smooth((side - phase * half) * r / 3.0 + 0.5);
            // the painter's moon (world.rs paint_moon): the same cream and the same grey seas
            let sea = [(-0.3f32, -0.2f32, 0.26f32), (0.25, 0.1, 0.2), (-0.05, 0.42, 0.16), (0.38, -0.36, 0.12)].iter()
                .map(|(sx, sy, k)| ((1.0 - ((dx - sx).powi(2) + ((dy - sy) / 0.9).powi(2)).sqrt() / k) * k * r).clamp(0.0, 1.0))
                .fold(0.0, f32::max) * 0.45;
            let col = c((246.0 - 29.0 * sea) as i32, (236.0 - 33.0 * sea) as i32, (210.0 - 42.0 * sea) as i32);
            let a = edge * sky[i] as f32 / 255.0 * (0.10 + 0.90 * lit) * (0.35 + 0.65 * dim);
            mix(&mut fr[i], col, (a * 256.0) as i32);
        });
    }

    /// The painted reflections waver with slow ripples, the moon lays a broken path of light on the pond, and rain
    /// leaves rings.
    fn water(&mut self, s: &Shot, dark: f32) {
        let Some((y0, y1)) = self.p.water else { return };
        let (w, h) = (self.p.w as i32, self.p.h as i32);
        let (y0, y1) = (y0.clamp(0, h), y1.clamp(0, h));
        let t = s.t as f32;
        let u = self.u;
        let calm = if s.weather == Weather::Rain { 1.5 } else { 1.0 };
        let path = s.moon.map(|m| (m.0, s.moon_dim * dark * 0.62));
        for y in y0..y1 {
            // rows further down are nearer to you: the ripples grow and spread
            let deep = (y - y0) as f32 / (y1 - y0).max(1) as f32;
            let yy = (y - y0) as f32 / u;
            let amp = (0.7 + 4.6 * deep) * u * calm;
            let up = ((yy * 0.50 / (0.35 + deep)) + t * 1.5).sin();
            let sy = (y + (up * (0.6 + 2.2 * deep) * u) as i32).clamp(y0, y1 - 1);
            let src = &self.p.base[(sy * w) as usize..][..w as usize];
            let sw = &self.p.wet[(sy * w) as usize..][..w as usize];
            let wet = &self.p.wet[(y * w) as usize..][..w as usize];
            let dst = &mut self.frame[(y * w) as usize..][..w as usize];
            let glint = ((yy * 1.9 / (0.3 + deep)) - t * 2.1).sin().max(0.0).powi(6) * 11.0;
            for bx in (0..w).step_by(16) {
                let xe = (bx + 16).min(w);
                if wet[bx as usize..xe as usize].iter().all(|v| *v == 0) {
                    continue;
                }
                let q = bx as f32 / u;
                let shift = (up * amp * 0.5 + (q * 0.011 + yy * 0.09 - t * 0.9).sin() * amp * 0.55) as i32;
                let g = (glint * (0.5 + 0.5 * (q * 0.021 + yy * 0.7 + t * 0.6).sin())) as i32;
                for x in bx..xe {
                    let v = wet[x as usize] as i32;
                    if v == 0 {
                        continue;
                    }
                    let sx = (x + shift).clamp(0, w - 1) as usize;
                    let d = &mut dst[x as usize];
                    if sw[sx] > 200 {
                        let q = src[sx];
                        mix(d, [q[0] as i32, q[1] as i32, q[2] as i32], v + (v >> 7));
                    }
                    if g > 0 {
                        screen(d, [255, 240, 225], (g * v) >> 8);
                    }
                }
            }
            if let Some((mx, k)) = path && k > 0.02 {
                let half = (26.0 + 95.0 * deep) * u;
                let row = (yy / (2.0 + 5.0 * deep)).floor();
                let sway = (vnoise(row * 0.7, t * 0.8) - 0.5) * half * 0.9;
                let part = half * (0.15 + 0.85 * vnoise(row * 1.3 + 50.0, t * 1.1));
                let c0 = mx + sway;
                for x in (c0 - part).max(0.0) as i32..(c0 + part).clamp(0.0, w as f32) as i32 {
                    let e = 1.0 - ((x as f32 - c0) / part).abs();
                    let on = smooth((vnoise(row * 2.1 + 9.0, t * 1.4 + 70.0) - 0.42) * 4.0);
                    let v = wet[x as usize] as f32 / 255.0;
                    screen(&mut dst[x as usize], c(236, 228, 204), (e.min(0.5) * on * k * v * 230.0) as i32);
                }
            }
        }
        if s.weather == Weather::Rain {
            for i in 0..70u32 {
                let life = 0.9 + 0.7 * rnd(i, 60);
                let q = t / life + rnd(i, 61);
                let (n, k) = (q.floor() as i32 as u32, q.fract());
                let (x, y) = (rnd(i, n.wrapping_add(7000)) * w as f32,
                              y0 as f32 + rnd(i, n.wrapping_add(9000)) * (y1 - y0) as f32);
                let r = (5.0 + 26.0 * k) * u * (0.45 + 0.8 * (y - y0 as f32) / (y1 - y0).max(1) as f32);
                let steps = (r * 5.0) as i32 + 8;
                for j in 0..steps {
                    let a = j as f32 / steps as f32 * std::f32::consts::TAU;
                    let (px, py) = ((x + a.cos() * r) as i32, (y + a.sin() * r * 0.30) as i32);
                    if px >= 0 && px < w && py >= y0 && py < y1 {
                        let ix = (py * w + px) as usize;
                        let v = self.p.wet[ix] as f32 / 255.0;
                        screen(&mut self.frame[ix], c(196, 212, 236), ((1.0 - k) * 105.0 * v) as i32);
                    }
                }
            }
        }
    }

    fn lanterns(&mut self, t: f64, dark: f32) {
        let t = t as f32;
        for i in 0..self.p.lights.len() {
            let (x, y, r, col) = self.p.lights[i];
            let k = i as u32;
            let f = 0.60 + 0.40 * vnoise(t * 2.3 + rnd(k, 70) * 90.0, k as f32) - 0.10 * vnoise(t * 9.0, k as f32 + 50.0);
            let a = f * (0.10 + 0.42 * dark);
            let col = [col[2] as i32, col[1] as i32, col[0] as i32];
            // (the painter already drew the steady part of the glow; this is the breathing on top)
            self.glow(x, y, r * 0.85, col, a * 0.42);
            self.glow(x, y, r * 0.22, col, a * 0.60);
        }
    }

    fn mist(&mut self, t: f64, at: f32, speed: f32, thick: f32, dark: f32) {
        let (mw, mh, m) = (self.mist.0, self.mist.1, &self.mist.2);
        let w = self.p.w;
        let off = (t * speed as f64 * self.u as f64).rem_euclid(mw as f64) as usize;
        let y0 = (self.p.h as f32 * at) as usize;
        let lerp = |a: f32, b: f32| (a + (b - a) * dark) as i32;
        let col = c(lerp(236.0, 128.0), lerp(236.0, 142.0), lerp(236.0, 172.0));
        let k = (thick * 256.0) as i32;
        for y in 0..mh {
            if y0 + y >= self.p.h {
                break;
            }
            let row = &mut self.frame[(y0 + y) * w..][..w];
            let src = &m[y * mw..][..mw];
            let back = &self.p.back[(y0 + y) * w..][..w];
            let first = (mw - off).min(w);
            let near = |b: u8| 60 + ((b as i32 * 196) >> 8);
            for ((d, a), b) in row[..first].iter_mut().zip(&src[off..]).zip(back) {
                mix(d, col, (((*a as i32 * k) >> 8) * near(*b)) >> 8);
            }
            for ((d, a), b) in row[first..].iter_mut().zip(src).zip(&back[first..]) {
                mix(d, col, (((*a as i32 * k) >> 8) * near(*b)) >> 8);
            }
        }
    }

    /// Zenko on her patch of ground: the umbrella, her shadow, herself, and the fire with its light
    fn hearth(&mut self, s: &Shot, dark: f32) {
        let gy = self.p.ground.2;
        let z = self.zoom();
        let (_, fx) = self.bed();
        let t = s.t as f32;
        let flick = 0.74 + 0.26 * vnoise(t * 5.0, 3.0) - 0.12 * vnoise(t * 13.0, 8.0);
        if s.fire > 0.0 {
            let r = 250.0 * self.u;
            self.glow(fx, gy - 24.0 * self.u, r, c(255, 138, 52), 0.40 * flick * s.fire);
        }
        if s.umbrella > 0.0 {
            if self.umbrella.is_none() {
                self.umbrella = umbrella(z as f32);
            }
            if let Some(p) = self.umbrella.take() {
                let x = self.bed().0 + SHADE * z as f32 - p.width() as f32 / 2.0;
                self.stamp(&p, x, gy - p.height() as f32 + 1.0, 1.0 - 0.28 * dark, s.umbrella);
                self.umbrella = Some(p);
            }
        }
        if let Some(f) = &s.fox {
            // by the fire its side of her glows warm
            let warm = (s.fire > 0.0).then_some((fx, flick * s.fire));
            self.fox(f, gy, z, dark, warm);
            if s.foxfire > 0.0 {
                self.foxfire(f.x, gy, z as f32, t, s.foxfire);
            }
        }
        if s.fire > 0.0 {
            if self.hearth.is_none() {
                self.hearth = hearth(z as f32);
            }
            self.flames(fx, gy - 4.0 * z as f32, z as f32, t, s.fire);
            if let Some(p) = self.hearth.take() {
                self.stamp(&p, fx - p.width() as f32 / 2.0, gy - p.height() as f32 + 3.0 * z as f32, 0.92, smooth(s.fire * 3.0));
                self.hearth = Some(p);
            }
            self.glow(fx, gy - 12.0 * z as f32, 34.0 * z as f32, c(255, 170, 80), 0.36 * flick * s.fire);
            for i in 0..14u32 {
                let life = 1.5 + 1.6 * rnd(i, 81);
                let q = t / life + rnd(i, 82);
                let (n, k) = (q.floor() as i32 as u32, q.fract());
                let sway = (k * 7.0 + rnd(i, 83) * 6.0).sin() * 9.0 * k;
                let x = fx + ((rnd(i, n.wrapping_add(300)) - 0.5) * 16.0 + sway) * z as f32;
                let y = gy - (12.0 + 72.0 * k) * z as f32;
                self.glow(x, y, (1.6 - 0.7 * k) * z as f32, c(255, 176, 84), (1.0 - k) * s.fire);
            }
        }
    }

    fn fox(&mut self, f: &FoxAt, gy: f32, z: i32, dark: f32, warm: Option<(f32, f32)>) {
        let Some(ci) = clip_ix(f.clip) else { return };
        let cl = &clips()[ci];
        let n = cl.frames.len();
        let k = (f.t.max(0.0) * cl.fps) as usize;
        let Some(p) = cl.frames.get(if f.once { k.min(n - 1) } else { k % n }) else { return };
        // her feet line is the clip's anchor
        let ox = if f.flip { -p.ox - p.w as i32 } else { p.ox };
        let (x0, y0) = (f.x as i32 + ox * z, gy as i32 + p.oy * z);
        let (w, h) = (self.p.w, self.p.h);
        // a soft shadow under her
        let (sw, sh) = (p.w as f32 * 0.42 * z as f32, 5.0 * z as f32);
        let mid = x0 as f32 + p.w as f32 * z as f32 / 2.0;
        let fr = &mut self.frame;
        Self::boxed(w, h, mid - sw, gy - sh, mid + sw, gy + sh, |px, py, i| {
            let d = 1.0 - ((px - mid) / sw).powi(2) - ((py - gy) / sh).powi(2);
            if d > 0.0 {
                mix(&mut fr[i], c(10, 10, 22), (d.min(0.6) * 150.0 * f.alpha) as i32);
            }
        });
        // night light: a touch cooler and dimmer, never muddy
        let amb = [1.0 - 0.08 * dark, 1.0 - 0.17 * dark, 1.0 - 0.20 * dark];
        for yy in 0..p.h * z as usize {
            let y = y0 + yy as i32;
            if y < 0 || y >= h as i32 {
                continue;
            }
            for xx in 0..p.w * z as usize {
                let x = x0 + xx as i32;
                if x < 0 || x >= w as i32 {
                    continue;
                }
                let sx = xx / z as usize;
                let q = p.px[(yy / z as usize) * p.w + if f.flip { p.w - 1 - sx } else { sx }];
                if q[3] == 0 {
                    continue;
                }
                let mut l = amb;
                if let Some((fx, k)) = warm {
                    let near = (1.0 - (fx - x as f32).abs() / (95.0 * z as f32)).max(0.0) * k;
                    l[2] += 0.30 * near;
                    l[1] += 0.13 * near;
                }
                let col = [(q[2] as f32 * l[0]) as i32, (q[1] as f32 * l[1]) as i32, (q[0] as f32 * l[2]) as i32]
                    .map(|v| v.min(255));
                mix(&mut self.frame[y as usize * w + x as usize], col, (q[3] as f32 / 255.0 * f.alpha * 256.0) as i32);
            }
        }
    }

    /// small blue kitsune flames circling up around her
    fn foxfire(&mut self, x: f32, gy: f32, z: f32, t: f32, a: f32) {
        for i in 0..11u32 {
            let q = (t * (0.35 + 0.25 * rnd(i, 91)) + rnd(i, 92)).fract();
            let an = t * 2.4 + i as f32 * 0.571;
            let (px, py) = (x + an.cos() * (52.0 - 18.0 * q) * z, gy - (6.0 + 92.0 * q) * z + an.sin() * 7.0 * z);
            let k = (std::f32::consts::PI * q).sin() * a;
            self.glow(px, py, 13.0 * z, c(70, 150, 255), k * 0.55);
            self.glow(px, py, 4.0 * z, c(214, 238, 255), k);
        }
    }

    fn flames(&mut self, x: f32, y: f32, z: f32, t: f32, a: f32) {
        let (hw, fh) = (23.0 * z, 54.0 * z * (0.82 + 0.18 * a));
        let (w, h) = (self.p.w, self.p.h);
        let fr = &mut self.frame;
        Self::boxed(w, h, x - hw, y - fh, x + hw, y + 2.0 * z, |px, py, i| {
            let v = ((y + 2.0 * z - py) / fh).clamp(0.0, 1.0);
            let n = vnoise((px - x) / (9.0 * z) + 40.0, v * 3.4 - t * 2.6 + 900.0) * 0.65
                + vnoise((px - x) / (4.2 * z) + 80.0, v * 7.0 - t * 4.4 + 900.0) * 0.35;
            // three tongues leaning on each other
            let q = (px - x) / hw + (n - 0.5) * 0.95 * v;
            let body = (0.72 * (1.0 - v).powf(0.8) * (0.55 + v * 0.9).min(1.0)).max(0.001);
            let heat = (1.0 - (q / body).abs()) * (1.0 - v * 0.55) + (n - 0.55) * 1.1 * v;
            if heat <= 0.0 {
                return;
            }
            let col = if heat > 0.62 {
                c(255, 238, 176)
            } else if heat > 0.38 {
                let k = (heat - 0.38) / 0.24;
                c(255, (178.0 + 60.0 * k) as i32, (70.0 + 106.0 * k) as i32)
            } else {
                let k = heat / 0.38;
                c((214.0 + 41.0 * k) as i32, (74.0 + 104.0 * k) as i32, (34.0 + 36.0 * k) as i32)
            };
            mix(&mut fr[i], col, (smooth(heat / 0.16) * a * 246.0) as i32);
        });
    }

    fn stamp(&mut self, p: &Pixmap, x: f32, y: f32, light: f32, alpha: f32) {
        let (w, h) = (self.p.w, self.p.h);
        let (x, y) = (x.round() as i32, y.round() as i32);
        let al = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let l = (light * al as f32) as u32;
        for sy in 0..p.height() as i32 {
            for sx in 0..p.width() as i32 {
                let (px, py) = (x + sx, y + sy);
                if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                    continue;
                }
                let q = &p.data()[((sy * p.width() as i32 + sx) * 4) as usize..][..4];
                if q[3] == 0 {
                    continue;
                }
                let d = &mut self.frame[py as usize * w + px as usize];
                let k = 255 - ((q[3] as u32 * al) >> 8);
                for (o, sc) in [(0, 2), (1, 1), (2, 0)] {
                    d[o] = (((q[sc] as u32 * l) >> 8) + d[o] as u32 * k / 255).min(255) as u8;
                }
            }
        }
    }

    fn streak(&mut self, x: f32, y: f32, dx: f32, dy: f32, wide: f32, col: [i32; 3], a: f32) {
        // a slanted line one or two pixels wide, softened at its sides and fading at its tail
        let (w, h) = (self.p.w as i32, self.p.h as i32);
        let n = dy.abs().max(1.0) as i32;
        for j in 0..n {
            let k = j as f32 / n as f32;
            let (px, py) = (x + dx * k, (y + dy * k) as i32);
            if py < 0 || py >= h {
                continue;
            }
            let (l, r) = (px - wide / 2.0, px + wide / 2.0);
            for xi in l.floor() as i32..=r.floor() as i32 {
                if xi < 0 || xi >= w {
                    continue;
                }
                let cov = (r.min(xi as f32 + 1.0) - l.max(xi as f32)).clamp(0.0, 1.0);
                screen(&mut self.frame[(py * w + xi) as usize], col, (cov * a * k * 256.0) as i32);
            }
        }
    }

    fn rain(&mut self, s: &Shot) {
        let (w, h, u) = (self.p.w as f32, self.p.h as f32, self.u);
        let t = s.t;
        // dry under the umbrella
        let dry = (s.umbrella > 0.5).then(|| {
            let z = self.zoom() as f32;
            let mid = self.bed().0 + SHADE * z;
            (mid - 92.0 * z, mid + 92.0 * z, self.p.ground.2 - 122.0 * z, self.p.ground.2 + 8.0 * z)
        });
        for (far, count) in [(1.0f32, 260u32), (0.55, 190), (0.0, 70)] {
            let near = 1.0 - far;
            let len = (26.0 + 62.0 * near) * u;
            for i in 0..count {
                let id = i + (far * 1000.0) as u32 * 7;
                let sp = (760.0 + 900.0 * near + 180.0 * rnd(id, 1)) * u;
                let span = h + len * 2.0;
                let q = t * (sp / span) as f64 + rnd(id, 2) as f64;
                let (n, k) = (q.floor() as i64 as u32, q.fract() as f32);
                let y = k * span - len;
                let x = rnd(id, n.wrapping_add(500)) * w * 1.1 - y * 0.10;
                if dry.is_some_and(|(a, b, c, d)| near > 0.3 && x > a && x < b && y + len > c && y < d) {
                    continue;
                }
                self.streak(x, y, -len * 0.10, len, (0.9 + 1.0 * near) * u.max(0.7), c(190, 206, 232), 0.26 + 0.16 * near);
            }
        }
        // little crowns where drops land on the ground
        let (x0, x1, gy) = self.p.ground;
        for i in 0..34u32 {
            let q = t as f32 / (0.45 + 0.3 * rnd(i, 21)) + rnd(i, 22);
            let (n, k) = (q.floor() as i32 as u32, q.fract());
            let x = x0 + (x1 - x0) * (rnd(i, n.wrapping_add(800)) * 1.6 - 0.3);
            let y = gy + (rnd(i, n.wrapping_add(900)) - 0.2) * 34.0 * u;
            if dry.is_some_and(|(a, b, _, _)| x > a && x < b) {
                continue;
            }
            for side in [-1.0f32, 1.0] {
                self.glow(x + side * 8.0 * k * u, y - (std::f32::consts::PI * k).sin() * 9.0 * u, 1.9 * u,
                          c(206, 220, 242), (1.0 - k) * 0.8);
            }
        }
        // drips off the umbrella's rim
        if let Some((a, b, _, d)) = dry {
            let z = self.zoom() as f32;
            for i in 0..7u32 {
                let q = t as f32 / (1.3 + rnd(i, 31)) + rnd(i, 32);
                let k = q.fract();
                let x = a + (b - a) * (0.03 + 0.94 * i as f32 / 6.0);
                let y = d - 110.0 * z + 102.0 * z * k * k;
                self.streak(x, y, 0.0, 9.0 * z * (0.3 + k), 1.6 * u, c(214, 226, 246), 0.7);
            }
        }
    }

    fn snow(&mut self, t: f64) {
        let (w, h, u) = (self.p.w as f32, self.p.h as f32, self.u);
        for i in 0..240u32 {
            let near = rnd(i, 1).powi(2);
            let q = t * ((0.035 + 0.075 * near) * (0.8 + 0.4 * rnd(i, 2))) as f64 + rnd(i, 3) as f64;
            let (n, k) = (q.floor() as i64 as u32, q.fract() as f32);
            let sway = (t as f32 * (0.4 + 0.6 * rnd(i, 4)) + rnd(i, 5) * 6.28).sin() * (10.0 + 26.0 * near) * u;
            let x = rnd(i, n.wrapping_add(100)) * w * 1.1 - k * 60.0 * u + sway;
            self.glow(x, k * h * 1.06 - 12.0 * u, (2.0 + 5.0 * near) * u, c(246, 249, 255), 0.55 + 0.45 * near);
        }
    }

    /// petals and leaves: little folded shapes that turn as they fall
    fn flutter(&mut self, t: f64, dark: f32, cols: &[(i32, i32, i32)], count: u32) {
        let (w, h, u) = (self.p.w, self.p.h, self.u);
        let dim = 1.0 - 0.35 * dark;
        for i in 0..count {
            let near = rnd(i, 1);
            let q = t * ((0.028 + 0.045 * near) * (0.8 + 0.4 * rnd(i, 2))) as f64 + rnd(i, 3) as f64;
            let (n, k) = (q.floor() as i64 as u32, q.fract() as f32);
            let tt = t as f32;
            let sway = (tt * (0.5 + 0.5 * rnd(i, 4)) + rnd(i, 5) * 6.28).sin();
            let x = rnd(i, n.wrapping_add(100)) * w as f32 * 1.25 - k * 0.22 * w as f32 + sway * 34.0 * u;
            let y = k * h as f32 * 1.08 - 20.0 * u;
            let r = (5.0 + 6.5 * near) * u;
            let an = sway * 0.9 + tt * (0.3 + 0.5 * rnd(i, 6));
            let turn = 0.28 + 0.72 * (tt * (0.9 + rnd(i, 7)) + rnd(i, 8) * 6.28).sin().abs();
            let (co, si) = (an.cos(), an.sin());
            let (cr, cg, cb) = cols[i as usize % cols.len()];
            let col = c((cr as f32 * dim) as i32, (cg as f32 * dim) as i32, (cb as f32 * dim) as i32);
            let fr = &mut self.frame;
            Self::boxed(w, h, x - r, y - r, x + r, y + r, |px, py, ix| {
                let (dx, dy) = (px - x, py - y);
                let (a, b) = ((dx * co + dy * si) / r, (dy * co - dx * si) / (r * 0.62 * turn));
                // pointed at one end, round at the other
                let b = b / (1.0 - 0.55 * a.max(0.0));
                let d = 1.0 - (a * a + b * b);
                if d > 0.0 {
                    mix(&mut fr[ix], col, ((d * r * 0.7).min(1.0) * 232.0) as i32);
                }
            });
        }
    }

    fn fireflies(&mut self, t: f64) {
        let (w, h, u) = (self.p.w as f32, self.p.h as f32, self.u);
        let t = t as f32;
        for i in 0..34u32 {
            let (a, b) = (rnd(i, 1) * 6.28, rnd(i, 2) * 6.28);
            let x = rnd(i, 3) * w + ((t * 0.11 + a).sin() * 120.0 + (t * 0.37 + b).sin() * 30.0) * u;
            let y = (0.52 + 0.42 * rnd(i, 4)) * h + ((t * 0.17 + b).sin() * 60.0 + (t * 0.53 + a).sin() * 14.0) * u;
            let on = smooth((t * (0.5 + 0.5 * rnd(i, 5)) + a).sin() * 0.9 + 0.35);
            self.glow(x, y, 20.0 * u, c(176, 226, 92), on * 0.42);
            self.glow(x, y, 4.2 * u, c(242, 255, 190), on);
        }
    }

    /// text with a soft dark edge; x is its left side, or its right side when `right`
    pub fn label(&mut self, l: &Label, x: f32, y: f32, right: bool, rgb: [i32; 3], a: f32) {
        let x = if right { x - l.w as f32 } else { x } as i32;
        for (dx, dy, col, k) in [(1, 2, c(0, 0, 0), 0.5), (0, 0, c(rgb[0], rgb[1], rgb[2]), 1.0)] {
            for ly in 0..l.h as i32 {
                for lx in 0..l.w as i32 {
                    let (px, py) = (x + lx + dx, y as i32 + ly + dy);
                    let v = l.a[(ly * l.w as i32 + lx) as usize];
                    if v > 0 && px >= 0 && py >= 0 && px < self.p.w as i32 && py < self.p.h as i32 {
                        mix(&mut self.frame[(py * self.p.w as i32 + px) as usize], col, (v as f32 * a * k) as i32);
                    }
                }
            }
        }
    }
}

fn fill(pm: &mut Pixmap, pts: impl FnOnce(&mut PathBuilder), r: u8, g: u8, b: u8) {
    let mut pb = PathBuilder::new();
    pts(&mut pb);
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(r, g, b, 255));
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn line(pm: &mut Pixmap, pts: impl FnOnce(&mut PathBuilder), width: f32, rgba: [u8; 4]) {
    let mut pb = PathBuilder::new();
    pts(&mut pb);
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
        let st = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
        pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
    }
}

/// a red paper umbrella (wagasa) standing open over her, seen a little from the side
fn umbrella(z: f32) -> Option<Pixmap> {
    let (w, h) = (188.0 * z, 146.0 * z);
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let (cx, top, rim) = (w / 2.0, 5.0 * z, 43.0 * z);
    // the bamboo pole
    line(&mut pm, |p| { p.move_to(cx, top + 4.0 * z); p.line_to(cx, h - 1.0); }, 3.0 * z, [58, 38, 30, 255]);
    line(&mut pm, |p| { p.move_to(cx - 0.7 * z, top + 40.0 * z); p.line_to(cx - 0.7 * z, h - 2.0 * z); }, 0.9 * z, [150, 106, 70, 255]);
    // the shaded inside, just showing under the rim
    fill(&mut pm, |p| {
        p.move_to(cx - 90.0 * z, rim);
        p.quad_to(cx, rim + 15.0 * z, cx + 90.0 * z, rim);
        p.quad_to(cx, rim - 16.0 * z, cx - 90.0 * z, rim);
    }, 74, 20, 26);
    for i in 0..9 {
        let q = -1.0 + i as f32 * 0.25;
        line(&mut pm, |p| { p.move_to(cx, rim + 3.0 * z); p.line_to(cx + q * 88.0 * z, rim + (1.0 - q * q) * 6.0 * z); }, 0.6 * z,
             [168, 116, 78, 200]);
    }
    // ten paper panels, lighter towards the fire's side
    let edge = |q: f32| (cx + q * 90.0 * z, rim + (1.0 - q * q) * 2.5 * z);
    let n = 10;
    // equal angles around the umbrella look narrower towards its sides
    let at = |i: i32| -(std::f32::consts::PI * i as f32 / n as f32).cos();
    let bulge = |q: f32, k: f32| (cx + q * 90.0 * z * k, top + (rim - top) * (0.10 + 0.90 * k * k) - (1.0 - k) * 2.0 * z);
    for i in 0..n {
        let (a, b) = (at(i), at(i + 1));
        let lit = 0.72 + 0.28 * (i as f32 / n as f32) + if i % 2 == 0 { 0.05 } else { 0.0 };
        let col = |r: f32, g: f32, b: f32| ((r * lit).min(255.0) as u8, (g * lit) as u8, (b * lit) as u8);
        let panel = |pm: &mut Pixmap, k0: f32, k1: f32, (r, g, bl): (u8, u8, u8)| {
            fill(pm, |p| {
                let s = 6;
                for j in 0..=s {
                    let (x, y) = bulge(a, k0 + (k1 - k0) * j as f32 / s as f32);
                    if j == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
                }
                if k1 >= 1.0 {
                    let ((x1, y1), (x2, y2)) = (edge(a), edge(b));
                    p.line_to(x1, y1);
                    p.quad_to((x1 + x2) / 2.0, (y1 + y2) / 2.0 - 1.6 * z, x2, y2);
                }
                for j in 0..=s {
                    let (x, y) = bulge(b, k1 - (k1 - k0) * j as f32 / s as f32);
                    p.line_to(x + 0.3, y);
                }
                p.close();
            }, r, g, bl);
        };
        panel(&mut pm, 0.0, 1.0, col(196.0, 44.0, 40.0));
        panel(&mut pm, 0.56, 0.72, col(244.0, 226.0, 198.0)); // the janome ring
        panel(&mut pm, 0.95, 1.0, col(120.0, 26.0, 30.0));
    }
    for i in 0..=n {
        let q = at(i);
        line(&mut pm, |p| {
            for j in 0..=8 {
                let (x, y) = bulge(q, j as f32 / 8.0);
                if j == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
            }
        }, 0.7 * z, [92, 18, 24, 190]);
    }
    fill(&mut pm, |p| p.push_circle(cx, top + 1.5 * z, 3.6 * z), 46, 28, 28);
    Some(pm)
}

/// the ring of stones and the logs in front of the flames
fn hearth(z: f32) -> Option<Pixmap> {
    let (w, h) = (58.0 * z, 17.0 * z);
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let cx = w / 2.0;
    for (x0, y0, x1, y1) in [(-17.0, 9.0, 13.0, 4.0), (17.0, 9.0, -13.0, 5.0)] {
        line(&mut pm, |p| { p.move_to(cx + x0 * z, y0 * z); p.line_to(cx + x1 * z, y1 * z); }, 4.4 * z, [44, 26, 22, 255]);
        line(&mut pm, |p| { p.move_to(cx + x0 * z, (y0 - 1.1) * z); p.line_to(cx + x1 * z, (y1 - 1.1) * z); }, 1.3 * z, [206, 92, 40, 255]);
    }
    for i in 0..7 {
        let q = (i as f32 - 3.0) / 3.0;
        let (x, y) = (cx + q * 24.0 * z, 9.6 * z + (1.0 - q * q) * 2.4 * z);
        let (rx, ry) = ((4.6 + 0.9 * rnd(i, 1)) * z, (3.7 + 0.8 * rnd(i, 2)) * z);
        let oval = |p: &mut PathBuilder, dx: f32, dy: f32, k: f32| {
            if let Some(r) = tiny_skia::Rect::from_xywh(x + dx - rx * k, y + dy - ry * k, rx * 2.0 * k, ry * 2.0 * k) {
                p.push_oval(r);
            }
        };
        fill(&mut pm, |p| oval(p, 0.0, 0.0, 1.0), 44, 44, 58);
        fill(&mut pm, |p| oval(p, -q * 0.8 * z, -0.8 * z, 0.74), 84, 78, 88);
        fill(&mut pm, |p| oval(p, -q * 1.4 * z, -1.7 * z, 0.38), 168, 112, 82);
    }
    Some(pm)
}

/// Zenko in the focus scene: she settles down, sleeps by the fire while you work, and wakes when time is up.
/// `t` = seconds since the scene opened, `done` = seconds since the session finished.
pub fn focus_fox(t: f64, done: Option<f64>, x: f32) -> FoxAt {
    let f = |clip, t, once| FoxAt { clip, t, once, x, flip: false, alpha: 1.0 };
    if let Some(d) = done {
        let w = clip_len("wake");
        return if d < w { f("wake", d, true) } else { f("happy", d - w, false) };
    }
    let down = clip_len("liedown");
    match t {
        t if t < 3.0 => f("idle", t, false),
        t if t < 3.0 + down => f("liedown", t - 3.0, true),
        t => f("sleep", t - 3.0 - down, false),
    }
}

pub fn clip_len(name: &str) -> f64 {
    clip_ix(name).map_or(0.0, |i| clips()[i].frames.len() as f64 / clips()[i].fps)
}

/// A visit to the wallpaper: she steps out of foxfire at one end of the path, strolls to the middle, sits and looks
/// around (or naps by the fire at night), strolls on and steps back out. None when it's over.
pub struct Visit {
    pub left: bool,
    pub nap: bool,
    pub rest: f64,
}

/// the umbrella stands this far from her bed, in art pixels, so it covers her and the fire
const SHADE: f32 = 33.0;

pub const PUFF: f64 = 1.1;

impl Visit {
    /// `t` seconds in. Gives her, the foxfire's strength, and how far the fire and umbrella at her resting place
    /// have come up (0 to 1).
    pub fn at(&self, t: f64, ground: (f32, f32, f32), mid: f32, z: i32) -> Option<(FoxAt, f32, f32)> {
        let speed = 26.0 * z as f64;
        let pad = 60.0 * z as f32;
        let (mut a, mut b) = (ground.0 + pad, ground.1 - pad);
        if b < a {
            (a, b) = (mid, mid);
        }
        if self.left {
            std::mem::swap(&mut a, &mut b);
        }
        let mid = mid.clamp(a.min(b), a.max(b));
        let flip = self.left;
        let (w1, w2) = ((mid - a).abs() as f64 / speed, (b - mid).abs() as f64 / speed);
        let (down, up) = if self.nap { (clip_len("liedown"), clip_len("wake")) } else { (0.0, 0.0) };
        let sit = down + self.rest + up;
        let go = |x: f32, clip, t, once, flip| FoxAt { clip, t, once, x, flip, alpha: 1.0 };
        let mut q = t;
        if q < PUFF {
            let k = (q / PUFF) as f32;
            let mut f = go(a, "stand", q, false, flip);
            f.alpha = smooth(k * 1.4 - 0.4);
            return Some((f, (std::f32::consts::PI * k).sin(), 0.0));
        }
        q -= PUFF;
        if q < w1 {
            return Some((go(a + (mid - a) * (q / w1) as f32, "walk", q, false, flip), 0.0, 0.0));
        }
        q -= w1;
        if q < sit {
            let f = if !self.nap {
                go(mid, "idle", q, false, false)
            } else if q < down {
                go(mid, "liedown", q, true, false)
            } else if q < down + self.rest {
                go(mid, "sleep", q - down, false, false)
            } else {
                go(mid, "wake", q - down - self.rest, true, false)
            };
            let up = smooth((q / 1.5).min((sit - q) / 1.5) as f32);
            return Some((f, 0.0, up));
        }
        q -= sit;
        if q < w2 {
            return Some((go(mid + (b - mid) * (q / w2) as f32, "walk", q, false, flip), 0.0, 0.0));
        }
        q -= w2;
        if q < PUFF {
            let k = (q / PUFF) as f32;
            let mut f = go(b, "stand", q, false, flip);
            f.alpha = 1.0 - smooth(k * 1.4);
            return Some((f, (std::f32::consts::PI * k).sin(), 0.0));
        }
        None
    }
}

/// Open-Meteo's weather code (None = not known) and the season: what falls, and world.rs's word for the sky
pub fn sky_of(code: Option<i64>, season: &str) -> (&'static str, &'static str) {
    let falls = match season {
        "spring" => "petals",
        "summer" => "fireflies",
        "autumn" => "leaves",
        _ => "",
    };
    match code {
        Some(71 | 73 | 75 | 77 | 85 | 86) => ("snow", "snow"),
        Some(95 | 96 | 99) => ("rain", "storm"),
        Some(51..=67 | 80..=82) => ("rain", "rain"),
        Some(45 | 48) => (falls, "fog"),
        Some(2 | 3) => (falls, "cloud"),
        Some(_) => (falls, ""),
        None => (if falls.is_empty() { "snow" } else { falls }, ""),
    }
}

/// What the main app tells the full-screen scene about the running session.
#[derive(Clone, Debug, Default)]
pub struct Timer {
    pub elapsed: f64,
    pub planned: f64,
    pub paused: bool,
    pub on_break: bool,
    pub task: String,
}

impl Timer {
    pub fn share(&self) -> f64 {
        if self.planned > 0.0 { (self.elapsed / self.planned).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// the time left, as "24:10" or "1:04:10"
    pub fn left(&self) -> String {
        let s = (self.planned - self.elapsed).max(0.0).ceil() as i64;
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{:02}:{:02}", s / 60, s % 60)
        }
    }

    pub fn note(&self) -> String {
        if self.on_break {
            "On a break".into()
        } else if self.paused {
            "Paused".into()
        } else {
            crate::session::clip(&self.task, 46)
        }
    }
}
