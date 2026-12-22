//! The painted world in the hub window (Dec 2026): the resting scenery under the pages, the camera's glide when a tab
//! changes, the layers' small shift with the mouse, and the opening scene. The pictures come from stage.rs and
//! opening.rs; this file keeps the clock and copies them to the screen.
//!
//! The back buffer always holds the window at rest. While something moves, frames are made in a second buffer of the
//! same size (`front`) and shown from there, so a moving frame never lays out or repaints a page.

use super::*;
use std::rc::Rc;
use zenko_desktop::opening::Opening;
use zenko_desktop::stage::{self, Stage, Still};
use zenko_desktop::ui::Scenery;

/// the camera's trip from one tab to the next (s)
const GLIDE_S: f64 = 0.62;
/// a moving frame dearer than this (ms) is made every second tick only; dearer than the second, the sway stops
const DEAR: (f64, f64) = (11.0, 30.0);

struct Glide {
    from: String,
    d: f32,
    t0: f64,
    /// the old page as it was on screen, and the scenery it was painted on
    page: Vec<u8>,
    still: Rc<Still>,
}

pub(super) struct Wd {
    stage: Stage,
    still: Rc<Still>,
    cam: (f32, f32),
    to: (f32, f32),
    moving: bool,
    sway: bool,
    cost: f64,
    tick: u32,
    glide: Option<Glide>,
    front: Option<(HDC, HBITMAP, i32, i32, *mut u8)>,
    festive: u8,
    festive_at: f64,
    open: Option<(Option<Opening>, Option<f64>)>,
}

impl Drop for Wd {
    fn drop(&mut self) {
        free(self.front.take());
    }
}

fn free(f: Option<(HDC, HBITMAP, i32, i32, *mut u8)>) {
    if let Some((dc, bmp, ..)) = f {
        unsafe {
            DeleteDC(dc);
            DeleteObject(bmp as _);
        }
    }
}

fn cfg(key: &str) -> bool {
    crate::win::with_fox(|fox, _| fox.cfg.b(key, false)).unwrap_or(false)
}

/// how festive the world is: a step for each part of the exams that is behind you
fn festive() -> u8 {
    let now_l = zenko_desktop::unix_now() + zenko_desktop::local_offset_pub() as f64;
    let (done, all) = stage::exams(&zenko_desktop::plan::load_deadlines(), now_l);
    zenko_desktop::world::festive_of(done, all)
}

fn scene(x: &HubW, fest: u8) -> zenko_desktop::world::Scene {
    let (_, month, _, hh, mm, _) = zenko_desktop::local_now();
    stage::scene_now(hh, mm, month, x.ctx.sky, x.ctx.seasons, x.ctx.weather.as_deref(), fest, &x.hub.t.night)
}

fn put_scenery(x: &mut HubW, img: Rc<Still>) {
    let (root, clear) = (x.hub.ids.stage, [x.hub.t.paper.clone(), x.hub.t.banner.clone()]);
    x.hub.ui.scenery = Some(Scenery { root, img, clear });
}

/// the scenery under the page made right for the window's size, the page, the hour and the theme; while the window's
/// edge is being dragged the last picture is only stretched
pub(super) fn sync(x: &mut HubW) {
    if !x.hub.t.world {
        return;
    }
    let r = stage_box(x);
    if let Some(wd) = x.wd.as_ref().filter(|_| x.rs.is_some()) {
        if (wd.still.w as i32, wd.still.h as i32) != (r.2, r.3) {
            let img = Rc::new(wd.still.stretch(r.2.max(1) as usize, r.3.max(1) as usize));
            put_scenery(x, img);
        }
        return;
    }
    sync_full(x);
}

