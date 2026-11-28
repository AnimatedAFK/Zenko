//! open_app's search (zenko.py APPS / SITES / start_menu_apps / open_app). The host supplies the OS parts.

use crate::routes17::py_title;

pub const APPS: &[(&str, &str)] = &[
    ("spotify", "spotify:"), ("word", "winword"), ("microsoft word", "winword"), ("excel", "excel"),
    ("powerpoint", "powerpnt"), ("power point", "powerpnt"), ("ppt", "powerpnt"), ("outlook", "outlook"),
    ("onenote", "onenote"), ("one note", "onenote"), ("teams", "msteams:"), ("microsoft teams", "msteams:"),
    ("chrome", "chrome"), ("google chrome", "chrome"), ("edge", "msedge"), ("microsoft edge", "msedge"),
    ("firefox", "firefox"), ("brave", "brave"), ("notepad", "notepad"), ("calculator", "calc"), ("calc", "calc"),
    ("paint", "mspaint"), ("file explorer", "explorer"), ("explorer", "explorer"), ("files", "explorer"),
    ("my files", "explorer"), ("settings", "ms-settings:"), ("windows settings", "ms-settings:"),
    ("vs code", "code"), ("vscode", "code"), ("visual studio code", "code"), ("terminal", "wt"), ("command prompt", "cmd"),
    ("task manager", "taskmgr"), ("camera", "microsoft.windows.camera:"), ("clock", "ms-clock:"), ("alarms", "ms-clock:"),
    ("photos", "ms-photos:"), ("mail", "outlookmail:"), ("calendar", "outlookcal:"), ("store", "ms-windows-store:"),
    ("snipping tool", "ms-screenclip:"), ("zoom", "zoommtg:"), ("whatsapp", "whatsapp:"), ("discord", "discord:"),
    ("remarkable", ""), ("anki", ""), ("obsidian", "obsidian:"), ("notion", "notion:"),
];

pub const SITES: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com"), ("gmail", "https://mail.google.com"), ("google", "https://www.google.com"),
    ("google drive", "https://drive.google.com"), ("drive", "https://drive.google.com"),
    ("google docs", "https://docs.google.com"), ("chatgpt", "https://chatgpt.com"), ("claude", "https://claude.ai"),
    ("uworld", "https://www.uworld.com"), ("amboss", "https://next.amboss.com"), ("pubmed", "https://pubmed.ncbi.nlm.nih.gov"),
    ("wikipedia", "https://www.wikipedia.org"), ("canvas", "https://canvas.instructure.com"), ("whatsapp web", "https://web.whatsapp.com"),
];

/// start_menu_apps(): [(name, shortcut path)] in os.walk order, first name wins
pub fn start_menu_apps(roots: &[std::path::PathBuf]) -> Vec<(String, String)> {
    fn walk(d: &std::path::Path, res: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        let mut files = vec![];
        let mut dirs = vec![];
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() { dirs.push(p) } else { files.push(p) }
        }
        for p in files {
            let f = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let fl = f.to_lowercase();
            if (fl.ends_with(".lnk") || fl.ends_with(".url")) && !fl.contains("uninstall") {
                let stem = f[..f.rfind('.').unwrap_or(f.len())].to_string();
                if !res.iter().any(|(k, _)| *k == stem) {
                    res.push((stem, p.to_string_lossy().into_owned()));
                }
            }
        }
        for d in dirs { walk(&d, res) }
    }
    let mut res = vec![];
    for r in roots { walk(r, &mut res) }
    res
}

/// the best Start-menu match (score >= 0.75), as open_app scores it
pub fn best_app<'a>(n: &str, apps: &'a [(String, String)]) -> Option<&'a (String, String)> {
    let (mut best, mut score) = (None, 0.0);
    for kv in apps {
        let kl = kv.0.to_lowercase();
        let s = crate::pydifflib::ratio(n, &kl) + if kl.starts_with(n) { 0.5 } else { 0.0 } + if kl.contains(n) { 0.3 } else { 0.0 };
        if s > score {
            best = Some(kv);
            score = s;
        }
    }
    if score >= 0.75 { best } else { None }
}

/// open_app after the clean-up: `start` is os.startfile (true when it worked), `browse` webbrowser.open
pub fn open_app_with(n: &str, raw: &str, apps: &dyn Fn() -> Vec<(String, String)>, start: &mut dyn FnMut(&str) -> bool,
                     browse: &mut dyn FnMut(&str)) -> String {
    if let Some((_, t)) = APPS.iter().find(|(k, _)| *k == n) {
        if !t.is_empty() && start(t) {
            return format!("Opening {}.", py_title(n));
        }
    }
    let list = apps();
    if let Some((k, v)) = best_app(n, &list) {
        if start(v) {
            return format!("Opening {k}.");
        }
    }
    if let Some((_, u)) = SITES.iter().find(|(k, _)| *k == n) {
        browse(u);
        return format!("Opening {} in your browser.", py_title(n));
    }
    if start(&n.replace(' ', "")) {
        return format!("Opening {n}.");
    }
    format!("I couldn't find an app called \u{201c}{}\u{201d} on this PC.", raw.trim())
}
