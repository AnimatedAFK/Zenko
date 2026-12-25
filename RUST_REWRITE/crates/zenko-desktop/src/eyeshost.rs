//! The window side of her eyes (zenko.py grab_screen_png, clipboard_image, chat_snap's hide-and-grab, ask_screen's
//! hide / capture / show again, show_pointer's flying arrow). The thinking is in the lib (eyes.rs).
use std::cell::RefCell;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use zenko_desktop::Companion;

enum Snap {
    /// chat_snap: the picture goes on the chat's attachment bar
    Chat,
    /// ask_screen(question, typed=True)
    Ask(String),
}

struct Pointer {
    hwnd: HWND,
    t0: std::time::Instant,
    from: (f64, f64),
    to: (f64, f64),
    u: f64,
    size: (i32, i32),
}

thread_local! {
    static PENDING: RefCell<Option<(f64, Snap)>> = const { RefCell::new(None) };
    /// ask_screen hid the hub: it comes back when she has answered
    static HID: RefCell<bool> = const { RefCell::new(false) };
    static PTR: RefCell<Option<Pointer>> = const { RefCell::new(None) };
    /// flashcards from a file: the subject, once the file is picked
    static PICK_CARDS: RefCell<Option<String>> = const { RefCell::new(None) };
    static PICK: RefCell<bool> = const { RefCell::new(false) };
    static PTR_DRAW: RefCell<Option<(String, String, String, String, String, f64)>> = const { RefCell::new(None) };
}

/// grab_screen_png(max_w): (png, (img w, h), (screen w, h)) of the main screen, smoothly scaled down
pub fn grab_screen_png(max_w: i32) -> Result<(Vec<u8>, (u32, u32), (i32, i32)), String> {
    unsafe {
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if sw <= 0 || sh <= 0 {
            return Err("no screen".into());
        }
        let sc = (max_w as f64 / sw as f64).min(1.0);
        let (w, h) = ((sw as f64 * sc) as i32, (sh as f64 * sc) as i32);
        let hdc = GetDC(std::ptr::null_mut());
        let mdc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old = SelectObject(mdc, bmp);
        SetStretchBltMode(mdc, HALFTONE);
        SetBrushOrgEx(mdc, 0, 0, std::ptr::null_mut());
        StretchBlt(mdc, 0, 0, w, h, hdc, 0, 0, sw, sh, SRCCOPY);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h,
                                          biPlanes: 1, biBitCount: 32, biCompression: 0, ..std::mem::zeroed() };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        GetDIBits(mdc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        SelectObject(mdc, old);
        DeleteObject(bmp);
        DeleteDC(mdc);
        ReleaseDC(std::ptr::null_mut(), hdc);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for i in 0..(w * h) as usize {
            rgb[i * 3] = buf[i * 4 + 2];
            rgb[i * 3 + 1] = buf[i * 4 + 1];
            rgb[i * 3 + 2] = buf[i * 4];
        }
        Ok((zenko_desktop::eyes::rgb_png(w as u32, h as u32, &rgb), (w as u32, h as u32), (sw, sh)))
    }
}