/// ... painted for real (the size has settled)
pub(super) fn sync_full(x: &mut HubW) {
    if !x.hub.t.world {
        return;
    }
    let r = stage_box(x);
    let page = x.hub.side.page.clone().unwrap_or_default();
    if r.2 < 2 || r.3 < 2 || page.is_empty() {
        return;
    }
    let (w, h) = (r.2 as usize, r.3 as usize);
    let n = now(x);
    let fest = match &x.wd {
        Some(wd) if n < wd.festive_at => wd.festive,
        _ => festive(),
    };
    let sc = scene(x, fest);
    let head = stage::heading_h(x.hub.zk_f);
    let paper = zenko_art::palette::hex_rgb(&x.hub.t.paper);
    if x.wd.is_none() {
        let mut stage = Stage::new(w, h, head, sc.clone(), paper, true);
        let still = stage.still(&page, (0.0, 0.0));
        x.wd = Some(Wd { stage, still, cam: (0.0, 0.0), to: (0.0, 0.0), moving: false, sway: cfg("world_sway"), cost: 0.0, tick: 0,
                         glide: None, front: None, festive: fest, festive_at: n + 60.0, open: None });
    }
    let wd = x.wd.as_mut().unwrap();
    if n >= wd.festive_at {
        wd.festive_at = n + 60.0;
        wd.sway = cfg("world_sway");
    }
    wd.festive = fest;
    let new = wd.stage.set(w, h, head, &sc, paper);
    if new {
        wd.moving = false;
    }
    if new || wd.still.place != page || (wd.still.w, wd.still.h) != (w, h) {
        if new {
            wd.glide = None;
        }
        wd.still = wd.stage.still(&page, wd.cam);
    }
    let img = wd.still.clone();
    if x.hub.ui.scenery.as_ref().map(|s| &s.img) != Some(&img) {
        put_scenery(x, img);
    }
}

/// a setting of the world was changed on the Settings page
pub(super) fn settings(x: &mut HubW) {
    let s = cfg("world_sway");
    if let Some(wd) = x.wd.as_mut() {
        wd.sway = s;
        wd.cost = 0.0;
        if !s {
            wd.to = (0.0, 0.0);
        }
    }
}

/// the mouse rests on a tab: its place is painted ahead, so the glide starts at once
pub(super) fn ahead(x: &mut HubW, page: &str) {
    if let Some(wd) = x.wd.as_mut() {
        wd.stage.ahead(page);
    }
}

/// the window's second buffer, made again after a resize
fn front(x: &mut HubW) -> Option<*mut u8> {
    let (w, h) = (x.hub.ui.ws[0].w, x.hub.ui.ws[0].h);
    let hwnd = x.hwnd;
    let wd = x.wd.as_mut()?;
    if wd.front.map(|f| (f.2, f.3)) != Some((w, h)) {
        free(wd.front.take());
        unsafe {
            let dc = GetDC(hwnd);
            let mdc = CreateCompatibleDC(dc);
            let (bmp, bits) = crate::uiwin::dib(dc, w, h);
            ReleaseDC(hwnd, dc);
            if bits.is_null() {
                DeleteDC(mdc);
                return None;
            }
            SelectObject(mdc, bmp as _);
            wd.front = Some((mdc, bmp, w, h, bits));
        }
    }
    wd.front.map(|f| f.4)
}

/// the back buffer's pixels, when it fits the window
fn back(x: &HubW) -> Option<(&'static [u8], usize)> {
    let (_, _, w, h, bits) = x.back?;
    if (w, h) != (x.hub.ui.ws[0].w, x.hub.ui.ws[0].h) || bits.is_null() {
        return None;
    }
    // (the bitmap lives until it is replaced in paint(), never while a frame is made)
    Some((unsafe { std::slice::from_raw_parts(bits, (w * h * 4) as usize) }, w as usize * 4))
}

/// a tab change begins: the page on screen is kept (show() has not touched it yet)
pub(super) fn leave(x: &mut HubW) -> Option<(Vec<u8>, Rc<Still>, String)> {
    let r = stage_box(x);
    let (b, ps) = back(x)?;
    let wd = x.wd.as_ref()?;
    let page = wd.still.place.clone();
    if (wd.still.w as i32, wd.still.h as i32) != (r.2, r.3) {
        return None;
    }
    unsafe { GdiFlush() };
    let mut v = Vec::with_capacity((r.2 * r.3 * 4) as usize);
    for y in r.1..r.1 + r.3 {
        let o = y as usize * ps + r.0 as usize * 4;
        v.extend_from_slice(&b[o..o + r.2 as usize * 4]);
    }
    Some((v, wd.still.clone(), page))
}

