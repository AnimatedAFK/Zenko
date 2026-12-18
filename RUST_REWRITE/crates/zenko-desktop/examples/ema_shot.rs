//! One still of the frame fox holding her ema clock, as a PNG (checks the ema's size against her body):
//!   cargo run --release -p zenko-desktop --example ema_shot -- out.png [size]
use serde_json::json;
use zenko_desktop::{Cfg, Companion};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or("ema.png".into());
    let mut cfg = json!({"frame_fox": true, "shrine_look": true, "robe": "none", "outfit": []});
    if let Some(s) = args.get(2) {
        cfg["size"] = s.clone().into();
    }
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    // the first idle frame (she sits holding the ema)
    let fr = f.frame(1000.5, (0, 0), (500, 500));
    let (w, h) = (fr.w as u32, fr.h as u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for p in &fr.px {
        if p[3] == 0 {
            data.extend_from_slice(&[40, 44, 60, 255]);
        } else {
            data.extend_from_slice(p);
        }
    }
    let file = std::fs::File::create(&out).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&data).unwrap();
    eprintln!("{out}: {w}x{h} state={}", f.last_state);
}
