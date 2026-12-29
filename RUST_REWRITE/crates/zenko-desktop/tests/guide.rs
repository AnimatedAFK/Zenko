//! The study guides: every page of every book is well formed, ends with questions and draws at every width and letter
//! size (also covered, for Test me) inside its canvas; search, flashcards, links and the verb explorer answer; the
//! guide's tab works by clicks in every book, and so does the Bible window with its three views.
use serde_json::json;
use std::collections::HashSet;
use zenko_desktop::bookpage::{Act, BookPage};
use zenko_desktop::guide::{self, Drawn, Hit, KINDS, Look, State};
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

fn draw(book: &str, id: &str, st: &State, w: i32) -> (Canvas, Drawn) {
    let th = shrine();
    let look = Look { th: &th, ui: "Jost", serif: "Georgia", jp: "Zen Old Mincho", zk_f: 1.0 };
    let mut c = Canvas::default();
    let d = guide::draw(&mut c, &Even, &look, "#111425", book, id, st, w);
    (c, d)
}

#[test]
fn the_text_is_well_formed() {
    let ps = guide::pages();
    let ids: HashSet<_> = ps.iter().map(|p| (p.book, &p.id)).collect();
    assert_eq!(ids.len(), ps.len(), "page ids repeat");
    for (book, least) in [("french", 60), ("bio", 40), ("chem", 30), ("math", 30), ("psych", 28), ("english", 30), ("bible", 90)] {
        assert!(guide::of(book).len() >= least, "{book}: {} pages", guide::of(book).len());
    }
    for p in ps {
        let at = format!("{}/{}", p.book, p.id);
        for (what, t) in [("kanji", &p.kanji), ("title", &p.title), ("group", &p.group), ("sub", &p.sub)] {
            assert!(!t.is_empty(), "{at}: no {what}");
        }
        // questions at the end of every page, each with an answer
        let qa: Vec<_> = p.blocks.iter().filter(|b| b.kind == "qa").collect();
        assert!(!qa.is_empty() && p.blocks.last().unwrap().kind == "qa", "{at}: no questions at the end");
        for r in qa.iter().flat_map(|b| &b.rows) {
            assert_eq!(r.matches('|').count(), 1, "{at}: {r}");
            assert!(r.split('|').all(|x| !x.trim().is_empty()), "{at}: {r}");
        }
        for b in &p.blocks {
            assert!(KINDS.contains(&b.kind.as_str()), "{at}: @{}", b.kind);
            for t in std::iter::once(&b.arg).chain(&b.rows) {
                // every {x:word} has a known colour, and every bracket closes
                let cs: Vec<char> = t.chars().collect();
                let mut deep = 0;
                for (i, c) in cs.iter().enumerate() {
                    if *c == '{' {
                        deep += 1;
                        if cs.get(i + 2) == Some(&':') && cs[i + 1].is_ascii_lowercase() {
                            assert!("mflsvaenopktwg".contains(cs[i + 1]), "{at}: {t}");
                        }
                    } else if *c == '}' {
                        deep -= 1;
                        assert!(deep >= 0, "{at}: {t}");
                    }
                }
                assert_eq!(deep, 0, "{at}: {t}");
                assert_eq!(t.matches('$').count() % 2, 0, "{at}: {t}");
            }
        }
    }
}

