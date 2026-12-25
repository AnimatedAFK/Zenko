//! The painted world's places as pictures: worldshot out.png <place|all> [w h] [hour] [month] [festive] [full]
use zenko_desktop::world::{PLACES, Scene, View, paint_sky, paint_place};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = |i: usize, d: f64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (out, place) = (a[1].clone(), a.get(2).cloned().unwrap_or("home".into()));
    let (w, h) = (g(3, 980.0) as usize, g(4, 760.0) as usize);
    let s = Scene { hour: g(5, 21.0), month: g(6, 12.0) as u32, festive: g(7, 0.0) as u8, ..Default::default() };
    let v = if a.iter().any(|x| x == "full") { View::full(w, h, false) } else { View::tab(w, h, 150.0, false) };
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
