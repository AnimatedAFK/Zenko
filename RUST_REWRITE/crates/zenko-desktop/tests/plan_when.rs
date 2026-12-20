//! (Rust) chosen dates and times for a deadline: the planner uses only those for it, and keeps them for it.
use zenko_desktop::plan::{Sess, Target, When, plan_study_slots, when_list};

const D0: i64 = 20000; // a Thursday ((20000 + 3) % 7 == 3)

fn t(id: &str, due_day: i64, mins: i64, prio: i64, when: Vec<When>) -> Target {
    Target { id: id.into(), title: id.into(), due: (due_day * 86400 + 9 * 3600) as f64, need: mins, hours: mins as f64 / 60.0, prio, when }
}

fn on(date: i64, from: f64, to: f64) -> When {
    When { date: Some(date), wd: None, from, to }
}

fn mins_of(s: &Sess) -> (i64, i64) {
    let (h, m) = s.start.split_once(':').unwrap();
    let a = h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap();
    (a, a + s.mins)
}

fn check(prio: i64) {
    let now = (D0 * 86400 + 8 * 3600) as f64;
    // general free time 19:00-21:00 every day
    let free = |_d: i64| (0..4).map(|i| 19.0 + i as f64 * 0.5).collect::<Vec<f64>>();
    let busy = |_d: i64| vec![];
    let bio = t("bio", D0 + 6, 180, prio, vec![on(D0 + 2, 16.0, 18.0), on(D0 + 4, 16.0, 17.5)]);
    let chem = t("chem", D0 + 6, 120, prio, vec![]);
    let (s, short) = plan_study_slots(&[bio, chem], &free, &busy, now, 50, 4, 45);
    let d2 = zenko_desktop::plan::iso(D0 + 2);
    let d4 = zenko_desktop::plan::iso(D0 + 4);
    for x in s.iter().filter(|x| x.id == "bio") {
        let (a, b) = mins_of(x);
        assert!(x.date == d2 && a >= 960 && b <= 1080 || x.date == d4 && a >= 960 && b <= 1050, "bio outside its times: {x:?}");
    }
    for x in s.iter().filter(|x| x.id == "chem") {
        let (a, b) = mins_of(x);
        assert!(a >= 1140 && b <= 1260, "chem took bio's chosen time: {x:?}");
    }
    let bio_got: i64 = s.iter().filter(|x| x.id == "bio").map(|x| x.mins).sum();
    assert!(bio_got >= 150, "bio should fill most of its 3.5 h of chosen time: {bio_got} ({s:?})");
    assert!(short.iter().all(|(id, _)| id == "bio"), "{short:?}");
    assert!(s.iter().any(|x| x.id == "chem"));
}

#[test]
fn chosen_dates_even_blocks() {
    check(0);
}

#[test]
fn chosen_dates_smart() {
    check(2);
}

#[test]
fn weekly_choice_and_general_overlap() {
    let now = (D0 * 86400 + 8 * 3600) as f64;
    // free 16:00-20:00 every day; maths only on Mondays 17:00-19:00
    let free = |_d: i64| (0..8).map(|i| 16.0 + i as f64 * 0.5).collect::<Vec<f64>>();
    let busy = |_d: i64| vec![];
    let maths = t("maths", D0 + 12, 150, 0, vec![When { date: None, wd: Some(0), from: 17.0, to: 19.0 }]);
    let eng = t("eng", D0 + 12, 300, 0, vec![]);
    let (s, _) = plan_study_slots(&[maths, eng], &free, &busy, now, 50, 4, 45);
    for x in s.iter().filter(|x| x.id == "maths") {
        let day = zenko_desktop::plan::parse_iso(&x.date).unwrap();
        let (a, b) = mins_of(x);
        assert_eq!((day + 3).rem_euclid(7), 0, "maths on a Monday only: {x:?}");
        assert!(a >= 1020 && b <= 1140, "{x:?}");
    }
    assert!(s.iter().filter(|x| x.id == "maths").map(|x| x.mins).sum::<i64>() >= 150);
    // English may use the free time around maths (and what maths leaves), never overlapping it
    let mut all: Vec<(String, i64, i64)> = s.iter().map(|x| { let (a, b) = mins_of(x); (x.date.clone(), a, b) }).collect();
    all.sort();
    for w in all.windows(2) {
        assert!(w[0].0 != w[1].0 || w[0].2 <= w[1].1, "overlap: {w:?}");
    }
}

#[test]
fn json_round_trip() {
    let w = on(D0 + 3, 16.5, 18.0);
    assert_eq!(When::from_json(&w.to_json()), Some(w.clone()));
    let life = serde_json::json!({"plan_when": {"x": [w.to_json(), on(D0 - 2, 9.0, 10.0).to_json(),
                                                     {"wd": 2, "from": 7.0, "to": 8.0}, {"from": 3.0, "to": 1.0, "wd": 1}]}});
    let got = when_list(&life, "x", D0);
    assert_eq!(got.len(), 2, "past dates and bad ranges are dropped: {got:?}");
}
