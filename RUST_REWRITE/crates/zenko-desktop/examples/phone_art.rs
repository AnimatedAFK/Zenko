//! Exports Zenko's real sprite frames for the phone app (android/app/src/main/res/drawable-nodpi):
//!   cargo run --release -p zenko-desktop --example phone_art -- <out dir>
//! Each mood becomes one horizontal strip PNG (transparent). Her plaque is left blank and the per-frame position of
//! its 17x5 text window is written to fox_frames.json, so the phone draws the live time on it in the same 3x5 font.
use zenko_desktop::{Cfg, Companion};

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn png(path: &str, w: usize, h: usize, rgba: &[u8]) {
    let mut raw = Vec::with_capacity(h * (w * 4 + 1));
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w * 4..(y + 1) * w * 4]);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    chunk(b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("phone_art".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut meta = serde_json::Map::new();
    // (name, mood, frames, step seconds)
    for (name, mood, n, step) in [("fox_idle", "", 48, 0.1), ("fox_sleep", "sleep", 40, 0.12), ("fox_happy", "happy", 24, 0.08)] {
        let cfg = Cfg::from(serde_json::json!({"theme": "snow", "outfit": [], "robe": "none", "ema_countdown": false}));
        let mut fox = Companion::new(cfg, 1.0, 1000.0);
        if mood == "sleep" {
            fox.sleeping = true;
        } else if !mood.is_empty() {
            fox.mood_override = Some((mood.to_string(), 1e9));
        }
        let (x0, y0) = (fox.colw as usize - 10, fox.fox_y as usize - 10);
        let (w, h) = (fox.w as usize - x0, fox.h as usize - y0);
        let mut strip = vec![0u8; w * n * h * 4];
        let mut plaques = vec![];
        let mut t = 1000.0;
        // warm up so idle moves have started
        for _ in 0..20 {
            zenko_desktop::set_fake_now(Some(1_700_000_000.0));
            fox.frame(t, (-5000, -5000), (0, 0));
            t += step;
        }
        for i in 0..n {
            // 08:08 fills the plaque's 17 columns exactly, so its ink marks the text window's corner
            zenko_desktop::set_fake_now(Some((8 * 3600 + 8 * 60) as f64 - zenko_desktop::local_offset_pub() as f64 + 86400.0 * 20000.0));
            let fr = fox.frame(t, (-5000, -5000), (0, 0));
            let ink = fox.pal.get(b'b').or(fox.pal.get(b'B')).unwrap_or([0, 0, 0]);
            let z = fox.z as usize;
            let bx = fox.colw as usize + zenko_art::core::BELLY_X as usize * z;
            let by = fox.fox_y as usize + zenko_art::core::BELLY_Y as usize * z;
            // the text window moves with her (dx, dy within a few pixels): find its ink
            let (mut mx, mut my, mut found) = (usize::MAX, usize::MAX, false);
            let mut px = fr.px.clone();
            if mood != "sleep" {
                for y in by.saturating_sub(4 * z)..(by + 14 * z).min(fr.h) {
                    for x in bx.saturating_sub(4 * z)..(bx + 38 * z).min(fr.w) {
                        let p = px[y * fr.w + x];
                        if p[3] == 255 && p[..3] == ink {
                            mx = mx.min(x);
                            my = my.min(y);
                            found = true;
                        }
                    }
                }
            }
            if found {
                // wood colour = the plaque pixel just left of the window; paint over the text
                let wood = px[my * fr.w + mx - z];
                // (the glyphs also cast a soft shade one pixel right and down)
                for y in my..my + 10 * z + 1 {
                    for x in mx..mx + 34 * z + 1 {
                        px[y * fr.w + x] = wood;
                    }
                }
                plaques.push(serde_json::json!([mx - x0, my - y0]));
            } else {
                plaques.push(serde_json::Value::Null);
            }
            for y in 0..h {
                for x in 0..w {
                    let p = px[(y0 + y) * fr.w + x0 + x];
                    let o = (y * w * n + i * w + x) * 4;
                    strip[o..o + 4].copy_from_slice(&p);
                }
            }
            t += step;
        }
        png(&format!("{dir}/{name}.png"), w * n, h, &strip);
        let ink = fox.pal.get(b'b').or(fox.pal.get(b'B')).unwrap_or([0, 0, 0]);
        meta.insert(name.into(), serde_json::json!({"w": w, "h": h, "frames": n, "ms": (step * 1000.0) as i64, "dot": fox.z * 2,
                                                    "ink": format!("#{:02x}{:02x}{:02x}", ink[0], ink[1], ink[2]), "plaque": plaques}));
        println!("{name}: {n} frames of {w}x{h}");
    }
    std::fs::write(format!("{dir}/fox_frames.json"), serde_json::to_string(&meta).unwrap()).unwrap();
}
