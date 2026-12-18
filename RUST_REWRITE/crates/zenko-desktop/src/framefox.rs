//! (Rust, cfg frame_fox) Zenko drawn from hand-built pixel frames and played frame by frame (no
//! warping or tweening). Every frame is made from ONE master drawing (the user's forest reference at
//! its native 114x96 pixel grid) by whole-pixel edits (tools/framefox_build/*.py), packed by
//! tools/framefox_pack.py into assets/framefox/frames.bin:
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

pub fn clip_ix(name: &str) -> Option<usize> {
    clips().iter().position(|c| c.name == name)
}

/// Blow one frame up by a whole number (nearest neighbour, so every art pixel stays a crisp square
/// of its own colour) and mirror it. The art is drawn 1:1, so zoom z shows it at z x.
pub fn scaled(p: &Pic, z: i32, flip: bool) -> Pic {
    let z = z.max(1) as usize;
    let (w, h) = (p.w * z, p.h * z);
    let mut px = vec![[0u8; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            let sx = if flip { p.w - 1 - x / z } else { x / z };
            px[y * w + x] = p.px[(y / z) * p.w + sx];
        }
    }
    let ox = p.ox * z as i32;
    let ox = if flip { -ox - w as i32 } else { ox };
    Pic { ox, oy: p.oy * z as i32, w, h, px }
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
    pub next_flick: f64,
    /// where her eyes follow the mouse: (-1 left / 1 right, -1 up)
    pub look: (i32, i32),
    /// running (a chase) rather than walking, and resting on a break
    pub fast: bool,
    pub rest: bool,
    cache: HashMap<(usize, usize, i32, bool), Pic>,
}

pub const FADE: f64 = 0.14;

fn one_shot(name: &str) -> bool {
    matches!(name, "liedown" | "wake" | "blink" | "flick" | "yawn" | "boop" | "surprised" | "affection" | "highfive"
        | "rear" | "leap" | "dive")
}

/// Every Zenko interaction and mood that the forest rig animates, and its clip. Anything not listed
/// (walks, grooming, treats, games, outfits that need art she doesn't have yet) falls back to the
/// classic fox; see docs/FOX_ANIMATIONS.md.
pub const INTERACTIONS: &[(&str, &str)] = &[
    // touch and play (pose state)
    ("hearts", "pet"), ("giggle", "giggle"), ("boop", "boop"), ("boop2", "happy"), ("sing", "sing"),
    ("sing2", "sing"), ("yawn", "yawn"), ("sulk", "sulk"), ("highfive", "highfive"), ("munch", "munch"),
    ("munch2", "munch"), ("lick", "groom"), ("lick2", "groom"), ("surprised", "surprised"), ("curious", "curious"), ("affection", "affection"),
    // moods (mood name)
    ("mood:happy", "happy"), ("mood:alert", "alert"), ("mood:sad", "sad"), ("mood:sleep", "sleepy"),
    ("mood:focus", "focus"),
];

/// The clip for a life-routine pose (stand, stretch, play bow, pounce steps, rest, sniff, shake).
pub fn rig_clip(pose: &str) -> &'static str {
    let c = match pose {
        "stand" => "stand",
        "stretch_front" => "stretch",
        "stretch_back" => "stretchb",
        "playbow" => "playbow",
        "crouch" => "crouch",
        "rear" => "rear",
        "leap" => "leap",
        "dive" => "dive",
        "land" => "land",
        "shake" => "shake",
        "lie" => "lie",
        "doze" => "doze",
        "sniff" => "sniff",
        _ => "stand",
    };
    if clip_ix(c).is_some() { c } else { "run" }
}

/// The clip for a pose state or mood, if the rig has one.
pub fn clip_for(state: &str, mood: &str) -> Option<&'static str> {
    let st = INTERACTIONS.iter().find(|(k, _)| *k == state).map(|p| p.1);
    let mo = || INTERACTIONS.iter().find(|(k, _)| k.strip_prefix("mood:") == Some(mood)).map(|p| p.1);
    st.or_else(mo).filter(|c| clip_ix(c).is_some())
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
            want = if self.fast && clip_ix("run").is_some() { "run" } else { "walk" }.into();
            if want == "walk" {
                ix = rest[1..].parse::<usize>().ok();
            }
        } else if let Some(rest) = state.strip_prefix("rig") {
            // a life routine pose: "rigL:crouch:3"
            flip = rest.starts_with('L');
            want = rig_clip(rest.split(':').nth(1).unwrap_or("")).into();
        } else if busy {
            want = self.cur.clone();
        } else if self.rest && matches!(state, "idle" | "blink" | "focus") && clip_ix("lie").is_some() {
            want = "lie".into();
        } else if let Some(c) = clip_for(state, mood) {
            want = c.into();
        } else if state == "blink" || state == "focus" && self.cur == "blink" {
            want = "blink".into();
        } else {
            want = match self.look {
                (_, -1) => "lookU",
                (-1, _) => "lookL",
                (1, _) => "lookR",
                _ => "idle",
            }
            .into();
            if clip_ix(&want).is_none() {
                want = "idle".into();
            }
            // now and then her big ear gives a little flick
            if self.next_flick == 0.0 {
                self.next_flick = now + 6.0 + 10.0 * rnd;
            } else if now >= self.next_flick && self.cur == "idle" && now - self.t0 > 2.0 {
                self.next_flick = now + 7.0 + 14.0 * rnd;
                want = "flick".into();
            }
        }
        self.flip = flip;
        if !(matches!(want.as_str(), "walk" | "run") || state.starts_with("rig")) {
            flip = false;
        }
        self.start(&want, now);
        let ci = clip_ix(&want)?;
        let c = &clips()[ci];
        let n = c.frames.len();
        let t = ((now - self.t0) * c.fps) as usize;
        let f = match (ix, want.as_str()) {
            (Some(i), _) => i % n,
            (_, w) if one_shot(w) => t.min(n - 1),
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
            .or_insert_with(|| scaled(&clips()[ci].frames[f], z, flip))
    }
}