/// clipboard_image(): (bytes, name) of a copied screenshot (Win+Shift+S, PrtScn) or a copied PNG / JPG file
pub fn clipboard_image() -> Result<Option<(Vec<u8>, String)>, String> {
    const CF_DIB: u32 = 8;
    const CF_HDROP: u32 = 15;
    unsafe {
        if IsClipboardFormatAvailable(CF_DIB) == 0 && IsClipboardFormatAvailable(CF_HDROP) == 0 {
            return Ok(None);
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Ok(None);
        }
        let mut out = Ok(None);
        if IsClipboardFormatAvailable(CF_HDROP) != 0 {
            let hd = GetClipboardData(CF_HDROP) as HDROP;
            let n = DragQueryFileW(hd, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
            for i in 0..n {
                let mut b = vec![0u16; 520];
                let l = DragQueryFileW(hd, i, b.as_mut_ptr(), 520) as usize;
                let p = String::from_utf16_lossy(&b[..l]);
                let low = p.to_lowercase();
                if low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") {
                    out = std::fs::read(&p).map(|d| Some((d, std::path::Path::new(&p).file_name()
                        .map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()))).map_err(|e| e.to_string());
                    break;
                }
            }
        }
        if matches!(out, Ok(None)) && IsClipboardFormatAvailable(CF_DIB) != 0 {
            let hm = GetClipboardData(CF_DIB);
            let p = GlobalLock(hm as _);
            if !p.is_null() {
                let data = std::slice::from_raw_parts(p as *const u8, GlobalSize(hm as _)).to_vec();
                GlobalUnlock(hm as _);
                out = zenko_desktop::eyes::dib_to_png(&data).map(|png| Some((png, "screenshot.png".into())));
            }
        }
        CloseClipboard();
        out
    }
}

/// chat_snap(): the hub hides, 380 ms later the screen is grabbed and the hub comes back
pub fn snap_chat(t: f64) {
    crate::hubw::hide_for_snap();
    PENDING.with(|p| *p.borrow_mut() = Some((t + 0.38, Snap::Chat)));
}

/// the app's commands for her eyes
pub fn command(fox: &mut Companion, t: f64, c: &str, fox_pos: (i32, i32), dpi: f64) -> bool {
    if let Some(q) = c.strip_prefix("ask_screen:") {
        // capture_then_ask, after the hub is out of the way (350 ms)
        if crate::hubw::hide_for_snap() {
            HID.with(|h| *h.borrow_mut() = true);
            PENDING.with(|p| *p.borrow_mut() = Some((t + 0.35, Snap::Ask(q.into()))));
        } else {
            ask_now(fox, t, q);
        }
        return true;
    }
    if let Some(p) = c.strip_prefix("startfile:") {
        startfile(p);
        return true;
    }
    if let Some(r) = c.strip_prefix("teach_say:") {
        // teach_say(text, secs, happy) in an open book
        let mut it = r.splitn(3, ':');
        let (secs, happy, text) = (it.next().unwrap_or("4").parse().unwrap_or(4.0), it.next() == Some("1"), it.next().unwrap_or("").to_string());
        crate::hubw::book_teach_say(&text, secs, happy);
        return true;
    }
    if c == "hub_refresh_page:notebook" {
        crate::hubw::nb_refresh();
        return true;
    }
    if let Some(m) = c.strip_prefix("brain_pull:") {
        fox.brain_pull(t, m);
        return true;
    }
    if c == "gym_refresh" {
        crate::hubw::gym_refresh();
        return true;
    }
    if let Some(sid) = c.strip_prefix("nb_cards_from_file:") {
        PICK_CARDS.with(|p| *p.borrow_mut() = Some(sid.into()));
        return true;
    }
    if c == "pick_files" {
        PICK.with(|p| *p.borrow_mut() = true);
        return true;
    }
    if c == "dl_render" {
        // the Upcoming page draws the review list when the status line arrives (hubup::files_tick)
        return true;
    }
    if c == "screen_done" {
        if HID.with(|h| std::mem::take(&mut *h.borrow_mut())) {
            crate::hubw::unhide();
        }
        return true;
    }
    if let Some(r) = c.strip_prefix("show_pointer:") {
        let mut p = r.splitn(3, ':');
        let x = p.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let y = p.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        show_pointer(fox, fox_pos, x, y, p.next().unwrap_or(""), dpi);
        return true;
    }
    false
}

fn ask_now(fox: &mut Companion, t: f64, q: &str) {
    match grab_screen_png(1280) {
        Ok((png, img, scr)) => fox.ask_screen_shot(png, img, scr, q),
        Err(e) => fox.screen_finish(t, "", Err(e)),
    }
}

