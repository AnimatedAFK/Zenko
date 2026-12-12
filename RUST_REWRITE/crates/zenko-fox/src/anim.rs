//! Time-based animation (any frame rate; tuned for 60 fps): acts (sit, stand, walk, lie/sleep, happy hop),
//! eased transitions with staggered timing (hips lead, head follows), springs for follow-through
//! (head, ears, every tail control point, the ema plaque), blinks, ear flicks, breathing and glances.

use crate::fox::{GROUND, Leg, Pose};
use crate::math::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Sit,
    Stand,
    Walk,
    Sleep,
    Happy,
}

pub struct Frame {
    pub pose: Pose,
    /// squash/stretch around her feet
    pub squash: (f32, f32),
    /// whole-body lift (hops), units
    pub lift: f32,
}

const STRIDE: f32 = 30.0;
const WALK_T: f32 = 0.92;
const DUTY: f32 = 0.6;
/// ground speed while walking (units per second) so paws never slide
pub const WALK_SPEED: f32 = STRIDE / (DUTY * WALK_T);

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

pub struct Fox {
    pub t: f32,
    act: Act,
    act_t: f32,
    from: Pose,
    last: Pose,
    walk_phase: f32,
    rng: Rng,
    next_blink: f32,
    blink_t: f32,
    double_blink: bool,
    next_flick: f32,
    flick_ear: usize,
    next_glance: f32,
    glance: V2,
    // springs
    head: [Spring; 2],
    head_rot: Spring,
    ears: [Spring; 2],
    look: [Spring; 2],
    tails: Vec<[[Spring; 2]; 4]>,
    ema: Spring,
    chest_prev: V2,
    chest_vel: V2,
    head_prev: V2,
    started: bool,
}

fn lerp_pose(a: &Pose, b: &Pose, k: [f32; 4]) -> Pose {
    // k: [hips/hind legs, chest/fore legs, head, tails]
    let (kh, kc, kd, kt) = (k[0], k[1], k[2], k[3]);
    let ll = |x: &Leg, y: &Leg, t: f32| Leg { paw: x.paw.lerp(y.paw, t), ang: mix(x.ang, y.ang, t), curl: mix(x.curl, y.curl, t) };
    let mut tails = vec![];
    for i in 0..a.tails.len().max(b.tails.len()) {
        let ta = a.tails.get(i).or(b.tails.get(i)).unwrap();
        let tb = b.tails.get(i).or(a.tails.get(i)).unwrap();
        tails.push([ta[0].lerp(tb[0], kt), ta[1].lerp(tb[1], kt), ta[2].lerp(tb[2], kt), ta[3].lerp(tb[3], kt)]);
    }
    Pose {
        pelvis: a.pelvis.lerp(b.pelvis, kh),
        chest: a.chest.lerp(b.chest, kc),
        head: a.head.lerp(b.head, kd),
        head_rot: mix(a.head_rot, b.head_rot, kd),
        turn: mix(a.turn, b.turn, kd),
        ear: [mix(a.ear[0], b.ear[0], kd), mix(a.ear[1], b.ear[1], kd)],
        eye_open: mix(a.eye_open, b.eye_open, kd),
        happy: mix(a.happy, b.happy, kd),
        look: a.look.lerp(b.look, kd),
        mouth: mix(a.mouth, b.mouth, kd),
        blush: mix(a.blush, b.blush, kd),
        fore: [ll(&a.fore[0], &b.fore[0], kc), ll(&a.fore[1], &b.fore[1], kc)],
        hind: [ll(&a.hind[0], &b.hind[0], kh), ll(&a.hind[1], &b.hind[1], kh)],
        sit: mix(a.sit, b.sit, kh),
        lie: mix(a.lie, b.lie, kc),
        tail_front: if kt > 0.5 { b.tail_front.clone() } else { a.tail_front.clone() },
        tails,
        breathe: mix(a.breathe, b.breathe, kc),
        ema: mix(a.ema, b.ema, kc),
        ema_swing: mix(a.ema_swing, b.ema_swing, kc),
    }
}

