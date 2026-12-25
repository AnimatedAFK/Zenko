//! What the desktop fox costs while nothing happens: ms per frame and per one-second tick, and how many frames
//! change anything. `cargo run --release --example idle_cost` (APPDATA = a folder with FoxBuddy/config.json).
use std::time::Instant;
use zenko_desktop::{Cfg, Companion};

fn main() {
    let mut fox = Companion::new(Cfg::load(), 1.0, 1000.0);
    let (mut t, mut frame, mut tick, mut pump, mut changed) = (1000.0, 0.0, 0.0, 0.0, 0);
    let mut last: Vec<[u8; 4]> = vec![];
    let n = 16 * 120;
    for i in 0..n {
        t += 0.06;
        if i % 16 == 0 {
            let a = Instant::now();
            fox.tick_1s(t, 1.0, 5.0, "Biology notes", "notepad.exe");
            fox.study_tick(t);
            zenko_desktop::brain::online_set(&fox.cfg.raw);
            fox.study_timer(t);
            fox.guard_timers(t);
            fox.url_wake_poll();
            tick += a.elapsed().as_secs_f64();
        }
        let a = Instant::now();
        fox.pump(t);
        pump += a.elapsed().as_secs_f64();
        let a = Instant::now();
        let f = fox.frame(t, (300, 300), (900, 700));
        frame += a.elapsed().as_secs_f64();
        if f.px != last {
            changed += 1;
            last = f.px;
        }
        fox.events.clear();
    }
    let ms = 1000.0 / n as f64;
    println!("frame {:.3} ms, pump {:.3} ms, 1 s tick {:.3} ms, {changed} of {n} frames changed, about {:.2}% of one core",
             frame * ms, pump * ms, tick * ms * 16.0, (frame + pump + tick) / (n as f64 * 0.06) * 100.0);
}
