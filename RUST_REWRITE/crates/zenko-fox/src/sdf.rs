//! Signed distance shapes with fur ("fluff") displacement.
//! Distances are in model units (the fox is drawn on a 360 x 270 unit stage; 1 unit = 1 px at scale 1).

use crate::math::*;

#[derive(Clone, Debug)]
pub enum Sh {
    Circle { c: V2, r: f32 },
    /// ellipse, rotated by `rot` radians
    Ell { c: V2, rx: f32, ry: f32, rot: f32 },
    /// uneven capsule (round cone) from a (radius ra) to b (radius rb)
    Cone { a: V2, b: V2, ra: f32, rb: f32 },
    /// closed polygon with corners rounded by r
    Poly { pts: Vec<V2>, r: f32 },
    /// open polyline stroke whose half-width goes w0 -> w1 along its length
    Stroke { pts: Vec<V2>, w0: f32, w1: f32 },
}

/// Fur displacement on the outer edge: sawtooth tufts that sweep along a flow direction.
#[derive(Clone, Debug)]
pub enum Fl {
    None,
    /// tufts around a centre (cheeks, ruffs): n tufts per full turn, sweep twists them
    Radial { c: V2, n: f32, amp: f32, phase: f32, sweep: f32 },
    /// tufts along an axis (tails, backs, bellies): spacing sp, pointing along dir
    Axis { o: V2, dir: V2, sp: f32, amp: f32, sweep: f32 },
}

#[derive(Clone, Debug)]
pub struct Prim {
    pub sh: Sh,
    pub mat: u8,
    /// gradient parameter at the shape's start and end (tails: 0 at the root, 1 at the tip)
    pub t0: f32,
    pub t1: f32,
    pub fl: Fl,
}

impl Prim {
    pub fn new(sh: Sh, mat: u8) -> Self {
        Prim { sh, mat, t0: 0.0, t1: 0.0, fl: Fl::None }
    }
    pub fn t(mut self, t0: f32, t1: f32) -> Self {
        self.t0 = t0;
        self.t1 = t1;
        self
    }
    pub fn fl(mut self, fl: Fl) -> Self {
        self.fl = fl;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub d: f32,
    pub mat: u8,
    pub t: f32,
    /// fur phase (fract = position inside a tuft), NaN when the shape has no fur
    pub u: f32,
}
impl Hit {
    pub const FAR: Hit = Hit { d: 1e9, mat: 0, t: 0.0, u: f32::NAN };
}

/// distance to a round cone, plus the 0..1 position along it (iq's sdUnevenCapsule)
fn cone(p: V2, a: V2, b: V2, ra: f32, rb: f32) -> (f32, f32) {
    let ba = b - a;
    let l = ba.len();
    if l < 1e-4 {
        return ((p - a).len() - ra.max(rb), 0.0);
    }
    let dir = ba * (1.0 / l);
    let q = p - a;
    let x = q.dot(dir); // axial
    let y = q.cross(dir).abs(); // radial
    let bb = ((ra - rb) / l).clamp(-0.999, 0.999);
    let aa = (1.0 - bb * bb).sqrt();
    let k = -y * bb + x * aa;
    let d = if k < 0.0 {
        v(y, x).len() - ra
    } else if k > aa * l {
        v(y, x - l).len() - rb
    } else {
        y * aa + x * bb - ra
    };
    (d, clamp01(x / l))
}

fn seg_dist(p: V2, a: V2, b: V2) -> (f32, f32) {
    let ba = b - a;
    let l2 = ba.dot(ba).max(1e-8);
    let t = clamp01((p - a).dot(ba) / l2);
    ((p - a - ba * t).len(), t)
}

fn poly(p: V2, pts: &[V2], r: f32) -> f32 {
    let n = pts.len();
    let mut d = (p - pts[0]).dot(p - pts[0]);
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let e = pts[j] - pts[i];
        let w = p - pts[i];
        let b = w - e * clamp01(w.dot(e) / e.dot(e));
        d = d.min(b.dot(b));
        let c1 = p.y >= pts[i].y;
        let c2 = p.y < pts[j].y;
        let c3 = e.x * w.y > e.y * w.x;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt() - r
}

impl Sh {
    /// (distance, 0..1 position along the shape)
    pub fn dist(&self, p: V2) -> (f32, f32) {
        match self {
            Sh::Circle { c, r } => ((p - *c).len() - r, 0.0),
            Sh::Ell { c, rx, ry, rot } => {
                let q = (p - *c).rot(-rot);
                let k0 = v(q.x / rx, q.y / ry).len();
                let k1 = v(q.x / (rx * rx), q.y / (ry * ry)).len();
                let d = if k1 > 1e-6 { k0 * (k0 - 1.0) / k1 } else { -rx.min(*ry) };
                (d, clamp01(0.5 + q.x / (2.0 * rx)))
            }
            Sh::Cone { a, b, ra, rb } => cone(p, *a, *b, *ra, *rb),
            Sh::Poly { pts, r } => (poly(p, pts, *r), 0.0),
            Sh::Stroke { pts, w0, w1 } => {
                let mut best = (1e9f32, 0.0f32);
                let mut total = 0.0;
                let lens: Vec<f32> = pts.windows(2).map(|w| (w[1] - w[0]).len()).collect();
                let all: f32 = lens.iter().sum::<f32>().max(1e-6);
                for (i, w) in pts.windows(2).enumerate() {
                    let (d, t) = seg_dist(p, w[0], w[1]);
                    let s = (total + t * lens[i]) / all;
                    let hw = mix(*w0, *w1, s);
                    let dd = d - hw;
                    if dd < best.0 {
                        best = (dd, s);
                    }
                    total += lens[i];
                }
                best
            }
        }
    }

