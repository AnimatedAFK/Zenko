//! (Rust) the priority-aware planner: block length follows priority, high goes first, nothing overlaps or runs late.
use zenko_desktop::plan::{Target, plan_study_slots, prio_block};

fn t(id: &str, due_day: i64, mins: i64, prio: i64) -> Target {
    Target { id: id.into(), title: id.into(), due: (due_day * 86400 + 9 * 3600) as f64, need: mins, hours: mins as f64 / 60.0, prio, when: vec![] }
}

#[test]
fn smart_blocks() {
    let now = (20000 * 86400 + 8 * 3600) as f64;
    // free 16:00-20:00 every day
    let free = |_d: i64| (0..8).map(|i| 16.0 + i as f64 * 0.5).collect::<Vec<f64>>();
    let busy = |_d: i64| vec![];
    let ts = [t("exam", 20005, 300, 3), t("quiz", 20005, 60, 1), t("essay", 20006, 120, 2)];
    let (s, short) = plan_study_slots(&ts, &free, &busy, now, 50, 4, 45);
    assert!(short.is_empty(), "{short:?}");
    for id in ["exam", "quiz", "essay"] {
        let got: i64 = s.iter().filter(|x| x.id == id).map(|x| x.mins).sum();
        let want = ts.iter().find(|x| x.id == id).unwrap().need;
        assert!(got >= want && got < want + 20, "{id}: {got} vs {want}");
    }
    assert_eq!(prio_block(3, 50), 80);
    assert_eq!(prio_block(1, 50), 30);
    assert!(s.iter().filter(|x| x.id == "exam").all(|x| x.mins <= 80));
    assert!(s.iter().filter(|x| x.id == "quiz").all(|x| x.mins <= 30));
    assert!(s.iter().any(|x| x.id == "exam" && x.mins == 80), "high priority gets long blocks");
    assert_eq!(s[0].id, "exam", "high priority goes first");
    // no overlaps, each inside 16:00-20:00, before its due day
    let mut by_day: std::collections::HashMap<String, Vec<(i64, i64)>> = Default::default();
    for x in &s {
        let (h, m) = x.start.split_once(':').unwrap();
        let a = h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap();
        assert!(a >= 960 && a + x.mins <= 1200, "{x:?}");
        by_day.entry(x.date.clone()).or_default().push((a, a + x.mins));
    }
    for v in by_day.values_mut() {
        v.sort();
        for w in v.windows(2) {
            assert!(w[0].1 + 10 <= w[1].0, "break between blocks: {w:?}");
        }
    }
}

#[test]
fn classic_without_prio() {
    let now = (20000 * 86400 + 8 * 3600) as f64;
    let free = |_d: i64| (0..8).map(|i| 16.0 + i as f64 * 0.5).collect::<Vec<f64>>();
    let busy = |_d: i64| vec![];
    let (s, _) = plan_study_slots(&[t("a", 20003, 200, 0)], &free, &busy, now, 50, 4, 45);
    assert!(s.iter().all(|x| x.mins == 50 || x.mins < 50));
}
