//! Zenko herself: the white zenko with red ear tips, golden eyes, red collar + bell, gold forehead jewel and
//! layered foxfire-tipped tails. `build` turns a Pose into painted layers (drawn back to front).
//! Stage: 360 x 270 units, ground at GROUND, she faces right (mirror for left).

use crate::math::*;
use crate::render::*;
use crate::sdf::*;

pub const STAGE_W: f32 = 360.0;
pub const STAGE_H: f32 = 270.0;
pub const GROUND: f32 = 250.0;

// materials
pub const FUR: u8 = 0;
pub const FUR_FAR: u8 = 1;
pub const TAIL: u8 = 2;
pub const TIP: u8 = 3;
pub const RED: u8 = 4;
pub const GOLD: u8 = 5;
pub const WOOD: u8 = 6;
pub const TAIL_FAR: u8 = 7;
pub const CORD: u8 = 8;

pub fn palette() -> Palette {
    let line = hex(0x34375a);
    let fur = Mat { lit: hex(0xfcfbf8), shade: hex(0xcdd0e6), deep: hex(0xa1a6c9), line, grad: None };
    let far = Mat { lit: hex(0xe4e6f2), shade: hex(0xb7bbd8), deep: hex(0x9095bb), line, grad: None };
    let tip = Mat { lit: hex(0xb4e2ff), shade: hex(0x78b2f2), deep: hex(0x5584d8), line: hex(0x2f4a8c), grad: None };
    Palette {
        mats: vec![
            fur,
            far,
            Mat { grad: Some((0.74, 0.97, TIP)), ..fur },
            tip,
            Mat { lit: hex(0xd8344a), shade: hex(0xa8203a), deep: hex(0x7c1630), line: hex(0x4b0f22), grad: None },
            Mat { lit: hex(0xf8dc8a), shade: hex(0xd09a3a), deep: hex(0xa06e22), line: hex(0x6a4512), grad: None },
            Mat { lit: hex(0xf4e0b6), shade: hex(0xdcb680), deep: hex(0xbb8d57), line: hex(0x5d3b20), grad: None },
            Mat { grad: Some((0.74, 0.97, TIP)), ..far },
            Mat { lit: hex(0xc9303f), shade: hex(0x9a1e33), deep: hex(0x751528), line: hex(0x4b0f22), grad: None },
        ],
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Leg {
    pub paw: V2,
    /// pastern / metatarsus angle from vertical (radians, + leans back)
    pub ang: f32,
    /// paw curl while lifted (0..1)
    pub curl: f32,
}

#[derive(Clone, Debug)]
pub struct Pose {
    pub pelvis: V2,
    pub chest: V2,
    pub head: V2,
    pub head_rot: f32,
    /// 0 = three-quarter view towards the right, 1 = face fully to the viewer
    pub turn: f32,
    /// ear angles (+ = folded back), near / far
    pub ear: [f32; 2],
    pub eye_open: f32,
    pub happy: f32,
    pub look: V2,
    pub mouth: f32,
    pub blush: f32,
    /// near fore, far fore
    pub fore: [Leg; 2],
    /// near hind, far hind
    pub hind: [Leg; 2],
    /// sitting amount (hind legs folded, haunch forward)
    pub sit: f32,
    /// lying down amount (fore legs folded forward)
    pub lie: f32,
    pub tails: Vec<[V2; 4]>,
    /// tails drawn in front of the body
    pub tail_front: Vec<bool>,
    pub breathe: f32,
    /// ema plaque: visibility and swing angle
    pub ema: f32,
    pub ema_swing: f32,
}

impl Pose {
    pub fn stand() -> Pose {
        let g = GROUND;
        Pose {
            pelvis: v(150.0, 182.0),
            chest: v(214.0, 180.0),
            head: v(248.0, 122.0),
            head_rot: 0.0,
            turn: 0.18,
            ear: [0.0, 0.0],
            eye_open: 1.0,
            happy: 0.0,
            look: v(0.6, 0.0),
            mouth: 0.0,
            blush: 0.5,
            fore: [Leg { paw: v(218.0, g - 5.0), ang: -0.12, curl: 0.0 }, Leg { paw: v(207.0, g - 5.0), ang: -0.12, curl: 0.0 }],
            hind: [Leg { paw: v(156.0, g - 5.0), ang: 0.30, curl: 0.0 }, Leg { paw: v(145.0, g - 5.0), ang: 0.30, curl: 0.0 }],
            sit: 0.0,
            lie: 0.0,
            tails: vec![],
            tail_front: vec![],
            breathe: 0.0,
            ema: 0.0,
            ema_swing: 0.0,
        }
    }
}

fn stroke(pts: Vec<V2>, w0: f32, w1: f32) -> Group {
    let mut g = Group::new(0.0);
    g.push(Prim::new(Sh::Stroke { pts, w0, w1 }, 0));
    g
}
fn one(sh: Sh) -> Group {
    let mut g = Group::new(0.0);
    g.push(Prim::new(sh, 0));
    g
}
fn arc(c: V2, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Vec<V2> {
    (0..=n)
        .map(|i| {
            let a = mix(a0, a1, i as f32 / n as f32);
            c + v(rx * a.cos(), ry * a.sin())
        })
        .collect()
}

/// sampled tail: cones along a cubic with a plump, pointed profile
fn tail_group(b: &[V2; 4], mat: u8, scale: f32) -> Group {
    let n = 9;
    let mut g = Group::new(3.0);
    let pts: Vec<V2> = (0..=n).map(|i| bezier(b, i as f32 / n as f32)).collect();
    let r = |t: f32| (mix(6.0, 0.8, t) + 16.5 * (std::f32::consts::PI * t.powf(0.72)).sin().max(0.0).powf(0.7)) * scale;
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let a = pts[i];
        let bb = pts[i + 1];
        let dir = (bb - a).norm();
        g.push(
            Prim::new(Sh::Cone { a, b: bb, ra: r(t0), rb: r(t1) }, mat)
                .t(t0, t1)
                .fl(Fl::Axis { o: pts[0], dir, sp: 11.0 * scale, amp: 4.4 * scale * (0.75 + 0.55 * (std::f32::consts::PI * t0).sin()) * (1.0 - 0.6 * smoothstep(0.75, 1.0, t1)), sweep: 0.05 }),
        );
    }
    g
}

pub struct EmaRect {
    pub c: V2,
    pub w: f32,
    pub h: f32,
    pub rot: f32,
}

/// Build every painted layer for a pose, back to front. Also returns where the ema plaque is (for the clock).
pub fn build(p: &Pose) -> (Vec<Layer>, Option<EmaRect>) {
    let mut out: Vec<Layer> = vec![];
    let dir = (p.chest - p.pelvis).norm();
    let nrm = {
        let n = dir.perp();
        if n.y < 0.0 { -n } else { n }
    };
    let br = 1.0 + p.breathe * 0.018;

    // ---------- tails behind ----------
    let n_t = p.tails.len();
    for (i, b) in p.tails.iter().enumerate().rev() {
        if p.tail_front.get(i).copied().unwrap_or(false) {
            continue;
        }
        let mat = if i == 0 { TAIL } else { TAIL_FAR };
        let mut l = Layer::new(tail_group(b, mat, 1.0 - 0.05 * i as f32));
        l.bulge = 14.0;
        l.cast = Some((v(2.0, 3.0), 7.0, 0.35));
        l.strands = 0.7;
        out.push(l);
    }
    let _ = n_t;

    // ---------- legs ----------
    let shoulder = p.chest + nrm * 6.0 + dir * 2.0;
    let hip = p.pelvis + nrm * 7.0 + dir * 5.0;
    let leg_layers = |near: bool, out: &mut Vec<Layer>| {
        let k = if near { 0 } else { 1 };
        let mat = if near { FUR } else { FUR_FAR };
        let sh_off = if near { v(0.0, 0.0) } else { dir * 6.0 - nrm * 2.0 };
        // hind
        {
            let lg = p.hind[k];
            let h0 = hip + sh_off;
            let meta = 20.0;
            let mdir = v(-(lg.ang).sin(), -(lg.ang).cos());
            let hock = lg.paw + v(-3.0, -1.0) + mdir * meta;
            let knee = ik2(h0, hock, 24.0, 24.0, -1.0);
            let mut g = Group::new(4.0);
            // thigh muscle (big, the fox "haunch")
            let tc = h0.lerp(knee, 0.42);
            let tdir = (knee - h0).norm();
            g.push(Prim::new(Sh::Ell { c: tc + nrm * -1.0, rx: 21.0 + p.sit * 2.0, ry: 17.0, rot: tdir.y.atan2(tdir.x) }, mat)
                .fl(Fl::Axis { o: h0, dir: -tdir, sp: 10.0, amp: 3.6, sweep: 0.08 }));
            g.push(Prim::new(Sh::Cone { a: knee, b: hock, ra: 8.6, rb: 5.6 }, mat));
            g.push(Prim::new(Sh::Cone { a: hock, b: lg.paw + v(-1.0, -1.0), ra: 5.4, rb: 4.8 }, mat));
            let pr = lg.curl * 0.9;
            g.push(Prim::new(Sh::Ell { c: lg.paw + v(3.0, 0.5).rot(pr), rx: 8.2, ry: 5.2, rot: pr }, mat));
            let mut l = Layer::new(g);
            l.bulge = 10.0;
            l.cast = if near { Some((v(1.5, 2.5), 6.0, 0.35)) } else { None };
            l.strands = 0.45;
            out.push(l);
        }
        // fore
        {
            let lg = p.fore[k];
            let s0 = shoulder + sh_off;
            let past = 9.0;
            let pdir = v(-(lg.ang).sin(), -(lg.ang).cos());
            let wrist = lg.paw + v(-2.0, -1.0) + pdir * past;
            let elbow = ik2(s0, wrist, 20.0, 21.0, 1.0);
            let mut g = Group::new(3.5);
            g.push(Prim::new(Sh::Cone { a: s0, b: elbow, ra: 13.0, rb: 8.6 }, mat));
            g.push(Prim::new(Sh::Cone { a: elbow, b: wrist, ra: 7.4, rb: 5.6 }, mat));
            g.push(Prim::new(Sh::Cone { a: wrist, b: lg.paw + v(-0.5, -1.0), ra: 5.6, rb: 5.0 }, mat));
            let pr = lg.curl * 1.1;
            g.push(Prim::new(Sh::Ell { c: lg.paw + v(3.0, 0.3).rot(pr), rx: 8.0, ry: 5.2, rot: pr }, mat));
            let mut l = Layer::new(g);
            l.bulge = 9.0;
            l.cast = if near { Some((v(1.5, 2.5), 6.0, 0.35)) } else { None };
            l.strands = 0.35;
            out.push(l);
        }
    };
    leg_layers(false, &mut out);

    // ---------- body ----------
    {
        let mut g = Group::new(9.0);
        let ch = p.chest;
        let pe = p.pelvis;
        g.push(Prim::new(Sh::Ell { c: ch + nrm * 7.0 + dir * 1.0, rx: 25.0 * br, ry: 27.0 * br, rot: dir.y.atan2(dir.x) }, FUR)
            .fl(Fl::Axis { o: ch, dir: -dir, sp: 10.0, amp: 3.8, sweep: 0.08 }));
        // ribcage -> waist (belly tucks up towards the hips)
        g.push(Prim::new(Sh::Cone { a: ch + nrm * 7.0 - dir * 6.0, b: pe + nrm * 0.0 + dir * 10.0, ra: 22.0 * br, rb: 15.5 }, FUR)
            .fl(Fl::Axis { o: ch, dir: -dir, sp: 11.0, amp: 4.6, sweep: 0.10 }));
        // back line
        g.push(Prim::new(Sh::Cone { a: ch - nrm * 8.0, b: pe - nrm * 6.0, ra: 15.0, rb: 15.0 }, FUR)
            .fl(Fl::Axis { o: ch, dir: -dir, sp: 12.0, amp: 2.6, sweep: 0.05 }));
        // hips / rump
        g.push(Prim::new(Sh::Circle { c: pe, r: 19.0 + p.sit * 4.0 }, FUR)
            .fl(Fl::Axis { o: ch, dir: -dir, sp: 11.0, amp: 3.6, sweep: 0.07 }));
        // neck
        let neck_top = p.head + v(-6.0, 12.0).rot(p.head_rot);
        g.push(Prim::new(Sh::Cone { a: ch - nrm * 2.0 + dir * 6.0, b: neck_top, ra: 19.0, rb: 15.0 }, FUR));
        let mut l = Layer::new(g);
        l.bulge = 22.0;
        l.strands = 0.5;
        out.push(l);
    }

    leg_layers(true, &mut out);

    // ---------- chest ruff ----------
    {
        let neck_top = p.head + v(-6.0, 12.0).rot(p.head_rot);
        let rc = p.chest.lerp(neck_top, 0.34) + nrm * 9.0 + dir * 11.0;
        let mut g = Group::new(5.0);
        let rdir = (neck_top - p.chest).norm();
        g.push(Prim::new(Sh::Ell { c: rc, rx: 15.0 * br, ry: 21.0 * br, rot: rdir.y.atan2(rdir.x) + 0.35 }, FUR)
            .fl(Fl::Radial { c: rc + rdir * 13.0, n: 16.0, amp: 6.0, phase: 0.3, sweep: 0.02 }));
        let mut l = Layer::new(g);
        l.bulge = 14.0;
        l.cast = Some((v(1.0, 2.0), 5.0, 0.25));
        l.strands = 0.75;
        out.push(l);
    }

    // ---------- head ----------
    let hr = p.head_rot;
    let hc = p.head;
    let tw = p.turn;
    let hp = |q: V2| hc + q.rot(hr);
    // facial midline offset (3/4 view pushes the face right)
    let mid = mix(10.0, 0.0, tw);
    // ears
    let ear = |near: bool| -> Layer {
        let (base, tip_dir, w, len) = if near {
            (v(mix(-11.0, -14.0, tw), -18.0), v(-0.30, -1.0), 13.0, 31.0)
        } else {
            (v(mix(13.0, 14.0, tw), -20.0), v(mix(0.26, 0.30, tw), -1.0), mix(11.0, 13.0, tw), mix(28.0, 31.0, tw))
        };
        let ang = if near { -p.ear[0] } else { p.ear[1] };
        let d = tip_dir.norm().rot(ang);
        let b = hp(base);
        let t = b + d.rot(hr) * len;
        let side = d.rot(hr).perp();
        let mut g = Group::new(0.0);
        g.push(Prim::new(Sh::Poly { pts: vec![b - side * w, t, b + side * w, b - d.rot(hr) * 6.0], r: 2.6 }, if near { FUR } else { FUR_FAR }));
        let mut l = Layer::new(g);
        l.bulge = 8.0;
        l.strands = 0.0;
        // inner ear
        let ib = b + (t - b) * 0.10;
        let it = b + (t - b) * 0.80;
        let iw = w * 0.62;
        l.pre.push(
            Decal::new(
                one(Sh::Poly { pts: vec![ib - side * iw, it, ib + side * iw], r: 1.8 }),
                Fill::VGrad { y0: it.y, y1: ib.y, c0: hex(0xf28aa8), c1: hex(0xf9c4d4) },
            )
            .soft(0.4),
        );
        // red tip
        l.pre.push(
            Decal::new(one(Sh::Circle { c: t + (b - t).norm() * 2.0, r: len * 0.36 }), Fill::Solid(hex(0xd8283e))).soft(0.8),
        );
        // ear fluff
        for (k, o) in [(-0.35f32, 0.0f32), (0.05, 0.12), (0.42, 0.04)] {
            let s = ib + side * (iw * k) - (t - b).norm() * 1.0;
            let e = s + (t - b).norm().rot(o * 2.0 - k * 0.5) * (len * 0.36);
            l.post.push(Decal::new(stroke(vec![s, s.lerp(e, 0.5) + side * (k * 1.5), e], 1.3, 0.15), Fill::Solid(hex(0xfdf8f6))).shaded());
        }
        l
    };
    out.push(ear(false));
    out.push(ear(true));
    {
        let mut g = Group::new(7.0);
        g.push(Prim::new(Sh::Circle { c: hp(v(0.0, 0.0)), r: 27.5 }, FUR));
        // cheek fluff (sideburns)
        let cc = hp(v(mix(-5.0, 0.0, tw), 11.0));
        g.push(Prim::new(Sh::Ell { c: cc, rx: mix(30.0, 31.0, tw), ry: 15.0, rot: hr }, FUR)
            .fl(Fl::Radial { c: cc + v(0.0, -14.0), n: 12.0, amp: 6.0, phase: 0.1, sweep: 0.03 }));
        // muzzle
        let mz = hp(v(mid + mix(15.0, 0.0, tw), mix(8.5, 11.0, tw)));
        g.push(Prim::new(Sh::Ell { c: mz, rx: mix(15.5, 11.0, tw), ry: mix(9.0, 8.5, tw), rot: hr + mix(0.22, 0.0, tw) }, FUR));
        let mut l = Layer::new(g);
        l.bulge = 18.0;
        l.cast = Some((v(1.5, 4.0), 9.0, 0.45));
        l.strands = 0.55;

        // blush
        for (ex, s) in [(mid - 16.0, 1.0f32), (mid + 13.0, 0.75)] {
            l.post.push(
                Decal::new(one(Sh::Ell { c: hp(v(ex, 9.0)), rx: 5.5 * s, ry: 3.0, rot: hr }), Fill::Solid(hex(0xff8fb2)))
                    .alpha(0.38 * p.blush)
                    .soft(3.0),
            );
        }
        // eyes
        let far_w = mix(0.78, 1.0, tw);
        eye(&mut l, hp(v(mid - 11.0, -1.0)), 7.6, 9.6, p, false, hr);
        eye(&mut l, hp(v(mid + 11.5 - (1.0 - far_w) * 6.0, -1.0)), 7.6 * far_w, 9.6, p, true, hr);
        // red markings above the eyes
        for (ex, s) in [(mid - 11.0, -1.0f32), (mid + 11.0, 1.0)] {
            let a = hp(v(ex - s * 3.0, -15.5));
            let b = hp(v(ex + s * 1.5, -18.0));
            l.post.push(Decal::new(stroke(vec![a, a.lerp(b, 0.5) + v(0.0, -0.4), b], 1.5, 0.35), Fill::Solid(hex(0xd23048))));
        }
        // forehead jewel
        {
            let j = hp(v(mid * 0.9, -14.0));
            let mut sg = Group::new(1.5);
            sg.push(Prim::new(Sh::Ell { c: j, rx: 2.6, ry: 3.0, rot: 0.0 }, 0));
            sg.push(Prim::new(Sh::Stroke { pts: vec![j + v(0.0, -1.0), j + v(0.4, -6.8)], w0: 2.0, w1: 0.1 }, 0));
            l.post.push(
                Decal::new(sg, Fill::VGrad { y0: j.y - 6.0, y1: j.y + 3.0, c0: hex(0xfff1b8), c1: hex(0xd29a34) })
                    .line(hex(0x8a5a14), 0.7),
            );
            l.post.push(Decal::new(one(Sh::Circle { c: j + v(-0.9, -0.6), r: 0.8 }), Fill::Solid(hex(0xffffff))));
        }
        // nose + mouth
        {
            let n = hp(v(mid + mix(29.5, 0.0, tw), mix(9.0, 8.0, tw)));
            l.post.push(
                Decal::new(one(Sh::Poly { pts: vec![n + v(-3.2, -1.6), n + v(3.2, -1.6), n + v(0.0, 1.6)], r: 1.0 }), Fill::Solid(hex(0x2a2032))),
            );
            l.post.push(Decal::new(one(Sh::Circle { c: n + v(-0.9, -1.4), r: 0.7 }), Fill::Solid(hex(0xb9b2d8))));
            let m0 = n + v(0.0, 2.2);
            let sx = mix(0.8, 1.0, tw);
            let open = p.mouth;
            let mc = hex(0x3d2b3e);
            l.post.push(Decal::new(stroke(vec![n + v(0.0, 1.0), m0], 0.6, 0.6), Fill::Solid(mc)));
            l.post.push(Decal::new(stroke(vec![m0, m0 + v(-2.4 * sx, 2.4 + open), m0 + v(-5.0 * sx, 1.0)], 0.7, 0.45), Fill::Solid(mc)));
            l.post.push(Decal::new(stroke(vec![m0, m0 + v(2.4 * sx, 2.4 + open), m0 + v(5.0 * sx, 1.0)], 0.7, 0.45), Fill::Solid(mc)));
            if open > 0.05 {
                l.post.push(
                    Decal::new(one(Sh::Ell { c: m0 + v(0.0, 2.2 + open * 0.8), rx: 2.6 * sx, ry: 1.6 * open + 0.3, rot: 0.0 }), Fill::Solid(hex(0xe0566e)))
                        .line(mc, 0.6),
                );
            }
        }
        out.push(l);
    }

    // ---------- collar + bell ----------
    let neck_top = p.head + v(-6.0, 12.0).rot(p.head_rot);

    let cc = (p.chest - nrm * 2.0 + dir * 6.0).lerp(neck_top, 0.52);
    let front = cc + v(12.5, 4.5);
    let back = cc + v(-14.0, -4.0);
    let midp = cc + v(1.0, 8.0);
    let bell_c = midp.lerp(front, 0.45) + v(0.0, 4.6);
    {
        let mut g = Group::new(0.0);
        g.push(Prim::new(Sh::Stroke { pts: vec![back, back.lerp(midp, 0.5) + v(0.0, 2.2), midp, front.lerp(midp, 0.5) + v(0.0, 1.4), front], w0: 2.3, w1: 3.0 }, RED));
        let mut l = Layer::new(g);
        l.bulge = 3.0;
        l.line_w = 1.0;
        l.strands = 0.0;
        out.push(l);
    }

    // ---------- ema plaque ----------
    let mut ema_rect = None;
    if p.ema > 0.01 {
        let hang = bell_c + v(0.0, 4.0);
        let rot = p.ema_swing;
        let ec = hang + v(0.0, 27.0).rot(rot);
        let (w, h) = (44.0, 34.0);
        let q = |x: f32, y: f32| ec + v(x, y).rot(rot);
        // cord
        {
            let mut g = Group::new(0.0);
            g.push(Prim::new(Sh::Stroke { pts: vec![hang, q(-w * 0.28, -h * 0.5 - 2.0)], w0: 0.9, w1: 0.9 }, CORD));
            g.push(Prim::new(Sh::Stroke { pts: vec![hang, q(w * 0.28, -h * 0.5 - 2.0)], w0: 0.9, w1: 0.9 }, CORD));
            let mut l = Layer::new(g);
            l.line_w = 0.6;
            l.bulge = 1.0;
            l.strands = 0.0;
            l.opacity = p.ema;
            out.push(l);
        }
        let mut g = Group::new(0.0);
        g.push(Prim::new(
            Sh::Poly { pts: vec![q(-w / 2.0, -h / 2.0 + 6.0), q(0.0, -h / 2.0 - 4.0), q(w / 2.0, -h / 2.0 + 6.0), q(w / 2.0, h / 2.0), q(-w / 2.0, h / 2.0)], r: 1.6 },
            WOOD,
        ));
        let mut l = Layer::new(g);
        l.bulge = 5.0;
        l.line_w = 1.2;
        l.strands = 0.0;
        l.opacity = p.ema;
        l.cast = Some((v(1.0, 2.5), 5.0, 0.4 * p.ema));
        // inner border + grain
        l.pre.push(
            Decal::new(
                one(Sh::Poly { pts: vec![q(-w / 2.0 + 3.0, -h / 2.0 + 7.5), q(0.0, -h / 2.0 - 0.8), q(w / 2.0 - 3.0, -h / 2.0 + 7.5), q(w / 2.0 - 3.0, h / 2.0 - 3.0), q(-w / 2.0 + 3.0, h / 2.0 - 3.0)], r: 1.0 }),
                Fill::Solid(hex(0xf7e7c4)),
            )
            .line(hex(0xc89a62), 0.7),
        );
        l.post.push(Decal::new(one(Sh::Circle { c: q(0.0, -h / 2.0 + 1.0), r: 1.3 }), Fill::Solid(hex(0x5d3b20))));
        out.push(l);
        ema_rect = Some(EmaRect { c: q(0.0, 3.0), w: w - 8.0, h: h - 12.0, rot });
    }

    // bell (over the ema cord)
    {
        let mut g = Group::new(0.0);
        g.push(Prim::new(Sh::Circle { c: bell_c, r: 4.3 }, GOLD));
        let mut l = Layer::new(g);
        l.bulge = 4.0;
        l.line_w = 1.0;
        l.strands = 0.0;
        l.post.push(Decal::new(stroke(vec![bell_c + v(-2.6, 0.9), bell_c + v(2.6, 0.9)], 0.45, 0.45), Fill::Solid(hex(0x6a4512))));
        l.post.push(Decal::new(one(Sh::Circle { c: bell_c + v(0.0, 2.3), r: 0.9 }), Fill::Solid(hex(0x6a4512))));
        l.post.push(Decal::new(one(Sh::Circle { c: bell_c + v(-1.4, -1.6), r: 1.1 }), Fill::Solid(hex(0xfffbe8))));
        out.push(l);
    }

    // ---------- tails in front ----------
    for (i, b) in p.tails.iter().enumerate().rev() {
        if !p.tail_front.get(i).copied().unwrap_or(false) {
            continue;
        }
        let mut l = Layer::new(tail_group(b, TAIL, 1.0 - 0.05 * i as f32));
        l.bulge = 14.0;
        l.cast = Some((v(2.0, 3.0), 7.0, 0.35));
        l.strands = 0.7;
        out.push(l);
    }
    (out, ema_rect)
}

/// One anime eye: golden iris with depth, pupil, two catch-lights, a heavy upper lash line with a flick.
fn eye(l: &mut Layer, e: V2, rx: f32, ry: f32, p: &Pose, far: bool, hr: f32) {
    let o = p.eye_open.clamp(0.0, 1.0) * (1.0 - p.happy);
    let outer = if far { 1.0 } else { -1.0 };
    let lid_y = e.y - ry + 2.0 * ry * (1.0 - o);
    if o > 0.04 {
        let mut clip = Group::new(0.0);
        clip.push(Prim::new(Sh::Poly { pts: vec![v(e.x - rx * 2.0, lid_y), v(e.x + rx * 2.0, lid_y), v(e.x + rx * 2.0, e.y + ry * 2.0), v(e.x - rx * 2.0, e.y + ry * 2.0)], r: 0.0 }, 0));
        let shape = one(Sh::Ell { c: e, rx, ry, rot: hr });
        l.post.push(
            Decal::new(shape.clone(), Fill::VGrad { y0: e.y - ry, y1: e.y + ry, c0: hex(0x7a3d0e), c1: hex(0xffd866) })
                .clip(clip.clone())
                .line(hex(0x3a2216), 1.0),
        );
        // inner glow at the bottom of the iris
        l.post.push(
            Decal::new(one(Sh::Ell { c: e + v(0.0, ry * 0.45), rx: rx * 0.72, ry: ry * 0.42, rot: hr }), Fill::Solid(hex(0xfff2b0)))
                .clip(clip.clone())
                .alpha(0.55)
                .soft(2.5),
        );
        let lk = p.look * 1.6;
        l.post.push(
            Decal::new(one(Sh::Ell { c: e + lk + v(0.0, 0.8), rx: rx * 0.44, ry: ry * 0.6, rot: hr }), Fill::Solid(hex(0x1c1220)))
                .clip(clip.clone())
                .soft(0.3),
        );
        // ring
        l.post.push(
            Decal::new(one(Sh::Ell { c: e + lk * 0.3, rx: rx * 0.9, ry: ry * 0.9, rot: hr }), Fill::Solid(hex(0x000000)))
                .clip(clip.clone())
                .alpha(0.0)
                .line(hex(0xa8601c), 0.7),
        );
        l.post.push(Decal::new(one(Sh::Circle { c: e + v(-rx * 0.34, -ry * 0.40) + lk * 0.4, r: rx * 0.33 }), Fill::Solid(hex(0xffffff))).clip(clip.clone()));
        l.post.push(Decal::new(one(Sh::Circle { c: e + v(rx * 0.38, ry * 0.36) + lk * 0.4, r: rx * 0.15 }), Fill::Solid(hex(0xffffff))).clip(clip.clone()).alpha(0.9));
        // lower lash hint
        l.post.push(
            Decal::new(stroke(arc(e, rx * 0.95, ry * 1.0, 0.55, 2.55, 10), 0.45, 0.45), Fill::Solid(hex(0x6a3d2a)))
                .alpha(0.55 * o),
        );
    }
    // upper lid line (moves down as she blinks, becomes a soft ‿ when closed)
    let k = mix(-0.25, 1.0, o);
    let n = 14;
    let (a0, a1) = (std::f32::consts::PI * 1.08, std::f32::consts::PI * 1.92);
    let mut pts: Vec<V2> = (0..=n)
        .map(|i| {
            let a = mix(a0, a1, i as f32 / n as f32);
            v(e.x + rx * 1.12 * a.cos(), e.y + ry * a.sin() * k + (1.0 - o) * ry * 0.30)
        })
        .collect();
    if outer > 0.0 {
        // far eye: outer corner on the right -> stroke thickens towards the right
    } else {
        pts.reverse();
    }
    let lc = hex(0x24182c);
    if p.happy > 0.02 {
        // ^ ^ happy eyes
        let hp: Vec<V2> = (0..=n)
            .map(|i| {
                let s = i as f32 / n as f32;
                v(e.x + rx * (s * 2.0 - 1.0) * 0.95, e.y + 2.0 - ry * 0.55 * (std::f32::consts::PI * s).sin())
            })
            .collect();
        l.post.push(Decal::new(stroke(hp, 1.4, 1.4), Fill::Solid(lc)).alpha(p.happy));
    }
    let a = 1.0 - p.happy;
    if a > 0.0 {
        l.post.push(Decal::new(stroke(pts.clone(), 0.9, 1.9), Fill::Solid(lc)).alpha(a));
        // lash flick at the outer corner
        let end = *pts.last().unwrap();
        let fl = v(outer * 3.6, -2.6 - 1.0 * o);
        l.post.push(Decal::new(stroke(vec![end, end + fl * 0.5 + v(0.0, 0.3), end + fl], 1.5, 0.2), Fill::Solid(lc)).alpha(a));
    }
}
