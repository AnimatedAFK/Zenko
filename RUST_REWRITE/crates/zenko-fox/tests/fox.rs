use zenko_fox::anim::*;
use zenko_fox::fox::{self, GROUND};

fn run(a: Act, secs: f32) -> Fox {
    let mut f = Fox::new(5);
    f.set(a);
    for _ in 0..(secs * 60.0) as i32 {
        let fr = f.step(1.0 / 60.0);
        let p = &fr.pose;
        for q in [p.pelvis, p.chest, p.head] {
            assert!(q.x.is_finite() && q.y.is_finite(), "{a:?} produced NaN");
        }
    }
    f
}

#[test]
fn every_act_stays_finite_and_on_stage() {
    for a in [Act::Sit, Act::Stand, Act::Walk, Act::Sleep, Act::Happy] {
        let mut f = run(a, 4.0);
        let fr = f.step(1.0 / 60.0);
        let p = &fr.pose;
        assert!(p.head.y > 40.0 && p.head.y < GROUND, "{a:?} head off stage");
        for l in p.fore.iter().chain(p.hind.iter()) {
            assert!(l.paw.y <= GROUND, "{a:?} paw below the ground");
        }
    }
}

#[test]
fn transitions_are_continuous() {
    // no pose jump bigger than a few units between 60 fps frames, through every switch
    let mut f = Fox::new(9);
    let plan = [(0, Act::Sit), (90, Act::Stand), (150, Act::Walk), (330, Act::Stand), (390, Act::Sit), (480, Act::Happy), (600, Act::Sleep)];
    let mut prev: Option<fox::Pose> = None;
    for i in 0..800 {
        for (s, a) in plan {
            if s == i {
                f.set(a);
            }
        }
        let fr = f.step(1.0 / 60.0);
        if let Some(pp) = &prev {
            let jump = |a: zenko_fox::math::V2, b: zenko_fox::math::V2| (a - b).len();
            assert!(jump(pp.head, fr.pose.head) < 6.0, "head jumped at frame {i}");
            assert!(jump(pp.pelvis, fr.pose.pelvis) < 6.0, "hips jumped at frame {i}");
            assert!(jump(pp.chest, fr.pose.chest) < 6.0, "chest jumped at frame {i}");
        }
        prev = Some(fr.pose);
    }
}

#[test]
fn walking_paws_do_not_slide() {
    // a planted paw moves backwards at exactly the walk speed (so the window moving at WALK_SPEED keeps it still)
    let mut f = run(Act::Walk, 2.0);
    let mut last = f.step(1.0 / 60.0).pose;
    let mut checked = 0;
    for _ in 0..120 {
        let p = f.step(1.0 / 60.0).pose;
        for k in 0..2 {
            let (a, b) = (last.hind[k], p.hind[k]);
            if a.curl == 0.0 && b.curl == 0.0 && (a.paw.y - b.paw.y).abs() < 1e-3 {
                let v = (b.paw.x - a.paw.x) * 60.0;
                if v < 0.0 {
                    assert!((v + WALK_SPEED).abs() < 1.0, "stance paw speed {v} vs {WALK_SPEED}");
                    checked += 1;
                }
            }
        }
        last = p;
    }
    assert!(checked > 20);
}

#[test]
fn renders_clean_soft_edges() {
    let mut f = run(Act::Sit, 1.0);
    let fr = f.step(1.0 / 60.0);
    let (c, ema) = zenko_fox::render(&fr.pose, 1.0, fr.squash, fr.lift, false, false);
    let px = c.to_rgba8();
    let solid = px.chunks(4).filter(|p| p[3] == 255).count();
    let soft = px.chunks(4).filter(|p| p[3] > 0 && p[3] < 255).count();
    assert!(solid > 8000, "too few fox pixels: {solid}");
    assert!(soft > 300, "edges should be anti-aliased");
    // premultiplied input must never exceed alpha (no bright fringe on the layered window)
    for p in &c.px {
        for ch in 0..3 {
            assert!(p[ch] <= p[3] + 1e-3);
        }
    }
    // the sitting fox holds the ema (the app paints the clock there)
    let e = ema.expect("ema rect while sitting");
    assert!(e.w > 20.0 && e.h > 10.0);
}

#[test]
fn rendering_is_deterministic_and_mirrors() {
    let p = {
        let mut f = run(Act::Stand, 1.0);
        f.step(1.0 / 60.0).pose
    };
    let (a, _) = zenko_fox::render(&p, 1.0, (1.0, 1.0), 0.0, false, true);
    let (b, _) = zenko_fox::render(&p, 1.0, (1.0, 1.0), 0.0, false, true);
    assert_eq!(a.to_rgba8(), b.to_rgba8());
    let (m, _) = zenko_fox::render(&p, 1.0, (1.0, 1.0), 0.0, true, true);
    // mirrored alpha matches column-flipped alpha (lighting may differ, coverage must not)
    let (w, h) = (a.w, a.h);
    let (aa, mm) = (a.to_rgba8(), m.to_rgba8());
    let mut diff = 0;
    for y in 0..h {
        for x in 0..w {
            let da = aa[(y * w + x) * 4 + 3] as i32;
            let dm = mm[(y * w + (w - 1 - x)) * 4 + 3] as i32;
            if (da - dm).abs() > 40 {
                diff += 1;
            }
        }
    }
    assert!(diff < (w * h) / 200, "mirror mismatch {diff}");
}
