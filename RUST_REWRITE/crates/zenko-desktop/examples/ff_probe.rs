use serde_json::json;
use zenko_desktop::{Cfg, Companion};
fn main() {
    let cfg = json!({"frame_fox": true, "shrine_look": true});
    let mut f = Companion::new(Cfg::from(cfg), 1.0, 1000.0);
    f.env.work = (0, 0, 1920, 1040);
    f.env.screen_w = 1920;
    let mut empty = 0;
    for i in 0..(600 * 20) {
        let now = 1001.0 + i as f64 / 20.0;
        let fr = f.frame(now, (0, 0), (500, 500));
        let solid = fr.px.iter().filter(|p| p[3] == 255).count();
        if solid < 3000 {
            empty += 1;
            if empty < 15 { eprintln!("t={:.2} solid={} state={} ff_on={} cur={}", now, solid, f.last_state, f.ff_on, f.ff.cur); }
        }
    }
    eprintln!("empty frames {empty} of {}", 600 * 20);
}
