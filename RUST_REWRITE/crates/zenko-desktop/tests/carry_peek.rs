//! (Rust) carried by the scruff, peeking from behind a window and the fullscreen ledge.
use serde_json::json;
use zenko_desktop::peek::PeekMode;
use zenko_desktop::{Cfg, Companion};

fn fox(extra: serde_json::Value) -> Companion {
    let mut c = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "peek_windows": true, "smooth_anim": true});
    for (k, v) in extra.as_object().unwrap() {
        c[k] = v.clone();
    }
    let mut f = Companion::new(Cfg::from(c), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    f
}

fn opaque(fr: &zenko_desktop::Frame) -> usize {
    fr.px.iter().filter(|p| p[3] > 0).count()
}

#[test]
fn carried_dangles_and_swings() {
    let mut f = fox(json!({}));
    let still = f.frame(1100.0, (0, 0), (500, 500));
    f.env.dragging = true;
    f.env.held = true;
    let mut t = 1100.0;
    let mut x = 500;
    // pulled right quickly: her feet swing left (negative sway) and the picture differs from sitting
    let mut last = f.frame(t, (0, 0), (x, 500));
    for _ in 0..8 {
        t += 0.05;
        x += 30;
        last = f.frame(t, (0, 0), (x, 500));
    }
    assert!(f.held.is_some());
    assert!(f.held.unwrap()[1] < -2.0, "sway {:?}", f.held);
    assert_ne!(still.px, last.px);
    assert!(opaque(&last) > opaque(&still) / 2);
    // let go of the motion: the swing settles back toward the middle
    for _ in 0..80 {
        t += 0.05;
        f.frame(t, (0, 0), (x, 500));
    }
    assert!(f.held.unwrap()[1].abs() < 1.5, "settles {:?}", f.held);
    // put down: back to normal
    f.env.held = false;
    f.env.dragging = false;
    f.frame(t + 0.05, (0, 0), (x, 500));
    assert!(f.held.is_none());
}

#[test]
fn fullscreen_ledge_and_back() {
    let mut f = fox(json!({}));
    f.frame(1100.0, (0, 0), (300, 700));
    f.env.full = Some((0, 0, 1920, 1080));
    f.win_move = None;
    let fr = f.frame(1101.0, (0, 0), (300, 700));
    assert_eq!(f.peek.as_ref().map(|p| p.mode.clone()), Some(PeekMode::Ledge));
    let (wx, wy) = f.win_move.take().expect("moves to the ledge");
    // her picture sits in the top strip, at the right of the screen
    assert!(wy + f.fox_y <= 10 && wx + f.colw > 1920 - 110 * f.z - 20, "{wx},{wy}");
    assert!(opaque(&fr) > 500);
    assert!(!f.peek_behind());
    // still fullscreen: stays put
    f.frame(1102.0, (0, 0), (wx, wy));
    assert!(f.win_move.is_none());
    f.env.full = None;
    f.frame(1103.0, (0, 0), (wx, wy));
    assert!(f.peek.is_none());
    assert_eq!(f.win_move, Some((300, 700)), "back home");
}

#[test]
fn peeks_from_behind_a_window() {
    let mut f = fox(json!({}));
    f.env.fg = Some((400, 300, 1400, 900));
    let mut t = 1100.0;
    let mut found = None;
    let mut pos = (100, 600);
    let mut home = pos;
    for _ in 0..12000 {
        t += 0.06;
        f.win_move = None;
        f.frame(t, (0, 0), pos);
        if let Some(p) = &f.peek {
            found = Some((p.mode.clone(), f.win_move));
            home = p.home;
            break;
        }
        if let Some(m) = f.win_move {
            pos = m;
        }
    }
    let (mode, mv) = found.unwrap_or_else(|| panic!("no peek: mood {} roam {:?} next {} t {t} play {:?}", f.current_mood(t), f.life.roam.is_some(), f.next_peek, f.play.is_some()));
    assert!(f.peek_behind());
    let (wx, wy) = mv.unwrap();
    let (gx, gy) = (wx + f.colw, wy + f.fox_y);
    let z = f.z;
    match mode {
        PeekMode::Peek('T') => assert!(gy < 300 && gy + 36 * z == 300 && gx > 300 && gx < 1400),
        PeekMode::Peek('L') => assert_eq!(gx + 30 * z, 400),
        PeekMode::Peek('R') => assert_eq!(gx + 42 * z, 1400),
        m => panic!("{m:?}"),
    }
    // you switch windows: she comes back out to where she was
    f.env.fg = Some((0, 0, 800, 600));
    f.win_move = None;
    f.frame(t + 0.1, (0, 0), (wx, wy));
    assert!(f.peek.is_none());
    assert_eq!(f.win_move, Some(home));
}

#[test]
fn off_without_the_setting() {
    let mut f = Companion::new(Cfg::from(json!({})), 1.0, 1000.0);
    f.env.full = Some((0, 0, 1920, 1080));
    f.frame(1100.0, (0, 0), (300, 700));
    assert!(f.peek.is_none());
}
