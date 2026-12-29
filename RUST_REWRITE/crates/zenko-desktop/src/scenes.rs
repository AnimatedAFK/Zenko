//! The two full-screen shrine scenes on Windows: the cinematic focus scene that covers the screen while a session
//! runs, and the living wallpaper behind the desktop icons. Each has its own thread and window, so they stay smooth
//! whatever the rest of the app is doing; the picture itself comes from worldfx.rs (lib). The main thread talks to
//! them through `focus_*` and `wall_*` below.

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmFlush, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetSystemPowerStatus,
                                        SYSTEM_POWER_STATUS, SetThreadExecutionState};
use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, DESKTOP_READOBJECTS, OpenInputDesktop};
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use zenko_desktop::world::Scene;
use zenko_desktop::worldfx::*;

/// How the world looks now; the main thread keeps it fresh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub weather: Option<i64>,
    pub season: String,
    pub month: u32,
    pub tint: [u8; 3],
    pub festive: u8,
    /// keep the wallpaper moving on battery too
    pub on_battery: bool,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

pub fn set_look(l: Look) {
    let mut g = LOOK.lock().unwrap();
    if g.as_ref() != Some(&l) {
        *g = Some(l);
    }
}

fn look() -> Look {
    LOOK.lock().unwrap().clone().unwrap_or_default()
}

fn local_hour() -> f64 {
    let (_, _, _, h, m, s) = zenko_desktop::local_now();
    h as f64 + m as f64 / 60.0 + s as f64 / 3600.0
}

fn moon_days() -> f32 {
    zenko_desktop::rewards::moon_age(zenko_desktop::unix_now() + zenko_desktop::local_offset_pub() as f64) as f32
}

unsafe fn class(name: &str, proc_: WNDPROC, cursor: bool) -> Vec<u16> {
    let cls = crate::gdi::wide(name);
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: proc_,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(std::ptr::null()),
            hIcon: crate::dialog::res_icon(true),
            hCursor: if cursor { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) } else { std::ptr::null_mut() },
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: crate::dialog::res_icon(false),
        };
        RegisterClassExW(&wc);
    }
    cls
}

/// the finished frame straight onto the window
unsafe fn show(hwnd: HWND, st: &Stage) {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = st.p.w as i32;
        bi.bmiHeader.biHeight = -(st.p.h as i32);
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let dc = GetDC(hwnd);
        if !dc.is_null() {
            SetDIBitsToDevice(dc, 0, 0, st.p.w as u32, st.p.h as u32, 0, 0, 0, st.p.h as u32, st.frame.as_ptr() as _, &bi,
                              DIB_RGB_COLORS);
            ReleaseDC(hwnd, dc);
        }
    }
}