/// the pending grab, and the pointer's flight
pub fn tick(fox: &mut Companion, t: f64) {
    fox.pull_watch();
    let due = PENDING.with(|p| {
        let mut g = p.borrow_mut();
        if g.as_ref().is_some_and(|(at, _)| t >= *at) { g.take().map(|x| x.1) } else { None }
    });
    match due {
        Some(Snap::Chat) => {
            let r = grab_screen_png(1600);
            crate::hubw::unhide();
            match r {
                Ok((png, _, _)) => crate::hubw::chat_set_attachment(png, "my screen.png"),
                Err(e) => crate::hubw::chat_status(&format!("Couldn't snap the screen ({e})")),
            }
        }
        Some(Snap::Ask(q)) => ask_now(fox, t, &q),
        None => {}
    }
    pointer_step();
}

unsafe extern "system" fn ptr_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PTR.with(|p| {
                    let mut g = p.borrow_mut();
                    if g.as_ref().is_some_and(|x| x.hwnd == hwnd) {
                        *g = None;
                    }
                });
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                paint_pointer(hwnd, dc);
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// the arrow (ORANGE, NIGHT outline) and the label in a bubble-coloured box with a GOLD border
unsafe fn paint_pointer(hwnd: HWND, dc: HDC) {
    use crate::gdi::rgb;
    let Some((acc, night, ink, bub, gold, dpi)) = PTR_DRAW.with(|d| d.borrow().clone()) else { return };
    let Some((u, wp, hp)) = PTR.with(|p| p.borrow().as_ref().map(|x| (x.u, x.size.0, x.size.1))) else { return };
    let (label, font) = (LABEL.with(|l| l.borrow().clone()), FONT.with(|f| f.borrow().clone()));
    unsafe {
        let br = CreateSolidBrush(crate::gdi::KEY);
        let r = RECT { left: 0, top: 0, right: wp, bottom: hp };
        FillRect(dc, &r, br);
        DeleteObject(br);
        let s = 2.0 * u;
        let pts: Vec<POINT> = [(0, 0), (0, 13), (3, 10), (5, 15), (7, 14), (5, 9), (9, 9)].iter()
            .map(|&(x, y)| POINT { x: (x as f64 * s + 3.0) as i32, y: (y as f64 * s + 3.0) as i32 }).collect();
        let pen = CreatePen(PS_SOLID, ((u * 2.0) as i32).max(2), rgb(&night));
        let fill = CreateSolidBrush(rgb(&acc));
        let (op, ob) = (SelectObject(dc, pen), SelectObject(dc, fill));
        Polygon(dc, pts.as_ptr(), pts.len() as i32);
        if !label.is_empty() {
            let f = crate::gdi::tk_font(&font, 10, true, dpi);
            let of = SelectObject(dc, f);
            let w: Vec<u16> = label.encode_utf16().collect();
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut sz);
            let tx = (26.0 * u) as i32 + 8;
            let ty = (30.0 * u) as i32 - sz.cy / 2;
            let pen2 = CreatePen(PS_INSIDEFRAME, 2, rgb(&gold));
            let b2 = CreateSolidBrush(rgb(&bub));
            SelectObject(dc, pen2);
            SelectObject(dc, b2);
            Rectangle(dc, tx - 7, ty - 4, tx + sz.cx + 8, ty + sz.cy + 5);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, rgb(&ink));
            TextOutW(dc, tx, ty, w.as_ptr(), w.len() as i32);
            SelectObject(dc, of);
            DeleteObject(f);
            DeleteObject(pen2);
            DeleteObject(b2);
        }
        SelectObject(dc, op);
        SelectObject(dc, ob);
        DeleteObject(pen);
        DeleteObject(fill);
        let _ = hwnd;
    }
}

