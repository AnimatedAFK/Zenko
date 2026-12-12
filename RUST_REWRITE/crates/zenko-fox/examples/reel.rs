//! Preview renderer: writes raw RGB24 frames to stdout (pipe into ffmpeg).
//! usage: reel <clip> <scale> ; clips: idle, walk, reel, sleep, happy
use zenko_fox::anim::*;
use zenko_fox::fox::GROUND;
use std::io::Write;

fn bg(w: usize, h: usize, scale: f32, scroll: f32) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0; 3]; w * h];
    let gy = (GROUND + 4.0 - 52.0) * scale;
    for y in 0..h {
        let t = y as f32 / h as f32;
        let top = [22.0 / 255.0, 28.0 / 255.0, 56.0 / 255.0];
        let bot = [8.0 / 255.0, 10.0 / 255.0, 18.0 / 255.0];
        for x in 0..w {
            let mut c = [0.0; 3];
            for i in 0..3 { c[i] = top[i] + (bot[i] - top[i]) * t; }
            // soft moon glow upper right
            let dx = x as f32 / w as f32 - 0.78; let dy = t - 0.18;
            let g = (-(dx * dx + dy * dy) * 9.0).exp() * 0.10;
            c[0] += g * 0.93; c[1] += g * 0.9; c[2] += g * 0.85;
            // gold hairline ground + scrolling dots
            let yy = y as f32 - gy;
            if yy.abs() < 0.7 * scale {
                let fade = 1.0 - ((x as f32 / w as f32) - 0.5).abs() * 1.8;
                let k = 0.22 * fade.max(0.0);
                c = [c[0] + (0.83 - c[0]) * k, c[1] + (0.69 - c[1]) * k, c[2] + (0.42 - c[2]) * k];
            }
            if yy > 4.0 * scale && yy < 5.2 * scale {
                let u = ((x as f32 / scale + scroll + 46.0) / 18.0).fract();
                if u < 0.08 {
                    let fade = 1.0 - ((x as f32 / w as f32) - 0.5).abs() * 1.8;
                    let k = 0.12 * fade.max(0.0);
                    c = [c[0] + (0.83 - c[0]) * k, c[1] + (0.69 - c[1]) * k, c[2] + (0.42 - c[2]) * k];
                }
            }
            out[y * w + x] = c;
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let clip = args.get(1).map(|s| s.as_str()).unwrap_or("idle");
    let scale: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let fps = 60.0;
    let dt = 1.0 / fps;
    // timeline: (start second, act)
    let (dur, plan): (f32, Vec<(f32, Act)>) = match clip {
        "idle" => (8.0, vec![(0.0, Act::Sit)]),
        "walk" => (4.6, vec![(0.0, Act::Walk)]),
        "sleep" => (6.0, vec![(0.0, Act::Sleep)]),
        "happy" => (3.9, vec![(0.0, Act::Happy)]),
        _ => (15.0, vec![(0.0, Act::Sit), (2.2, Act::Stand), (3.2, Act::Walk), (7.0, Act::Stand), (8.0, Act::Sit), (9.6, Act::Happy), (12.2, Act::Sit)]),
    };
    let mut f = Fox::new(11);
    f.set(plan[0].1);
    // settle into the first act before recording
    for _ in 0..120 { f.step(dt); }
    let n = (dur * fps).round() as usize;
    let mut scroll = 0.0f32;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut bgc: Option<Vec<[f32; 3]>> = None;
    for i in 0..n {
        let t = i as f32 * dt;
        for &(s, a) in &plan { if (t - s).abs() < dt * 0.5 { f.set(a); } }
        let fr = f.step(dt);
        if f.act() == Act::Walk { scroll += WALK_SPEED * dt; bgc = None; }
        let (c, _) = zenko_fox::render_view(&fr.pose, scale, fr.squash, fr.lift, false, true, (46.0, 52.0, 272.0, 214.0));
        let (w, h) = (c.w, c.h);
        if bgc.is_none() { bgc = Some(bg(w, h, scale, scroll)); }
        let b = bgc.as_ref().unwrap();
        let mut buf = Vec::with_capacity(w * h * 3);
        for (k, p) in c.px.iter().enumerate() {
            let a = p[3].clamp(0.0, 1.0);
            for ch in 0..3 {
                let v = p[ch] + b[k][ch] * (1.0 - a);
                buf.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        out.write_all(&buf).unwrap();
        if i == 0 { eprintln!("{}x{}", w, h); }
    }
}
