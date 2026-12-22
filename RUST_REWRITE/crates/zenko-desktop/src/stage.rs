//! The painted world behind the hub's pages: which place shows, at what hour, dimmed so text stays easy to read; the
//! camera's glide from one place to the next, and the small shift of the layers with the mouse. Platform free: it
//! works on pixel buffers, the window (hubw.rs) only copies them to the screen.
//!
//! The window's back buffer always holds the page as it is at rest. For a moving frame the scenery is composed again
//! at the camera's place and the page's own pixels (those that differ from the resting scenery) are laid over it, so a
//! frame of motion never lays the page out or paints its text again.

use crate::world::{self, Layer, Scene, View, World};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// a finished picture of the scenery (four bytes a pixel), told apart by its number
#[derive(Clone, Debug)]
pub struct Still {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub bgr: bool,
    pub place: String,
    id: u64,
}

impl PartialEq for Still {
    fn eq(&self, o: &Still) -> bool {
        self.id == o.id
    }
}

impl Still {
    /// the picture pulled to another size (a stand-in while the window's edge is dragged)
    pub fn stretch(&self, w: usize, h: usize) -> Still {
        let (w, h) = (w.max(1), h.max(1));
        let cols: Vec<usize> = (0..w).map(|x| x * self.w / w * 4).collect();
        let mut px = vec![0u8; w * h * 4];
        for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
            let s = &self.px[y * self.h / h * self.w * 4..][..self.w * 4];
            for (d, c) in row.chunks_exact_mut(4).zip(&cols) {
                d.copy_from_slice(&s[*c..*c + 4]);
            }
        }
        Still { w, h, px, bgr: self.bgr, place: self.place.clone(), id: NEXT.fetch_add(1, Ordering::Relaxed) }
    }
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// how far the mouse shifts the nearest layer (px)
pub const SWAY: (f32, f32) = (18.0, 7.0);
/// how many places stay painted
const KEEP: usize = 3;

/// the height of a page's heading over the scenery (one line under the title), which is where the horizon lies
pub fn heading_h(zk_f: f64) -> f32 {
    (150.0 * zk_f / 1.07) as f32
}

pub struct Stage {
    view: View,
    scene: Scene,
    paper: [u8; 3],
    sky: Option<Arc<Layer>>,
    veil: Option<Arc<Layer>>,
    worlds: Vec<Arc<World>>,
    /// a place being painted on another thread, before it is needed
    soon: Option<(String, std::thread::JoinHandle<World>)>,
}

impl Stage {
    pub fn new(w: usize, h: usize, heading: f32, scene: Scene, paper: [u8; 3], bgr: bool) -> Stage {
        Stage { view: View::tab(w.max(1), h.max(1), heading.min(h.max(1) as f32 * 0.4).max(40.0), bgr), scene, paper, sky: None, veil: None, worlds: vec![], soon: None }
    }