unsafe fn pump() {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

/// wait up to `d`, still answering window messages
unsafe fn rest(d: Duration) {
    unsafe {
        MsgWaitForMultipleObjects(0, std::ptr::null(), 0, d.as_millis() as u32, QS_ALLINPUT);
        pump();
    }
}

/// until the screen's next refresh
unsafe fn vsync() {
    unsafe {
        let t = Instant::now();
        if DwmFlush() != 0 || t.elapsed() < Duration::from_micros(200) {
            std::thread::sleep(Duration::from_millis(4));
        }
    }
}

// ---- the focus scene ------------------------------------------------------------------------------------------------

static FOCUS_ON: AtomicBool = AtomicBool::new(false);
static FOCUS_FRONT: AtomicBool = AtomicBool::new(false);
static FOCUS_CLOSE: AtomicBool = AtomicBool::new(false);
static PAUSE: AtomicBool = AtomicBool::new(false);
/// the session now, and when it was told
static TIMER: Mutex<Option<(Timer, Instant)>> = Mutex::new(None);
/// when the session finished
static DONE: Mutex<Option<Instant>> = Mutex::new(None);

pub fn focus_open(t: Timer) {
    *TIMER.lock().unwrap() = Some((t, Instant::now()));
    *DONE.lock().unwrap() = None;
    FOCUS_CLOSE.store(false, Relaxed);
    if !FOCUS_ON.swap(true, Relaxed) {
        std::thread::spawn(|| {
            // whatever goes wrong in here, the flags are put back so the desktop fox returns
            let _ = std::panic::catch_unwind(|| unsafe { focus_run() });
            FOCUS_FRONT.store(false, Relaxed);
            FOCUS_ON.store(false, Relaxed);
        });
    }
}

pub fn focus_is_open() -> bool {
    FOCUS_ON.load(Relaxed)
}

/// the scene is open and it is the window you're looking at
pub fn focus_front() -> bool {
    FOCUS_FRONT.load(Relaxed)
}

pub fn focus_timer(t: Timer) {
    *TIMER.lock().unwrap() = Some((t, Instant::now()));
}

/// the session is over: finished (she wakes up and is happy, then the scene fades) or stopped (it fades now)
pub fn focus_end(done: bool) {
    if done {
        DONE.lock().unwrap().get_or_insert_with(Instant::now);
    } else {
        FOCUS_CLOSE.store(true, Relaxed);
    }
}

/// Space was pressed in the scene: pause or go on
pub fn take_pause() -> bool {
    PAUSE.swap(false, Relaxed)
}

thread_local! {
    /// the last sign of life in the scene, and whether the pointer hides now
    static STIR: RefCell<(Option<Instant>, (i32, i32))> = const { RefCell::new((None, (0, 0))) };
}

const STIR_SECS: f64 = 4.0;

fn stirred() -> f64 {
    STIR.with(|s| s.borrow().0.map_or(1e9, |t| t.elapsed().as_secs_f64()))
}

fn stir() {
    STIR.with(|s| s.borrow_mut().0 = Some(Instant::now()));
}

unsafe extern "system" fn focus_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONUP | WM_RBUTTONUP | WM_CLOSE => {
                FOCUS_CLOSE.store(true, Relaxed);
                0
            }
            WM_KEYDOWN => {
                match wp as u16 {
                    VK_ESCAPE => FOCUS_CLOSE.store(true, Relaxed),
                    // (bit 30: the key was already down)
                    VK_SPACE if lp & (1 << 30) == 0 => {
                        PAUSE.store(true, Relaxed);
                        stir();
                    }
                    _ => stir(),
                }
                0
            }
            WM_MOUSEMOVE => {
                // Windows sends moves by itself when windows change: only a real one counts
                let at = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
                let moved = STIR.with(|s| {
                    let mut s = s.borrow_mut();
                    let far = (at.0 - s.1.0).abs() + (at.1 - s.1.1).abs() > 6;
                    if far {
                        s.1 = at;
                    }
                    far
                });
                if moved {
                    stir();
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
                }
                0
            }
            WM_SETCURSOR => {
                SetCursor(if stirred() < STIR_SECS { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) } else { std::ptr::null_mut() });
                1
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(hwnd, std::ptr::null());
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn focus_run() {
    unsafe {
        // real pixels on every screen, whatever its scaling
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // the screen the pointer is on
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut mi) == 0 {
            return;
        }
        let r = mi.rcMonitor;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 320 || h < 240 {
            return;
        }
        let l = look();
        let snow = sky_of(l.weather, &l.season).0 == "snow" && l.weather.is_some();
        let (hour, falls) = (21.5, if snow { Weather::Snow } else { Weather::Rain });
        let sc = Scene { hour, month: l.month.max(1), weather: if snow { "snow" } else { "rain" }.into(), festive: l.festive,
                         tint: l.tint, moon: false };
        let mut pic = Painted::shrine(w as usize, h as usize, &sc);
        pic.vignette(0.8);
        let mut st = Stage::new(pic);
        let cls = class("ZenkoRustFocus", Some(focus_proc), false);
        let title = crate::gdi::wide("Zenko focus scene");
        let hwnd = CreateWindowExW(WS_EX_LAYERED, cls.as_ptr(), title.as_ptr(), WS_POPUP, r.left, r.top, w, h,
                                   std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
        if hwnd.is_null() {
            return;
        }
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        stir();
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        // the display stays on while the scene is up (you may be writing on paper for an hour)
        SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        let u = h as f32 / 1080.0;
        let t0 = Instant::now();
        let mut last: Option<Instant> = None;
        let mut closing: Option<Instant> = None;
        let mut texts: Option<((String, String), Label, Label)> = None;
        let hint = Label::new("Click or press Esc for your desktop, Space to pause. The timer keeps going.", 21.0 * u, Face::Sans);
        let (mut fade, mut hints, mut dim) = (-1i32, 1.0f32, 1.0f32);
        let big = w as i64 * h as i64 > 3_000_000;
        loop {
            pump();
            if IsWindow(hwnd) == 0 {
                break;
            }
            let front = GetForegroundWindow() == hwnd;
            FOCUS_FRONT.store(front && closing.is_none(), Relaxed);
            let done = DONE.lock().unwrap().map(|d| d.elapsed().as_secs_f64());
            if closing.is_none() && (FOCUS_CLOSE.load(Relaxed) || done.is_some_and(|d| d > clip_len("wake") + 5.0)) {
                closing = Some(Instant::now());
            }
            // half speed on very big screens, slower still when something else is in front
            let gap = if closing.is_none() && !front { 0.12 } else if big { 1.0 / 24.0 } else { 1.0 / 31.0 };
            if last.is_some_and(|l| l.elapsed().as_secs_f64() < gap - 0.004) {
                vsync();
                continue;
            }
            let dt = last.map_or(0.0, |l| l.elapsed().as_secs_f32()).min(0.2);
            last = Some(Instant::now());
            let t = t0.elapsed().as_secs_f64();
            let tm = {
                let g = TIMER.lock().unwrap();
                let (mut tm, at) = g.clone().unwrap_or((Timer::default(), Instant::now()));
                if !tm.paused && done.is_none() {
                    // the app counts once a second; in between the moon glides on
                    tm.elapsed = (tm.elapsed + at.elapsed().as_secs_f64().min(1.0)).min(tm.planned);
                }
                tm
            };
            let share = if done.is_some() { 1.0 } else { tm.share() };
            let (mx, my) = moon_arc(w as usize, h as usize, share);
            dim += ((if tm.paused { 0.35 } else { 1.0 }) - dim) * (dt * 1.5).min(1.0);
            let bed = st.bed().0;
            st.draw(&Shot { t, hour, weather: falls, moon: Some((mx, my, 14.76)), moon_dim: dim,
                            fox: Some(focus_fox(t, done, bed)), fire: 1.0, umbrella: 1.0, foxfire: 0.0 });
            let key = (if done.is_some() { "Done!".to_string() } else { tm.left() }, tm.note());
            if texts.as_ref().is_none_or(|x| x.0 != key) {
                let (a, b) = (Label::new(&key.0, 58.0 * u, Face::Display), Label::new(&key.1, 23.0 * u, Face::Sans));
                texts = Some((key, a, b));
            }
            let awake = stirred() < STIR_SECS || tm.paused || done.is_some();
            hints += ((if awake { 1.0 } else { 0.0 }) - hints) * (dt * 2.5).min(1.0);
            if let Some((_, a, b)) = &texts {
                let (x, ink) = ((w as f32) - 60.0 * u, [250, 240, 218]);
                st.label(a, x, h as f32 - 138.0 * u, true, ink, 0.42 + 0.5 * hints);
                st.label(b, x, h as f32 - 68.0 * u, true, ink, 0.30 + 0.5 * hints);
                if hints > 0.02 {
                    st.label(&hint, 60.0 * u, h as f32 - 66.0 * u, false, ink, 0.62 * hints);
                }
            }
            show(hwnd, &st);
            let a = match closing {
                Some(c) => 1.0 - c.elapsed().as_secs_f32() / 0.6,
                None => smooth(t as f32 / 1.8),
            };
            let a = (a.clamp(0.0, 1.0) * 255.0) as i32;
            if a != fade {
                fade = a;
                SetLayeredWindowAttributes(hwnd, 0, a as u8, LWA_ALPHA);
            }
            if closing.is_some() && a == 0 {
                break;
            }
            if stirred() > STIR_SECS && front {
                SetCursor(std::ptr::null_mut());
            }
        }
        SetThreadExecutionState(ES_CONTINUOUS);
        DestroyWindow(hwnd);
        pump();
    }
}

// ---- the living wallpaper -------------------------------------------------------------------------------------------

static WALL_WANT: AtomicBool = AtomicBool::new(false);
static WALL_ALIVE: AtomicBool = AtomicBool::new(false);
static WALL_SEEN: AtomicBool = AtomicBool::new(false);
static WALL_FAILED: AtomicBool = AtomicBool::new(false);
/// Zenko is in the painting: since when, and when she was called back out
static VISIT: Mutex<Option<(Instant, Visit, Option<Instant>)>> = Mutex::new(None);

pub fn wall_set(on: bool) {
    WALL_WANT.store(on, Relaxed);
    if on && !WALL_ALIVE.swap(true, Relaxed) {
        std::thread::spawn(|| {
            let _ = std::panic::catch_unwind(|| unsafe { wall_run() });
            WALL_SEEN.store(false, Relaxed);
            WALL_ALIVE.store(false, Relaxed);
            *VISIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        });
    }
}

/// some of the desktop shows, and the painting is moving on it
pub fn wall_seen() -> bool {
    WALL_SEEN.load(Relaxed)
}

/// Windows wouldn't let the painting go behind the icons (told once)
pub fn wall_failed() -> bool {
    WALL_FAILED.swap(false, Relaxed)
}

pub fn visit_start(v: Visit) {
    *VISIT.lock().unwrap() = Some((Instant::now(), v, None));
}

pub fn visiting() -> bool {
    VISIT.lock().unwrap().as_ref().is_some_and(|v| v.2.is_none())
}

/// she's needed on the desktop: she fades out of the painting at once
pub fn visit_recall() {
    if let Some(v) = VISIT.lock().unwrap().as_mut() {
        v.2.get_or_insert_with(Instant::now);
    }
}

/// the app is closing
pub fn quit() {
    WALL_WANT.store(false, Relaxed);
    FOCUS_CLOSE.store(true, Relaxed);
    let t = Instant::now();
    while (WALL_ALIVE.load(Relaxed) || FOCUS_ON.load(Relaxed)) && t.elapsed() < Duration::from_millis(900) {
        std::thread::sleep(Duration::from_millis(15));
    }
}

unsafe extern "system" fn wall_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(hwnd, std::ptr::null());
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// Explorer's desktop windows: what the painting hangs in, the window it goes right under (or the top), and whether
/// this is the "raised" desktop of Windows 11 24H2 and later.
struct Desk {
    parent: HWND,
    under: HWND,
    raised: bool,
}

unsafe extern "system" fn find_defview(h: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let d = crate::gdi::wide("SHELLDLL_DefView");
        let v = FindWindowExW(h, std::ptr::null_mut(), d.as_ptr(), std::ptr::null());
        if v.is_null() {
            return 1;
        }
        *(lp as *mut (HWND, HWND)) = (h, v);
        0
    }
}