#[test]
fn every_page_draws_inside_its_canvas() {
    let mut out = vec![];
    for p in guide::pages() {
        for (w, size) in [(330, 0.9), (490, 1.2), (700, 1.2), (900, 1.8), (1500, 1.35)] {
            for test in [false, true] {
                let (c, d) = draw(p.book, &p.id, &State { test, size, ..Default::default() }, w);
                let at = format!("{}/{} at {w} test {test}", p.book, p.id);
                assert!(d.h > 150 && !c.items.is_empty(), "{at}");
                for it in &c.items {
                    for q in it.coords.chunks(2) {
                        if q.iter().any(|v| !v.is_finite()) || q[0] < -1.0 || q[0] > w as f64 + 1.0 || q[1] < -1.0 || q[1] > d.h as f64 + 1.0 {
                            out.push(format!("{at}: {:?} {:?} ({}) of {}", it.coords, it.text, it.fill, d.h));
                            break;
                        }
                    }
                    // no formula or colour mark is left as it was typed
                    if it.text.contains(['\\', '{', '}', '$']) {
                        out.push(format!("{at}: raw text {:?}", it.text));
                    }
                }
                let covers = d.hits.iter().filter(|h| matches!(h.1, Hit::Reveal(_))).count();
                assert!(covers > 0, "{at}: nothing to answer");
                // links lead somewhere
                for h in &d.hits {
                    if let Hit::Go(id) = &h.1 {
                        match id.strip_prefix("ref:") {
                            Some(r) => assert!(p.book == "bible" && zenko_desktop::routes17::bible_parse_ref(r).is_some(), "{at}: {r}"),
                            None => assert_eq!(&guide::page(p.book, id).id, id, "{at}: a dead link"),
                        }
                    }
                }
            }
        }
    }
    let n = out.len();
    out.truncate(60);
    assert!(out.is_empty(), "{n} items wrong:\n{}", out.join("\n"));
}

#[test]
fn the_bible_pages_know_their_books() {
    use zenko_desktop::bible::{book, n_books};
    for i in 0..n_books() {
        let (code, name, chapters, ..) = book(i);
        let p = guide::page("bible", &format!("b_{code}"));
        assert_eq!(p.title, name);
        // its parts cover every chapter once, in order
        let b = p.blocks.iter().find(|b| b.kind == "chapters").unwrap();
        let mut next = 1;
        for r in &b.rows {
            let c = r.split('|').nth(1).unwrap().trim();
            let (a, e) = c.split_once('-').unwrap_or((c, c));
            // (a book of letters and stories may tell two parts of one chapter)
            assert_eq!(a.parse::<i64>().unwrap(), next, "{name}: {r}");
            next = e.parse::<i64>().unwrap() + 1;
        }
        assert_eq!(next, chapters + 1, "{name}");
        // its verses are in this book, in chapters it has
        for r in p.blocks.iter().filter(|b| b.kind == "refs").flat_map(|b| &b.rows) {
            let (bi, ch, vs) = zenko_desktop::routes17::bible_parse_ref(r.split('|').next().unwrap().trim()).unwrap();
            assert!(bi == i && ch <= chapters && vs.is_some(), "{name}: {r}");
        }
    }
    // (every other page's verses too)
    for r in guide::of("bible").iter().flat_map(|p| &p.blocks).filter(|b| b.kind == "refs").flat_map(|b| &b.rows) {
        let (bi, ch, _) = zenko_desktop::routes17::bible_parse_ref(r.split('|').next().unwrap().trim()).unwrap_or_else(|| panic!("{r}"));
        assert!((1..=book(bi).2).contains(&ch), "{r}");
    }
}

#[test]
fn a_covered_answer_opens() {
    let mut st = State { test: true, ..Default::default() };
    let n = |st: &State| draw("french", "house", st, 700).1.hits.iter().filter(|h| matches!(h.1, Hit::Reveal(_))).count();
    let all = n(&st);
    assert!(all > 5);
    let Some(Hit::Reveal(k)) = draw("french", "house", &st, 700).1.hits.iter().map(|h| h.1.clone()).find(|h| matches!(h, Hit::Reveal(_))) else { panic!() };
    st.shown.insert(k);
    assert_eq!(n(&st), all - 1);
}

