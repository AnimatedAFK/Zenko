//! (Rust, cfg frame_fox) Zenko drawn from hand-made sprite-sheet frames and played frame by
//! frame (no warping or tweening). The frames come from the user's ChatGPT sheets, cut and keyed
//! by tools/framefox_slice.py and packed by tools/framefox_pack.py into assets/framefox/frames.bin:
//! "ZFF1", u16 clips; per clip u8 name_len, name, u8 fps, u8 frames; per frame i16 ox, oy (from
//! the clip's anchor: frame 0's centre x and feet line), u16 w, h, u32 len, zlib RGBA (straight).
use std::collections::HashMap;
use std::sync::OnceLock;

static BIN: &[u8] = include_bytes!("../../../assets/framefox/frames.bin");

#[derive(Clone)]
pub struct Pic {
    pub ox: i32,
    pub oy: i32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

pub struct Clip {
    pub name: String,
    pub fps: f64,
    pub frames: Vec<Pic>,
}

pub fn parse(b: &[u8]) -> Option<Vec<Clip>> {
    let mut i = 0usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = b.get(i..i + n)?;
        i += n;
        Some(s)
    };
    if take(4)? != b"ZFF1" {
        return None;
    }
    let u16_ = |s: &[u8]| u16::from_le_bytes([s[0], s[1]]);
    let n = u16_(take(2)?) as usize;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let ln = take(1)?[0] as usize;
        let name = String::from_utf8_lossy(take(ln)?).to_string();
        let h2 = take(2)?;
        let (fps, nf) = (h2[0] as f64, h2[1] as usize);
        let mut frames = Vec::with_capacity(nf);
        for _ in 0..nf {
            let h = take(12)?;
            let ox = i16::from_le_bytes([h[0], h[1]]) as i32;
            let oy = i16::from_le_bytes([h[2], h[3]]) as i32;
            let (w, hh) = (u16_(&h[4..6]) as usize, u16_(&h[6..8]) as usize);
            let zl = u32::from_le_bytes([h[8], h[9], h[10], h[11]]) as usize;
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib(take(zl)?).ok()?;
            if raw.len() != w * hh * 4 {
                return None;
            }
            let px = raw.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
            frames.push(Pic { ox, oy, w, h: hh, px });
        }
        out.push(Clip { name, fps, frames });
    }
    Some(out)
}

pub fn clips() -> &'static [Clip] {
    static C: OnceLock<Vec<Clip>> = OnceLock::new();
    C.get_or_init(|| parse(BIN).unwrap_or_default())
}

fn clip_ix(name: &str) -> Option<usize> {
    clips().iter().position(|c| c.name == name)
}

