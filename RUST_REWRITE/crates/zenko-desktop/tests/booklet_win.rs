//! The booklet windows: built, searched letter by letter, every chip clicked, All, laid out at several sizes,
//! without a panic and quickly enough to type into.
use zenko_desktop::booklet::{Book, BookletWin, search, sections};
use zenko_desktop::toolwin::{ToolFonts, set_entry};
use zenko_desktop::ui::Ui;

struct F;
impl zenko_desktop::ui::Fonts for F {
    fn width(&self, f: &zenko_desktop::ui::Font, s: &str) -> i32 {
        (s.chars().count() as i32) * (f.size.abs().max(6) * 3 / 4)
    }
    fn metrics(&self, f: &zenko_desktop::ui::Font) -> (i32, i32) {
        let s = f.size.abs().max(6);
        (s, s / 3)
    }
}

fn run(book: Book) {
    let cfg = zenko_desktop::Cfg::from(serde_json::json!({"shrine_look": true}));
    let th = zenko_desktop::theme::theme(&cfg);
    let tf = ToolFonts { ui: "Segoe UI".into(), serif: "Georgia".into(), jp: "Yu Mincho".into() };
    let mut ui = Ui::new(&th.paper);
    let mut bw = BookletWin::build(&mut ui, &th, &tf, book);
    for (w, h) in [(860, 720), (560, 420), (1400, 1000)] {
        bw.fit(&mut ui, &F, w, h);
    }
    let t0 = std::time::Instant::now();
    for q in ["enthalpy", "pka", "nmr", "sine", "binomial", "zz qq", "\\frac", "$", "(", "**", "ΔH", "C=O"] {
        let mut typed = String::new();
        for ch in q.chars() {
            typed.push(ch);
            set_entry(&mut ui, bw.q, &typed);
            bw.find(&mut ui, false);
            bw.fit(&mut ui, &F, 860, 720);
        }
        let _ = search(book.text(), q);
    }
    let chips: Vec<usize> = bw.chips.iter().map(|c| c.0).collect();
    assert_eq!(chips.len(), sections(book.text()).len());
    for id in chips {
        assert!(bw.click(&mut ui, id));
        bw.fit(&mut ui, &F, 860, 720);
    }
    bw.show_all(&mut ui);
    bw.fit(&mut ui, &F, 860, 720);
    let _ = ui.draw(&F, &th, 1.0);
    eprintln!("{:?}: {:?}", book, t0.elapsed());
}

#[test]
fn chem_booklet_works() {
    run(Book::Chem);
}

#[test]
fn math_booklet_works() {
    run(Book::Math);
}

/// the wheel, PageDown and the slim scrollbar move the booklet's text (it used to sit on its first screen)
#[test]
fn booklet_scrolls() {
    use zenko_desktop::toolwin::{bar_to, key_scroll, text_at, wheel_text};
    let cfg = zenko_desktop::Cfg::from(serde_json::json!({"shrine_look": true}));
    let th = zenko_desktop::theme::theme(&cfg);
    let tf = ToolFonts { ui: "Segoe UI".into(), serif: "Georgia".into(), jp: "Yu Mincho".into() };
    let mut ui = Ui::new(&th.paper);
    let mut bw = BookletWin::build(&mut ui, &th, &tf, Book::Chem);
    bw.fit(&mut ui, &F, 860, 720);
    let out = bw.out;
    let view = |ui: &Ui| match &ui.ws[out].kind {
        zenko_desktop::ui::Kind::Text { t, .. } => t.yview(&F),
        _ => unreachable!(),
    };
    let (x, y) = ui.abs(bw.out);
    let (cx, cy) = (x + 40, y + 40);
    assert_eq!(text_at(&ui, cx, cy), Some((bw.out, false)));
    assert_eq!(view(&ui).0, 0.0);
    assert!(wheel_text(&mut ui, &F, cx, cy, -240));
    let a = view(&ui).0;
    assert!(a > 0.0, "wheel down scrolls");
    assert!(key_scroll(&mut ui, &F, 0x22));
    let b = view(&ui).0;
    assert!(b > a, "PageDown scrolls further");
    for _ in 0..10 {
        assert!(wheel_text(&mut ui, &F, 5, 5, 120 * 50));
    }
    assert_eq!(view(&ui).0, 0.0, "wheel up to the top");
    let h = ui.ws[bw.out].h;
    bar_to(&mut ui, &F, bw.out, y + h);
    assert!(view(&ui).1 > 0.99, "bar dragged to the bottom shows the end");
    bw.fit(&mut ui, &F, 860, 720);
    assert!(view(&ui).1 > 0.99, "a refit keeps the place");
}
