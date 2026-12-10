//! (Rust) The "it's time" card: when a timetable item starts, Zenko's window opens on the Timetable and this card
//! comes up on top (themed like her other windows: the banner, her happy picture, the task and three choices).

use std::cell::RefCell;
use zenko_desktop::Companion;
use zenko_desktop::theme::Theme;
use zenko_desktop::toolwin::{lab_w, set_text};
use zenko_desktop::ui::{Anchor, Fill, Font, Kind, Pack, Side, Ui};

const WIN: &str = "ttnow";

#[derive(Default)]
struct St {
    item: usize,
    pic: usize,
    sub: usize,
    start_at: f64,
    next: f64,
    frame: i32,
}

thread_local! {
    static S: RefCell<St> = RefCell::new(St::default());
}

fn photo(fox: &mut Companion, now: f64, frame: i32) -> std::rc::Rc<zenko_desktop::tkcanvas::Photo> {
    let im = fox.ttnow_photo(now, frame);
    std::rc::Rc::new(zenko_desktop::tkcanvas::Photo { w: im.w, h: im.h, px: im.px })
}

/// tt_now:i
pub fn open(fox: &mut Companion, i: usize, th: &Theme, font_ui: &str, dpi: f64, now: f64) {
    if i >= fox.tt.len() {
        return;
    }
    crate::uiwin::close(WIN);
    let it = fox.tt[i].clone();
    let task = it["task"].as_str().map(String::from).unwrap_or_else(|| it["task"].to_string());
    let m = it["mins"].as_i64().unwrap_or(30);
    let start = it["start"].as_str().unwrap_or("").to_string();
    let end = {
        let (h, mi) = start.split_once(':').map(|(a, b)| (a.parse::<i64>().unwrap_or(0), b.parse::<i64>().unwrap_or(0))).unwrap_or((0, 0));
        let e = h * 60 + mi + m;
        format!("{:02}:{:02}", (e / 60) % 24, e % 60)
    };
    let (_, serif, jp) = crate::hubw::tool_fonts(font_ui);
    let mut ui = Ui::new(&th.paper);
    let b = lab_w(&mut ui, 0, "\u{26e9}  \u{6642}\u{9593}\u{3067}\u{3059}  \u{b7}  It's time", &th.banner, &th.gold,
                  Font::new(&jp, 14, true), Anchor::W, false, 0);
    (ui.ws[b].padx, ui.ws[b].pady) = (16, 10);
    ui.pack(b, Pack::default().fill(Fill::X));
    let row = ui.frame(0, &th.paper);
    ui.pack(row, Pack::default().fill(Fill::X).padx(16, 18).pady(12, 4));
    let pic = ui.image_label(row, photo(fox, now, 0), &th.paper, 0);
    ui.pack(pic, Pack::default().side(Side::Left).padx(0, 12));
    let col = ui.frame(row, &th.paper);
    ui.pack(col, Pack::default().side(Side::Left).fill(Fill::X).expand());
    let t = lab_w(&mut ui, col, &task, &th.paper, &th.ink, Font::new(&serif, 20, true), Anchor::W, true, 340);
    ui.pack(t, Pack::default().fill(Fill::X).pady(6, 2));
    let w = lab_w(&mut ui, col, &format!("{start} \u{2013} {end}   \u{b7}   {m} min"), &th.paper, &th.gold,
                  Font::new(font_ui, 11, true), Anchor::W, false, 0);
    ui.pack(w, Pack::default().fill(Fill::X));
    let sub = lab_w(&mut ui, col, "Your timetable says it's time to start. Let's do it together~", &th.paper, &th.grey,
                    Font::new(font_ui, 10, false), Anchor::W, true, 340);
    ui.pack(sub, Pack::default().fill(Fill::X).pady(6, 0));
    let bar = ui.frame(0, &th.paper);
    ui.pack(bar, Pack::default().fill(Fill::X).padx(16, 16).pady(12, 16));
    let faces = zenko_desktop::pagekit::Faces { ui: font_ui.to_string(), title: String::new() };
    let go = zenko_desktop::pagekit::tt_btn(&mut ui, bar, "\u{25b6}  Start now", "tn_start", Some(&th.acc), Some(&th.onacc), 12, 16, 5, th, &faces);
    ui.pack(go, Pack::default().side(Side::Left));
    for (txt, cmd) in [("5 more minutes", "tn_snooze"), ("Not now", "tn_close")] {
        let x = zenko_desktop::pagekit::tt_btn(&mut ui, bar, txt, cmd, None, None, 10, 10, 4, th, &faces);
        ui.pack(x, Pack::default().side(Side::Left).padx(8, 0));
    }
    let (sw, sh) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    crate::uiwin::open_window_fit(WIN, "Zenko - it's time", ui, th.clone(), dpi, |w, h| ((sw - w) / 2, (sh - h) / 3));
    S.with(|s| *s.borrow_mut() = St { item: i, pic, sub, start_at: now, next: now + 0.35, frame: 0 });
    let h = crate::uiwin::hwnd_of(WIN);
    if !h.is_null() {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            SetForegroundWindow(h);
            let mut fi = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd: h, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
                                      uCount: 3, dwTimeout: 0 };
            FlashWindowEx(&mut fi);
        }
    }
}

/// her little happy bounce on the card, and a gentle nudge in the line after a minute
pub fn tick(fox: &mut Companion, now: f64) {
    if !crate::uiwin::is_open(WIN) {
        return;
    }
    let (due, frame, pic, sub, t0) = S.with(|s| {
        let s = s.borrow();
        (now >= s.next, s.frame + 1, s.pic, s.sub, s.start_at)
    });
    if !due {
        return;
    }
    let p = photo(fox, now, frame);
    let late = now - t0 > 60.0;
    crate::uiwin::with_ui(WIN, |ui, _| {
        if let Kind::Label { image, .. } = &mut ui.ws[pic].kind {
            *image = Some(p);
        }
        if late {
            set_text(ui, sub, "Still here~ even 10 minutes is a good start. Shall we?");
        }
    });
    S.with(|s| {
        let mut s = s.borrow_mut();
        s.frame = frame;
        s.next = now + 0.35;
    });
}

pub fn out(o: &crate::uiwin::UiOut, fox: &mut Companion, t: f64) -> bool {
    if o.win != WIN {
        return false;
    }
    let i = S.with(|s| s.borrow().item);
    match o.cmd.as_str() {
        "tn_start" => {
            crate::uiwin::close(WIN);
            fox.events.push(zenko_desktop::Ev::Command(format!("tt_start:{i}")));
        }
        "tn_snooze" => {
            crate::uiwin::close(WIN);
            fox.tt_snooze(t, i);
        }
        "tn_close" => crate::uiwin::close(WIN),
        _ => {}
    }
    true
}
