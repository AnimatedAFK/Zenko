//! zenko.py make_timetable_pdf + export_pdf: a black-and-white 3:4 PDF of a day's timetable (the reMarkable's shape).
use crate::Companion;

/// pdf_esc(t): latin-1 with "?" for the rest, and \ ( ) escaped
pub fn pdf_esc(t: &str) -> String {
    t.chars().map(|c| if (c as u32) < 256 { c } else { '?' }).collect::<String>()
        .replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect()
}

/// make_timetable_pdf(title, rows): rows = (time, task, minutes, done)
pub fn make_timetable_pdf(title: &str, rows: &[(String, String, i64, bool)]) -> Vec<u8> {
    let (w, h, per) = (504, 672, 10);
    let chunks: Vec<&[(String, String, i64, bool)]> = if rows.is_empty() { vec![&[]] } else { rows.chunks(per).collect() };
    let mut objs: Vec<Vec<u8>> = vec![vec![], vec![],
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec()];
    let mut kids = vec![];
    let n = chunks.len();
    for (pi, chunk) in chunks.iter().enumerate() {
        let mut ops: Vec<String> = vec![];
        let text = |ops: &mut Vec<String>, x: i64, y: i64, size: i64, t: &str, bold: bool| {
            ops.push(format!("BT /{} {size} Tf {x} {y} Td ({}) Tj ET", if bold { "F2" } else { "F1" }, pdf_esc(t)));
        };
        let t = if n > 1 { format!("{title}  (page {})", pi + 1) } else { title.to_string() };
        text(&mut ops, 36, 626, 20, &t, true);
        ops.push("1.5 w 36 614 m 468 614 l S".into());
        let mut y: i64 = 580;
        for (tm, task, mn, done) in chunk.iter() {
            ops.push(format!("1.2 w 36 {} 18 18 re S", y - 2));
            if *done {
                ops.push(format!("2 w 39 {} m 44 {} l 52 {} l S", y + 6, y + 1, y + 13));
            }
            text(&mut ops, 66, y + 2, 16, tm, true);
            text(&mut ops, 122, y + 2, 15, &task.chars().take(34).collect::<String>(), false);
            text(&mut ops, 122, y - 12, 9, &format!("{mn} min"), false);
            ops.push(format!("0.4 w 36 {} m 468 {} l S", y - 22, y - 22));
            y -= 46;
        }
        text(&mut ops, 36, 112, 11, "Notes", true);
        for i in 0..5 {
            ops.push(format!("0.4 w 36 {} m 468 {} l S", 92 - i * 18, 92 - i * 18));
        }
        let content = latin1(&ops.join("\n"));
        let mut o = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        o.extend(&content);
        o.extend(b"\nendstream");
        objs.push(o);
        let cobj = objs.len();
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 3 0 R \
                           /F2 4 0 R >> >> /Contents {cobj} 0 R >>").into_bytes());
        kids.push(objs.len());
    }
    objs[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    objs[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.iter().map(|k| format!("{k} 0 R")).collect::<Vec<_>>().join(" "),
                      kids.len()).into_bytes();
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
                            "November", "December"];

impl Companion {
    /// export_pdf(): the day's timetable (tt_day days from today) into Documents; Some(folder) when it saved
    pub fn export_pdf(&mut self, _now: f64, tt_day: i64) -> Option<String> {
        let today = crate::plan::parse_iso(&crate::today_iso()).unwrap_or(0);
        let day = today + tt_day;
        let d = crate::plan::iso(day);
        let rows: Vec<(String, String, i64, bool)> = crate::tt::tt_today(&self.tt, &d).into_iter().map(|i| {
            let it = &self.tt[i];
            let s = |k: &str| it[k].as_str().map(String::from).unwrap_or_else(|| it[k].to_string());
            (s("start"), s("task"), it["mins"].as_f64().unwrap_or(0.0) as i64, crate::tt::tt_done(it, &d))
        }).collect();
        if rows.is_empty() {
            self.say("Nothing to export yet. Add some timetable items first.", 6.0);
            return None;
        }
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
        let mut folder = std::path::Path::new(&home).join("Documents");
        if !folder.is_dir() {
            folder = crate::data_dir();
        }
        let (y, mo, dd): (i64, i64, i64) = (d[0..4].parse().unwrap_or(0), d[5..7].parse().unwrap_or(1), d[8..10].parse().unwrap_or(1));
        let title = format!("Timetable - {} {dd:02} {} {y}", DAYS[crate::lifechat::weekday(day)], MONTHS[mo as usize - 1]);
        let path = folder.join(format!("Zenko_timetable_{d}.pdf"));
        let r = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&path, make_timetable_pdf(&title, &rows)));
        if let Err(e) = r {
            self.say(&format!("Couldn't save the PDF: {e}"), 8.0);
            return None;
        }
        let f = folder.to_string_lossy().to_string();
        self.say(&format!("Saved {} in {f}. Import it with the reMarkable desktop app.",
                          path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), 12.0);
        self.events.push(crate::Ev::Beep { kind: "happy".into(), variety: false });
        Some(f)
    }
}
