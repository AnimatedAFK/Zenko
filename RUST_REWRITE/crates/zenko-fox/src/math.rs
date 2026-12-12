//! Small 2D maths kit (f32) used by the painted fox.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

#[inline]
pub const fn v(x: f32, y: f32) -> V2 {
    V2 { x, y }
}

impl Add for V2 {
    type Output = V2;
    #[inline]
    fn add(self, o: V2) -> V2 {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V2 {
    type Output = V2;
    #[inline]
    fn sub(self, o: V2) -> V2 {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for V2 {
    type Output = V2;
    #[inline]
    fn mul(self, k: f32) -> V2 {
        v(self.x * k, self.y * k)
    }
}
impl Neg for V2 {
    type Output = V2;
    #[inline]
    fn neg(self) -> V2 {
        v(-self.x, -self.y)
    }
}

impl V2 {
    #[inline]
    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    #[inline]
    pub fn cross(self, o: V2) -> f32 {
        self.x * o.y - self.y * o.x
    }
    #[inline]
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    #[inline]
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l < 1e-6 { v(1.0, 0.0) } else { self * (1.0 / l) }
    }
    /// 90 degrees clockwise on screen (y down): (1,0) -> (0,1)
    #[inline]
    pub fn perp(self) -> V2 {
        v(-self.y, self.x)
    }
    #[inline]
    pub fn rot(self, a: f32) -> V2 {
        let (s, c) = a.sin_cos();
        v(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    #[inline]
    pub fn lerp(self, o: V2, t: f32) -> V2 {
        self + (o - self) * t
    }
    #[inline]
    pub fn mulv(self, o: V2) -> V2 {
        v(self.x * o.x, self.y * o.y)
    }
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}
/// polynomial smooth minimum (k = blend radius)
#[inline]
pub fn smin(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 0.0 {
        return if a < b { (a, 0.0) } else { (b, 1.0) };
    }
    let h = clamp01(0.5 + 0.5 * (b - a) / k);
    (mix(b, a, h) - k * h * (1.0 - h), 1.0 - h)
}
#[inline]
pub fn hash1(n: f32) -> f32 {
    // integer hash of the (rounded) input: cheap and stable
    let mut x = (n * 64.0).round() as i32 as u32;
    x = x.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Easing curves for animation
pub fn ease_in_out(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - clamp01(t)).powi(3)
}
pub fn ease_in(t: f32) -> f32 {
    clamp01(t).powi(3)
}
/// ease-out with a soft overshoot ("back")
pub fn ease_out_back(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 1.4;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn bezier(p: &[V2; 4], t: f32) -> V2 {
    let u = 1.0 - t;
    p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

/// Two-bone IK: joint position between `a` and `b` for bone lengths l1, l2; `bend` = +1/-1 picks the side.
pub fn ik2(a: V2, b: V2, l1: f32, l2: f32, bend: f32) -> V2 {
    let mut d = b - a;
    let mut dl = d.len().max(0.001);
    if dl > l1 + l2 - 0.01 {
        d = d * ((l1 + l2 - 0.01) / dl);
        dl = l1 + l2 - 0.01;
    }
    dl = dl.max((l1 - l2).abs() + 0.01);
    let x = (l1 * l1 + dl * dl - l2 * l2) / (2.0 * dl);
    let h = (l1 * l1 - x * x).max(0.0).sqrt();
    let u = d.norm();
    a + u * x + u.perp() * (h * bend)
}

/// Critically damped / underdamped spring for one scalar (semi-implicit Euler, stable at 60 fps).
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: f32,
    pub vel: f32,
}
impl Spring {
    pub fn new(x: f32) -> Self {
        Spring { x, vel: 0.0 }
    }
    /// omega = stiffness (rad/s), zeta = damping ratio (1 = critical, <1 bouncy)
    pub fn step(&mut self, target: f32, omega: f32, zeta: f32, dt: f32) -> f32 {
        let n = (dt / (1.0 / 240.0)).ceil().max(1.0) as i32;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = omega * omega * (target - self.x) - 2.0 * zeta * omega * self.vel;
            self.vel += a * h;
            self.x += self.vel * h;
        }
        self.x
    }
}

impl std::ops::AddAssign for V2 {
    #[inline]
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}