    /// rough bounding box (min, max)
    pub fn bbox(&self) -> (V2, V2) {
        match self {
            Sh::Circle { c, r } => (*c - v(*r, *r), *c + v(*r, *r)),
            Sh::Ell { c, rx, ry, .. } => {
                let m = rx.max(*ry);
                (*c - v(m, m), *c + v(m, m))
            }
            Sh::Cone { a, b, ra, rb } => {
                let m = ra.max(*rb);
                (v(a.x.min(b.x) - m, a.y.min(b.y) - m), v(a.x.max(b.x) + m, a.y.max(b.y) + m))
            }
            Sh::Poly { pts, r } | Sh::Stroke { pts, w0: r, .. } => {
                let mut lo = v(1e9, 1e9);
                let mut hi = v(-1e9, -1e9);
                for q in pts {
                    lo = v(lo.x.min(q.x), lo.y.min(q.y));
                    hi = v(hi.x.max(q.x), hi.y.max(q.y));
                }
                let m = match self {
                    Sh::Stroke { w0, w1, .. } => w0.max(*w1),
                    _ => *r,
                };
                (lo - v(m, m), hi + v(m, m))
            }
        }
    }
}

/// sawtooth tuft profile: slow rise, sharp drop -> a tuft pointing "forward" in u; 0 at the valley
#[inline]
fn tuft(u: f32) -> f32 {
    let f = u - u.floor();
    let f = f * (1.25 - 0.25 * f); // ~ f^0.8: lean each clump forward
    let k = 1.0 - (2.0 * f - 1.0).abs();
    k * (1.45 - 0.45 * k) // ~ k^0.7: convex lobes, sharp notches
}

impl Prim {
    #[inline]
    fn amp(&self) -> f32 {
        match self.fl {
            Fl::None => 0.0,
            Fl::Radial { amp, .. } | Fl::Axis { amp, .. } => amp * 1.1,
        }
    }

    #[inline]
    pub fn hit(&self, p: V2) -> Hit {
        self.hit_b(p, f32::INFINITY).unwrap()
    }