/// ... and the new page is painted at rest into the back buffer: the glide starts
pub(super) fn arrive(x: &mut HubW, old: (Vec<u8>, Rc<Still>, String), d: i32) {
    unsafe { render_back(x) };
    let t0 = now(x);
    if let Some(wd) = x.wd.as_mut() {
        wd.glide = Some(Glide { from: old.2, d: d as f32, t0, page: old.0, still: old.1 });
        wd.moving = false;
    }
    glide_frame(x, 0.0);
}

/// the stage part of `front` at `t` of the glide (or, with none, at the camera's place)
fn glide_frame(x: &mut HubW, t: f64) {
    let r = stage_box(x);
    let Some((b, ps)) = back(x) else { return };
    let page = x.hub.side.page.clone().unwrap_or_default();
    let (w, h) = (x.hub.ui.ws[0].w, x.hub.ui.ws[0].h);
    let Some(bits) = front(x) else { return };
    let wd = x.wd.as_mut().unwrap();
    if (wd.still.w as i32, wd.still.h as i32) != (r.2, r.3) {
        return;
    }
    unsafe { GdiFlush() };
    let at = r.1 as usize * ps + r.0 as usize * 4;
    let buf = &mut unsafe { std::slice::from_raw_parts_mut(bits, (w * h * 4) as usize) }[at..];
    match &wd.glide {
        Some(g) => {
            let (e, a_old, a_new, dy) = stage::glide_at(t);
            wd.stage.frame(&page, Some((&g.from, g.d, e)), wd.cam, buf, ps);
            stage::over(buf, ps, &g.page, r.2 as usize * 4, &g.still, a_old, 0);
            stage::over(buf, ps, &b[at..], ps, &wd.still, a_new, dy);
        }
        None => {
            wd.stage.frame(&page, None, wd.cam, buf, ps);
            stage::over(buf, ps, &b[at..], ps, &wd.still, 255, 0);
        }
    }
}

/// the part of the window that is shown from `front` now
pub(super) fn live(x: &HubW) -> Option<(HDC, (i32, i32, i32, i32))> {
    let wd = x.wd.as_ref()?;
    let f = wd.front?;
    if (f.2, f.3) != (x.hub.ui.ws[0].w, x.hub.ui.ws[0].h) {
        return None;
    }
    if wd.open.is_some() {
        return Some((f.0, (0, 0, f.2, f.3)));
    }
    (wd.glide.is_some() || wd.moving).then(|| (f.0, stage_box(x)))
}

unsafe fn show_front(x: &HubW) {
    if let Some((fdc, r)) = live(x) {
        unsafe {
            let dc = GetDC(x.hwnd);
            BitBlt(dc, r.0, r.1, r.2, r.3, fdc, r.0, r.1, SRCCOPY);
            ReleaseDC(x.hwnd, dc);
        }
    }
}

/// the tab change is over (or cut short by the next one): the back buffer holds the finished page
pub(super) fn end_glide(x: &mut HubW) {
    if x.wd.as_mut().is_some_and(|wd| wd.glide.take().is_some()) {
        unsafe { InvalidateRect(x.hwnd, std::ptr::null(), 0) };
    }
}

pub(super) fn gliding(x: &HubW) -> bool {
    x.wd.as_ref().is_some_and(|w| w.glide.is_some() || w.open.is_some())
}

/// the mouse is at (mx, my) in the window (None: it left)
pub(super) fn mouse(x: &mut HubW, at: Option<(i32, i32)>) {
    let (w, h) = x.size;
    let still = x.slide_s.is_none() || x.hub.side.page.as_deref() == Some("notebook");
    if let Some(wd) = x.wd.as_mut() {
        wd.to = match at {
            Some((mx, my)) if wd.sway && !still && wd.cost < DEAR.1 => stage::aim(mx, my, w, h),
            _ => (0.0, 0.0),
        };
    }
}

