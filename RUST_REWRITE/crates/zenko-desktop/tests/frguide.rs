//! The French book's guide: every page's text is well formed, every page draws at every width (also covered, for
//! Test me) inside its canvas, search, flashcards and the verb explorer answer, and the book's tab works by clicks.
use serde_json::json;
use std::collections::HashSet;
use zenko_desktop::bookpage::{Act, BookPage};
use zenko_desktop::frguide::{self, Drawn, Hit, KINDS, Look, State};
use zenko_desktop::tkcanvas::Canvas;
use zenko_desktop::ui::{Font, Fonts, Kind, Ui};
use zenko_sound::mt::PyRandom;

/// letters about as wide as the app's own font
struct Even;
impl Fonts for Even {
    fn width(&self, f: &Font, s: &str) -> i32 {
        (s.chars().count() as f64 * f.size as f64 * if f.bold { 0.78 } else { 0.7 }) as i32
    }
    fn metrics(&self, f: &Font) -> (i32, i32) {
        (f.size * 13 / 10, f.size / 2)
    }
}

fn shrine() -> zenko_desktop::theme::Theme {
    zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(json!({"theme": "snow", "shrine_look": true})))
}

fn draw(id: &str, st: &State, w: i32) -> (Canvas, Drawn) {
    let th = shrine();
    let look = Look { th: &th, ui: "Jost", serif: "Georgia", jp: "Zen Old Mincho", zk_f: 1.0 };
    let mut c = Canvas::default();
    let d = frguide::draw(&mut c, &Even, &look, "#111425", id, st, w);
    (c, d)
}

#[test]
fn the_text_is_well_formed() {
    let ps = frguide::pages();
    assert!(ps.len() >= 60, "{} pages", ps.len());
    let ids: HashSet<_> = ps.iter().map(|p| &p.id).collect();
    assert_eq!(ids.len(), ps.len(), "page ids repeat");
    for p in ps {
        for (what, t) in [("kanji", &p.kanji), ("title", &p.title), ("group", &p.group), ("sub", &p.sub)] {
            assert!(!t.is_empty(), "{}: no {what}", p.id);
        }
        assert!(!p.blocks.is_empty(), "{}: empty", p.id);
        for b in &p.blocks {
            assert!(KINDS.contains(&b.kind.as_str()), "{}: @{}", p.id, b.kind);
            for t in std::iter::once(&b.arg).chain(&b.rows) {
                // every {x:word} closes, isn't nested and has a known colour
                let mut open = false;
                let cs: Vec<char> = t.chars().collect();
                for (i, c) in cs.iter().enumerate() {
                    match c {
                        '{' => {
                            assert!(!open && cs.get(i + 2) == Some(&':') && "mflsvaenopktwg".contains(cs[i + 1]), "{}: {t}", p.id);
                            open = true;
                        }
                        '}' => {
                            assert!(open, "{}: {t}", p.id);
                            open = false;
                        }
                        _ => {}
                    }
                }
                assert!(!open, "{}: {t}", p.id);
                assert!(!frguide::plain(t).contains(['{', '}']), "{}: {t}", p.id);
            }
        }
    }
}

#[test]
fn every_page_draws_inside_its_canvas() {
    let mut out = vec![];
    for p in frguide::pages() {
        for w in [330, 490, 700, 1200] {
            for test in [false, true] {
                let (c, d) = draw(&p.id, &State { test, ..Default::default() }, w);
                assert!(d.h > 150 && !c.items.is_empty(), "{} {w}", p.id);
                for it in &c.items {
                    for q in it.coords.chunks(2) {
                        if q[0] < -1.0 || q[0] > w as f64 + 1.0 || q[1] < -1.0 || q[1] > d.h as f64 + 1.0 {
                            out.push(format!("{} at {w} test {test}: {:?} {:?} ({}) of {}", p.id, it.coords, it.text, it.fill, d.h));
                        }
                    }
                }
                let covers = d.hits.iter().filter(|h| matches!(h.1, Hit::Reveal(_))).count();
                assert!(test || covers == 0, "{}: covered outside Test me", p.id);
                // links lead somewhere
                for h in &d.hits {
                    if let Hit::Go(id) = &h.1 {
                        assert_eq!(&frguide::page(id).id, id, "{}: a dead link", p.id);
                    }
                }
            }
        }
    }
    assert!(out.is_empty(), "{} items outside:\n{}", out.len(), out.join("\n"));
}

