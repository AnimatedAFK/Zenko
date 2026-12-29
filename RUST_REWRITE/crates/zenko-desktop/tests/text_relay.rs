//! text changed by code shows at once, though its box keeps its size (the Notes page showed the page clicked before)
use zenko_desktop::tktext::{RELAY, Text};
use zenko_desktop::ui::{Fill, Font, Fonts, Kind, Pack, Ui};

struct Mono;
impl Fonts for Mono {
    fn width(&self, _: &Font, s: &str) -> i32 {
        s.chars().count() as i32 * 8
    }
    fn metrics(&self, _: &Font) -> (i32, i32) {
        (12, 4)
    }
}

#[test]
fn new_words_same_box() {
    RELAY.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut ui = Ui::new("#000000");
    let id = ui.text(0, Text::new(Font::new("Mono", 10, false), "#ffffff", "#000000"), "");
    ui.pack(id, Pack::default().fill(Fill::Both).expand());
    let lines = |ui: &Ui| match &ui.ws[id].kind {
        Kind::Text { t, .. } => t.dlines.len(),
        _ => 0,
    };
    ui.text_mut(id).insert_end("one", &[]);
    ui.layout_at(&Mono, 400, 300);
    assert_eq!(lines(&ui), 1);
    ui.text_mut(id).delete_all();
    ui.text_mut(id).insert_end("one\ntwo\nthree", &[]);
    ui.layout_at(&Mono, 400, 300);
    assert_eq!(lines(&ui), 3);
}