/// one timer tick: a frame of whatever moves
pub(super) fn step(x: &mut HubW, n: f64, dt: f64) {
    if x.wd.is_none() || x.minimized {
        return;
    }
    if x.wd.as_ref().unwrap().open.is_some() {
        opening_frame(x, n);
        return;
    }
    if let Some(t0) = x.wd.as_ref().unwrap().glide.as_ref().map(|g| g.t0) {
        let t = (n - t0) / GLIDE_S;
        if t >= 1.0 {
            end_glide(x);
        } else {
            glide_frame(x, t);
            unsafe { show_front(x) };
        }
        return;
    }
    if x.rs.is_some() || x.drag.is_some() {
        return;
    }
    let wd = x.wd.as_mut().unwrap();
    wd.tick = wd.tick.wrapping_add(1);
    let skip = wd.cost > DEAR.0 && wd.tick % 2 == 1;
    if skip {
        return;
    }
    let dt = if wd.cost > DEAR.0 { dt * 2.0 } else { dt };
    match stage::ease(wd.cam, wd.to, dt as f32) {
        Some(cam) => {
            wd.cam = cam;
            wd.moving = true;
            let t0 = std::time::Instant::now();
            glide_frame(x, 0.0);
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            let wd = x.wd.as_mut().unwrap();
            wd.cost += (ms - wd.cost) * 0.15;
            if wd.cost >= DEAR.1 {
                wd.to = (0.0, 0.0);
            }
            unsafe { show_front(x) };
        }
        None if wd.moving => {
            // at rest: the page is painted properly on the scenery as it lies now (damage() sees the new picture)
            wd.moving = false;
            let page = wd.still.place.clone();
            wd.still = wd.stage.still(&page, wd.cam);
            let img = wd.still.clone();
            put_scenery(x, img);
        }
        None => {}
    }
}

/// the opening scene: once for each start of the app, or when the Settings page asks for it
pub(super) fn opening_start(x: &mut HubW, asked: bool) {
    static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !asked && (PLAYED.swap(true, std::sync::atomic::Ordering::Relaxed) || x.slide_s.is_none() || !cfg("opening_scene")) {
        return;
    }
    end_glide(x);
    let fest = x.wd.as_ref().map(|w| w.festive).unwrap_or(0);
    let sc = scene(x, fest);
    let (w, h) = (x.hub.ui.ws[0].w.max(1) as usize, x.hub.ui.ws[0].h.max(1) as usize);
    if front(x).is_none() {
        return;
    }
    let mut o = Opening::new(w, h, &sc, true);
    let bits = x.wd.as_ref().unwrap().front.unwrap().4;
    let buf = unsafe { std::slice::from_raw_parts_mut(bits, w * h * 4) };
    // (its first frame is all mist, so no page is needed yet)
    let none = vec![0u8; w * 4];
    o.frame(0.0, buf, w * 4, (&none, 0));
    let wd = x.wd.as_mut().unwrap();
    wd.moving = false;
    wd.open = Some((Some(o), None));
}

fn opening_frame(x: &mut HubW, n: f64) {
    let Some(b) = back(x) else { return };
    let size = (x.hub.ui.ws[0].w as usize, x.hub.ui.ws[0].h as usize);
    let wd = x.wd.as_mut().unwrap();
    let Some((o, t0)) = wd.open.as_mut() else { return };
    let t0 = *t0.get_or_insert(n);
    let (Some(o), Some(f)) = (o.as_mut(), wd.front) else { return };
    let go = o.size() == size && (f.2 as usize, f.3 as usize) == size && {
        unsafe { GdiFlush() };
        let buf = unsafe { std::slice::from_raw_parts_mut(f.4, size.0 * size.1 * 4) };
        o.frame(n - t0, buf, b.1, b)
    };
    if go {
        unsafe { show_front(x) };
    } else {
        opening_end(x);
    }
}

/// a click or a key: straight to the window. True when there was a scene to skip
pub(super) fn opening_end(x: &mut HubW) -> bool {
    let was = x.wd.as_mut().is_some_and(|w| w.open.take().is_some());
    if was {
        unsafe { InvalidateRect(x.hwnd, std::ptr::null(), 0) };
    }
    was
}
