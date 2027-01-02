//! (Rust) "Zenko's mind", the IB examiner's window, and cutting the microphone into sentences
use zenko_desktop::examwin::{self, ExamWin};
use zenko_desktop::mindwin::{MindWin, TABS, View, Want};
use zenko_desktop::pcfit::Pc;
use zenko_desktop::recall::{Found, Hit, Progress};
use zenko_desktop::smart::ExamState;
use zenko_desktop::toolwin::{ToolFonts, set_entry};
use zenko_desktop::ui::{Kind, Ui};
use zenko_desktop::wake::{Cutter, stops};

struct F;
impl zenko_desktop::ui::Fonts for F {
    fn width(&self, f: &zenko_desktop::ui::Font, s: &str) -> i32 {
        (s.chars().count() as i32) * (f.size.abs().max(6) * 3 / 4)
    }
    fn metrics(&self, f: &zenko_desktop::ui::Font) -> (i32, i32) {
        let s = f.size.abs().max(6);
        (s, s / 3)
    }
}
fn th() -> zenko_desktop::theme::Theme {
    zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(serde_json::json!({})))
}
fn tf() -> ToolFonts {
    ToolFonts { ui: "a".into(), serif: "b".into(), jp: "c".into() }
}
/// every button's command and every word that can be seen
fn cmds(ui: &Ui) -> Vec<String> {
    ui.ws.iter().filter(|w| w.mapped).filter_map(|w| match &w.kind {
        Kind::Button { cmd, .. } | Kind::Check { cmd, .. } => Some(cmd.clone()),
        _ => None,
    }).collect()
}
fn hit(n: &str, text: &str) -> Hit {
    Hit { name: n.into(), kind: "file".into(), path: format!("C:\\{n}"), cmd: String::new(), page: 3, text: text.into(), score: 1.0 }
}
fn view() -> View {
    View {
        pc: Some(Pc { ram: 16.9e9, free: 9e9, cores: 8, gpu: None, disk: 200e9 }),
        models: Some(vec![("llama3.2:3b".into(), 2.0)]),
        cur: "llama3.2:3b".into(),
        memory: vec![("Goals".into(), vec![("g1".into(), "a 7 in bio".into(), "today".into())]), ("Syllabus".into(), vec![(String::new(), "B1.1".into(), "2 of 5".into())])],
        folders: vec!["C:\\Notes".into()],
        ears: true,
        ..Default::default()
    }
}

#[test]
fn brain_tab_offers_what_fits() {
    let mut ui = Ui::new("#ffffff");
    let mut m = MindWin::build(&mut ui, &th(), &tf(), "brain", view());
    m.fit(&mut ui, &F, 900, 680);
    let c = cmds(&ui);
    let setup = c.iter().find(|c| c.starts_with("mi_setup:")).expect("a brain to get").clone();
    assert!(matches!(&m.cmd(&mut ui, &setup)[..], [Want::Setup(x)] if x.starts_with("qwen3.5:")));
    // downloading: no second button, a bar that grows without drawing the tab again
    let mut v = view();
    v.pull = Some(("Downloading x: 1 of 3 GB".into(), 0.3));
    assert!(m.update(&mut ui, v.clone()));
    assert!(!cmds(&ui).iter().any(|c| c.starts_with("mi_setup")));
    let n = ui.ws.len();
    v.pull = Some(("Downloading x: 2 of 3 GB".into(), 0.6));
    assert!(m.update(&mut ui, v.clone()));
    assert_eq!(n, ui.ws.len());
    assert!(!m.update(&mut ui, v));
    // no Ollama: where to get it
    m.update(&mut ui, View { models: None, why: "not found".into(), ..view() });
    m.fit(&mut ui, &F, 900, 680);
    assert!(cmds(&ui).contains(&"mi_ollama".to_string()));
    // a check box tells its new state
    if let Some(Kind::Check { on, .. }) = ui.ws.iter_mut().filter(|w| w.mapped).map(|w| &mut w.kind).find(|k| matches!(k, Kind::Check { cmd, .. } if cmd == "mi_chk:agent_on")) {
        *on = true;
    }
    assert_eq!(m.cmd(&mut ui, "mi_chk:agent_on"), [Want::Cfg("agent_on".into(), true)]);
}

#[test]
fn memory_is_erased_line_by_line_or_all_after_a_second_press() {
    let mut ui = Ui::new("#ffffff");
    let mut m = MindWin::build(&mut ui, &th(), &tf(), "memory", view());
    m.fit(&mut ui, &F, 900, 680);
    assert!(m.cmd(&mut ui, "mi_erase").is_empty(), "nothing picked");
    m.cmd(&mut ui, "mi_row:0");
    assert_eq!(m.sel, None, "a heading can't be picked");
    m.cmd(&mut ui, "mi_row:1");
    assert_eq!(m.cmd(&mut ui, "mi_erase"), [Want::Erase("g1".into())]);
    m.cmd(&mut ui, "mi_row:3");
    assert!(m.cmd(&mut ui, "mi_erase").is_empty(), "a syllabus rating isn't a memory");
    assert!(m.cmd(&mut ui, "mi_erase_all").is_empty());
    m.cmd(&mut ui, "mi_row:1");
    assert!(m.cmd(&mut ui, "mi_erase_all").is_empty(), "another click in between: asked again");
    assert_eq!(m.cmd(&mut ui, "mi_erase_all"), [Want::EraseAll]);
}