/// tail as a cubic from its root: start angle a, bend per segment c, length len (screen angles, y down)
fn tail(root: V2, a: f32, c: f32, len: f32) -> [V2; 4] {
    let s = len / 3.0;
    let p1 = root + v(a.cos(), a.sin()) * s;
    let a2 = a + c;
    let p2 = p1 + v(a2.cos(), a2.sin()) * s;
    let a3 = a2 + c * 1.15;
    let p3 = p2 + v(a3.cos(), a3.sin()) * s;
    [root, p1, p2, p3]
}

fn tail_root(p: &Pose) -> V2 {
    let dir = (p.chest - p.pelvis).norm();
    let n = dir.perp();
    let n = if n.y < 0.0 { -n } else { n };
    p.pelvis - dir * 14.0 - n * 6.0
}

impl Fox {
    pub fn new(seed: u64) -> Self {
        let p = pose_sit(0.0);
        let mut f = Fox {
            t: 0.0,
            act: Act::Sit,
            act_t: 10.0,
            from: p.clone(),
            last: p.clone(),
            walk_phase: 0.0,
            rng: Rng(seed.max(1) * 2654435761),
            next_blink: 1.2,
            blink_t: -1.0,
            double_blink: false,
            next_flick: 3.0,
            flick_ear: 0,
            next_glance: 2.0,
            glance: v(0.6, 0.0),
            head: [Spring::new(p.head.x), Spring::new(p.head.y)],
            head_rot: Spring::new(0.0),
            ears: [Spring::new(0.0), Spring::new(0.0)],
            look: [Spring::new(0.6), Spring::new(0.0)],
            tails: vec![],
            ema: Spring::new(0.0),
            chest_prev: p.chest,
            chest_vel: v(0.0, 0.0),
            head_prev: p.head,
            started: false,
        };
        f.tails = p.tails.iter().map(|b| b.map(|q| [Spring::new(q.x), Spring::new(q.y)])).collect();
        f
    }

    pub fn act(&self) -> Act {
        self.act
    }

    pub fn set(&mut self, a: Act) {
        if a == self.act {
            return;
        }
        self.from = self.last.clone();
        self.act = a;
        self.act_t = 0.0;
    }

    fn target(&self, a: Act, t: f32) -> (Pose, f32, (f32, f32)) {
        match a {
            Act::Sit => (pose_sit(t), 0.0, (1.0, 1.0)),
            Act::Stand => (pose_stand(t), 0.0, (1.0, 1.0)),
            Act::Walk => (pose_walk(self.walk_phase, t), 0.0, (1.0, 1.0)),
            Act::Sleep => (pose_sleep(t), 0.0, (1.0, 1.0)),
            Act::Happy => pose_happy(t),
        }
    }

