//! The painted world behind the hub's tabs (world.rs, stage.rs, ui.rs scenery) and the opening scene (opening.rs).

use serde_json::json;
use zenko_desktop::opening::{FADE, LEN, Opening};
use zenko_desktop::stage::{self, Stage, glide_at, over, scene_now};
use zenko_desktop::theme::{Theme, theme};
use zenko_desktop::world::{PLACES, Scene, festive_of};
use zenko_desktop::{Cfg, ui};

const HOURS: [u32; 8] = [0, 5, 6, 9, 13, 17, 19, 21];

/// every letter 7 px wide, every line 14 high
struct NoFont;
impl ui::Fonts for NoFont {
    fn width(&self, _: &ui::Font, s: &str) -> i32 {
        s.chars().count() as i32 * 7
    }
    fn metrics(&self, _: &ui::Font) -> (i32, i32) {
        (10, 4)
    }
}

fn look(name: &str) -> Theme {
    theme(&Cfg::from(json!({"theme": name, "shrine_look": true, "painted_world": true})))
}

fn rgb(h: &str) -> [u8; 3] {
    zenko_art::palette::hex_rgb(h)
}

fn lum(c: [u8; 3]) -> f64 {
    let f = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn scene(t: &Theme, hour: u32, month: u32, fest: u8) -> Scene {
    scene_now(hour, 0, month, true, true, None, fest, &t.night)
}

/// text lying straight on the scenery (the heading's words on the left, and anything under the heading) can be read:
/// at 99 of 100 spots the ink has a contrast of 4.5 or more, the quiet grey 3
fn readable(name: &str, hours: &[u32]) {
    let t = look(name);
    let (w, h, head) = (980usize, 700usize, 150.0);
    let (ink, grey) = (lum(rgb(&t.ink)), lum(rgb(&t.grey)));
    let mut bad = vec![];
    for &hour in hours {
        let mut st = Stage::new(w, h, head, scene(&t, hour, if hour % 2 == 0 { 4 } else { 11 }, (hour % 5) as u8), rgb(&t.paper), false);
        for (place, _) in PLACES {
            let s = st.still(place, (0.0, 0.0));
            for (part, x1, y0, y1) in [("heading", w * 45 / 100, 20, head as usize - 14), ("page", w, head as usize + 16, h)] {
                let mut l: Vec<f64> = vec![];
                for y in (y0..y1).step_by(5) {
                    for x in (24..x1).step_by(7) {
                        let i = (y * w + x) * 4;
                        l.push(lum([s.px[i], s.px[i + 1], s.px[i + 2]]));
                    }
                }
                for (what, c, need) in [("ink", ink, 4.5), ("grey", grey, 3.0)] {
                    let mut k: Vec<f64> = l.iter().map(|b| contrast(c, *b)).collect();
                    k.sort_by(f64::total_cmp);
                    let low = k[k.len() / 100];
                    if low < need {
                        bad.push(format!("{name} {place} {hour}h {part}: {what} {low:.2}"));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} hard to read:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn text_reads_at_every_hour() {
    readable("snow", &HOURS);
}

#[test]
fn text_reads_in_every_theme() {
    for n in ["classic", "ember", "fennec", "midnight", "sakura", "mint", "silver"] {
        readable(n, &[13, 22]);
    }
}

#[test]
fn every_tab_has_its_own_place() {
    let t = look("snow");
    let mut st = Stage::new(600, 500, 110.0, scene(&t, 21, 12, 0), rgb(&t.paper), false);
    let all: Vec<_> = PLACES.iter().map(|p| st.still(p.0, (0.0, 0.0))).collect();
    for i in 0..all.len() {
        assert!(all[i].px.chunks_exact(4).all(|p| p[3] == 255 || p[3] == 0), "{}", PLACES[i].0);
        for j in 0..i {
            let d = all[i].px.chunks_exact(4).zip(all[j].px.chunks_exact(4)).filter(|(a, b)| a != b).count();
            assert!(d > 600 * 500 / 20, "{} and {} look the same", PLACES[i].0, PLACES[j].0);
        }
    }
}

#[test]
fn festive_grows_with_the_exams() {
    assert_eq!([festive_of(0, 9), festive_of(1, 9), festive_of(4, 9), festive_of(8, 9), festive_of(9, 9), festive_of(0, 0)], [0, 1, 2, 3, 4, 0]);
    let mut last = 0;
    for d in 0..=14 {
        assert!(festive_of(d, 14) >= last);
        last = festive_of(d, 14);
    }
    let day = 86400.0;
    let ex = |d: &str, k: &str| json!({"title": "x", "kind": k, "date": d, "time": "09:00"});
    let all = [ex("2027-05-03", "Exam"), ex("2027-05-05", "Exam"), ex("2027-05-03", "Homework")];
    let nine = zenko_desktop::plan::deadline_due(&all[0]).unwrap();
    // not while the paper is being written, only after it
    assert_eq!(stage::exams(&all, nine + 2.0 * 3600.0), (0, 2));
    assert_eq!(stage::exams(&all, nine + 3.0 * 3600.0), (1, 2));
    assert_eq!(stage::exams(&all, nine + 3.0 * day), (2, 2));
    // each step changes the picture
    let t = look("snow");
    let px: Vec<_> = (0..=4).map(|f| Stage::new(700, 560, 120.0, scene(&t, 21, 12, f), rgb(&t.paper), false).still("home", (0.0, 0.0))).collect();
    for i in 1..5 {
        assert!(px[i].px != px[i - 1].px, "step {i} looks like the one before");
    }
}

#[test]
fn a_glide_starts_and_ends_at_rest() {
    let t = look("snow");
    let (w, h) = (700usize, 560usize);
    let mut st = Stage::new(w, h, 120.0, scene(&t, 18, 11, 1), rgb(&t.paper), true);
    let near = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    for (a, b) in [("home", "timetable"), ("map", "chat")] {
        let (sa, sb) = (st.still(a, (3.0, 1.0)), st.still(b, (3.0, 1.0)));
        let mut buf = vec![0u8; w * h * 4];
        st.frame(b, Some((a, 1.0, 1.0)), (3.0, 1.0), &mut buf, w * 4);
        assert!(near(&buf, &sb.px) <= 2, "{a} to {b} ends beside the still picture");
        // (at the start only the sky, which stands still, may already be the new place's)
        st.frame(b, Some((a, 1.0, 0.0)), (3.0, 1.0), &mut buf, w * 4);
        let off = buf.chunks_exact(4).zip(sa.px.chunks_exact(4)).filter(|(a, b)| near(a, b) > 3).count();
        assert!(off < w * h / 12, "{a} to {b} starts with a jump: {off}");
    }
    let (e, old, new, dy) = glide_at(0.0);
    assert_eq!((e, old, new, dy), (0.0, 255, 0, 14));
    let (e, old, new, dy) = glide_at(1.0);
    assert_eq!((e, old, new, dy), (1.0, 0, 255, 0));
}

#[test]
fn the_page_lies_over_moving_scenery_unchanged() {
    let t = look("snow");
    let (w, h) = (500usize, 420usize);
    let mut st = Stage::new(w, h, 100.0, scene(&t, 21, 12, 0), rgb(&t.paper), true);
    let rest = st.still("notes", (0.0, 0.0));
    let mut page = rest.px.clone();
    for y in 150..300 {
        for x in 60..400 {
            page[(y * w + x) * 4..][..3].copy_from_slice(&[1, 254, 3]);
        }
    }
    // at rest it gives the page itself; with the camera moved the card stays and the scenery moves
    let mut buf = rest.px.clone();
    over(&mut buf, w * 4, &page, w * 4, &rest, 255, 0);
    assert!(buf.chunks_exact(4).zip(page.chunks_exact(4)).all(|(a, b)| a[..3] == b[..3]));
    st.frame("notes", None, (18.0, 7.0), &mut buf, w * 4);
    let moved = buf.clone();
    over(&mut buf, w * 4, &page, w * 4, &rest, 255, 0);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let want: &[u8] = if (150..300).contains(&y) && (60..400).contains(&x) { &[1, 254, 3] } else { &moved[i..i + 3] };
            assert_eq!(&buf[i..i + 3], want);
        }
    }
    // the picture stretched while the window is resized fits the new size
    let s = rest.stretch(733, 391);
    assert_eq!((s.w, s.h, s.px.len()), (733, 391, 733 * 391 * 4));
}

#[test]
fn a_place_painted_ahead_is_the_same_picture() {
    let t = look("snow");
    let mk = || Stage::new(500, 420, 100.0, scene(&t, 9, 4, 0), rgb(&t.paper), true);
    let (mut a, mut b) = (mk(), mk());
    a.ahead("garden");
    assert!(a.still("garden", (0.0, 0.0)).px == b.still("garden", (0.0, 0.0)).px);
    // set() with nothing changed keeps it all; another hour paints again
    assert!(!a.set(500, 420, 100.0, &scene(&t, 9, 4, 0), rgb(&t.paper)));
    assert!(a.set(500, 420, 100.0, &scene(&t, 10, 4, 0), rgb(&t.paper)));
}

#[test]
fn it_fits_every_window_up_to_full_screen() {
    let t = look("snow");
    for (w, h) in [(1usize, 1usize), (40, 30), (860, 640), (1660, 1000), (2300, 1390), (3560, 2100)] {
        let mut st = Stage::new(w, h, stage::heading_h(1.3), scene(&t, 21, 12, 4), rgb(&t.paper), true);
        let s = st.still("home", (stage::SWAY.0, -stage::SWAY.1));
        assert_eq!(s.px.len(), w * h * 4);
        if w < 800 {
            continue;
        }
        // no uncovered edge: the outermost pixels are painted even with the camera pushed to its limit
        for cam in [(stage::SWAY.0, stage::SWAY.1), (-stage::SWAY.0, -stage::SWAY.1)] {
            let s = st.still("home", cam);
            for (x, y) in [(0, h - 1), (w - 1, h - 1), (0, h / 2), (w - 1, h / 2), (w / 2, h - 1), (0, 0), (w - 1, 0)] {
                let i = (y * w + x) * 4;
                assert!(s.px[i..i + 3] != [0, 0, 0], "{w}x{h}: ({x}, {y}) is empty");
            }
        }
    }
}

#[test]
fn only_plain_backgrounds_let_the_world_through() {
    let t = look("snow");
    let mut st = Stage::new(400, 300, 80.0, scene(&t, 21, 12, 0), rgb(&t.paper), false);
    let img = st.still("home", (0.0, 0.0));
    let mut u = ui::Ui::new(&t.night);
    let root = u.frame(0, &t.paper);
    let plain = u.frame(root, &t.paper);
    let solid = u.frame(root, &t.card);
    let inner = u.frame(solid, &t.card);
    for (i, (x, y, w, h)) in [(0, (0, 0, 400, 300)), (root, (0, 0, 400, 300)), (plain, (0, 0, 400, 100)), (solid, (0, 100, 400, 100)), (inner, (10, 10, 50, 50))] {
        let k = &mut u.ws[i];
        (k.x, k.y, k.w, k.h, k.mapped) = (x, y, w, h, true);
    }
    let rects = |u: &ui::Ui| u.draw(&NoFont, &t, 0.0).iter().filter(|d| matches!(d, ui::Draw::Rect { .. })).count();
    let before = rects(&u);
    u.scenery = Some(ui::Scenery { root, img, clear: [t.paper.clone(), t.banner.clone()] });
    let d = u.draw(&NoFont, &t, 0.0);
    assert_eq!(d.iter().filter(|d| matches!(d, ui::Draw::Scene { .. })).count(), 1);
    // the plain frame's background is gone, the card and what it holds keep theirs
    assert_eq!(rects(&u), before - 1);
}

#[test]
fn the_opening_scene_runs_and_lands_on_the_page() {
    let t = look("snow");
    for (w, h) in [(900usize, 640usize), (1920, 1040)] {
        let mut o = Opening::new(w, h, &scene(&t, 21, 12, 0), true);
        let page: Vec<u8> = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let mut buf = vec![0u8; w * h * 4];
        assert!(o.frame(0.0, &mut buf, w * 4, (&page, w * 4)));
        let mist = buf.clone();
        assert!(o.frame(1.4, &mut buf, w * 4, (&page, w * 4)));
        assert!(buf != mist);
        let gate = buf.clone();
        assert!(o.frame(3.0, &mut buf, w * 4, (&page, w * 4)));
        assert!(buf != gate);
        // the name is there: many bright strokes across the middle
        let mid = &buf[h * 36 / 100 * w * 4..h * 54 / 100 * w * 4];
        assert!(mid.chunks_exact(4).filter(|p| p[1] > 235 && p[2] > 240).count() > w * h / 200);
        assert!(FADE < LEN);
        assert!(o.frame(LEN - 0.001, &mut buf, w * 4, (&page, w * 4)));
        let off = buf.chunks_exact(4).zip(page.chunks_exact(4)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap()).max().unwrap();
        assert!(off <= 2, "it ends beside the page by {off}");
        assert!(!o.frame(LEN, &mut buf, w * 4, (&page, w * 4)));
    }
}

#[test]
fn it_is_off_unless_asked_for() {
    // the lib's plain config (what every golden uses) knows nothing of it; the app's own turns it on
    assert!(!theme(&Cfg::from(json!({"shrine_look": true}))).world);
    assert!(!theme(&Cfg::from(json!({"painted_world": true}))).world, "it belongs to the shrine look");
    assert!(look("snow").world);
}

/// the Timetable's day sits in the middle, its cards take the room there is, and the header's buttons stay on one row
#[test]
fn the_timetable_fills_a_big_window() {
    use zenko_desktop::ttpage::{TtData, TtPage};
    let t = look("snow");
    let tt: Vec<_> = (0..12).map(|i| json!({"id": i, "start": format!("{:02}:00", 8 + i), "mins": 45, "task": "Biology", "date": "2026-12-22", "done": []})).collect();
    let d = TtData { today: zenko_desktop::plan::parse_iso("2026-12-22").unwrap(), tt, ..Default::default() };
    let f = zenko_desktop::pagekit::Faces::of("Arial", &t);
    let mut u = ui::Ui::new(&t.night);
    let pg = u.frame(0, &t.paper);
    u.pack(pg, ui::Pack::default().fill(ui::Fill::Both).expand());
    let icon = std::rc::Rc::new(zenko_desktop::tkcanvas::Photo { w: 80, h: 80, px: vec![[0; 4]; 6400] });
    let mut p = TtPage::build(&mut u, pg, &t, &f, icon, &d);
    let mut last = 0;
    for (w, h) in [(900, 640), (1650, 950), (2290, 1350), (900, 640)] {
        u.layout_at(&NoFont, w, h);
        p.fit(&mut u, &NoFont, 1.0, w, h);
        let (cv, bx) = (&u.ws[p.sc.cv], u.abs(p.sc.cv).0);
        assert!((bx - (w - cv.w) / 2).abs() <= 14, "{w}: the day starts at {bx}, {} wide", cv.w);
        if w > 900 {
            assert!(cv.h > last + 100, "{w}x{h}: {} high after {last}", cv.h);
        }
        last = cv.h;
        // nothing hangs out of the window: the foot is whole
        let foot = u.ws[p.msg].parent.unwrap();
        assert!(u.abs(foot).1 + u.ws[foot].h <= h && u.ws[foot].h >= u.ws[foot].rh);
        let ys: Vec<i32> = (0..u.ws.len()).filter(|&i| matches!(&u.ws[i].kind, ui::Kind::Button { cmd, .. } if cmd.starts_with("tt_nav")))
            .map(|i| u.abs(i).1).collect();
        assert_eq!(ys.len(), 3);
        assert!(ys.iter().all(|y| *y == ys[0]), "the buttons are on two rows: {ys:?}");
    }
}
