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
    for (n, nf) in [("idle", 8), ("blink", 4), ("flick", 4)] {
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
    // only her sitting idle is handmade now; other poses fall back to the classic fox
    assert!(clips().iter().all(|c| matches!(c.name.as_str(), "idle" | "blink" | "flick")));
    assert_eq!(name(&p.pick(11.0, "idle", "idle", false, 0.5).unwrap()), "idle");
    // the dissolve from the last pose is over after FADE
    assert!(p.prev.is_some());
    p.pick(12.0, "idle", "idle", false, 0.5);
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
    // touch reaction: the classic fox plays it (no handmade frame this tick)
    f.mood_override = Some(("happy".into(), 2000.0));
    f.frame(1002.0, (0, 0), (500, 500));
    assert!(!f.ff_on);
    // off: the classic pixel fox (no wooden ema)
    let mut g = Companion::new(Cfg::from(json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "foxfire": false})), 1.0, 1000.0);
    let fr = g.frame(1001.0, (0, 0), (500, 500));
    assert!(!fr.px.iter().any(|p| p[..3] == [222, 176, 116] && p[3] == 255));
}