unsafe fn desk() -> Option<Desk> {
    unsafe {
        let (pn, ww) = (crate::gdi::wide("Progman"), crate::gdi::wide("WorkerW"));
        let progman = FindWindowW(pn.as_ptr(), std::ptr::null());
        if progman.is_null() {
            return None;
        }
        let look = || {
            let mut f: (HWND, HWND) = (std::ptr::null_mut(), std::ptr::null_mut());
            EnumWindows(Some(find_defview), &mut f as *mut _ as LPARAM);
            let raised = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0 && f.0 == progman;
            // the layer that shows the picture: a child of Progman on the raised desktop, else the window after the icons'
            let layer = if raised { FindWindowExW(progman, std::ptr::null_mut(), ww.as_ptr(), std::ptr::null()) }
                        else if f.0 != progman && !f.0.is_null() { FindWindowExW(std::ptr::null_mut(), f.0, ww.as_ptr(), std::ptr::null()) }
                        else { std::ptr::null_mut() };
            (f.1, raised, layer)
        };
        let mut l = look();
        if l.2.is_null() {
            // ask Explorer (once) to put the wallpaper on a layer of its own, behind the icons
            let mut res = 0usize;
            SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, &mut res);
            for _ in 0..10 {
                l = look();
                if !l.2.is_null() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let (view, raised, layer) = l;
        if view.is_null() {
            return None;
        }
        if raised {
            Some(Desk { parent: progman, under: view, raised })
        } else if !layer.is_null() {
            Some(Desk { parent: layer, under: HWND_TOP, raised })
        } else {
            None
        }
    }
}

fn primary() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// the main screen's corner inside the parent, which may span several screens
unsafe fn place(hwnd: HWND, d: &Desk, (w, h): (i32, i32)) {
    unsafe {
        let mut o = POINT { x: 0, y: 0 };
        MapWindowPoints(std::ptr::null_mut(), d.parent, &mut o, 1);
        SetWindowPos(hwnd, d.under, o.x, o.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

unsafe fn hang(d: &Desk, size: (i32, i32)) -> Option<HWND> {
    unsafe {
        let cls = class("ZenkoRustWall", Some(wall_proc), true);
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if d.raised { WS_EX_LAYERED | WS_EX_TRANSPARENT } else { 0 };
        let hwnd = CreateWindowExW(ex, cls.as_ptr(), std::ptr::null(), WS_POPUP | WS_DISABLED, 0, 0, size.0, size.1,
                                   std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
        if hwnd.is_null() {
            return None;
        }
        if d.raised {
            // the raised desktop only shows layered children, and wants the alpha set before the move
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_DISABLED) as isize);
        if SetParent(hwnd, d.parent).is_null() || GetAncestor(hwnd, GA_PARENT) != d.parent {
            DestroyWindow(hwnd);
            return None;
        }
        place(hwnd, d, size);
        Some(hwnd)
    }
}

struct Cover {
    work: RECT,
    hit: bool,
}

unsafe extern "system" fn covers(h: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let c = &mut *(lp as *mut Cover);
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return 1;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TRANSPARENT != 0 {
            return 1; // click-through overlays (recorders, game bars)
        }
        let mut cls = [0u16; 32];
        let n = GetClassNameW(h, cls.as_mut_ptr(), 32).max(0) as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        if cls == "Progman" || cls == "WorkerW" {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut _, 4);
        let mut r: RECT = std::mem::zeroed();
        if cloaked != 0 || GetWindowRect(h, &mut r) == 0 {
            return 1;
        }
        let w = &c.work;
        if r.left <= w.left + 2 && r.top <= w.top + 2 && r.right >= w.right - 2 && r.bottom >= w.bottom - 2 {
            c.hit = true;
            return 0;
        }
        1
    }
}

/// nobody can see the desktop: a window fills the screen, or the PC is locked
unsafe fn hidden() -> bool {
    unsafe {
        let d = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if d.is_null() {
            return true;
        }
        CloseDesktop(d);
        let mut c = Cover { work: std::mem::zeroed(), hit: false };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut c.work as *mut RECT as *mut _, 0);
        EnumWindows(Some(covers), &mut c as *mut Cover as LPARAM);
        c.hit
    }
}

/// frames a second: full speed on mains, slower on battery when allowed there, else a still (0)
fn speed(on_battery: bool, big: bool) -> f64 {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let known = unsafe { GetSystemPowerStatus(&mut s) } != 0;
    if known && s.SystemStatusFlag == 1 {
        0.0 // battery saver
    } else if known && s.ACLineStatus == 0 {
        if on_battery { 12.0 } else { 0.0 }
    } else if big {
        15.0
    } else {
        24.0
    }
}

unsafe fn wall_run() {
    unsafe {
        // the same scaling mode as Explorer's desktop: hanging a window in one with another mode makes Windows switch
        // the whole app over
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut tries = 0;
        'hang: while WALL_WANT.load(Relaxed) {
            let size = primary();
            let hung = desk().and_then(|d| hang(&d, size).map(|h| (d, h)));
            let Some((d, hwnd)) = hung else {
                // Explorer may still be starting
                tries += 1;
                if tries == 6 {
                    WALL_FAILED.store(true, Relaxed);
                    return;
                }
                for _ in 0..25 {
                    if !WALL_WANT.load(Relaxed) {
                        return;
                    }
                    rest(Duration::from_millis(200));
                }
                continue;
            };
            tries = 0;
            let t0 = Instant::now();
            let mut painted: Option<(Look, i64)> = None;
            let mut stage: Option<Stage> = None;
            let (mut check, mut last): (Option<Instant>, Option<Instant>) = (None, None);
            let (mut fps, mut hid) = (0.0, false);
            let mut l = look();
            while WALL_WANT.load(Relaxed) {
                pump();
                if check.is_none_or(|c| c.elapsed().as_secs_f64() > 0.7) {
                    check = Some(Instant::now());
                    // Explorer restarted, or the screen changed: hang the picture again
                    if IsWindow(hwnd) == 0 || IsWindow(d.parent) == 0 || primary() != size {
                        WALL_SEEN.store(false, Relaxed);
                        visit_recall();
                        if IsWindow(hwnd) != 0 {
                            DestroyWindow(hwnd);
                        }
                        rest(Duration::from_millis(800));
                        continue 'hang;
                    }
                    if d.raised && GetWindow(d.under, GW_HWNDNEXT) != hwnd {
                        place(hwnd, &d, size); // something slid in between
                    }
                    l = look();
                    hid = hidden();
                    fps = speed(l.on_battery, size.0 as i64 * size.1 as i64 > 3_000_000);
                    WALL_SEEN.store(!hid && fps > 0.0 && stage.is_some(), Relaxed);
                }
                if hid {
                    rest(Duration::from_millis(300));
                    continue;
                }
                let gap = if fps > 0.0 { 1.0 / fps } else { 60.0 };
                if last.is_some_and(|q| q.elapsed().as_secs_f64() < gap - 0.004) {
                    if fps > 0.0 { vsync() } else { rest(Duration::from_millis(300)) }
                    continue;
                }
                last = Some(Instant::now());
                let hour = local_hour();
                let (falls, sky) = sky_of(l.weather, &l.season);
                let dark = night(hour);
                // painted again every five minutes, or when the weather or the theme changes
                let key = (l.clone(), (hour * 12.0) as i64);
                if painted.as_ref() != Some(&key) {
                    let sc = Scene { hour, month: l.month.max(1), weather: sky.into(), festive: l.festive, tint: l.tint,
                                     moon: (6.0..18.0).contains(&hour) };
                    let p = Painted::shrine(size.0 as usize, size.1 as usize, &sc);
                    match stage.as_mut() {
                        Some(s) => s.repaint(p),
                        None => stage = Some(Stage::new(p)),
                    }
                    painted = Some(key);
                }
                let Some(st) = stage.as_mut() else { continue };
                let moon = (!(6.0..18.0).contains(&hour)).then(|| (st.p.moon.0, st.p.moon.1, moon_days()));
                let mut shot = Shot { t: t0.elapsed().as_secs_f64(), hour, weather: Weather::of(falls, hour), moon, moon_dim: 1.0,
                                      fox: None, fire: 0.0, umbrella: 0.0, foxfire: 0.0 };
                {
                    let mut g = VISIT.lock().unwrap();
                    if let Some((at, v, back)) = g.as_ref() {
                        let out = back.map_or(0.0, |b| b.elapsed().as_secs_f32() / 0.5);
                        match v.at(at.elapsed().as_secs_f64(), st.p.ground, st.bed().0, st.zoom()) {
                            Some((mut f, ff, up)) if out < 1.0 && fps > 0.0 => {
                                f.alpha *= 1.0 - out;
                                let up = up * (1.0 - out);
                                shot.foxfire = ff.max(if back.is_some() { 1.0 - out } else { 0.0 });
                                shot.fire = if v.nap { up * dark } else { 0.0 };
                                shot.umbrella = if falls == "rain" { up } else { 0.0 };
                                shot.fox = Some(f);
                            }
                            _ => *g = None,
                        }
                    }
                }
                st.draw(&shot);
                show(hwnd, st);
            }
            WALL_SEEN.store(false, Relaxed);
            DestroyWindow(hwnd);
            pump();
            // your own wallpaper is still underneath, untouched: only ask for it to be drawn again
            RedrawWindow(d.parent, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
    }
}