    /// the size, the hour or the theme changed: true when the pictures have to be painted again
    pub fn set(&mut self, w: usize, h: usize, heading: f32, scene: &Scene, paper: [u8; 3]) -> bool {
        let n = Stage::new(w, h, heading, scene.clone(), paper, self.view.bgr);
        if n.view == self.view && n.scene == self.scene && n.paper == self.paper {
            return false;
        }
        *self = n;
        true
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// paint a place on another thread: it is probably shown next
    pub fn ahead(&mut self, place: &str) {
        if self.worlds.iter().any(|w| w.place == place) || self.soon.as_ref().is_some_and(|s| s.0 == place || !s.1.is_finished()) {
            return;
        }
        let sky = self.sky();
        let (p, v, s) = (place.to_string(), self.view, self.scene.clone());
        self.soon = Some((p.clone(), std::thread::spawn(move || world::paint_place(&p, &v, &s, &sky))));
    }

    fn sky(&mut self) -> Arc<Layer> {
        self.sky.get_or_insert_with(|| world::paint_sky(&self.view, &self.scene)).clone()
    }

    fn world(&mut self, place: &str) -> Arc<World> {
        if let Some(i) = self.worlds.iter().position(|w| w.place == place) {
            let w = self.worlds.remove(i);
            self.worlds.push(w.clone());
            return w;
        }
        let ready = if self.soon.as_ref().is_some_and(|s| s.0 == place) { self.soon.take().and_then(|s| s.1.join().ok()) } else { None };
        let sky = self.sky();
        let w = Arc::new(ready.unwrap_or_else(|| world::paint_place(place, &self.view, &self.scene, &sky)));
        self.worlds.push(w.clone());
        if self.worlds.len() > KEEP {
            self.worlds.remove(0);
        }
        w
    }

    fn veil(&mut self) -> Arc<Layer> {
        let (v, s, p) = (self.view, &self.scene, self.paper);
        self.veil.get_or_insert_with(|| Arc::new(world::paint_veil(&v, s, p))).clone()
    }

    /// the scenery at rest with the camera at `cam`
    pub fn still(&mut self, place: &str, cam: (f32, f32)) -> Rc<Still> {
        let v = self.view;
        let mut px = vec![0u8; v.w * v.h * 4];
        self.frame(place, None, cam, &mut px, v.w * 4);
        Rc::new(Still { w: v.w, h: v.h, px, bgr: v.bgr, place: place.into(), id: NEXT.fetch_add(1, Ordering::Relaxed) })
    }

    /// one moving frame into `buf`: the place, or the glide (from another place, +1 to the right / -1 to the left,
    /// how far along 0..1, already eased)
    pub fn frame(&mut self, place: &str, glide: Option<(&str, f32, f32)>, cam: (f32, f32), buf: &mut [u8], stride: usize) {
        let new = self.world(place);
        let old = glide.map(|g| (self.world(g.0), g.1, g.2));
        let veil = self.veil();
        let v = self.view;
        let mut jobs: Vec<(Arc<Layer>, (f32, f32), u32)> = vec![];
        match old {
            None => jobs.extend(new.layers.iter().map(|l| (l.clone(), (cam.0 * l.depth, cam.1 * l.depth), 255))),
            Some((old, d, e)) => {
                let trip = |dep: f32| v.w as f32 * 1.35 * dep.powf(1.35);
                let a_old = (255.0 * ((1.0 - e) / 0.45).clamp(0.0, 1.0)) as u32;
                let a_new = (255.0 * (e / 0.55).clamp(0.0, 1.0)) as u32;
                for name in ["sky", "moon", "far", "hills", "mid", "near", "front"] {
                    if let Some(l) = new.layers.iter().find(|l| l.name == name && l.depth < 0.1) {
                        // the sky and the moon stand still
                        jobs.push((l.clone(), (cam.0 * l.depth, cam.1 * l.depth), 255));
                        continue;
                    }
                    for (w, x, a) in [(&old, -d * e, a_old), (&new, d * (1.0 - e), a_new)] {
                        if let Some(l) = w.layers.iter().find(|l| l.name == name && l.depth >= 0.1) {
                            jobs.push((l.clone(), (x * trip(l.depth) + cam.0 * l.depth, cam.1 * l.depth), a));
                        }
                    }
                }
            }
        }
        jobs.push((veil, (0.0, 0.0), 255));
        bands(buf, stride, v.h, |y0, y1, part| {
            for (l, off, a) in &jobs {
                l.blend_rows(part, stride, v, *off, *a, y0, y1);
            }
        });
    }
}

/// `f(first row, end row, those rows)` over the picture in a few bands at once
pub(crate) fn bands(buf: &mut [u8], stride: usize, h: usize, f: impl Fn(usize, usize, &mut [u8]) + Sync) {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let n = if h * stride < 1_200_000 { 1 } else { cores.clamp(1, 4) };
    let step = h.div_ceil(n);
    if n == 1 {
        f(0, h, buf);
        return;
    }
    std::thread::scope(|s| {
        for (i, part) in buf[..h * stride].chunks_mut(step * stride).enumerate() {
            let f = &f;
            s.spawn(move || f(i * step, (i * step + part.len() / stride).min(h), part));
        }
    });
}

/// lay a page over the scenery already in `dst`: the pixels of `page` (the window's back buffer from the stage's top
/// left on, `ps` bytes a row) that differ from the resting scenery `still` it was painted on, faded to `alpha` and
/// moved down by `dy`
pub fn over(dst: &mut [u8], ds: usize, page: &[u8], ps: usize, still: &Still, alpha: u32, dy: i32) {
    let (w, h) = (still.w, still.h);
    if alpha == 0 {
        return;
    }
    bands(dst, ds, h, |y0, y1, part| {
        for y in y0..y1 {
            let sy = y as i32 - dy;
            if sy < 0 || sy >= h as i32 {
                continue;
            }
            let sy = sy as usize;
            let d = &mut part[(y - y0) * ds..(y - y0) * ds + w * 4];
            let s = &page[sy * ps..sy * ps + w * 4];
            let b = &still.px[sy * w * 4..(sy + 1) * w * 4];
            for ((d, s), b) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)).zip(b.chunks_exact(4)) {
                let same = s[0] == b[0] && s[1] == b[1] && s[2] == b[2];
                let a = if same { 0 } else { alpha + (alpha >> 7) };
                for c in 0..3 {
                    d[c] = ((s[c] as u32 * a + d[c] as u32 * (256 - a)) >> 8) as u8;
                }
            }
        }
    });
}