#[test]
fn a_covered_answer_opens() {
    let mut st = State { test: true, ..Default::default() };
    let n = |st: &State| draw("house", st, 700).1.hits.iter().filter(|h| matches!(h.1, Hit::Reveal(_))).count();
    let all = n(&st);
    assert!(all > 5);
    let Some(Hit::Reveal(k)) = draw("house", &st, 700).1.hits.iter().map(|h| h.1.clone()).find(|h| matches!(h, Hit::Reveal(_))) else { panic!() };
    st.shown.insert(k);
    assert_eq!(n(&st), all - 1);
}

#[test]
fn search_cards_and_steps() {
    let ids = |q: &str| frguide::search(q).into_iter().map(|h| h.0.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids("negative").first(), Some(&"negative"));
    assert_eq!(ids("ete"), ids("\u{c9}T\u{c9}"));
    assert!(!ids("ete").is_empty() && ids("zzzz").is_empty() && ids("  ").is_empty());
    // the line shown has none of the text format's marks
    for (p, l) in ["ete", "acheter", "fete", "aller", "oral"].iter().flat_map(|q| frguide::search(q)) {
        assert!(!l.contains(['{', '}', '|']) && !l.starts_with('!'), "{}: {l}", p.id);
    }
    for p in frguide::pages().iter().filter(|p| p.id.starts_with("t_")) {
        let c = frguide::cards(p);
        assert!(c.len() >= 10, "{}: {} cards", p.id, c.len());
        assert!(c.iter().all(|(q, a)| q.len() > 12 && !a.is_empty() && !q.contains('{') && !a.contains('{')), "{}", p.id);
    }
    let ps = frguide::pages();
    let (first, last) = (&ps[0].id, &ps[ps.len() - 1].id);
    assert_eq!(frguide::step(first, 1), ps[1].id);
    assert_eq!(frguide::step(first, -1), last);
    assert_eq!(frguide::step(last, 1), first);
}

#[test]
fn the_verb_explorer_knows_its_verbs() {
    let show = |v: &str, k: usize| frguide::tenses(v)[k][2].replace('+', " ").replace('-', "");
    assert_eq!(show("aller", 0), "vais,vas,va,allons,allez,vont");
    assert_eq!(show("finir", 0), "finis,finis,finit,finissons,finissez,finissent");
    assert_eq!(show("manger", 2), "mangeais,mangeais,mangeait,mangions,mangiez,mangeaient");
    assert_eq!(show("commencer", 2), "commen\u{e7}ais,commen\u{e7}ais,commen\u{e7}ait,commencions,commenciez,commen\u{e7}aient");
    assert_eq!(show("avoir", 1), "ai eu,as eu,a eu,avons eu,avez eu,ont eu");
    assert!(show("aller", 1).starts_with("suis all\u{e9}(e),"));
    assert_eq!(show("faire", 4), "ferai,feras,fera,ferons,ferez,feront");
    assert_eq!(show("venir", 5), "viendrais,viendrais,viendrait,viendrions,viendriez,viendraient");
    // every verb the explorer offers has its six tenses of six forms
    let mut n = 0;
    for h in draw("explorer", &State::default(), 700).1.hits {
        if let Hit::Verb(v) = h.1 {
            let t = frguide::tenses(&v);
            assert!(t.len() == 6 && t.iter().all(|r| r[2].split(',').filter(|f| !f.is_empty()).count() == 6), "{v}: {t:?}");
            n += 1;
        }
    }
    assert!(n > 20, "{n} verbs");
}