/// Resize (premultiplied bilinear, so edges stay clean) and mirror one frame. s = 1 at zoom 2.
pub fn scaled(p: &Pic, s: f64, flip: bool) -> Pic {
    let (w, h) = (((p.w as f64 * s).round() as usize).max(1), ((p.h as f64 * s).round() as usize).max(1));
    let pm = |q: [u8; 4]| {
        let a = q[3] as f64 / 255.0;
        [q[0] as f64 * a, q[1] as f64 * a, q[2] as f64 * a, q[3] as f64]
    };
    let mut px = vec![[0u8; 4]; w * h];
    let same = w == p.w && h == p.h;
    for y in 0..h {
        for x in 0..w {
            let v = if same {
                p.px[y * p.w + x]
            } else {
                let sx = ((x as f64 + 0.5) / s - 0.5).clamp(0.0, (p.w - 1) as f64);
                let sy = ((y as f64 + 0.5) / s - 0.5).clamp(0.0, (p.h - 1) as f64);
                let (x0, y0) = (sx as usize, sy as usize);
                let (x1, y1) = ((x0 + 1).min(p.w - 1), (y0 + 1).min(p.h - 1));
                let (fx, fy) = (sx - x0 as f64, sy - y0 as f64);
                let g = |xx: usize, yy: usize| pm(p.px[yy * p.w + xx]);
                let (a, b, c, d) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
                let mut o = [0.0; 4];
                for k in 0..4 {
                    o[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
                }
                if o[3] < 1.0 {
                    [0, 0, 0, 0]
                } else {
                    let al = o[3] / 255.0;
                    [(o[0] / al).round().min(255.0) as u8, (o[1] / al).round().min(255.0) as u8, (o[2] / al).round().min(255.0) as u8, o[3].round() as u8]
                }
            };
            let dx = if flip { w - 1 - x } else { x };
            px[y * w + dx] = v;
        }
    }
    let ox = (p.ox as f64 * s).round() as i32;
    let ox = if flip { -ox - w as i32 } else { ox };
    Pic { ox, oy: (p.oy as f64 * s).round() as i32, w, h, px }
}

/// Which clip is playing and since when; one-shot clips (lie down, wake, shy) finish before the next.
#[derive(Default)]
pub struct Player {
    pub cur: String,
    pub t0: f64,
    pub flip: bool,
    /// the last picture shown and when it changed clip, for a short dissolve between clips
    pub prev: Option<(usize, usize, bool, f64)>,
    pub shown: Option<(usize, usize, bool)>,
    pub next_shy: f64,
    cache: HashMap<(usize, usize, i32, bool), Pic>,
}

pub const FADE: f64 = 0.14;

fn one_shot(name: &str) -> bool {
    matches!(name, "liedown" | "wake" | "shy")
}

impl Player {
    fn done(&self, now: f64) -> bool {
        match clip_ix(&self.cur) {
            Some(i) => {
                let c = &clips()[i];
                now - self.t0 >= c.frames.len() as f64 / c.fps
            }
            None => true,
        }
    }

    fn start(&mut self, name: &str, now: f64) {
        if self.cur != name {
            // a short dissolve from the last picture, so a change of pose never pops
            self.prev = self.shown.map(|sh| (sh.0, sh.1, sh.2, now));
            self.cur = name.to_string();
            self.t0 = now;
        }
    }

    /// Pick the clip, frame and facing for the desktop fox's state this tick.
    pub fn pick(&mut self, now: f64, state: &str, mood: &str, curled: bool, rnd: f64) -> Option<(usize, usize, bool)> {
        let busy = one_shot(&self.cur) && !self.done(now);
        let mut want: String;
        let (mut ix, mut flip): (Option<usize>, bool) = (None, self.flip);
        if curled {
            want = if self.cur == "sleep" || (self.cur == "liedown" && self.done(now)) {
                "sleep".into()
            } else {
                "liedown".into()
            };
        } else if (self.cur == "sleep" || self.cur == "liedown") || (self.cur == "wake" && busy) {
            want = "wake".into();
        } else if let Some(rest) = state.strip_prefix("qwalk") {
            flip = rest.starts_with('L');
            want = "walk".into();
            ix = rest[1..].parse::<usize>().ok();
        } else if let Some(rest) = state.strip_prefix("rig") {
            flip = rest.starts_with('L');
            want = "run".into();
        } else if busy {
            want = self.cur.clone();
        } else if state == "lick" || state == "lick2" {
            want = "groom".into();
        } else if mood == "happy" {
            want = "happy".into();
        } else {
            want = "front".into();
            if mood == "idle" && state != "alert" && state != "alert2" {
                if self.next_shy == 0.0 {
                    self.next_shy = now + 30.0 + 40.0 * rnd;
                } else if now >= self.next_shy && self.cur == "front" && now - self.t0 > 4.0 {
                    self.next_shy = now + 35.0 + 50.0 * rnd;
                    want = "shy".into();
                }
            }
        }
        self.flip = flip;
        if want == "front" {
            flip = false;
        }
        self.start(&want, now);
        let ci = clip_ix(&want)?;
        let c = &clips()[ci];
        let n = c.frames.len();
        let t = ((now - self.t0) * c.fps) as usize;
        let f = match (ix, want.as_str()) {
            (Some(i), _) => i % n,
            (_, "liedown" | "wake" | "shy") => t.min(n - 1),
            // the front idle breathes back and forth through its frames instead of jumping 7 -> 0
            (_, "front") => {
                let k = t % (2 * n - 2);
                if k < n { k } else { 2 * n - 2 - k }
            }
            _ => t % n,
        };
        let sh = (ci, f, flip);
        self.shown = Some(sh);
        if self.prev.is_some_and(|p| now - p.3 >= FADE) {
            self.prev = None;
        }
        Some(sh)
    }

    pub fn pic(&mut self, ci: usize, f: usize, z: i32, flip: bool) -> &Pic {
        self.cache
            .entry((ci, f, z, flip))
            .or_insert_with(|| scaled(&clips()[ci].frames[f], z as f64 / 2.0, flip))
    }
}
