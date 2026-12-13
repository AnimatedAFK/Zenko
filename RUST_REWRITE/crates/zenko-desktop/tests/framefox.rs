//! (Rust, cfg frame_fox) the sprite-sheet fox: packed clips load, states map to the right clips,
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
    for n in ["front", "idle", "walk", "run", "groom", "shy", "happy", "liedown", "sleep", "wake"] {
        let k = c.iter().find(|x| x.name == n).unwrap_or_else(|| panic!("missing {n}"));
        assert_eq!(k.frames.len(), 8, "{n}");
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
    assert_eq!(name(&a), "front");
    let w = p.pick(10.1, "qwalkL3", "idle", false, 0.5).unwrap();
    assert_eq!((name(&w), w.1, w.2), ("walk", 3, true));
    let w = p.pick(10.2, "qwalkR5", "idle", false, 0.5).unwrap();
    assert_eq!((name(&w), w.1, w.2), ("walk", 5, false));
    assert_eq!(name(&p.pick(10.3, "lick", "idle", false, 0.5).unwrap()), "groom");
    assert_eq!(name(&p.pick(10.4, "idle", "happy", false, 0.5).unwrap()), "happy");
    // curling up: lie down plays through once, then the sleep loop; waking plays before sitting again
    assert_eq!(name(&p.pick(20.0, "curl", "sleep", true, 0.5).unwrap()), "liedown");
    assert_eq!(name(&p.pick(20.5, "curl", "sleep", true, 0.5).unwrap()), "liedown");
    assert_eq!(name(&p.pick(22.0, "curl", "sleep", true, 0.5).unwrap()), "sleep");
    assert_eq!(name(&p.pick(30.0, "idle", "idle", false, 0.5).unwrap()), "wake");
    assert_eq!(name(&p.pick(30.5, "idle", "idle", false, 0.5).unwrap()), "wake");
    assert_eq!(name(&p.pick(32.0, "idle", "idle", false, 0.5).unwrap()), "front");
    // the dissolve from the last pose is over after FADE
    assert!(p.prev.is_some());
    p.pick(32.5, "idle", "idle", false, 0.5);
    assert!(p.prev.is_none());
}

#[test]
fn desktop_frame_draws_sheet_fox() {
    let cfg = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true, "foxfire": false});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    let fr = f.frame(1001.0, (0, 0), (500, 500));
    let soft = fr.px.iter().filter(|p| p[3] > 0 && p[3] < 255).count();
    let solid = fr.px.iter().filter(|p| p[3] == 255).count();
    assert!(solid > 8000, "solid {solid}");
    assert!(soft > 100, "soft edges {soft}");
    // the ema's wood is there while she sits facing you
    assert!(fr.px.iter().any(|p| p[..3] == [222, 176, 116] && p[3] == 255));
    // off: the classic pixel fox (no soft pixels)
    let mut g = Companion::new(Cfg::from(json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "foxfire": false})), 1.0, 1000.0);
    let fr = g.frame(1001.0, (0, 0), (500, 500));
    assert_eq!(fr.px.iter().filter(|p| p[3] > 0 && p[3] < 255).count(), 0);
}
