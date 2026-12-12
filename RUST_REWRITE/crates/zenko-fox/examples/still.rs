use zenko_fox::{fox, math::*};
fn main() {
    let mut p = fox::Pose::stand();
    let tb = p.pelvis + v(-12.0, -8.0);
    p.tails = vec![
        [tb, tb + v(-26.0, 4.0), tb + v(-52.0, 0.0), tb + v(-66.0, -34.0)],
        [tb, tb + v(-22.0, -8.0), tb + v(-40.0, -30.0), tb + v(-44.0, -62.0)],
        [tb, tb + v(-14.0, -14.0), tb + v(-22.0, -44.0), tb + v(-12.0, -72.0)],
    ];
    p.tail_front = vec![false; 3];
    let t = std::time::Instant::now();
    let (c, _) = zenko_fox::render(&p, 2.0, (1.0, 1.0), 0.0, false, true);
    eprintln!("render {:?}", t.elapsed());
    std::fs::write("/tmp/fox_still.rgba", c.to_rgba8()).unwrap();
    println!("{} {}", c.w, c.h);
}
