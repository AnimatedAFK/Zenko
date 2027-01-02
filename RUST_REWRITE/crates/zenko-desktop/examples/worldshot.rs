//! The painted world's places as pictures: worldshot out.png <place|all> [w h] [hour] [month] [festive] [full]
use zenko_desktop::world::{PLACES, Scene, View, paint_sky, paint_place};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = |i: usize, d: f64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (out, place) = (a[1].clone(), a.get(2).cloned().unwrap_or("home".into()));
    let (w, h) = (g(3, 980.0) as usize, g(4, 760.0) as usize);
    let s = Scene { hour: g(5, 21.0), month: g(6, 12.0) as u32, festive: g(7, 0.0) as u8, ..Default::default() };
    let v = if a.iter().any(|x| x == "full") { View::full(w, h, false) } else { View::tab(w, h, 150.0, false) };
    if place == "speed" {
        // a glide and a sway at this size: ms a frame
        use zenko_desktop::stage::{Stage, over};
        let mut st = Stage::new(w, h, 170.0, s.clone(), [11, 15, 35], true);
        let (a, b) = (st.still("home", (0.0, 0.0)), st.still("map", (0.0, 0.0)));
        let mut buf = vec![0u8; w * h * 4];
        let t0 = std::time::Instant::now();
        for i in 0..40 {
            st.frame("map", Some(("home", 1.0, i as f32 / 40.0)), (5.0, 2.0), &mut buf, w * 4);
            over(&mut buf, w * 4, &a.px, w * 4, &a, 200, 0);
            over(&mut buf, w * 4, &b.px, w * 4, &b, 200, 5);
        }
        let g = t0.elapsed().as_secs_f64() * 1e3 / 40.0;
        let t0 = std::time::Instant::now();
        for i in 0..40 {
            st.frame("map", None, (i as f32 / 3.0, 2.0), &mut buf, w * 4);
            over(&mut buf, w * 4, &b.px, w * 4, &b, 255, 0);
        }
        println!("{w}x{h}: glide {g:.1} ms, sway {:.1} ms a frame", t0.elapsed().as_secs_f64() * 1e3 / 40.0);
        return;
    }
    if place == "opening" {
        // frames of the opening scene: out_<ms>.png, onto a plain page
        let mut o = zenko_desktop::opening::Opening::new(w, h, &s, false);
        // PAGE=window.png (w x h, 8 bit): what it opens onto; FILM=1 keeps every second frame
        let page = std::env::var("PAGE").ok().map_or(vec![24u8; w * h * 4], |p| {
            let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(p).unwrap())).read_info().unwrap();
            let mut b = vec![0; r.output_buffer_size()];
            let i = r.next_frame(&mut b).unwrap();
            let n = i.line_size / i.width as usize;
            b.chunks_exact(n).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
        });
        let every = if std::env::var("FILM").is_ok() { 2 } else { 15 };
        let mut buf = vec![0u8; w * h * 4];
        let (mut worst, mut sum, mut n) = (0.0f64, 0.0, 0);
        for i in 0..240 {
            let t = i as f64 / 60.0;
            let t0 = std::time::Instant::now();
            if !o.frame(t, &mut buf, w * 4, (&page, w * 4)) {
                break;
            }
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            (worst, sum, n) = (worst.max(ms), sum + ms, n + 1);
            if i % every == 0 {
                buf.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out.replace(".png", &format!("_{i:03}.png"))).unwrap()), w as u32, h as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&buf).unwrap();
            }
        }
        println!("opening: mean {:.1} ms, worst {worst:.1} ms", sum / n as f64);
        return;
    }
    let names: Vec<&str> = if place == "all" { PLACES.iter().map(|p| p.0).collect() } else { vec![place.as_str()] };
    let t0 = std::time::Instant::now();
    let far = paint_sky(&v, &s);
    println!("far {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    for n in names {
        let t = std::time::Instant::now();
        let wd = paint_place(n, &v, &s, &far);
        let t1 = t.elapsed();
        let mut buf = vec![0u8; w * h * 4];
        let t = std::time::Instant::now();
        wd.compose(&mut buf, w * 4, 0.0, 0.0);
        println!("{n}: paint {:.0} ms, compose {:.1} ms, {:.1} MB", t1.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 1e3,
                 wd.layers[1..].iter().map(|l| l.px.len()).sum::<usize>() as f64 / 1e6);
        let p = if place == "all" { out.replace(".png", &format!("_{n}.png")) } else { out.clone() };
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(p).unwrap()), w as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&buf).unwrap();
    }
}