    /// advance by dt seconds and return the frame to draw
    pub fn step(&mut self, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        self.act_t += dt;
        if self.act == Act::Walk {
            self.walk_phase = (self.walk_phase + dt / WALK_T) % 1.0;
        }
        let (to, lift, squash) = self.target(self.act, self.t);
        // staggered transition: hips lead, then chest, head, tails follow through
        let dur = match self.act {
            Act::Walk => 0.45,
            Act::Sleep => 1.1,
            _ => 0.7,
        };
        let g = |delay: f32, len: f32| ease_in_out((self.act_t - delay * dur) / (len * dur));
        let k = [g(0.0, 0.8), g(0.1, 0.85), g(0.22, 0.78), g(0.15, 0.85)];
        let mut p = lerp_pose(&self.from, &to, k);
        self.last = p.clone();

        // --- life on top ---
        // blink
        if self.t >= self.next_blink && self.blink_t < 0.0 {
            self.blink_t = 0.0;
            self.double_blink = self.rng.next() < 0.2;
        }
        let mut lid = 1.0;
        if self.blink_t >= 0.0 {
            self.blink_t += dt;
            let bt = self.blink_t;
            let one = |x: f32| if x < 0.06 { 1.0 - ease_in(x / 0.06) } else { ease_out((x - 0.06) / 0.11) };
            lid = if bt < 0.17 {
                one(bt)
            } else if self.double_blink && bt < 0.38 {
                one(bt - 0.21).min(1.0)
            } else {
                self.blink_t = -1.0;
                self.next_blink = self.t + self.rng.range(2.4, 5.5);
                1.0
            };
        }
        p.eye_open *= lid;
        // glances
        if self.t >= self.next_glance {
            self.next_glance = self.t + self.rng.range(1.5, 4.0);
            self.glance = if self.rng.next() < 0.5 { v(0.6, 0.0) } else { v(self.rng.range(-0.8, 0.9), self.rng.range(-0.6, 0.4)) };
        }
        let lx = self.look[0].step(self.glance.x + p.look.x - 0.6, 30.0, 0.9, dt);
        let ly = self.look[1].step(self.glance.y + p.look.y, 30.0, 0.9, dt);
        p.look = v(lx, ly);

        // head follows its target with a little lag
        if !self.started {
            self.head[0].x = p.head.x;
            self.head[1].x = p.head.y;
        }
        let hx = self.head[0].step(p.head.x, 16.0, 0.85, dt);
        let hy = self.head[1].step(p.head.y, 16.0, 0.85, dt);
        let hvel = (v(hx, hy) - self.head_prev) * (1.0 / dt.max(1e-4));
        self.head_prev = v(hx, hy);
        p.head = v(hx, hy);
        p.head_rot = self.head_rot.step(p.head_rot, 12.0, 0.8, dt);

        // ears: bouncy springs pushed by head motion + occasional flick
        if self.t >= self.next_flick {
            self.next_flick = self.t + self.rng.range(3.5, 8.0);
            self.flick_ear = (self.rng.next() * 2.0) as usize % 2;
            self.ears[self.flick_ear].vel += 9.0;
        }
        for i in 0..2 {
            let push = (hvel.y * 0.004 + hvel.x * 0.002).clamp(-0.5, 0.5);
            let e = self.ears[i].step(p.ear[i] + push, 26.0, 0.32, dt);
            p.ear[i] = e;
        }

        // tails: every control point on a spring, softer towards the tip (follow-through)
        if self.tails.len() != p.tails.len() || !self.started {
            self.tails = p.tails.iter().map(|b| b.map(|q| [Spring::new(q.x), Spring::new(q.y)])).collect();
        }
        for (ti, b) in p.tails.iter_mut().enumerate() {
            let sp = &mut self.tails[ti];
            for j in 0..4 {
                let (om, z) = match j {
                    0 => (40.0, 1.0),
                    1 => (20.0, 0.75),
                    2 => (13.0, 0.62),
                    _ => (9.0 - ti as f32 * 0.6, 0.55),
                };
                let x = sp[j][0].step(b[j].x, om, z, dt);
                let y = sp[j][1].step(b[j].y, om, z, dt);
                b[j] = v(x, y);
            }
        }

        // ema plaque swings from chest acceleration
        let cv = (p.chest - self.chest_prev) * (1.0 / dt.max(1e-4));
        let acc = (cv - self.chest_vel) * (1.0 / dt.max(1e-4));
        self.chest_vel = cv;
        self.chest_prev = p.chest;
        if self.started {
            self.ema.vel += (-acc.x * 0.0006).clamp(-2.0, 2.0);
        }
        p.ema_swing = self.ema.step(p.ema_swing, 7.5, 0.25, dt).clamp(-0.6, 0.6);
        self.started = true;

        Frame { pose: p, squash, lift }
    }
}

// ---------------------------------------------------------------- poses

