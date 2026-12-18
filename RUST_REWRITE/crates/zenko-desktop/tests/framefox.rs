//! (Rust, cfg frame_fox) the handmade pixel fox: packed clips load, states map to the right clips,
//! one-shot clips finish, and the desktop frame draws her with soft edges and the ema clock.
use serde_json::json;
use zenko_desktop::framefox::{clips, Player};
use zenko_desktop::{Cfg, Companion};

fn name(p: &(usize, usize, bool)) -> &'static str {
    &clips()[p.0].name
}

#[test]
fn clips_load() {
    let c = clips();
    for (n, nf) in [("idle", 48), ("blink", 4), ("flick", 4), ("lookL", 48), ("lookR", 48), ("lookU", 48), ("focus", 48), ("sleepy", 48), ("sad", 48), ("happy", 24), ("alert", 24), ("curious", 36), ("excited", 24), ("surprised", 17), ("affection", 27), ("pet", 28), ("giggle", 24), ("boop", 21), ("sing", 24), ("sulk", 36), ("yawn", 27), ("liedown", 18), ("sleep", 30), ("wake", 44), ("walk", 8), ("run", 6), ("stand", 48), ("sniff", 16), ("shake", 8), ("leap", 4), ("crouch", 8), ("rear", 3), ("dive", 3), ("land", 16), ("playbow", 16), ("stretch", 24), ("stretchb", 24), ("lie", 30), ("doze", 30), ("groom", 28), ("highfive", 18), ("munch", 16)] {
        let k = c.iter().find(|x| x.name == n).unwrap_or_else(|| panic!("missing {n}"));
        assert_eq!(k.frames.len(), nf, "{n}");
        assert!(k.fps > 0.0);
        for f in &k.frames {
            assert_eq!(f.px.len(), f.w * f.h);
            // feet sit on the anchor line (frames end within a few px of it)
            assert!((f.oy + f.h as i32).abs() <= 40, "{n} {}", f.oy + f.h as i32);
        }
    }
}

#[test]
fn states_pick_clips() {
    let mut p = Player::default();
    let a = p.pick(10.0, "idle", "idle", false, 0.5).unwrap();
    assert_eq!(name(&a), "idle");
    assert_eq!(name(&p.pick(10.05, "blink", "idle", false, 0.5).unwrap()), "blink");
    assert_eq!(name(&p.pick(10.3, "idle", "happy", false, 0.5).unwrap()), "happy");
    assert_eq!(name(&p.pick(10.4, "hearts", "idle", false, 0.5).unwrap()), "pet");
    assert_eq!(name(&p.pick(10.5, "yawn", "idle", false, 0.5).unwrap()), "yawn");
    // every interaction in the table reaches a real clip
    for (k, c) in zenko_desktop::framefox::INTERACTIONS {
        assert!(clips().iter().any(|x| x.name == *c), "{k} -> {c}");
    }
    let mut q = Player::default();
    assert_eq!(name(&q.pick(5.0, "sulk", "idle", false, 0.5).unwrap()), "sulk");
    assert_eq!(name(&q.pick(5.1, "idle", "alert", false, 0.5).unwrap()), "alert");
    assert_eq!(name(&q.pick(5.2, "idle", "sad", false, 0.5).unwrap()), "sad");
    q.look = (-1, 0);
    assert_eq!(name(&q.pick(6.0, "idle", "idle", false, 0.5).unwrap()), "lookL");
    // curling up: lie down plays through once, then the sleep loop; waking plays before sitting again
    assert_eq!(name(&p.pick(20.0, "curl", "sleep", true, 0.5).unwrap()), "liedown");
    assert_eq!(name(&p.pick(20.5, "curl", "sleep", true, 0.5).unwrap()), "liedown");
    assert_eq!(name(&p.pick(22.0, "curl", "sleep", true, 0.5).unwrap()), "sleep");
    assert_eq!(name(&p.pick(30.0, "idle", "idle", false, 0.5).unwrap()), "wake");
    assert_eq!(name(&p.pick(30.5, "idle", "idle", false, 0.5).unwrap()), "wake");
    assert_eq!(name(&p.pick(33.0, "idle", "idle", false, 0.5).unwrap()), "wake");
    assert_eq!(name(&p.pick(34.0, "idle", "idle", false, 0.5).unwrap()), "idle");
    // the dissolve from the last pose is over after FADE
    assert!(p.prev.is_some());
    p.pick(35.0, "idle", "idle", false, 0.5);
    assert!(p.prev.is_none());
}

