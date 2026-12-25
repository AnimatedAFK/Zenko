//! The moving shrine (worldfx.rs): every weather, hour and size draws without trouble, the timer moon and her visits
//! follow the clock, and the masks keep things where they belong.
use zenko_desktop::world::Scene;
use zenko_desktop::worldfx::*;

fn shrine(w: usize, h: usize) -> Stage {
    Stage::new(Painted::shrine(w, h, &Scene { moon: false, ..Default::default() }))
}

fn shot(t: f64) -> Shot {
    Shot { t, hour: 22.0, weather: Weather::Clear, moon: None, moon_dim: 1.0, fox: None, fire: 0.0, umbrella: 0.0, foxfire: 0.0 }
}

fn changed(a: &[Px], b: &[Px]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

#[test]
fn every_look_at_odd_sizes() {
    for (w, h) in [(320, 240), (641, 367), (333, 700), (1100, 300)] {
        let mut st = shrine(w, h);
        for wx in [Weather::Clear, Weather::Rain, Weather::Snow, Weather::Petals, Weather::Leaves, Weather::Fireflies] {
            for (i, t) in [0.0, 1.7, 46.9, 47.3, 5000.0, 400_000.25].into_iter().enumerate() {
                let (mx, my) = moon_arc(w, h, i as f64 / 5.0);
                let bed = st.bed().0;
                st.draw(&Shot { t, hour: i as f64 * 4.7, weather: wx, moon: Some((mx, my, i as f32 * 5.9)), moon_dim: 0.7,
                                fox: Some(focus_fox(t, None, bed)), fire: 1.0, umbrella: 1.0, foxfire: 0.5 });
                assert!(st.frame.iter().all(|p| p[3] == 255));
            }
        }
        // off the picture on every side
        for (x, y) in [(-500.0, -500.0), (w as f32 + 400.0, 10.0), (3.0, h as f32 * 3.0)] {
            st.draw(&Shot { moon: Some((x, y, 14.7)), fox: Some(FoxAt { clip: "walk", t: 1.0, once: false, x, flip: true, alpha: 0.4 }),
                            ..shot(3.0) });
        }
        st.label(&Label::new("24:10 é 茶", 30.0, Face::Sans), 5.0, h as f32 - 8.0, true, [255, 255, 255], 1.0);
    }
}

#[test]
fn it_moves_and_repaints() {
    let mut st = shrine(960, 540);
    let a = st.draw(&shot(10.0)).to_vec();
    assert!(changed(&a, st.draw(&shot(10.0))) == 0, "the same moment is the same picture");
    assert!(changed(&a, st.draw(&shot(11.0))) > 5000);
    st.repaint(Painted::shrine(960, 540, &Scene { hour: 12.0, month: 7, ..Default::default() }));
    assert!(changed(&a, st.draw(&Shot { hour: 12.0, ..shot(10.0) })) > 300_000);
}

#[test]
fn moon_is_the_timer_and_stays_behind_the_mountains() {
    let (x0, y0) = moon_arc(1920, 1080, 0.0);
    let (x1, y1) = moon_arc(1920, 1080, 0.5);
    let (x2, y2) = moon_arc(1920, 1080, 1.0);
    assert!(x0 < x1 && x1 < x2 && y1 < y0 && (y0 - y2).abs() < 1.0);
    assert_eq!(moon_arc(1920, 1080, 7.0), (x2, y2));
    // a moon put behind the shrine's roof hardly changes the roof, one in open sky is bright
    let mut st = shrine(960, 540);
    let at = |open: bool, p: &Painted| (0..p.w * 300).find(|i| p.sky[*i] == if open { 255 } else { 0 } && (300..660).contains(&(i % p.w)) && i / p.w > 40).unwrap();
    for open in [true, false] {
        let i = at(open, &st.p);
        let (x, y) = ((i % 960) as f32 + 0.5, (i / 960) as f32 + 0.5);
        let was = st.p.base[i];
        st.draw(&Shot { moon: Some((x, y, 14.76)), ..shot(5.0) });
        let gain = st.frame[i][1] as i32 - was[1] as i32;
        assert_eq!(gain > 90, open, "gain {gain}");
    }
}

#[test]
fn masks_and_ground() {
    let p = Painted::shrine(1920, 1080, &Scene::default());
    let (w0, w1) = p.water.unwrap();
    assert!(w0 > 540 && w1 <= 1080);
    assert!(p.wet[..w0 as usize * 1920].iter().all(|v| *v == 0));
    assert!(p.wet.iter().filter(|v| **v > 200).count() > 200_000);
    assert!(p.sky[960] > 200 && p.sky[1070 * 1920 + 960] == 0);
    assert!(p.lights.len() >= 3 && p.ground.1 - p.ground.0 > 400.0);
}

#[test]
fn her_evening_and_her_visits() {
    assert_eq!(focus_fox(1.0, None, 5.0).clip, "idle");
    assert_eq!(focus_fox(3.5, None, 5.0).clip, "liedown");
    assert_eq!(focus_fox(60.0, None, 5.0).clip, "sleep");
    assert_eq!(focus_fox(60.0, Some(0.5), 5.0).clip, "wake");
    assert_eq!(focus_fox(60.0, Some(9.0), 5.0).clip, "happy");
    let g = (1000.0, 1700.0, 890.0);
    for (left, nap) in [(false, false), (true, false), (false, true), (true, true)] {
        let v = Visit { left, nap, rest: 20.0 };
        let (mut t, mut last, mut seen) = (0.0, None::<FoxAt>, vec![]);
        while let Some((f, ff, up)) = v.at(t, g, 1320.0, 2) {
            assert!(f.x >= g.0 && f.x <= g.1 && (0.0..=1.0).contains(&f.alpha) && (0.0..=1.0).contains(&ff) && (0.0..=1.0).contains(&up));
            if let Some(l) = &last {
                assert!((l.x - f.x).abs() < 5.0, "she never jumps");
            }
            if seen.last() != Some(&f.clip) {
                seen.push(f.clip);
            }
            last = Some(f);
            t += 1.0 / 24.0;
            assert!(t < 120.0);
        }
        let mid: &[&str] = if nap { &["liedown", "sleep", "wake"] } else { &["idle"] };
        assert_eq!(seen, [&["stand", "walk"], mid, &["walk", "stand"]].concat());
        assert!(last.unwrap().alpha < 0.1);
    }
}

#[test]
fn weather_words_and_timer_text() {
    assert_eq!(sky_of(Some(63), "winter"), ("rain", "rain"));
    assert_eq!(sky_of(Some(95), "summer"), ("rain", "storm"));
    assert_eq!(sky_of(Some(0), "winter"), ("", ""), "a clear winter day has no snowfall");
    assert_eq!(sky_of(None, "winter").0, "snow");
    assert_eq!(sky_of(Some(3), "spring"), ("petals", "cloud"));
    assert_eq!(Weather::of("fireflies", 12.0), Weather::Clear);
    assert_eq!(Weather::of("fireflies", 22.0), Weather::Fireflies);
    let mut t = Timer { elapsed: 50.2, planned: 1500.0, task: "Chemistry".into(), ..Default::default() };
    assert_eq!((t.left().as_str(), t.note().as_str()), ("24:10", "Chemistry"));
    t.planned = 3914.0;
    t.elapsed = 0.0;
    t.paused = true;
    assert_eq!((t.left().as_str(), t.note().as_str()), ("1:05:14", "Paused"));
    assert_eq!(Timer::default().share(), 0.0);
    assert!(night(12.0) == 0.0 && night(0.0) == 1.0 && night(6.0) == 0.5);
}
