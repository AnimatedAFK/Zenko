//! Stills and timings of the focus scene and the living wallpaper, without Windows.
//!   cargo run --release -p zenko-desktop --example sceneshot -- out.png focus|wall w h t [hour] [weather] [month] [seconds]
//! with "-" for out.png: raw rgb24 frames for ffmpeg, `seconds` long
use zenko_desktop::world::Scene;
use zenko_desktop::worldfx::*;

/// clip mode: raw rgb24 frames to stdout (for ffmpeg), `n` seconds from `t` at 24 a second, the session's moon
/// crossing `share0` to `share1`
fn clip(st: &mut Stage, s: &Shot, focus: bool, secs: f64) {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let (w, h) = (st.p.w, st.p.h);
    let u = h as f32 / 1080.0;
    let n = (secs * 24.0) as i32;
    let v = Visit { left: false, nap: night(s.hour) > 0.5, rest: (secs - 14.0).max(3.0) };
    for i in 0..n {
        let q = i as f64 / 24.0;
        let mut s = s.clone();
        s.t += q;
        if focus {
            // half an hour in a few seconds, ending as she wakes
            let done = (q > secs - 7.0).then_some(q - (secs - 7.0));
            let p = (q / (secs - 7.0)).min(1.0);
            let (x, y) = moon_arc(w, h, p);
            s.moon = Some((x, y, 14.76));
            s.fox = Some(focus_fox(q + 1.5, done, st.bed().0));
            st.draw(&s);
            let tm = Timer { elapsed: 1500.0 * p, planned: 1500.0, ..Default::default() };
            let text = if done.is_some() { "Done!".into() } else { tm.left() };
            let l = Label::new(&text, 58.0 * u, Face::Display);
            st.label(&l, w as f32 - 60.0 * u, h as f32 - 138.0 * u, true, [250, 240, 218], 0.8);
            let l = Label::new("Chemistry revision", 23.0 * u, Face::Sans);
            st.label(&l, w as f32 - 60.0 * u, h as f32 - 68.0 * u, true, [250, 240, 218], 0.6);
        } else {
            let at = v.at(q, st.p.ground, st.bed().0, st.zoom());
            s.fox = at.as_ref().map(|a| a.0.clone());
            s.foxfire = at.as_ref().map_or(0.0, |a| a.1);
            s.fire = if v.nap { at.as_ref().map_or(0.0, |a| a.2) } else { 0.0 };
            s.umbrella = if s.weather == Weather::Rain { at.map_or(0.0, |a| a.2) } else { 0.0 };
            st.draw(&s);
        }
        let px: Vec<u8> = st.frame.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        out.write_all(&px).unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, t) = (n(3, 1920.0) as usize, n(4, 1080.0) as usize, n(5, 60.0));
    let focus = a[2] == "focus";
    let hour = n(6, if focus { 21.5 } else { 16.0 });
    let kind = a.get(7).map(String::as_str).unwrap_or(if focus { "rain" } else { "petals" });
    let t0 = std::time::Instant::now();
    let day = night(hour) <= 0.3;
    let sc = Scene { hour, month: n(8, 12.0) as u32, weather: if focus || kind == "rain" { "rain".into() } else { kind.into() },
                     moon: day && !focus, ..Default::default() };
    let mut p = Painted::shrine(w, h, &sc);
    if focus {
        p.vignette(0.8);
    }
    let mut st = Stage::new(p);
    let t1 = std::time::Instant::now();
    let p = (t / 1500.0).min(1.0);
    let (mx, my) = moon_arc(w, h, p);
    let (bed, _) = st.bed();
    let (fox, ff, up) = if focus {
        (Some(focus_fox(t, None, bed)), 0.0, 1.0)
    } else {
        let v = Visit { left: false, nap: night(hour) > 0.5, rest: 20.0 };
        v.at(t, st.p.ground, bed, st.zoom()).map_or((None, 0.0, 0.0), |(f, k, up)| (Some(f), k, up))
    };
    let moon = if focus { Some((mx, my, 14.76)) } else { (night(hour) > 0.3).then_some((st.p.moon.0, st.p.moon.1, 9.0)) };
    let mut s = Shot { t, hour, weather: Weather::of(kind, hour), moon, moon_dim: 1.0, fox, fire: if night(hour) > 0.5 { up } else { 0.0 },
                       umbrella: if kind == "rain" { up } else { 0.0 }, foxfire: ff };
    if a[1] == "-" {
        return clip(&mut st, &s, focus, n(9, 10.0));
    }
    for i in 0..30 {
        s.t = t - 1.0 + i as f64 / 30.0;
        st.draw(&s);
    }
    println!("build {:?}, frame {:?}", t1 - t0, t1.elapsed() / 30);
    if focus {
        let l = Label::new("23:41", h as f32 * 0.052, Face::Display);
        let u = h as f32 / 1080.0;
        st.label(&l, w as f32 - 64.0 * u, h as f32 - 120.0 * u, true, [250, 240, 220], 0.9);
        let l = Label::new("Chemistry: équilibre 平衡", h as f32 * 0.02, Face::Sans);
        st.label(&l, w as f32 - 64.0 * u, h as f32 - 60.0 * u, true, [250, 240, 220], 0.7);
    }
    let f = std::fs::File::create(&a[1]).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_compression(png::Compression::Fast);
    let px: Vec<u8> = st.frame.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