fn breath(t: f32, period: f32) -> f32 {
    let x = (t / period) * std::f32::consts::TAU;
    // gentle in, slower out
    (x.sin() * 0.85 + (2.0 * x).sin() * 0.15) * 0.5 + 0.5
}

pub fn pose_stand(t: f32) -> Pose {
    let mut p = Pose::stand();
    let b = breath(t, 3.4);
    p.breathe = b;
    p.chest.y -= b * 0.6;
    p.head += v((t * 0.7).sin() * 0.8, (t * 0.53).sin() * 0.6 - b * 0.4);
    p.head_rot = (t * 0.41).sin() * 0.03;
    let r = tail_root(&p);
    let w = (t * 1.6).sin();
    p.tails = vec![
        tail(r, 2.60 + w * 0.05, 0.45, 82.0),
        tail(r, 3.15 + w * 0.06, 0.36, 80.0),
        tail(r, 3.70 + w * 0.07, 0.24, 74.0),
    ];
    p.tail_front = vec![false; 3];
    p
}

pub fn pose_sit(t: f32) -> Pose {
    let g = GROUND;
    let mut p = Pose::stand();
    let b = breath(t, 3.6);
    p.breathe = b;
    p.sit = 1.0;
    p.pelvis = v(160.0, 220.0);
    p.chest = v(200.0, 180.0 - b * 0.8);
    p.head = v(226.0, 122.0 - b * 0.9) + v((t * 0.37).sin() * 1.2, (t * 0.51).sin() * 0.7);
    p.head_rot = (t * 0.29).sin() * 0.05 - 0.02;
    p.turn = 0.45;
    p.fore = [Leg { paw: v(211.0, g - 5.0), ang: -0.06, curl: 0.0 }, Leg { paw: v(200.0, g - 5.0), ang: -0.06, curl: 0.0 }];
    p.hind = [Leg { paw: v(186.0, g - 5.0), ang: 1.42, curl: 0.0 }, Leg { paw: v(176.0, g - 5.0), ang: 1.42, curl: 0.0 }];
    p.ema = 1.0;
    let r = tail_root(&p);
    let w = (t * 0.9).sin();
    let w2 = (t * 0.9 - 0.9).sin();
    p.tails = vec![
        // the front tail wraps around her paws
        [r, r + v(-30.0, 20.0), v(160.0 + w2 * 1.5, g - 6.0), v(222.0 + w2 * 2.0, g - 12.0)],
        tail(r, 2.95 + w * 0.05, 0.36, 80.0),
        tail(r, 3.35 + w2 * 0.06, 0.40, 74.0),
    ];
    p.tail_front = vec![true, false, false];
    p
}

pub fn pose_walk(ph: f32, t: f32) -> Pose {
    let g = GROUND;
    let mut p = Pose::stand();
    let tau = std::f32::consts::TAU;
    let bob = |o: f32| (2.0 * tau * (ph - o)).cos();
    p.pelvis.y += 1.3 * bob(0.30);
    p.chest.y += 1.3 * bob(0.05);
    p.head += v(0.0, 0.8 * bob(0.15));
    p.head_rot = 0.02 * (tau * ph).sin();
    p.breathe = breath(t, 1.6);
    p.turn = 0.12;
    // lateral-sequence walk: near hind, near fore, far hind, far fore
    let leg = |off: f32, anchor: f32, lift: f32, fore: bool| -> Leg {
        let s = (ph + off).rem_euclid(1.0);
        let (x, y, curl) = if s < DUTY {
            let k = s / DUTY;
            (mix(STRIDE * 0.5, -STRIDE * 0.5, k), 0.0, 0.0)
        } else {
            let k = (s - DUTY) / (1.0 - DUTY);
            let e = ease_in_out(k);
            let h = (std::f32::consts::PI * k).sin().powf(0.9);
            (mix(-STRIDE * 0.5, STRIDE * 0.5, e), -lift * h, h)
        };
        let base_ang = if fore { -0.10 } else { 0.30 };
        let ang = base_ang + if fore { curl * 0.9 } else { -curl * 0.35 };
        Leg { paw: v(anchor + x, g - 5.0 + y), ang, curl }
    };
    p.hind = [leg(0.0, 158.0, 9.0, false), leg(0.5, 147.0, 9.0, false)];
    p.fore = [leg(0.25, 220.0, 10.0, true), leg(0.75, 209.0, 10.0, true)];
    let r = tail_root(&p);
    let w = (tau * ph).sin();
    p.tails = vec![
        tail(r, 2.70 + w * 0.07, 0.40, 82.0),
        tail(r, 3.20 + w * 0.08, 0.34, 80.0),
        tail(r, 3.72 + w * 0.09, 0.22, 74.0),
    ];
    p.tail_front = vec![false; 3];
    p
}