thread_local! {
    static LABEL: RefCell<String> = const { RefCell::new(String::new()) };
    static FONT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// show_pointer(x, y, label): a little fox-coloured arrow flies from the fox to (x, y) on screen and points at it
fn show_pointer(fox: &Companion, (wx, wy): (i32, i32), x: i32, y: i32, label: &str, dpi: f64) {
    if let Some(old) = PTR.with(|p| p.borrow_mut().take()) {
        unsafe { DestroyWindow(old.hwnd) };
    }
    let th = zenko_desktop::theme::theme(&fox.cfg);
    PTR_DRAW.with(|d| *d.borrow_mut() = Some((th.acc.clone(), th.night.clone(), th.ink.clone(), th.bub.clone(), th.gold.clone(), dpi)));
    LABEL.with(|l| *l.borrow_mut() = label.to_string());
    FONT.with(|f| *f.borrow_mut() = crate::gdi::app_font(&fox.cfg));
    let u = fox.u.max(1.0);
    let (wp, hp) = ((220.0 * u) as i32, (64.0 * u) as i32);
    let fx = (wx + fox.colw + (fox.w - fox.colw) / 2) as f64;
    let fy = (wy + fox.fox_y) as f64;
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = crate::gdi::wide("ZenkoRustPointer");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(ptr_proc), cbClsExtra: 0,
            cbWndExtra: 0, hInstance: hinst, hIcon: std::ptr::null_mut(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(), lpszMenuName: std::ptr::null(), lpszClassName: cls.as_ptr(), hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), std::ptr::null(),
                                   WS_POPUP, (fx - 3.0) as i32, (fy - 3.0) as i32, wp, hp, std::ptr::null_mut(),
                                   std::ptr::null_mut(), hinst, std::ptr::null());
        if hwnd.is_null() {
            return;
        }
        SetLayeredWindowAttributes(hwnd, crate::gdi::KEY, 0, LWA_COLORKEY);
        PTR.with(|p| *p.borrow_mut() = Some(Pointer { hwnd, t0: std::time::Instant::now(), from: (fx, fy), to: (x as f64, y as f64), u,
                                                       size: (wp, hp) }));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    pointer_step();
}

/// show_pointer's step(): an eased flight with a little hop (0.75 s), then a bob until 10 s have passed
fn pointer_step() {
    let Some((hwnd, el, (fx, fy), (x, y), u, (wp, hp))) = PTR.with(|p| p.borrow().as_ref()
        .map(|p| (p.hwnd, p.t0.elapsed().as_secs_f64(), p.from, p.to, p.u, p.size))) else { return };
    if el >= 10.0 {
        unsafe { DestroyWindow(hwnd) };
        return;
    }
    let t = el / 0.75;
    let (cx, cy) = if t < 1.0 {
        let e = 1.0 - (1.0 - t).powi(3);
        (fx + (x - fx) * e, fy + (y - fy) * e - 60.0 * (1.0 - (2.0 * e - 1.0).powi(2)))
    } else {
        let m = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
        let bob = 4.0 * u * (((m * 2.0) % 2.0) - 1.0).abs();
        (x + bob, y + bob)
    };
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, (cx - 3.0) as i32, (cy - 3.0) as i32, wp, hp, SWP_NOACTIVATE);
    }
}

/// drop_files_hook(widget): files dragged from Explorer onto the window
pub fn accept_files(hwnd: HWND) {
    unsafe { DragAcceptFiles(hwnd, 1) };
}

