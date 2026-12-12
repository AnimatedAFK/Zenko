use zenko_fox::anim::*;
fn main() {
    for scale in [1.0f32, 1.5, 2.0] {
        for a in [Act::Sit, Act::Walk] {
            let mut f = Fox::new(3);
            f.set(a);
            for _ in 0..60 { f.step(1.0 / 60.0); }
            let t = std::time::Instant::now();
            let n = 30;
            for _ in 0..n {
                let fr = f.step(1.0 / 60.0);
                let _ = zenko_fox::render(&fr.pose, scale, fr.squash, fr.lift, false, true);
            }
            println!("scale {scale} {a:?}: {:.1} ms/frame", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
    }
}