pub fn pose_sleep(t: f32) -> Pose {
    let g = GROUND;
    let mut p = Pose::stand();
    let b = breath(t, 4.6);
    p.breathe = b * 1.6;
    p.sit = 1.0;
    p.lie = 1.0;
    p.pelvis = v(158.0, 224.0 - b * 0.6);
    p.chest = v(208.0, 222.0 - b * 1.0);
    p.head = v(238.0, 206.0 - b * 0.5);
    p.head_rot = 0.12;
    p.turn = 0.35;
    p.eye_open = 0.0;
    p.ear = [0.35, 0.25];
    p.blush = 0.8;
    p.fore = [Leg { paw: v(252.0, g - 5.0), ang: 1.35, curl: 0.0 }, Leg { paw: v(242.0, g - 5.0), ang: 1.35, curl: 0.0 }];
    p.hind = [Leg { paw: v(190.0, g - 5.0), ang: 1.48, curl: 0.0 }, Leg { paw: v(180.0, g - 5.0), ang: 1.48, curl: 0.0 }];
    let r = tail_root(&p);
    let w = (t * 0.5).sin();
    p.tails = vec![
        [r, r + v(-20.0, 14.0), v(160.0, g - 4.0), v(222.0 + w, g - 10.0)],
        [r, r + v(-30.0, 2.0), v(108.0, g - 12.0), v(124.0 + w, g - 30.0)],
        tail(r, 3.6 + w * 0.03, 0.5, 70.0),
    ];
    p.tail_front = vec![true, false, false];
    p
}

/// a happy hop: anticipation squash, jump with stretch, landing squash, settle (1.3 s loop)
pub fn pose_happy(t: f32) -> (Pose, f32, (f32, f32)) {
    let mut p = pose_sit(t);
    p.happy = 1.0;
    p.mouth = 0.8;
    p.blush = 1.0;
    p.ear = [-0.12, -0.12];
    let period = 1.3;
    let k = (t / period).fract();
    let (lift, sq) = if k < 0.16 {
        let e = ease_out(k / 0.16);
        (0.0, 1.0 - 0.07 * e)
    } else if k < 0.52 {
        let s = (k - 0.16) / 0.36; // airborne
        let h = 1.0 - (2.0 * s - 1.0).powi(2);
        (16.0 * h, 1.0 + 0.06 * (1.0 - s * 1.6).abs().min(1.0) * (1.0 - h * 0.5))
    } else if k < 0.64 {
        let e = (k - 0.52) / 0.12;
        (0.0, 1.0 - 0.08 * (std::f32::consts::PI * e).sin())
    } else {
        let e = (k - 0.64) / 0.36;
        (0.0, 1.0 + 0.015 * (std::f32::consts::PI * 2.0 * e).sin() * (1.0 - e))
    };
    let w = (t * 9.0).sin();
    let r = tail_root(&p);
    p.tails[1] = tail(r, 3.05 + w * 0.22, 0.4, 80.0);
    p.tails[2] = tail(r, 3.45 - w * 0.2, 0.42, 74.0);
    (p, lift, (1.0 / sq.sqrt(), sq))
}