/// WM_DROPFILES: the dropped paths, handed to on_files_dropped
pub fn dropped(wp: WPARAM) {
    let hd = wp as HDROP;
    let mut files = vec![];
    unsafe {
        let n = DragQueryFileW(hd, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
        for i in 0..n {
            let mut b = vec![0u16; 520];
            let l = DragQueryFileW(hd, i, b.as_mut_ptr(), 520) as usize;
            files.push(std::path::PathBuf::from(String::from_utf16_lossy(&b[..l])));
        }
        DragFinish(hd);
    }
    crate::win::with_fox(move |fox, t| fox.on_files_dropped(t, files));
}

/// pick_files(): askopenfilenames for an exam schedule, syllabus or calendar
pub fn pick_files(owner: HWND) -> Vec<std::path::PathBuf> {
    pick_files_with(owner, "Pick your exam schedule, syllabus or calendar",
                    &[("Documents", "*.pdf;*.docx;*.xlsx;*.pptx;*.txt;*.csv;*.ics;*.md;*.png;*.jpg;*.jpeg"), ("All files", "*.*")])
}

/// filedialog.askopenfilenames(title, filetypes)
pub fn pick_files_with(owner: HWND, title: &str, types: &[(&str, &str)]) -> Vec<std::path::PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut filt: Vec<u16> = vec![];
    for &(n, p) in types {
        filt.extend(format!("{n} ({p})").encode_utf16());
        filt.push(0);
        filt.extend(p.encode_utf16());
        filt.push(0);
    }
    filt.push(0);
    let t = crate::gdi::wide(title);
    let mut buf = vec![0u16; 32768];
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filt.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = t.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_ALLOWMULTISELECT;
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return vec![];
    }
    // one file: its full path; several: the folder, then each name (each ends with a 0, the list with two)
    let parts: Vec<String> = buf.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
    match parts.len() {
        0 => vec![],
        1 => vec![std::path::PathBuf::from(&parts[0])],
        _ => parts[1..].iter().map(|n| std::path::Path::new(&parts[0]).join(n)).collect(),
    }
}

thread_local! {
    static DEFER: std::cell::RefCell<Vec<Box<dyn FnOnce()>>> = std::cell::RefCell::new(Vec::new());
}

/// Queue work (usually a modal dialog) to run outside the app borrow.
pub fn defer(f: Box<dyn FnOnce()>) {
    DEFER.with(|d| d.borrow_mut().push(f));
}

/// the file dialog (and deferred dialogs), once the app's tick is done with (they run a message loop of their own)
pub fn pick_pending(owner: HWND) {
    let fs: Vec<Box<dyn FnOnce()>> = DEFER.with(|d| std::mem::take(&mut *d.borrow_mut()));
    for f in fs {
        f();
    }
    if let Some(sid) = PICK_CARDS.with(|p| p.borrow_mut().take()) {
        let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default();
        let types = [("Notes", "*.pdf;*.docx;*.pptx;*.txt;*.md;*.rtf;*.html"), ("All files", "*.*")];
        if let Some(p) = crate::voicehost::open_file(owner, "Pick your notes", &home, &types) {
            crate::win::with_fox(move |fox, _| fox.cards_from_file(p, &sid));
        }
    }
    if !PICK.with(|p| std::mem::take(&mut *p.borrow_mut())) {
        return;
    }
    let fs = pick_files(owner);
    if !fs.is_empty() {
        crate::win::with_fox(move |fox, t| fox.import_files(t, fs));
    }
}

/// os.startfile(target): true when Windows opened it
fn startfile(t: &str) -> bool {
    let w: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let r = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), w.as_ptr(), std::ptr::null(),
                                                     std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL)
    };
    r as isize > 32
}

/// Companion::open_app_hook: open_app's Windows half
pub fn open_app_hook(n: &str, raw: &str) -> String {
    let roots = || {
        let pd = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        let ad = std::env::var("APPDATA").unwrap_or_default();
        let sub = ["Microsoft", "Windows", "Start Menu", "Programs"];
        let mk = |b: &str| sub.iter().fold(std::path::PathBuf::from(b), |p, s| p.join(s));
        zenko_desktop::apps::start_menu_apps(&[mk(&pd), mk(&ad)])
    };
    zenko_desktop::apps::open_app_with(n, raw, &roots, &mut |t| startfile(t), &mut |u| crate::toolwins::open_url(u))
}
