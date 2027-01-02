//! The smart parts against a real Ollama on this machine: smartlive agent|notes|exam [photo]. Prints what she did and how long it took.
use serde_json::json;
use zenko_desktop::{Cfg, Companion, brainflow::{Job, JobOut}, smart::SmartJob};

fn pump(f: &mut Companion, t: &mut f64) {
    loop {
        let js = f.take_jobs();
        if js.is_empty() {
            return;
        }
        for j in js {
            if let Job::Smart(s) = j {
                let (k, t0) = (format!("{s:?}").chars().take(12).collect::<String>(), std::time::Instant::now());
                let o = s.run();
                *t += 1.0;
                f.job_done(*t, JobOut::Smart(Box::new(o)));
                println!("   ({k}: {:.0} s)", t0.elapsed().as_secs_f64());
            } else {
                println!("   (another job: {:?})", format!("{j:?}").chars().take(150).collect::<String>());
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::env::temp_dir().join(format!("zk_live_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d); std::env::set_var("TZ", "UTC") };
    const NOW: f64 = 1798889760.0; // Sat 2027-01-02 11:36 UTC
    zenko_desktop::set_fake_now(Some(NOW));
    zenko_desktop::web::set_fetch(std::sync::Arc::new(|r: &zenko_desktop::web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| {
        use std::io::Write;
        let mut c = std::process::Command::new("curl").args(["-s", "--noproxy", "127.0.0.1", "-X", &r.method, "-H", "Content-Type: application/json", "--data-binary", "@-", "-w", "\n%{http_code}", &r.url])
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        c.stdin.take().unwrap().write_all(&r.body).map_err(|e| e.to_string())?;
        let o = c.wait_with_output().map_err(|e| e.to_string())?.stdout;
        let i = o.iter().rposition(|b| *b == b'\n').unwrap_or(0);
        chunk(&o[..i], i as u64);
        match String::from_utf8_lossy(&o[i + 1..]).parse().unwrap_or(0) { 0 => Err("no answer".into()), n => Ok(n) }
    }));
    zenko_desktop::ollama::modern(|| false);
    zenko_desktop::ollama::FLOOR.store(8192, std::sync::atomic::Ordering::Relaxed);
    let m = std::env::var("MODEL").unwrap_or("qwen3.5:4b".into());
    let mut f = Companion::new(Cfg::from(json!({"agent_on": true, "memory_on": true, "recall_on": true, "web_enabled": false, "llm_enabled": true, "llm_model": m, "vision_model": m})), 1.0, 1000.0);
    f.tt = vec![json!({"task": "Bio: enzymes", "start": "14:00", "mins": 45, "date": "2027-01-02", "daily": false, "done": []}),
                json!({"task": "Chem: equilibrium", "start": "17:30", "mins": 60, "date": "2027-01-02", "daily": false, "done": []}),
                json!({"task": "Math: integration", "start": "10:00", "mins": 60, "date": "2027-01-03", "daily": false, "done": []})];
    zenko_desktop::tt::save_tt(&f.tt);
    f.ema_add("print EE draft", Some(NOW + 72000.0), None);
    f.add_deadline(0.0, "Psych IA draft", "2027-01-11", "", None, "typed");
    let mut t = 10.0;
    match a.get(1).map(String::as_str).unwrap_or("agent") {
        "agent" => {
            let said: Vec<String> = a[2..].to_vec();
            let own = ["Move bio to 5, make 10 cards on enzymes and start a lock-in", "can you clear everything i have tomorrow", "no keep it",
                       "my goal is a 7 in bio and i keep messing up dihybrid crosses", "what should i focus on this week?"];
            for q in if said.is_empty() { own.iter().map(|s| s.to_string()).collect() } else { said } {
                println!("> {q}");
                let n = f.chat_log.len();
                if f.chat_send(t, &q, (0, 0)) != zenko_desktop::chat::Sent::Answered {
                    f.brain_fallback(t);
                }
                pump(&mut f, &mut t);
                for l in f.chat_log.iter().skip(n + 1) {
                    println!("  {}: {}", l.0, l.1.replace('\n', "\n     "));
                }
            }
            for x in &f.tt {
                println!("{} {} {}", x["date"], x["start"], x["task"]);
            }
            println!("{}", f.memory_text());
        }
        "notes" => {
            f.recall_add(&a[2]);
            pump(&mut f, &mut t);
            println!("{} {:?}", f.smart.index_note, zenko_desktop::recall::counts());
            for q in &a[3..] {
                f.find_mine(t, q, false);
                pump(&mut f, &mut t);
                println!("> {q} (by meaning: {}) {}", f.smart.found.meaning, f.smart.found.note);
                for h in f.smart.found.hits.iter().take(4) {
                    println!("   {:.2} {} [{}] {}", h.score, zenko_desktop::recall::place(h), h.kind, zenko_desktop::recall::best_line(&h.text, q).chars().take(110).collect::<String>());
                }
            }
            f.recall_answer();
            pump(&mut f, &mut t);
            println!("= {}\n{}", f.smart.found.answer, f.smart.found.note);
        }
        _ => {
            f.exam_scheme(a[2].clone().into());
            pump(&mut f, &mut t);
            f.exam_read(vec![std::fs::read(&a[3]).unwrap()]);
            pump(&mut f, &mut t);
            let (s, r) = (f.smart.exam.scheme.clone().unwrap().1.unwrap(), f.smart.exam.read.clone().unwrap().unwrap());
            println!("scheme {} chars\nread: {r}", s.len());
            f.exam_mark(zenko_desktop::examiner::Task { subject: "Biology HL".into(), number: a[4].clone(), question: a[5].clone(), marks: 0, scheme: s, answer: r, model: String::new() });
            pump(&mut f, &mut t);
            match f.smart.exam.marked.clone().unwrap() {
                Ok(m) => println!("{}\ncards: {}", zenko_desktop::examiner::report(&m), f.exam_cards(t, &m, "bio")),
                Err(e) => println!("ERR {e}"),
            }
            println!("{}", f.memory_text());
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    let _ = SmartJob::Warm(String::new());
}
