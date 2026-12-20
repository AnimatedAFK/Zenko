//! Raw RGBA frames of the desktop window with the sprite-sheet fox, for ffmpeg:
//! cargo run --release --example framefox_reel | ffmpeg -f rawvideo -pix_fmt rgba -s WxH -r 60 -i - out.mp4
//! (W, H are printed on stderr.)
use serde_json::json;
use std::io::Write;
use zenko_desktop::{Cfg, Companion};

fn main() {
    let cfg = json!({"pet_needs": false, "random_events": false, "daily_checkin": false, "frame_fox": true});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    let mut o = std::io::stdout().lock();
    let secs: f64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(6.0);
    for i in 0..(secs * 60.0) as usize {
        let fr = f.frame(1001.0 + i as f64 / 60.0, (0, 0), (500, 500));
        if i == 0 {
            eprintln!("{}x{}", fr.w, fr.h);
        }
        for p in &fr.px {
            // over a dark desktop
            let a = p[3] as u32;
            let bg = [30u32, 34, 52];
            o.write_all(&[0, 1, 2].map(|c| ((p[c] as u32 * a + bg[c] * (255 - a)) / 255) as u8)).unwrap();
            o.write_all(&[255]).unwrap();
        }
    }
}
