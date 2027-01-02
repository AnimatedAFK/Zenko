//! Screenshots of the hub window without Windows: the frame, the sidebar and one page laid out by the real lib code,
//! painted by skin.rs (the same smooth painter the app uses) with text from ab_glyph.
//!   cargo run --release -p zenko-desktop --example hubshot -- out.png <page> [w h] [theme]
//! pages: home, deadlines, daily. Set APPDATA to a scratch folder (the app's data files are read from there).
use ab_glyph::{Font as _, FontVec, PxScale, ScaleFont};
use std::collections::HashMap;
use zenko_desktop::hubside::SideCtx;
use zenko_desktop::hubwin::{Hub, zk_factor};
use zenko_desktop::pagekit::Faces;
use zenko_desktop::skin::{Surface, TextPainter, paint_list};
use zenko_desktop::ui::{Font, Fonts, Place};

struct Faces2 {
    files: HashMap<String, FontVec>,
}

fn load(p: &str) -> Option<FontVec> {
    FontVec::try_from_vec(std::fs::read(p).ok()?).ok()
}

impl Faces2 {
    fn new() -> Faces2 {
        let a = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/");
        let s = "/usr/share/fonts/truetype/";
        let list = [
            ("zs", format!("{a}zenko-sans.ttf")), ("zsb", format!("{a}zenko-sans-bold.ttf")),
            ("zd", format!("{a}zenko-display.ttf")), ("zdb", format!("{a}zenko-display-bold.ttf")),
            ("zm", format!("{a}ZenMaruGothic-Regular.ttf")), ("zmb", format!("{a}ZenMaruGothic-Bold.ttf")),
            ("zo", format!("{a}ZenOldMincho-Bold.ttf")),
            ("ls", format!("{s}liberation/LiberationSans-Regular.ttf")), ("lsb", format!("{s}liberation/LiberationSans-Bold.ttf")),
            ("lr", format!("{s}liberation/LiberationSerif-Regular.ttf")), ("lrb", format!("{s}liberation/LiberationSerif-Bold.ttf")),
            ("lm", format!("{s}liberation/LiberationMono-Regular.ttf")), ("li", format!("{s}liberation/LiberationSerif-Italic.ttf")),
            ("dj", format!("{s}dejavu/DejaVuSans.ttf")),
            ("jp", "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf".into()),
        ];
        Faces2 { files: list.iter().filter_map(|(k, p)| load(p).map(|f| (k.to_string(), f))).collect() }
    }
    fn key(&self, f: &Font) -> &FontVec {
        let fam = f.family.to_lowercase();
        let k = if fam.starts_with("zenko sans") {
            if f.bold { "zsb" } else { "zs" }
        } else if fam.starts_with("zenko display") {
            if f.bold { "zdb" } else { "zd" }
        } else if fam.contains("maru") {
            if f.bold { "zmb" } else { "zm" }
        } else if fam.contains("old mincho") {
            "zo"
        } else if fam.contains("georgia") || fam.contains("serif") || fam.contains("cambria") || fam.contains("mincho") {
            if f.italic { "li" } else if f.bold { "lrb" } else { "lr" }
        } else if fam.contains("symbol") {
            "dj"
        } else if fam.contains("consol") || fam.contains("mono") || fam.contains("courier") {
            "lm"
        } else if fam.contains("gothic") || fam.contains("meiryo") {
            "jp"
        } else if f.bold {
            "lsb"
        } else {
            "ls"
        };
        self.files.get(k).or_else(|| self.files.get("ls")).unwrap()
    }
    fn px(f: &Font) -> f32 {
        if f.size < 0 { (-f.size) as f32 } else { (f.size as f32 * 96.0 / 72.0).round() }
    }
    /// the font for each char (the fallback when the face lacks it) and its scale
    fn pick<'a>(&'a self, f: &Font, ch: char) -> (&'a FontVec, PxScale) {
        let mut ft = self.key(f);
        if ft.glyph_id(ch).0 == 0 && !ch.is_whitespace() {
            ft = self.files.get("dj").filter(|d| d.glyph_id(ch).0 != 0).or(self.files.get("jp")).unwrap_or(ft);
        }
        let em = Self::px(f);
        let upem = ft.units_per_em().unwrap_or(1000.0);
        let hu = ft.height_unscaled();
        (ft, PxScale::from(em * hu / upem))
    }
}

