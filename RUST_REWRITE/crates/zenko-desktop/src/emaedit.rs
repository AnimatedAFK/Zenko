//! zenko.py's "Edit ema" window (ema_edit): the Reminders page's Edit pill opens it. A "Rewrite this ema" card with
//! What, When (the time as she'd say it) and Every day, an error line, and Cancel / Save (Enter saves too).

use std::cell::RefCell;
use zenko_desktop::Companion;
use zenko_desktop::pagekit::{Faces, hub_card, tt_btn};
use zenko_desktop::theme::Theme;
use zenko_desktop::toolwin::{lab_w, set_text};
use zenko_desktop::ui::{Anchor, Fill, Font, Kind, Pack, Side, Ui};

const WIN: &str = "emaedit";

#[derive(Default)]
struct St {
    id: String,
    what: usize,
    when: usize,
    daily: usize,
    err: usize,
}

thread_local! {
    static S: RefCell<St> = RefCell::new(St::default());
}

/// run:ema_edit\t<id>
pub fn open(fox: &mut Companion, id: &str, th: &Theme, font_ui: &str, dpi: f64) {
    let Some(e) = fox.ema_list().into_iter().find(|e| e["id"] == id) else { return };
    crate::uiwin::close(WIN);
    let bg = th.card.clone();
    let f = Faces { ui: font_ui.to_string(), title: String::new() };
    let mut ui = Ui::new(&th.paper);
    let card = hub_card(&mut ui, 0, Some("Rewrite this ema"), "round", th, &f);
    ui.pack(card, Pack::default().fill(Fill::Both).expand().padx(14, 14).pady(14, 14));
    let body = ui.frame(card, &bg);
    ui.pack(body, Pack::default().fill(Fill::X).padx(16, 16).pady(0, 14));
    let small = |ui: &mut Ui, t: &str, wrap: i32| {
        let l = lab_w(ui, body, t, &bg, &th.grey, Font::new(font_ui, 9, true), Anchor::W, true, wrap);
        ui.pack(l, Pack::default().fill(Fill::X));
    };
    small(&mut ui, "What", 0);
    let text = e["text"].as_str().map(String::from).unwrap_or_default();
    let what = ui.entry(body, 44, Font::new(font_ui, 11, false), &text, &th.field);
    ui.named(what, "what");
    ui.pack(what, Pack::default().fill(Fill::X).ipady(4).pady(2, 8));
    small(&mut ui, "When  (e.g. 6pm, tomorrow 7:30am, in 20 min, friday at 4pm, or leave empty for anytime)", 420);
    let cur = zenko_desktop::ema::ema_when_text(e["at"].as_f64(), zenko_desktop::unix_now());
    let when = ui.entry(body, 44, Font::new(font_ui, 11, false), &cur, &th.field);
    ui.named(when, "when");
    ui.pack(when, Pack::default().fill(Fill::X).ipady(4).pady(2, 8));
    let daily = ui.check(body, "Every day", &bg, &th.ink, Font::new(font_ui, 10, false), e["repeat"] == "daily", &th.field,
                         "ee_daily", 0, 2);
    ui.pack(daily, Pack::default().anchor(Anchor::W));
    let err = lab_w(&mut ui, body, "", &bg, &th.bad, Font::new(font_ui, 9, true), Anchor::W, false, 0);
    ui.pack(err, Pack::default().fill(Fill::X));
    let br = ui.frame(body, &bg);
    ui.pack(br, Pack::default().fill(Fill::X).pady(8, 0));
    let s = tt_btn(&mut ui, br, "Save", "ee_save", Some(&th.acc), Some(&th.onacc), 10, 16, 3, th, &f);
    ui.pack(s, Pack::default().side(Side::Right));
    let c = tt_btn(&mut ui, br, "Cancel", "ee_cancel", Some(&th.start), None, 10, 12, 3, th, &f);
    ui.pack(c, Pack::default().side(Side::Right).padx(8, 8));
    ui.focus = Some(what);
    // over the hub (or the middle of the screen), a third of the way down
    let hub = crate::hubw::rect();
    let (sw, sh) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let (px, py, pw, ph) = hub.unwrap_or((0, 0, sw, sh));
    crate::uiwin::open_window_fit(WIN, "Edit ema", ui, th.clone(), dpi, |w, h| (px + (pw - w) / 2, py + (ph - h) / 3));
    S.with(|x| *x.borrow_mut() = St { id: id.to_string(), what, when, daily, err });
    let h = crate::uiwin::hwnd_of(WIN);
    if !h.is_null() {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            SetForegroundWindow(h);
        }
    }
}

fn save(fox: &mut Companion) {
    let st = S.with(|s| (s.borrow().id.clone(), s.borrow().what, s.borrow().when, s.borrow().daily, s.borrow().err));
    let (id, what, when, daily, err) = st;
    let Some((t, w, d)) = crate::uiwin::with_ui(WIN, |ui, _| {
        let on = matches!(ui.ws[daily].kind, Kind::Check { on: true, .. });
        (ui.text_of(what), ui.text_of(when), on)
    }) else { return };
    match zenko_desktop::ema::ema_edit_read(&t, &w, zenko_desktop::unix_now()) {
        Ok((text, at)) => {
            fox.ema_rewrite(&id, &text, at, d);
            crate::uiwin::close(WIN);
        }
        Err(m) => {
            crate::uiwin::with_ui(WIN, |ui, fonts| {
                set_text(ui, err, m);
                let (w, h) = (ui.ws[0].w, ui.ws[0].h);
                ui.layout_at(fonts, w, h);
            });
        }
    }
}

/// the window's commands: Save (or Enter in a box), Cancel, the Every day box
pub fn out(o: &crate::uiwin::UiOut, fox: &mut Companion) -> bool {
    if o.win != WIN {
        return false;
    }
    match o.cmd.as_str() {
        "key:13" => save(fox),
        "ee_save" => {
            fox.events.push(zenko_desktop::Ev::Ui("tap".into())); // PixelButton._release
            save(fox);
        }
        "ee_cancel" => {
            fox.events.push(zenko_desktop::Ev::Ui("tap".into()));
            crate::uiwin::close(WIN);
        }
        "key:9" => {
            // Tab: the other box
            let (a, b) = S.with(|s| (s.borrow().what, s.borrow().when));
            crate::uiwin::with_ui(WIN, |ui, fonts| {
                ui.focus = Some(if ui.focus == Some(a) { b } else { a });
                ui.select_all(fonts);
            });
        }
        _ => {}
    }
    true
}