#[test]
fn search_cards_and_steps() {
    let ids = |q: &str| guide::search("french", q).into_iter().map(|h| h.0.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids("negative").first(), Some(&"negative"));
    assert_eq!(ids("ete"), ids("\u{c9}T\u{c9}"));
    assert!(!ids("ete").is_empty() && ids("zzzz").is_empty() && ids("  ").is_empty());
    // the line shown has none of the text format's marks
    for (p, l) in ["ete", "acheter", "fete", "aller", "oral"].iter().flat_map(|q| guide::search("french", q)) {
        assert!(!l.contains(['{', '}', '|']) && !l.starts_with('!'), "{}: {l}", p.id);
    }
    for p in guide::of("french").into_iter().filter(|p| p.id.starts_with("t_")) {
        let c = guide::cards(p);
        assert!(c.len() >= 10, "{}: {} cards", p.id, c.len());
        assert!(c.iter().all(|(q, a)| q.len() > 12 && !a.is_empty() && !q.contains('{') && !a.contains('{')), "{}", p.id);
    }
    for s in &guide::STYLES {
        let ps = guide::of(s.book);
        let (first, last) = (&ps[0].id, &ps[ps.len() - 1].id);
        assert_eq!(guide::step(s.book, first, 1), ps[1].id);
        assert_eq!(guide::step(s.book, first, -1), last);
        assert_eq!(guide::step(s.book, last, 1), first);
        // every page gives cards: its questions at least
        assert!(ps.iter().all(|p| guide::cards(p).len() >= 2), "{}", s.book);
    }
    for (b, q) in [("bio", "enzyme"), ("chem", "entropy"), ("math", "derivative"), ("psych", "memory"), ("english", "tone"), ("bible", "covenant")] {
        let found = guide::search(b, q);
        assert!(!found.is_empty(), "{b}: {q}");
        for (p, line) in found {
            let place = |w: &str| w.split_once(',').is_some_and(|(x, y)| x.parse::<f64>().is_ok() && y.parse::<f64>().is_ok());
            assert!(!line.split_whitespace().any(place), "{b}/{}: {line}", p.id);
        }
    }
}