impl Fonts for Faces2 {
    fn width(&self, f: &Font, s: &str) -> i32 {
        let mut w = 0.0;
        for ch in s.chars() {
            let (ft, sc) = self.pick(f, ch);
            w += ft.as_scaled(sc).h_advance(ft.glyph_id(ch));
        }
        w.round() as i32
    }
    fn metrics(&self, f: &Font) -> (i32, i32) {
        let ft = self.key(f);
        let (_, sc) = self.pick(f, 'a');
        let s = ft.as_scaled(sc);
        (s.ascent().ceil() as i32, (-s.descent()).ceil() as i32)
    }
}

struct Paint<'a>(&'a Faces2);

impl TextPainter for Paint<'_> {
    fn text(&mut self, buf: &mut [u8], w: usize, h: usize, x: i32, y: i32, baseline: bool, s: &str, f: &Font,
            color: [u8; 3], clip: (i32, i32, i32, i32)) {
        let (asc, des) = self.0.metrics(f);
        for (li, line) in s.split('\n').enumerate() {
            let by = if baseline { y } else { y + asc } + li as i32 * (asc + des);
            let mut pen = x as f32;
            for ch in line.chars() {
                let (ft, sc) = self.0.pick(f, ch);
                let gid = ft.glyph_id(ch);
                let g = gid.with_scale_and_position(sc, ab_glyph::point(pen, by as f32));
                pen += ft.as_scaled(sc).h_advance(gid);
                if let Some(o) = ft.outline_glyph(g) {
                    let b = o.px_bounds();
                    o.draw(|gx, gy, c| {
                        let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                        if px < clip.0 || py < clip.1 || px >= clip.0 + clip.2 || py >= clip.1 + clip.3
                            || px < 0 || py < 0 || px as usize >= w || py as usize >= h {
                            return;
                        }
                        let a = (c.min(1.0) * 255.0) as u32;
                        let i = (py as usize * w + px as usize) * 4;
                        for k in 0..3 {
                            buf[i + k] = ((buf[i + k] as u32 * (255 - a) + color[k] as u32 * a) / 255) as u8;
                        }
                    });
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or("hub.png".into());
    let page = args.get(2).cloned().unwrap_or("home".into());
    let w: i32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1240);
    let h: i32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(800);
    let theme_name = args.get(5).cloned().unwrap_or("snow".into());
    let now = zenko_desktop::unix_now();
    let cfg = zenko_desktop::Cfg::load();
    let mut cfgv = cfg.raw.clone();
    cfgv["theme"] = theme_name.clone().into();
    cfgv["robe"] = "none".into();
    let cfg = zenko_desktop::Cfg::from(cfgv);
    let t = zenko_desktop::theme::theme(&cfg);
    let font_ui = zenko_desktop::theme::ui_family(&cfg, "Zen Maru Gothic");
    let fonts = Faces2::new();
    if page == "chem" || page == "math" {
        // a booklet window (args 6: a search)
        let book = if page == "chem" { zenko_desktop::booklet::Book::Chem } else { zenko_desktop::booklet::Book::Math };
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let mut bw = zenko_desktop::booklet::BookletWin::build(&mut ui, &t, &tf, book);
        if let Some(q) = args.get(6) {
            zenko_desktop::toolwin::set_entry(&mut ui, bw.q, q);
            bw.find(&mut ui, true);
        }
        bw.fit(&mut ui, &fonts, w, h);
        let d = ui.draw(&fonts, &t, 1.0);
        save(&out, w, h, &d, &fonts);
        return;
    }
    if let Some(tab) = page.strip_prefix("mind_") {
        // "Zenko's mind" with made-up facts (arg 6 "new": nothing installed yet)
        use zenko_desktop::{mindwin::{MindWin, View}, pcfit::Pc, recall::{Found, Hit}};
        let new = args.get(6).is_some();
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let hit = |n: &str, k: &str, p: u32, x: &str| Hit { name: n.into(), kind: k.into(), path: "a.pdf".into(), cmd: String::new(), page: p, text: x.into(), score: 1.0 };
        let row = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        let v = View {
            pc: Some(Pc { ram: 16.9e9, free: 9.1e9, cores: 8, gpu: None, disk: 210e9 }),
            models: if new { None } else { Some(vec![("qwen3.5:4b".into(), 3.4), ("llama3.2:3b".into(), 2.0), ("qwen3-embedding:0.6b".into(), 0.6)]) },
            why: "I can't find Ollama on this PC. It's the free program that runs the brain.".into(), cur: "qwen3.5:4b".into(),
            pull: new.then(|| ("Downloading qwen3.5:4b: 1.2 of 3.4 GB".into(), 0.35)), note: "qwen3.5:4b works! It writes about 8 words a second on this PC.".into(),
            llm: true, agent: true, online: "Gemini".into(), memory_on: true, recall_on: true, ears: !new, wake_on: !new, wake_note: "On. Say \u{201c}Hey Zenko\u{201d} and what you need.".into(),
            memory: vec![("Goals".into(), vec![row("1", "get a 7 in Biology HL", "you said so, 2 Jan")]), ("Weak topics".into(), vec![row("2", "genetics: dihybrid crosses", "missed 3 times"), row("3", "buffer calculations", "IB examiner, 1 Jan")])],
            folders: vec!["C:\\Users\\me\\Documents\\School".into()], counts: Some((42, 1310, 1310, 2)), progress: None, index_note: "42 documents read. 2 are scans without words.".into(),
            found: Found { q: "why does yield go up under pressure".into(), meaning: true, hits: vec![
                hit("Chemistry notes.pdf", "file", 12, "The Haber process makes ammonia.\nIncreasing the pressure shifts the equilibrium towards the side with fewer gas molecules, so the yield of ammonia rises.\nA catalyst of iron speeds up both directions equally."),
                hit("Equilibrium", "notebook", 1, "Le Chatelier"), hit("R2.3 How far?", "syllabus", 1, "K only changes with temperature")], ..Default::default() },
            ..Default::default()
        };
        let mut m = MindWin::build(&mut ui, &t, &tf, tab, v);
        m.fit(&mut ui, &fonts, w, h);
        save(&out, w, h, &ui.draw(&fonts, &t, 1.0), &fonts);
        return;
    }
    if page == "exam" {
        use zenko_desktop::{examiner::{Lost, Marked, Point}, examwin::ExamWin, smart::ExamState};
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let mut m = ExamWin::build(&mut ui, &t, &tf);
        if args.get(6).is_some() {
            let pt = |p: &str, q: &str, w: &str, g: i64| Point { point: p.into(), quote: q.into(), why: w.into(), worth: 1, given: g };
            ui.text_mut(m.question).set_plain(&fonts, "Explain how temperature affects the rate of an enzyme-controlled reaction. [4]");
            m.set_scheme(&mut ui, "bio_markscheme.pdf", "a b c d e f");
            m.update(&mut ui, &fonts, &ExamState { rev: 1, read: Some(Ok("As temperature rises the molecules have more kinetic energy so there are more collisions. Above the optimum the enzyme dies.".into())), ..Default::default() });
            m.update(&mut ui, &fonts, &ExamState { rev: 2, marked: Some(Ok(Marked { got: 2, max: 4, points: vec![pt("higher temperature gives more kinetic energy", "more kinetic energy", "", 1), pt("more frequent collisions between substrate and active site", "more collisions", "", 1),
                pt("bonds break and the active site changes shape / denatures", "the enzyme dies", "An enzyme isn't alive. Say it denatures.", 0), pt("rate falls above the optimum", "", "You didn't say what happens to the rate.", 0)],
                lost: vec![Lost { topic: "denaturation".into(), fix: "Write \u{201c}denatures\u{201d} and say the active site changes shape.".into(), ask: "What happens above the optimum?".into() }],
                better: "As temperature rises, enzyme and substrate gain kinetic energy and collide more often, so the rate rises. Above the optimum the enzyme denatures.".into(), guess: false, subject: "Biology HL".into(), question: "x".into() })), ..Default::default() });
        }
        m.fit(&mut ui, &fonts, w, h);
        save(&out, w, h, &ui.draw(&fonts, &t, 1.0), &fonts);
        return;
    }
    if let Some(m) = page.strip_prefix("bible_") {
        // the Bible window: bible_read, bible_study or bible_<guide page>; arg 6: commands split by ',', e.g. "bible_test,bible_size:1"
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let bf = zenko_desktop::biblewin::BibleFonts { heb: "SBL Hebrew".into(), grk: "SBL Greek".into() };
        let heb = std::env::var("BIBLE").is_ok_and(|v| v == "heb");
        let pos = if heb { serde_json::json!([18, 23, 1, "KJV"]) } else { serde_json::json!([42, 3, 16, "KJV"]) };
        let mut b = zenko_desktop::biblewin::BibleWin::build(&mut ui, &t, &tf, &bf, &pos, 393);
        let mode = if m == "read" || m == "study" { m } else { "guide" };
        b.set_view(&mut ui, &serde_json::json!({"mode": mode, "page": m}));
        let want = b.load_chapter(&mut ui);
        b.fit(&mut ui, &fonts, w, h);
        // (made-up verses the length of real ones: the pictures need no network)
        let verses: Vec<(i64, String)> = (1..=30).map(|i| (i, ["For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.",
            "The LORD is my shepherd; I shall not want.", "And this is the condemnation, that light is come into the world, and men loved darkness rather than light."][i as usize % 3].to_string())).collect();
        let notes = serde_json::Map::new();
        if let Some(ow) = b.chapter_done(&mut ui, &fonts, &want, Ok((verses, "KJV".into())), &notes) {
            let words: Vec<&str> = if heb {
                vec!["Psa.23.1#01=L\tמִזְמ֥וֹר (miz.mor)\ta psalm\t{H4210}\tHNcmsa", "Psa.23.1#03=L\tיְהוָ֥ה (yah.weh)\tYahweh\t{H3068G}\tHNpt",
                     "Psa.23.1#04=L\tרֹ֝עִ֗/י (ro.'i)\t[is] shepherd/ my\t{H7462B}/H9020\tHVqrmsc/Sp1bs", "Psa.23.1#05=L\tלֹ֣א (lo')\tnot\t{H3808}\tHTn"]
            } else {
                vec!["Jhn.3.16#01=NKO\tΟὕτως (Houtōs)\tthus\tG3779=ADV\tοὕτω=thus", "Jhn.3.16#02=NKO\tγὰρ (gar)\tfor\tG1063=CONJ\tγάρ=for",
                     "Jhn.3.16#03=NKO\tἠγάπησεν (ēgapēsen)\tloved\tG0025=V-AAI-3S\tἀγαπάω=to love", "Jhn.3.16#04=NKO\tὁ (ho)\t-\tG3588=T-NSM\tὁ=the",
                     "Jhn.3.16#05=NKO\tΘεὸς (Theos)\tGod\tG2316=N-NSM\tθεός=God", "Jhn.3.16#06=NKO\tτὸν (ton)\tthe\tG3588=T-ASM\tὁ=the",
                     "Jhn.3.16#07=NKO\tκόσμον (kosmon)\tworld\tG2889=N-ASM\tκόσμος=world"]
            };
            let ws = words.iter().filter_map(|l| zenko_desktop::bible::step_parse_line(l)).map(|r| r.3).collect();
            b.orig_done(&mut ui, &ow, Ok(ws), &notes);
            if let Some((l, s)) = b.word(&mut ui, 2) {
                b.word_done(&mut ui, 2, zenko_desktop::biblewin::word_job(&l, &s));
            }
        }
        b.fit(&mut ui, &fonts, w, h);
        for c in args.get(6).map(|s| s.as_str()).unwrap_or("").split(',').filter(|c| !c.is_empty()) {
            let (c, a) = c.split_once(':').unwrap_or((c, ""));
            let _ = b.view_cmd(&mut ui, c, a);
            b.fit(&mut ui, &fonts, w, h);
        }
        if std::env::var("FRG_FULL").is_ok() {
            // the whole guide page in one tall window
            let s = b.sh.as_ref().unwrap();
            let tall = ui.ws[s.body.page].opt_h + 130;
            b.fit(&mut ui, &fonts, w, tall);
            let d = ui.draw(&fonts, &t, 1.0);
            save(&out, w, tall, &d, &fonts);
            return;
        }
        let d = ui.draw(&fonts, &t, 1.0);
        save(&out, w, h, &d, &fonts);
        return;
    }
    if let Some(k) = page.strip_prefix("syl_") {
        // the syllabus window (k = bio/chem/...; arg 6: commands split by ',', e.g. "syl_conf:4,syl_cards,syl_show")
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let mut life = serde_json::json!({});
        if let Some(s) = zenko_desktop::syllabus::subject(k) {
            // a few ratings so the colours show
            for (i, at) in s.flat().into_iter().enumerate().take(14) {
                zenko_desktop::syllabus::set_rating(&mut life, k, &s.topic(at).code, [5, 4, 2, 3, 1, 4, 5, 2, 3, 4, 1, 5, 3, 2][i]);
            }
        }
        let mut sw = zenko_desktop::syllabus::SylWin::build(&mut ui, &t, &tf, k, &life);
        sw.fit(&mut ui, &fonts, w, h);
        if let Some(cmds) = args.get(6) {
            for c in cmds.split(',') {
                let _ = sw.cmd(&mut ui, c, &life);
                sw.fit(&mut ui, &fonts, w, h);
            }
        }
        sw.fit(&mut ui, &fonts, w, h);
        let d = ui.draw(&fonts, &t, 1.0);
        save(&out, w, h, &d, &fonts);
        return;
    }
    if page == "oral" {
        // the French oral (arg 6: steps split by ';': a command, "wait:<seconds>" or "said:<text>")
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let mut life = serde_json::json!({});
        for q in ["id1", "id2", "id3", "ex1", "pl1", "repas1", "cafe2"] {
            zenko_desktop::oral::note(&mut life, q, (3, 5), "2026-12-22");
        }
        let ears = args.get(7).map(|s| s == "ears").unwrap_or(false);
        let mut o = zenko_desktop::oralwin::OralWin::build(&mut ui, &t, &tf, 1.0, ears, "French mock oral in 48 days.", 7, &life);
        let mut at = 0.0;
        for c in args.get(6).map(|s| s.split(';').collect::<Vec<_>>()).unwrap_or_default() {
            if let Some(s) = c.strip_prefix("wait:") {
                let end = at + s.parse::<f64>().unwrap_or(0.0);
                while at < end {
                    at += 0.1;
                    let _ = o.tick(&mut ui, at, &life);
                }
                o.level(&mut ui, 5000);
            } else if let Some(s) = c.strip_prefix("said:") {
                if let Some(a) = o.answers.iter().find(|a| a.waiting).map(|a| a.num) {
                    let _ = o.heard(&mut ui, a, Ok(s.into()), at, &life);
                }
            } else {
                let _ = o.cmd(&mut ui, c, at, &life);
            }
            o.fit(&mut ui, &fonts, w, h);
        }
        o.fit(&mut ui, &fonts, w, h);
        let d = ui.draw(&fonts, &t, 1.0);
        save(&out, w, h, &d, &fonts);
        return;
    }
    if page == "plan_paste" {
        let tf = zenko_desktop::toolwin::ToolFonts { ui: font_ui.clone(), serif: "Georgia".into(), jp: "Zen Old Mincho".into() };
        let mut ui = zenko_desktop::ui::Ui::new(&t.paper);
        let mut pw = zenko_desktop::planpaste::PlanWin::build(&mut ui, &t, &tf);
        if let Some(f) = args.get(6) {
            let txt = std::fs::read_to_string(f).unwrap_or_default();
            pw.set_input(&mut ui, &fonts, &txt);
            pw.check(&mut ui);
        }
        pw.fit(&mut ui, &fonts, w, h);
        let d = ui.draw(&fonts, &t, 1.0);
        save(&out, w, h, &d, &fonts);
        return;
    }
    let mut fox = zenko_desktop::Companion::new(cfg.clone(), 1.0, now);
    let nav = zenko_desktop::hubwin::nav_list(&cfg);
    let mut hub = Hub::new(&t, &font_ui, nav, true, cfg.b("ui_border", true), w, h, 3, 0.0);
    (hub.side.w, hub.side.h) = (1, 1);
    hub.side.layout(false);
    hub.side.status_text = "Ready when you are".into();
    hub.fit_fonts(zk_factor(w, h, 1.0, font_ui == "Zen Maru Gothic"));
    hub.layout(&fonts, w, h);
    let (_, month, _, hh, mm, _) = zenko_desktop::local_now();
    let ctx = SideCtx {
        t: t.clone(), font_ui: font_ui.clone(), jp: "IPAGothic".into(), fox_name: "Zenko".into(),
        catchphrase: "Kon! Kon!".into(), part: zenko_desktop::hubside::daypart(hh, mm).0.into(),
        season: zenko_desktop::hubside::season_of(month).into(), sky: true, seasons: true, weather: None,
        nav_compact: false, zk_f: hub.zk_f, hd: true, pins: vec![], linked: false, scene: String::new(),
    };
    hub.side.page = Some(page.clone());
    hub.muted = zenko_desktop::sound::mutes(&cfg);
    hub.mutes_draw();
    hub.side.draw(&ctx);
    hub.side_sync();
    hub.tip_update(0.0);
    let f = Faces::of(&font_ui, &t);
    let cm10 = (100.0 * 96.0 / 25.4 + 0.5) as i32;
    let pg = hub.ui.frame(hub.ids.stage, &t.paper);
    hub.ui.ws[pg].place = Some(Place { y: 0, relw: Some(1.0), relh: Some(1.0), ..Default::default() });
    match page.as_str() {
        "home" => {
            let d = fox.home_data();
            let mut hp = zenko_desktop::homepage::HomePage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            hp.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "daily" => {
            let d = fox.daily_data();
            let mut dp = zenko_desktop::dailypage::DailyPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            dp.fit(&mut hub.ui, &fonts, &t, &f, &d, hub.zk_f, w, h);
        }
        "deadlines" => {
            let mut d = fox.up_data();
            d.jp = "IPAGothic".into();
            d.serif = "Georgia".into();
            d.mincho = "Zen Old Mincho".into();
            hub.layout(&fonts, w, h);
            let main = hub.ui.ws[hub.ids.stage].w;
            let wide = main >= 1000;
            let s = if wide { if w >= 1180 { 340 } else { 290 } } else { 300 };
            let mut up = zenko_desktop::uppage::UpPage::build(&mut hub.ui, pg, &t, &f, cm10, &d, wide, s);
            // UP_PICK=n: a calendar day n days from today is picked (the clock edits that date)
            if let Some(n) = std::env::var("UP_PICK").ok().and_then(|v| v.parse::<i64>().ok()) {
                up.dl_day = Some(d.today + n);
                up.render(&mut hub.ui, &t, &f, cm10, &d, wide, s);
            }
            let im = fox.small_fox(now);
            up.set_fox(std::rc::Rc::new(zenko_desktop::tkcanvas::Photo { w: im.w, h: im.h, px: im.px }));
            up.draw_clock(&mut hub.ui, &t, &f, &d);
            hub.layout(&fonts, w, h);
            up.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
            up.tick(&mut hub.ui, &t, &d);
        }
        // the French book's guide: frg_<page>; FRG = "test", "tutor" or "find:word"
        p if p.starts_with("frg_") => {
            let bk = std::env::var("FRG_BOOK").unwrap_or("french".into());
            let mut d = fox.book_data(&bk);
            (d.jp, d.serif, d.jpg, d.now) = ("Zen Old Mincho".into(), "Georgia".into(), "IPAGothic".into(), now);
            let opt = std::env::var("FRG").unwrap_or_default();
            d.life["book_state"][&bk] = serde_json::json!({"page": p[4..], "tab": if opt == "tutor" { "tutor" } else { "guide" }});
            let mut bp = zenko_desktop::bookpage::BookPage::build(&mut hub.ui, pg, &t, &font_ui, cm10, d, zenko_sound::mt::PyRandom::new(1));
            hub.layout(&fonts, w, h);
            if let Some(g) = bp.guide.as_mut() {
                g.st.size = std::env::var("FRG_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                g.hide = std::env::var("FRG_WIDE").is_ok();
                g.st.test = opt == "test";
                g.st.query = opt.strip_prefix("find:").unwrap_or("").into();
            }
            bp.fit(&mut hub.ui, &fonts, pg, hub.zk_f, w, h);
            if std::env::var("FRG_LIST").is_ok() {
                bp.command(&mut hub.ui, "bk:frg:wide");
                bp.fit(&mut hub.ui, &fonts, pg, hub.zk_f, w, h);
            }
            println!("{} page height {:?}", p, bp.guide.as_ref().map(|g| g.drawn.h));
            // FRG_FULL: only the drawn page, whole
            if std::env::var("FRG_FULL").is_ok() && let Some(g) = &bp.guide {
                let (gw, gh) = (hub.ui.ws[g.cv].w, g.drawn.h);
                let ops = zenko_desktop::canvasdraw::render(hub.ui.ws[g.cv].tk_canvas().unwrap(), &fonts);
                let bg = zenko_desktop::ui::Draw::Rect { x: 0, y: 0, w: gw + 20, h: gh, color: bp.page.clone() };
                save(&out, gw + 20, gh, &[bg, zenko_desktop::ui::Draw::Tk { x: 10, y: 0, ops }], &fonts);
                return;
            }
        }
        "timetable" => {
            let d = fox.tt_data();
            let im = fox.small_fox(now);
            let icon = std::rc::Rc::new(zenko_desktop::tkcanvas::Photo { w: im.w, h: im.h, px: im.px });
            let mut p = zenko_desktop::ttpage::TtPage::build(&mut hub.ui, pg, &t, &f, icon, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, hub.zk_f, w, h);
        }
        "reminders" => {
            let mut d = fox.rem_data();
            (d.jp, d.serif) = ("IPAGothic".into(), "Georgia".into());
            let mut p = zenko_desktop::rempage::RemPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h, &d);
        }
        "settings" => {
            let mut d = fox.set_data();
            d.font_ui = font_ui.clone();
            let mut p = zenko_desktop::setpage::SetPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "customize" => {
            fox.accessories(now);
            let d = fox.cust_data();
            let mut p = zenko_desktop::custpage::CustPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "notes" => {
            let life = fox.life_now();
            let mut p = zenko_desktop::notespage::NotesPage::build(&mut hub.ui, pg, &t, &f, cm10, &life, &[], "");
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "screen" => {
            let secs = now.floor() as i64 + zenko_desktop::local_offset_pub();
            let d = zenko_desktop::screenpage::ScreenData {
                life: fox.life_now(), screen_time: true, nudges: true, exclude: fox.screen_exclude(),
                today: secs.div_euclid(86400), hour: secs.rem_euclid(86400) / 3600, now, jp: "Zen Old Mincho".into(),
                serif: "Georgia".into(),
            };
            let mut p = zenko_desktop::screenpage::ScreenPage::build(&mut hub.ui, pg, &t, &f, cm10, 1, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "exercise" => {
            let gym = fox.gym_do(|g| g.clone());
            let today = (now.floor() as i64 + zenko_desktop::local_offset_pub()).div_euclid(86400);
            let d = zenko_desktop::gympage::GymData { gym, today_iso: zenko_desktop::plan::iso(today), today,
                                                      jp: "Zen Old Mincho".into(), serif: "Georgia".into() };
            let mut p = zenko_desktop::gympage::GymPage::build(&mut hub.ui, pg, &t, &f, cm10, &d, 0.0);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "garden" => {
            let life = fox.life_now();
            let secs = now.floor() as i64 + zenko_desktop::local_offset_pub();
            let (hours, got) = zenko_desktop::rewards::journey_state(&life);
            let d = zenko_desktop::gardenpage::GardenData {
                garden: life["garden"].clone(), fishing: life["fishing"].clone(), cfg: fox.cfg.raw.clone(),
                today: secs.div_euclid(86400), hour: hh as u32, minute: mm as u32, month: month as u32, sky: true, seasons: true,
                hours, got, pal: fox.pal.clone(), look: fox.look_ref().clone(), tails: fox.tail_count(now), hd: true,
                jp: "Zen Old Mincho".into(), jpg: "IPAGothic".into(), serif: "Georgia".into(), ground_i: -1,
                ..Default::default()
            };
            let mut p = zenko_desktop::gardenpage::GardenPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
            p.draw(&mut hub.ui);
        }
        "map" => {
            let life = fox.life_now();
            let (hours, _) = zenko_desktop::rewards::journey_state(&life);
            let d = zenko_desktop::mappage::MapData { hours, quiz: vec![], pal: fox.pal.clone(), tails: 3, hd: true,
                jp: "Zen Old Mincho".into(), serif: "Georgia".into(), season: "winter".into() };
            let mut p = zenko_desktop::mappage::MapPage::build(&mut hub.ui, pg, &t, &f, cm10, &d);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
            p.draw(&mut hub.ui, &fonts);
        }
        "square" => {
            let secs = now.floor() as i64 + zenko_desktop::local_offset_pub();
            let d = zenko_desktop::squarepage::SquareData {
                on: false, state: "off".into(), uid: "me".into(), name: String::new(), msgs: vec![], changed: 0, yukata: 3,
                mask: false, now, offset: zenko_desktop::local_offset_pub(), day: secs.div_euclid(86400), hour: hh as u32,
                preview: Default::default(), jp: "IPAGothic".into(),
            };
            let mut p = zenko_desktop::squarepage::SquarePage::build(&mut hub.ui, pg, &t, &f, cm10, &d, h, 7);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
            p.paint(&mut hub.ui, &fonts);
        }
        "you" => {
            let raw = fox.cfg.raw.clone();
            let mut p = zenko_desktop::youpage::YouPage::build(&mut hub.ui, pg, &t, &f, cm10, &raw,
                                                               &zenko_desktop::chat::learned_summary());
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, &t, &f, hub.zk_f, w, h);
        }
        "chat" => {
            let mut p = zenko_desktop::chatpage::ChatPage::build(&mut hub.ui, pg, &t, &font_ui, false, cm10);
            hub.layout(&fonts, w, h);
            p.fit(&mut hub.ui, &fonts, hub.zk_f);
            hub.layout(&fonts, w, h);
            p.draw_title(&mut hub.ui, &fonts, &t, &font_ui, "", hub.zk_f);
        }
        "notebook" => {
            let mut d = fox.shelf_data();
            (d.jp, d.serif) = ("Zen Old Mincho".into(), "Georgia".into());
            let mut p = zenko_desktop::shelfpage::ShelfPage::build(&mut hub.ui, pg, &t.paper, 5);
            hub.layout(&fonts, w, h);
            p.draw(&mut hub.ui, &fonts, &d);
        }
        _ => {}
    }
    hub.layout(&fonts, w, h);
    if t.world {
        // WORLD_AT=hour,month,festive: another time than now
        let v: Vec<f64> = std::env::var("WORLD_AT").unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
        let g = |i: usize, d: f64| v.get(i).copied().unwrap_or(d);
        let hour = g(0, hh as f64 + mm as f64 / 60.0);
        let sc = zenko_desktop::stage::scene_now(hour as u32, (hour.fract() * 60.0) as u32, g(1, month as f64) as u32, true, true, None,
                                                 g(2, 0.0) as u8, &t.night);
        let st = &hub.ui.ws[hub.ids.stage];
        let mut stage = zenko_desktop::stage::Stage::new(st.w as usize, st.h as usize, zenko_desktop::stage::heading_h(hub.zk_f), sc,
                                                         zenko_art::palette::hex_rgb(&t.paper), false);
        let img = stage.still(&page, (0.0, 0.0));
        hub.ui.scenery = Some(zenko_desktop::ui::Scenery { root: hub.ids.stage, img, clear: [t.paper.clone(), t.banner.clone()] });
    }
    let t0 = std::time::Instant::now();
    let d = hub.ui.draw(&fonts, &t, 1.0);
    let t_draw = t0.elapsed();
    let t1 = save(&out, w, h, &d, &fonts);
    println!("{out}: {} items, draw list {:.1} ms, paint {:.1} ms", d.len(), t_draw.as_secs_f64() * 1e3,
             t1 * 1e3);
}

fn save(out: &str, w: i32, h: i32, d: &[zenko_desktop::ui::Draw], fonts: &Faces2) -> f64 {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let t1 = std::time::Instant::now();
    {
        let mut s = Surface::new(&mut buf, w as usize, h as usize, false, (0, 0, w, h));
        let mut tp = Paint(fonts);
        paint_list(&mut s, d, &mut tp);
    }
    let t_paint = t1.elapsed();
    for p in buf.chunks_mut(4) {
        p[3] = 255;
    }
    let file = std::fs::File::create(out).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&buf).unwrap();
    t_paint.as_secs_f64()
}