/// where the camera wants to be for the mouse at (mx, my) in a window of w x h
pub fn aim(mx: i32, my: i32, w: i32, h: i32) -> (f32, f32) {
    let k = |v: i32, n: i32| ((v as f32 / n.max(1) as f32) * 2.0 - 1.0).clamp(-1.0, 1.0);
    (-k(mx, w) * SWAY.0, -k(my, h) * SWAY.1)
}

/// the camera eased towards `to` over `dt` seconds; None when it has arrived
pub fn ease(cam: (f32, f32), to: (f32, f32), dt: f32) -> Option<(f32, f32)> {
    let (dx, dy) = (to.0 - cam.0, to.1 - cam.1);
    if dx.abs() < 0.35 && dy.abs() < 0.35 {
        return None;
    }
    let k = 1.0 - (-dt / 0.16).exp();
    Some((cam.0 + dx * k, cam.1 + dy * k))
}

/// the page change's timing at `t` (0..1): (the camera's eased way, the old page's strength, the new page's, how far
/// the new page still has to rise)
pub fn glide_at(t: f64) -> (f32, u32, u32, i32) {
    let t = t.clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    let old = 1.0 - (t / 0.28).min(1.0);
    let n = ((t - 0.22) / 0.6).clamp(0.0, 1.0);
    let n = 1.0 - (1.0 - n) * (1.0 - n);
    (e as f32, (old * 255.0) as u32, (n * 255.0) as u32, ((1.0 - n) * 14.0).round() as i32)
}

/// the scene for the app's state now; the hour in quarter steps, so it is painted again four times an hour
pub fn scene_now(hour: u32, minute: u32, month: u32, sky: bool, seasons: bool, weather: Option<&str>, festive: u8, night: &str) -> Scene {
    Scene {
        hour: if sky { hour as f64 + (minute / 15) as f64 * 0.25 } else { 22.0 },
        month: if seasons { month } else { 7 },
        // (the app's "weather" can also be a season's particles: only real rain and snow change the sky)
        weather: weather.filter(|w| matches!(*w, "rain" | "snow")).unwrap_or("").into(),
        festive,
        tint: zenko_art::palette::hex_rgb(night),
        moon: true,
    }
}

/// the finished and all exams among the deadlines (kind "Exam"), for how festive the world is
pub fn exams(items: &[serde_json::Value], now_l: f64) -> (usize, usize) {
    let ex: Vec<_> = items.iter().filter(|d| d["kind"].as_str() == Some("Exam")).collect();
    // finished: its start is three hours past (the longest paper), so the lanterns come up once you're out
    let done = ex.iter().filter(|d| crate::plan::deadline_due(d).is_some_and(|t| t + 3.0 * 3600.0 <= now_l)).count();
    (done, ex.len())
}

/// how festive the world is now, a step for each part of the exams that is behind you (the file is read once a minute)
pub fn festive_now() -> u8 {
    thread_local! {
        static LAST: std::cell::Cell<(f64, u8)> = const { std::cell::Cell::new((f64::MIN, 0)) };
    }
    let now = crate::unix_now();
    let (at, v) = LAST.get();
    if (0.0..60.0).contains(&(now - at)) {
        return v;
    }
    let (done, all) = exams(&crate::plan::load_deadlines(), now + crate::local_offset_pub() as f64);
    let v = world::festive_of(done, all);
    LAST.set((now, v));
    v
}
