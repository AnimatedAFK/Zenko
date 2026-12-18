//! (Rust, frame_fox) the fox animation test screen: plays every clip (or the ones named) through the
//! real clip data at 60 fps, 2x, one after another, as raw RGB frames for ffmpeg:
//! cargo run --release --example fox_gallery [clip ...] | ffmpeg -f rawvideo -pix_fmt rgb24 -s 480x280 -r 60 -i - out.mp4
//! `--list` prints every clip and the interactions mapped to it.
use std::io::Write;
use zenko_desktop::framefox::{clips, scaled, INTERACTIONS};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--list") {
        for c in clips() {
            let users: Vec<&str> = INTERACTIONS.iter().filter(|(_, v)| *v == c.name).map(|(k, _)| *k).collect();
            println!("{:10} {:3} frames @ {:4.1} fps  <- {}", c.name, c.frames.len(), c.fps, users.join(", "));
        }
        return;
    }
    let (w, h, z) = (480usize, 280usize, 2);
    let mut o = std::io::stdout().lock();
    for c in clips().iter().filter(|c| args.is_empty() || args.contains(&c.name)) {
        let n = c.frames.len();
        let secs = (n as f64 / c.fps).max(2.0);
        for i in 0..(secs * 60.0) as usize {
            let f = ((i as f64 / 60.0) * c.fps) as usize % n;
            let p = scaled(&c.frames[f], z, false);
            let mut buf = vec![[34u8, 38, 58]; w * h];
            let (ax, ay) = (w as i32 / 2 + 40, h as i32 - 20);
            for y in 0..p.h {
                for x in 0..p.w {
                    let px = p.px[y * p.w + x];
                    let (sx, sy) = (ax + p.ox + x as i32, ay + p.oy + y as i32);
                    if px[3] > 0 && sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                        buf[sy as usize * w + sx as usize] = [px[0], px[1], px[2]];
                    }
                }
            }
            for p in &buf {
                o.write_all(p).unwrap();
            }
        }
    }
}