#[test]
fn the_tab_in_the_book() {
    let dir = std::env::temp_dir().join(format!("zk_frg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("FoxBuddy")).unwrap();
    unsafe { std::env::set_var("APPDATA", &dir) };
    let now = 1_798_000_000.0;
    let mut fox = zenko_desktop::Companion::new(zenko_desktop::Cfg::from(json!({})), 1.0, now);
    let mut book = |th: &zenko_desktop::theme::Theme, key: &str| {
        let mut d = fox.book_data(key);
        (d.jp, d.serif, d.jpg, d.now) = ("Yu Mincho".into(), "Georgia".into(), "Yu Gothic".into(), now);
        let mut ui = Ui::new(&th.paper);
        let mut p = BookPage::build(&mut ui, 0, th, "Jost", 38, d, PyRandom::new(1));
        p.fit(&mut ui, &Even, 0, 1.0, 1000, 700);
        (ui, p)
    };
    // zenko.py's look has no guide, and no other book has one
    let plain = zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(json!({"theme": "snow"})));
    assert!(book(&plain, "french").1.guide.is_none());
    assert!(book(&shrine(), "bio").1.guide.is_none());

    let (mut ui, mut p) = book(&shrine(), "french");
    let page = |p: &BookPage| p.guide.as_ref().unwrap().page.clone();
    assert_eq!(page(&p), "start");
    p.command(&mut ui, "bk:frg:step:1");
    assert_eq!(page(&p), frguide::pages()[1].id);
    let acts = p.command(&mut ui, "bk:frg:page:house");
    assert_eq!(page(&p), "house");
    assert!(acts.iter().any(|a| matches!(a, Act::Save)), "the page isn't remembered");
    assert_eq!(p.life["book_state"]["french"]["page"], "house");
    // Test me, then a click on the first covered answer the window shows
    p.command(&mut ui, "bk:frg:page:falsefriends");
    p.command(&mut ui, "bk:frg:test");
    p.fit(&mut ui, &Even, 0, 1.0, 1000, 700);
    let (ax, ay) = ui.abs(p.guide.as_ref().unwrap().cv);
    let r = p.guide.as_ref().unwrap().drawn.hits.iter().find(|h| matches!(h.1, Hit::Reveal(_))).unwrap().0;
    assert!(p.guide_click(&mut ui, ax + r[0] as i32 + 3, ay + r[1] as i32 + 3).is_some());
    assert_eq!(p.guide.as_ref().unwrap().st.shown.len(), 1);
    // the search box
    let find = p.guide.as_ref().unwrap().find;
    let Kind::Entry { e, .. } = &mut ui.ws[find].kind else { panic!() };
    e.text = "conditional".encode_utf16().collect();
    assert!(p.key_return(&mut ui, find).is_some());
    p.fit(&mut ui, &Even, 0, 1.0, 1000, 700);
    let g = p.guide.as_ref().unwrap();
    assert_eq!(g.st.query, "conditional");
    let (r, to) = g.drawn.hits.iter().find_map(|h| if let Hit::Go(id) = &h.1 { Some((h.0, id.clone())) } else { None }).unwrap();
    let (ax, ay) = ui.abs(g.cv);
    p.guide_click(&mut ui, ax + r[0] as i32 + 3, ay + r[1] as i32 + 3).unwrap();
    assert_eq!(page(&p), to);
    assert!(p.guide.as_ref().unwrap().st.query.is_empty());
    // cards are asked for, and the other tab brings the tutor back
    assert!(p.command(&mut ui, "bk:frg:cards").iter().any(|a| matches!(a, Act::Run(c) if c.starts_with("frg_cards\t"))));
    assert!(p.command(&mut ui, "bk:frg:tab:tutor").iter().any(|a| matches!(a, Act::Render)));
    assert_eq!(p.life["book_state"]["french"]["tab"], "tutor");
    let _ = std::fs::remove_dir_all(&dir);
}
