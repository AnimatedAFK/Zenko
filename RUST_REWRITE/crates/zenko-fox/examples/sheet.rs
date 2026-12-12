// renders a few poses side by side to /tmp/fox_sheet.rgba
use zenko_fox::anim::*;
fn main() {
    let scale = 1.5;
    let mut tiles = vec![];
    for (a, t) in [(Act::Sit, 3.0), (Act::Stand, 3.0), (Act::Walk, 0.4), (Act::Sleep, 3.0), (Act::Happy, 1.7)] {
        let mut f = Fox::new(7);
        f.set(a);
        let mut fr = f.step(1.0 / 60.0);
        for _ in 0..(t * 60.0) as i32 { fr = f.step(1.0 / 60.0); }
        let (c, _) = zenko_fox::render(&fr.pose, scale, fr.squash, fr.lift, false, true);
        tiles.push(c);
    }
    let (w, h) = (tiles[0].w, tiles[0].h);
    let mut out = vec![0u8; w * 3 * h * 2 * 4];
    for (i, c) in tiles.iter().enumerate() {
        let (ox, oy) = ((i % 3) * w, (i / 3) * h);
        let px = c.to_rgba8();
        for y in 0..h { for x in 0..w {
            let s = (y * w + x) * 4; let d = ((oy + y) * w * 3 + ox + x) * 4;
            out[d..d + 4].copy_from_slice(&px[s..s + 4]);
        }}
    }
    std::fs::write("/tmp/fox_sheet.rgba", out).unwrap();
    println!("{} {}", w * 3, h * 2);
}