#[test]
fn search_finds_opens_and_answers() {
    let mut ui = Ui::new("#ffffff");
    let mut m = MindWin::build(&mut ui, &th(), &tf(), "search", view());
    m.fit(&mut ui, &F, 900, 680);
    assert!(m.key(&mut ui, 0x0d).is_empty());
    set_entry(&mut ui, m.entry, "haber yield");
    assert_eq!(m.key(&mut ui, 0x0d), [Want::Find("haber yield".into())]);
    let f = Found { q: "haber yield".into(), hits: vec![hit("a.pdf", "x * y_1 $5\nhigh pressure lifts the haber yield\nz"), hit("b.pdf", "other")], ..Default::default() };
    let mut v = View { found: f, ..view() };
    m.update(&mut ui, v.clone());
    m.fit(&mut ui, &F, 900, 680);
    assert!(ui.text_mut(m.out).plain().contains("high pressure lifts the haber yield"));
    assert!(ui.text_mut(m.out).plain().contains("$5") && !ui.text_mut(m.out).plain().contains("\\$"));
    m.cmd(&mut ui, "mi_row:1");
    assert!(ui.text_mut(m.out).plain().contains("other"));
    assert!(matches!(&m.cmd(&mut ui, "mi_open")[..], [Want::Open(h)] if h.name == "b.pdf" && h.page == 3));
    assert_eq!(m.cmd(&mut ui, "mi_answer"), [Want::Answer]);
    // reading goes on while you type: the box keeps its words
    set_entry(&mut ui, m.entry, "half a quest");
    v.progress = Some(Progress { on: true, what: "Reading c.pdf".into(), done: 1, all: 9 });
    m.update(&mut ui, v);
    m.fit(&mut ui, &F, 900, 680);
    assert_eq!(zenko_desktop::toolwin::entry_text(&ui, m.entry), "half a quest");
    assert!(cmds(&ui).contains(&"mi_stop".to_string()));
    for (t, _) in TABS {
        m.cmd(&mut ui, &format!("mi_tab:{t}"));
        for (w, h) in [(620, 460), (900, 680), (1600, 1000)] {
            m.fit(&mut ui, &F, w, h);
            ui.draw(&F, &th(), 1.0);
        }
    }
}

#[test]
fn examiner_window() {
    let mut ui = Ui::new("#ffffff");
    let mut m = ExamWin::build(&mut ui, &th(), &tf());
    m.fit(&mut ui, &F, 1000, 760);
    assert!(m.cmd(&mut ui, "ex_mark", false).is_empty(), "no question yet");
    ui.text_mut(m.question).set_plain(&F, "State two functions of proteins.");
    set_entry(&mut ui, m.marks, "2");
    m.cmd(&mut ui, "ex_sub:1", false);
    assert!(m.cmd(&mut ui, "ex_mark", false).is_empty(), "no answer yet");
    // two pages read one after the other end up under each other, a markscheme between them changes nothing
    m.update(&mut ui, &F, &ExamState { rev: 1, read: Some(Ok("enzymes".into())), ..Default::default() });
    m.update(&mut ui, &F, &ExamState { rev: 2, scheme: Some(("ms.pdf".into(), Ok("enzymes; transport;".into()))), ..Default::default() });
    m.update(&mut ui, &F, &ExamState { rev: 3, read: Some(Ok("transport".into())), ..Default::default() });
    match &m.cmd(&mut ui, "ex_mark", false)[..] {
        [examwin::Want::Mark(t)] => {
            assert_eq!((t.answer.as_str(), t.marks, t.subject.as_str()), ("enzymes\n\ntransport", 2, examwin::SUBJECTS[1].1));
            assert!(t.scheme.contains("transport;"));
        }
        x => panic!("{x:?}"),
    }
    assert!(m.cmd(&mut ui, "ex_mark", true).is_empty(), "busy");
    ui.draw(&F, &th(), 1.0);
}

fn tone(n: usize, amp: i16) -> Vec<Vec<u8>> {
    (0..n).map(|_| (0..1600).flat_map(|i| (if i / 20 % 2 == 0 { amp } else { -amp }).to_le_bytes()).collect()).collect()
}

#[test]
fn sentences_are_cut_out_of_the_microphone() {
    let mut c = Cutter::default();
    let mut got = vec![];
    let sound = [tone(20, 30), tone(12, 4000), tone(4, 30), tone(6, 4000), tone(30, 30), tone(1, 8000), tone(20, 30), tone(200, 4000), tone(20, 30), tone(10, 4000), tone(12, 30)].concat();
    for p in sound {
        got.extend(c.feed(&p));
    }
    // one sentence with a short pause inside, no click, no 20 s speech, one more sentence
    assert_eq!(got.len(), 2, "{:?}", got.iter().map(Vec::len).collect::<Vec<_>>());
    assert!(got[0].len() >= 22 * 3200 && got[0].len() <= 40 * 3200);
    assert!(stops("Stop listening.") && stops("stop listening") && !stops("stop the session"));
}