#[test]
fn desktop_frame_draws_sheet_fox() {
    let cfg = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true, "foxfire": false});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    let fr = f.frame(1001.0, (0, 0), (500, 500));
    let solid = fr.px.iter().filter(|p| p[3] == 255).count();
    assert!(solid > 20000, "solid {solid}");
    // crisp pixel art: whole art pixels are z x z squares of one colour (z = 2 here)
    let i = fr.px.iter().position(|p| p[3] == 255 && p[..3] == [252, 252, 252]).unwrap();
    let (x, y) = (i % fr.w, i / fr.w);
    let same = |dx: usize, dy: usize| fr.px[(y + dy) * fr.w + x + dx] == fr.px[i];
    assert!(same(1, 0) || same(0, 1));
    // the ema's wood is there while she sits facing you
    assert!(fr.px.iter().any(|p| p[..3] == [222, 176, 116] && p[3] == 255));
    // a happy mood plays the frame fox's happy clip
    f.mood_override = Some(("happy".into(), 2000.0));
    f.frame(1002.0, (0, 0), (500, 500));
    assert!(f.ff_on);
    // off: the classic pixel fox (no wooden ema)
    let mut g = Companion::new(Cfg::from(json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "foxfire": false})), 1.0, 1000.0);
    let fr = g.frame(1001.0, (0, 0), (500, 500));
    assert!(!fr.px.iter().any(|p| p[..3] == [222, 176, 116] && p[3] == 255));
}

#[test]
fn off_screen_fox_walks_home() {
    let cfg = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true, "foxfire": false});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    // a saved spot that left her behind the taskbar
    f.frame(1001.0, (0, 0), (700, 1030));
    assert_eq!(f.win_move, Some(f.roam_home()));
    // at home she stays put
    let mut g = Companion::new(Cfg::from(json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true})), 1.0, 1000.0);
    g.env.work = (0, 0, 1920, 1040);
    let h = g.roam_home();
    g.frame(1001.0, (0, 0), h);
    assert!(g.win_move.is_none());
}

#[test]
fn walks_routines_and_paws() {
    let mut p = Player::default();
    let w = p.pick(1.0, "qwalkL3", "idle", false, 0.5).unwrap();
    assert_eq!((name(&w), w.1, w.2), ("walk", 3, true));
    p.fast = true;
    assert_eq!(
        name(&p.pick(1.1, "qwalkR0", "idle", false, 0.5).unwrap()),
        "run"
    );
    p.fast = false;
    for (pose, clip) in [
        ("stand", "stand"),
        ("stretch_front", "stretch"),
        ("stretch_back", "stretchb"),
        ("playbow", "playbow"),
        ("crouch", "crouch"),
        ("leap", "leap"),
        ("land", "land"),
        ("shake", "shake"),
        ("lie", "lie"),
        ("doze", "doze"),
        ("sniff", "sniff"),
    ] {
        let r = p
            .pick(2.0, &format!("rigR:{pose}:0"), "idle", false, 0.5)
            .unwrap();
        assert_eq!(name(&r), clip, "{pose}");
        assert!(!r.2);
    }
    assert!(
        p.pick(3.0, "rigL:sniff:0", "idle", false, 0.5).unwrap().2,
        "facing left flips"
    );
    let mut q = Player::default();
    assert_eq!(
        name(&q.pick(1.0, "lick", "idle", false, 0.5).unwrap()),
        "groom"
    );
    assert_eq!(
        name(&q.pick(2.0, "munch2", "idle", false, 0.5).unwrap()),
        "munch"
    );
    assert_eq!(
        name(&q.pick(3.0, "highfive", "idle", false, 0.5).unwrap()),
        "highfive"
    );
    // the high five finishes before anything else takes over
    assert_eq!(
        name(&q.pick(3.5, "idle", "idle", false, 0.5).unwrap()),
        "highfive"
    );
    let mut r = Player::default();
    r.rest = true;
    assert_eq!(
        name(&r.pick(1.0, "idle", "sleep", false, 0.5).unwrap()),
        "lie"
    );
}

#[test]
fn touch_zones_follow_the_forest_fox() {
    use zenko_desktop::play::ff_zone_at;
    assert_eq!(ff_zone_at(72.0, 37.0), "boop");
    assert_eq!(ff_zone_at(90.0, 12.0), "pet");
    assert_eq!(ff_zone_at(20.0, 60.0), "tail");
    assert_eq!(ff_zone_at(85.0, 75.0), "belly");
    let cfg = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true, "foxfire": false});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    f.frame(1001.0, (0, 0), (500, 500));
    let (x, y, w, h, _) = f.ff_rect.unwrap();
    // her tails are on the left of the picture, her head top right
    assert_eq!(f.ff_zone(x + w / 6, y + h * 2 / 3), Some("tail"));
    assert_eq!(f.ff_zone(x + w * 4 / 5, y + h / 8), Some("pet"));
}