#[test]
fn the_verb_explorer_knows_its_verbs() {
    let show = |v: &str, k: usize| guide::tenses(v)[k][2].replace('+', " ").replace('-', "");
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
    for h in draw("french", "explorer", &State::default(), 700).1.hits {
        if let Hit::Verb(v) = h.1 {
            let t = guide::tenses(&v);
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
    // zenko.py's look has no guide
    let plain = zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(json!({"theme": "snow"})));
    assert!(book(&plain, "french").1.guide.is_none());
    // every subject's book opens on its own, and walks through it in windows of every size
    for key in ["bio", "chem", "math", "psych", "english"] {
        assert!(book(&plain, key).1.guide.is_none());
        let (mut ui, mut p) = book(&shrine(), key);
        let first = p.guide.as_ref().unwrap().page.clone();
        assert_eq!(first, guide::of(key)[0].id);
        for (w, h) in [(1920, 1050), (1000, 700), (640, 520), (1920, 1050)] {
            p.command(&mut ui, "bk:frg:step:1");
            p.fit(&mut ui, &Even, 0, 1.0, w, h);
            let g = p.guide.as_ref().unwrap();
            assert!(g.drawn.h > 150 && ui.ws[g.cv].w <= w, "{key} {w}");
            // the page has most of the window, and its buttons are all inside it
            assert!(ui.ws[p.rsc.cv].h * 2 > h - 60, "{key} {w}x{h}: {} high", ui.ws[p.rsc.cv].h);
            for id in ui.packed(p.rightp).into_iter().flat_map(|x| ui.packed(x)).flat_map(|x| ui.packed(x)) {
                assert!(ui.abs(id).0 + ui.ws[id].rw <= w, "{key} {w}x{h}: a button outside");
            }
        }
        assert_eq!(p.guide.as_ref().unwrap().page, guide::of(key)[4].id);
        let on = |ui: &Ui, id: usize| ui.shown(id) && ui.abs(id).0 + 40 < 640 && ui.ws[id].w > 40;
        // a small window shows the page or the list, each with its way to the other
        p.fit(&mut ui, &Even, 0, 1.0, 640, 520);
        p.command(&mut ui, "bk:frg:wide");
        p.fit(&mut ui, &Even, 0, 1.0, 640, 520);
        assert!(ui.ws[p.lsc.cv].w > 400 && !on(&ui, p.rsc.cv), "{key}");
        p.command(&mut ui, &format!("bk:frg:page:{}", guide::of(key)[2].id));
        p.fit(&mut ui, &Even, 0, 1.0, 640, 520);
        assert!(ui.ws[p.rsc.cv].w > 400 && !on(&ui, p.lsc.cv));
        p.command(&mut ui, "bk:frg:step:2");
        assert!(p.command(&mut ui, "bk:frg:tab:tutor").iter().any(|a| matches!(a, Act::Render)));
    }

    let (mut ui, mut p) = book(&shrine(), "french");
    let page = |p: &BookPage| p.guide.as_ref().unwrap().page.clone();
    assert_eq!(page(&p), "start");
    p.command(&mut ui, "bk:frg:step:1");
    assert_eq!(page(&p), guide::of("french")[1].id);
    let acts = p.command(&mut ui, "bk:frg:page:house");
    assert_eq!(page(&p), "house");
    assert!(acts.iter().any(|a| matches!(a, Act::Save)), "the page isn't remembered");
    assert_eq!(p.life["book_state"]["french"]["page"], "house");
    // Test me, then a click on the first covered answer the window shows
    p.command(&mut ui, "bk:frg:page:falsefriends");
    p.command(&mut ui, "bk:frg:test");
    p.fit(&mut ui, &Even, 0, 1.0, 1000, 700);
    let r = p.guide.as_ref().unwrap().drawn.hits.iter().find(|h| matches!(h.1, Hit::Reveal(_))).unwrap().0;
    ui.ws[p.rsc.cv].yoff = (r[1] as i32 - 100).max(0);
    p.fit(&mut ui, &Even, 0, 1.0, 1000, 700);
    let (ax, ay) = ui.abs(p.guide.as_ref().unwrap().cv);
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

#[test]
fn the_bible_window_has_three_views() {
    use zenko_desktop::bibleview::{Ask, Mode};
    use zenko_desktop::biblewin::{BibleFonts, BibleWin};
    use zenko_desktop::toolwin::{ToolFonts, set_entry};
    let th = shrine();
    let f = ToolFonts { ui: "Jost".into(), serif: "Georgia".into(), jp: "Yu Mincho".into() };
    let bf = BibleFonts { heb: "SBL Hebrew".into(), grk: "SBL Greek".into() };
    let mut ui = Ui::new(&th.paper);
    let mut b = BibleWin::build(&mut ui, &th, &f, &bf, &json!([42, 3, 16, "KJV"]), 393);
    b.set_view(&mut ui, &serde_json::Value::Null);
    let verses = |n: i64| (1..=n).map(|i| (i, "In the beginning God created the heaven and the earth. ".repeat(3))).collect::<Vec<_>>();
    let notes = serde_json::Map::new();
    let want = b.load_chapter(&mut ui);
    b.fit(&mut ui, &Even, 1280, 820);
    let ow = b.chapter_done(&mut ui, &Even, &want, Ok((verses(36), "KJV".into())), &notes).unwrap();
    let ws = ["Jhn.3.16#01=NKO\t\u{39f}\u{1f55}\u{3c4}\u{3c9}\u{3c2} (Hout\u{14d}s)\tthus\tG3779=ADV\t\u{3bf}\u{1f55}\u{3c4}\u{3c9}=thus", "Jhn.3.16#03=NKO\t\u{1f20}\u{3b3}\u{3ac}\u{3c0}\u{3b7}\u{3c3}\u{3b5}\u{3bd} (\u{113}gap\u{113}sen)\tloved\tG0025=V-AAI-3S\t\u{1f00}\u{3b3}\u{3b1}\u{3c0}\u{3ac}\u{3c9}=to love"]
        .iter().map(|l| zenko_desktop::bible::step_parse_line(l).unwrap().3).collect();
    b.orig_done(&mut ui, &ow, Ok(ws), &notes);

    // every view in every size of window: its panes are there, inside the window, and the others are gone
    for (w, h) in [(1280, 820), (1920, 1050), (700, 720), (560, 420), (1280, 820)] {
        for m in ["read", "study", "guide"] {
            assert_eq!(b.view_cmd(&mut ui, "bible_mode", m), Some(Ask::Save));
            b.fit(&mut ui, &Even, w, h);
            let s = b.sh.as_ref().unwrap();
            let on = |id: usize| ui.shown(id);
            assert_eq!((on(b.read), on(b.st_cv), on(s.body.cv)), (m != "guide", m == "study", m == "guide"), "{m} {w}x{h}");
            for id in [b.read, b.st_cv, s.body.cv, s.head].into_iter().filter(|&i| on(i)) {
                let ((x, y), q) = (ui.abs(id), &ui.ws[id]);
                assert!(x >= 0 && y >= 0 && x + q.w <= w && y + q.h <= h, "{m} {w}x{h}: {x},{y} {}x{}", q.w, q.h);
            }
            let read = if m == "guide" { s.body.cv } else { b.read };
            assert!(ui.ws[read].h > 50, "{m} {w}x{h}: {} high", ui.ws[read].h);
        }
    }

    // the letters grow, and stop growing
    let size = |ui: &Ui, b: &BibleWin| if let Kind::Text { t, .. } = &ui.ws[b.read].kind { t.font.size } else { 0 };
    let was = size(&ui, &b);
    b.view_cmd(&mut ui, "bible_size", "1");
    assert!(size(&ui, &b) > was);
    for _ in 0..30 {
        b.view_cmd(&mut ui, "bible_size", "1");
    }
    b.fit(&mut ui, &Even, 1280, 820);
    assert!(b.sh.as_ref().unwrap().size < 2.0);
    b.view_cmd(&mut ui, "bible_mode", "read");
    b.set_view(&mut ui, &json!({"mode": "read", "size": 1.0, "page": "start"}));
    b.fit(&mut ui, &Even, 1280, 820);

    // a chapter's mark under the heading opens it
    let head = b.sh.as_ref().unwrap().head;
    let (hx, hy) = ui.abs(head);
    let (hw, hh) = (ui.ws[head].w, ui.ws[head].h);
    let mut opened = HashSet::new();
    for x in (hx..hx + hw).step_by(7) {
        for y in (hy..hy + hh).step_by(5) {
            if b.over_link(&ui, x, y)
                && let Some(Ask::Chapter(w)) = b.view_click(&mut ui, x, y) {
                opened.insert(w.ch);
            }
        }
    }
    assert_eq!(opened.len(), 21, "John has 21 chapters");

    // the page about this book: a chapter square, then a verse, lead back to the reading page
    let link = |b: &mut BibleWin, ui: &mut Ui, what: &str| {
        let s = b.sh.as_ref().unwrap();
        let (page, cv) = (s.body.page, s.body.cv);
        let r = s.drawn.hits.iter().find(|h| matches!(&h.1, Hit::Go(g) if g == what)).unwrap_or_else(|| panic!("no {what}")).0;
        // scroll until it's in sight
        ui.ws[cv].yoff = (r[1] as i32 - 40).max(0);
        b.fit(ui, &Even, 1280, 820);
        let (x, y) = ui.abs(page);
        b.view_click(ui, x + r[0] as i32 + 6, y + r[1] as i32 + 6)
    };
    b.view_cmd(&mut ui, "bible_about", "");
    b.fit(&mut ui, &Even, 1280, 820);
    assert_eq!(b.sh.as_ref().unwrap().page, "b_Jhn");
    let Some(Ask::Chapter(w)) = link(&mut b, &mut ui, "ref:John 11") else { panic!("no chapter") };
    assert_eq!((w.bi, w.ch, b.sh.as_ref().unwrap().mode), (42, 11, Mode::Read));
    b.view_cmd(&mut ui, "bible_about", "");
    b.fit(&mut ui, &Even, 1280, 820);
    let Some(Ask::Chapter(w)) = link(&mut b, &mut ui, "ref:John 3:16") else { panic!("no verse") };
    assert_eq!((w.bi, w.ch, b.vs, b.sh.as_ref().unwrap().mode), (42, 3, 16, Mode::Study));

    // Test me, search, the next page, the list
    b.view_cmd(&mut ui, "bible_mode", "guide");
    b.open_page(&mut ui, "story");
    b.view_cmd(&mut ui, "bible_test", "");
    b.fit(&mut ui, &Even, 1280, 820);
    let covered = |b: &BibleWin| b.sh.as_ref().unwrap().drawn.hits.iter().filter(|h| matches!(h.1, Hit::Reveal(_))).count();
    let n = covered(&b);
    assert!(n > 2);
    let s = b.sh.as_ref().unwrap();
    let (r, cv, page) = (s.drawn.hits.iter().find(|h| matches!(h.1, Hit::Reveal(_))).unwrap().0, s.body.cv, s.body.page);
    ui.ws[cv].yoff = (r[1] as i32 - 40).max(0);
    b.fit(&mut ui, &Even, 1280, 820);
    let (x, y) = ui.abs(page);
    assert_eq!(b.view_click(&mut ui, x + r[0] as i32 + 5, y + r[1] as i32 + 5), Some(Ask::Nothing));
    b.fit(&mut ui, &Even, 1280, 820);
    assert_eq!(covered(&b), n - 1);
    b.view_cmd(&mut ui, "bible_step", "1");
    assert_eq!(b.sh.as_ref().unwrap().page, "creation");
    let find = b.sh.as_ref().unwrap().find;
    set_entry(&mut ui, find, "covenant");
    b.view_cmd(&mut ui, "bible_find", "");
    b.fit(&mut ui, &Even, 1280, 820);
    assert!(b.sh.as_ref().unwrap().drawn.hits.iter().any(|h| h.1 == Hit::Go("covenants".into())));
    assert_eq!(b.view_cmd(&mut ui, "bible_cards", ""), Some(Ask::Cards("creation".into())));

    // the wheel, PageDown, End and the scrollbar move the page, and stop at its ends
    b.open_page(&mut ui, "exodus");
    b.fit(&mut ui, &Even, 1280, 820);
    let s = b.sh.as_ref().unwrap();
    let (body, list) = (s.body, s.list);
    let (x, y) = ui.abs(body.cv);
    assert!(b.view_wheel(&mut ui, x + 50, y + 50, -120) && ui.ws[body.cv].yoff > 0);
    b.view_wheel(&mut ui, x + 50, y + 50, 12000);
    assert_eq!(ui.ws[body.cv].yoff, 0);
    assert!(b.view_key(&mut ui, &Even, 0x23));
    assert_eq!(ui.ws[body.cv].yoff, ui.ws[body.inner].rh - ui.ws[body.cv].h);
    let (sx, sy) = ui.abs(body.sb);
    assert!(b.view_press(&mut ui, &Even, sx + 4, sy + 2) && ui.ws[body.cv].yoff == 0);
    assert!(b.view_drag(&mut ui, &Even, sy + 300) && ui.ws[body.cv].yoff > 0);
    assert!(b.view_release() && !b.view_release());
    let (lx, ly) = ui.abs(list.cv);
    let was = ui.ws[list.cv].yoff;
    b.view_wheel(&mut ui, lx + 20, ly + 20, -240);
    assert!(ui.ws[list.cv].yoff > was);

    // what's remembered comes back
    let v = b.sh.as_ref().unwrap().value();
    let mut ui2 = Ui::new(&th.paper);
    let mut b2 = BibleWin::build(&mut ui2, &th, &f, &bf, &b.pos_value(), 393);
    b2.set_view(&mut ui2, &v);
    assert_eq!(b2.sh.as_ref().unwrap().value(), v);
    // and zenko.py's window has none of it
    let plain = zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(json!({"theme": "snow"})));
    assert!(BibleWin::build(&mut Ui::new(&plain.paper), &plain, &f, &bf, &json!([42, 3, 16, "KJV"]), 393).sh.is_none());
}