    /// None when the prim is certainly farther than `bound` (skips the fur maths)
    #[inline]
    pub fn hit_b(&self, p: V2, bound: f32) -> Option<Hit> {
        let (mut d, s) = self.sh.dist(p);
        if d - self.amp() > bound {
            return None;
        }
        let mut u = f32::NAN;
        match self.fl {
            Fl::None => {}
            Fl::Radial { c, n, amp, phase, sweep } => {
                let q = p - c;
                let r = q.len();
                let a = q.y.atan2(q.x);
                let uu = a / std::f32::consts::TAU * n + phase + r * sweep;
                let idx = uu.floor();
                let var = 0.55 + 0.45 * hash1(idx + self.mat as f32 * 7.0);
                let w = smoothstep(-amp * 2.2, amp * 0.3, d) * smoothstep(3.0, 9.0, r);
                d -= amp * var * tuft(uu) * w;
                u = uu;
            }
            Fl::Axis { o, dir, sp, amp, sweep } => {
                let q = p - o;
                let along = q.dot(dir);
                let across = q.cross(dir).abs();
                let uu = along / sp + across * sweep;
                let idx = uu.floor();
                let var = 0.55 + 0.45 * hash1(idx * 1.37 + 3.0);
                let w = smoothstep(-amp * 2.2, amp * 0.3, d);
                if w > 0.0 {
                    // a second, finer octave breaks up the regular rhythm
                    let u2 = uu * 2.3 + 0.37;
                    d -= amp * (var * tuft(uu) * 0.8 + 0.3 * hash1(u2.floor() + 9.1) * tuft(u2)) * w;
                }
                u = uu;
            }
        }
        Some(Hit { d, mat: self.mat, t: mix(self.t0, self.t1, s), u })
    }

    pub fn bbox(&self) -> (V2, V2) {
        let (lo, hi) = self.sh.bbox();
        let a = match self.fl {
            Fl::None => 0.0,
            Fl::Radial { amp, .. } | Fl::Axis { amp, .. } => amp,
        };
        (lo - v(a, a), hi + v(a, a))
    }
}

/// A group of prims joined with a smooth union of radius k.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub prims: Vec<Prim>,
    pub k: f32,
    /// cached prim bounding boxes (filled by `prepare`) used to skip far prims
    bb: Vec<(V2, V2)>,
}

impl Group {
    pub fn new(k: f32) -> Self {
        Group { prims: vec![], k, bb: vec![] }
    }
    pub fn prepare(&mut self) {
        self.bb = self.prims.iter().map(|p| p.bbox()).collect();
    }
    pub fn push(&mut self, p: Prim) -> &mut Self {
        self.prims.push(p);
        self
    }
    #[inline]
    pub fn hit(&self, p: V2) -> Hit {
        let mut best = Hit::FAR;
        let cull = self.bb.len() == self.prims.len();
        for (i, pr) in self.prims.iter().enumerate() {
            if cull && best.d < 1e8 {
                let (lo, hi) = self.bb[i];
                let dx = (lo.x - p.x).max(p.x - hi.x);
                let dy = (lo.y - p.y).max(p.y - hi.y);
                // lower bound of the prim's distance: outside the box, the box distance; inside, minus its inradius
                let lb = if dx > 0.0 || dy > 0.0 {
                    v(dx.max(0.0), dy.max(0.0)).len()
                } else {
                    -0.5 * (hi.x - lo.x).min(hi.y - lo.y)
                };
                if lb > best.d + self.k + 0.5 {
                    continue;
                }
            }
            let h = match pr.hit_b(p, best.d + self.k) {
                Some(h) => h,
                None => continue,
            };
            if best.d >= 1e8 {
                best = h;
                continue;
            }
            let (d, w) = smin(best.d, h.d, self.k);
            // material of the closer one; keep fur phase of the closer one
            if w > 0.5 {
                best = Hit { d, ..h };
            } else {
                best.d = d;
            }
        }
        best
    }
    #[inline]
    pub fn d(&self, p: V2) -> f32 {
        self.hit(p).d
    }
    pub fn bbox(&self) -> (V2, V2) {
        let mut lo = v(1e9, 1e9);
        let mut hi = v(-1e9, -1e9);
        for p in &self.prims {
            let (a, b) = p.bbox();
            lo = v(lo.x.min(a.x), lo.y.min(a.y));
            hi = v(hi.x.max(b.x), hi.y.max(b.y));
        }
        (lo - v(self.k, self.k), hi + v(self.k, self.k))
    }
}
