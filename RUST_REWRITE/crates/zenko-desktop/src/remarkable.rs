//! The reMarkable link, ported from zenko.py: the free rmapi helper (download, install from a file, pair, ls, get),
//! reading a notebook (.rmdoc: rm_pages in reading order, rm_page_content = what the rmscene package reads from a v6
//! .rm page: the pen strokes and the typed text, render_strokes_png, rm_read_doc with the vision model for handwriting).
use crate::brain;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn rm_dir() -> PathBuf {
    crate::data_dir().join("remarkable")
}

fn rm_tool_path() -> PathBuf {
    rm_dir().join(if cfg!(windows) { "rmapi.exe" } else { "rmapi" })
}

fn rm_conf() -> PathBuf {
    rm_dir().join("rmapi.conf")
}

pub fn rm_notes() -> PathBuf {
    rm_dir().join("notes")
}

fn releases() -> String {
    std::env::var("FOX_RMAPI_RELEASES").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://api.github.com/repos/ddvk/rmapi/releases/latest".into())
}

/// shutil.which("rmapi")
fn which() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or(".COM;.EXE;.BAT;.CMD".into()).split(';').map(|s| s.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    for d in std::env::split_paths(&path) {
        for e in &exts {
            let p = d.join(format!("rmapi{e}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// _check_windows_exe(data): a Windows program this PC can run (64-bit Intel/AMD, 32-bit, or ARM64)
pub fn check_windows_exe(data: &[u8]) -> bool {
    if data.len() < 0x40 || &data[..2] != b"MZ" {
        return false;
    }
    let off = u32::from_le_bytes([data[0x3c], data[0x3d], data[0x3e], data[0x3f]]) as usize;
    if data.get(off..off + 4) != Some(b"PE\0\0") {
        return false;
    }
    let Some(m) = data.get(off + 4..off + 6).map(|b| u16::from_le_bytes([b[0], b[1]])) else { return false };
    matches!(m, 0x8664 | 0x14c | 0xaa64)
}

/// rm_tool(): the helper, if it is there (a wrong Mac/Linux download from an older version is removed)
pub fn rm_tool() -> Option<PathBuf> {
    let t = rm_tool_path();
    if t.exists() {
        if cfg!(windows) && let Ok(b) = std::fs::read(&t) {
            if !check_windows_exe(&b[..b.len().min(4096)]) {
                let _ = std::fs::remove_file(&t);
                return which();
            }
        }
        return Some(t);
    }
    which()
}

pub fn rm_paired() -> bool {
    std::fs::metadata(rm_conf()).map(|m| m.len() > 20).unwrap_or(false)
}

/// rm_install_from_file(path): an rmapi.exe (or the .zip it comes in) you downloaded yourself
pub fn rm_install_from_file(path: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(rm_dir());
    let exe_name = if cfg!(windows) { "rmapi.exe" } else { "rmapi" };
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let data = if path.to_string_lossy().to_lowercase().ends_with(".zip") {
        let z = crate::unzip::entries(&raw)?;
        match z.into_iter().find(|(n, _)| n.rsplit('/').next().unwrap_or("").to_lowercase() == exe_name) {
            Some((_, d)) => d,
            None => return Err("That zip isn't the Windows version (no rmapi.exe inside). On the GitHub page, download \
the file whose name has 'windows' in it - not 'darwin' (Mac) or 'linux'.".into()),
        }
    } else {
        raw
    };
    if cfg!(windows) && !check_windows_exe(&data) {
        return Err("That file isn't a Windows program. Download the one with 'windows' in its name (not 'darwin' = Mac, not 'linux').".into());
    }
    std::fs::write(rm_tool_path(), &data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(rm_tool_path(), std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// _ps_get(url, out_path): a download with Windows' own networking (the system proxy / VPN and certificates)
fn ps_get(url: &str, out: Option<&Path>, timeout: u64) -> Result<Vec<u8>, String> {
    if !cfg!(windows) {
        return Err("no powershell".into());
    }
    let mut cmd = "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; $ProgressPreference='SilentlyContinue'; ".to_string();
    match out {
        Some(p) => cmd += &format!("Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{}'", p.to_string_lossy().replace('\'', "''")),
        None => cmd += &format!("(Invoke-WebRequest -UseBasicParsing -Uri '{url}').Content"),
    }
    let r = run_hidden(Path::new("powershell"), &["-NoProfile".into(), "-Command".into(), cmd], None, timeout, None)?;
    if r.0 != 0 {
        let e = String::from_utf8_lossy(&r.2).trim().lines().next().unwrap_or("download failed").chars().take(160).collect();
        return Err(e);
    }
    Ok(r.1)
}

/// subprocess.run(..., capture_output, timeout, creationflags=NO_WINDOW): (code, stdout, stderr)
fn run_hidden(tool: &Path, args: &[String], input: Option<&str>, timeout: u64, cwd: Option<&Path>) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    use std::io::Write;
    let mut c = std::process::Command::new(tool);
    c.args(args).env("RMAPI_CONFIG", rm_conf()).stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut ch = c.spawn().map_err(|e| {
        let s = e.to_string();
        if e.raw_os_error() == Some(193) || e.raw_os_error() == Some(216) || s.contains("not compatible") || s.contains("not a valid") {
            "WRONG_EXE".to_string()
        } else {
            format!("Couldn't start the helper ({s}).")
        }
    })?;
    if let Some(mut si) = ch.stdin.take() {
        let _ = si.write_all(input.unwrap_or("").as_bytes());
    }
    let out = std::sync::Arc::new(std::sync::Mutex::new(None));
    let o2 = out.clone();
    let h = std::thread::spawn(move || {
        let r = ch.wait_with_output();
        *o2.lock().unwrap() = Some(r);
    });
    let t0 = std::time::Instant::now();
    while !h.is_finished() {
        if t0.elapsed().as_secs() >= timeout {
            return Err("TIMEOUT".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let r = out.lock().unwrap().take().unwrap().map_err(|e| e.to_string())?;
    Ok((r.status.code().unwrap_or(-1), r.stdout, r.stderr))
}

/// rm_install_tool(): the latest build of rmapi (free, open source) into Zenko's folder; returns its tag
pub fn rm_install_tool() -> Result<String, String> {
    let _ = std::fs::create_dir_all(rm_dir());
    let mut errors = vec![];
    let rel = match crate::web::http_json(&releases(), 20.0) {
        Ok(r) => Some(r),
        Err(e) => {
            errors.push(e);
            match ps_get(&releases(), None, 180).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) {
                Ok(r) => Some(r),
                Err(e) => {
                    errors.push(e);
                    None
                }
            }
        }
    };
    let Some(rel) = rel.filter(|r| r.as_object().is_some_and(|o| !o.is_empty())) else {
        return Err(format!("I couldn't reach GitHub to download the helper. Use 'Download manually' instead (details: {})",
                           errors.join(" / ").chars().take(200).collect::<String>()));
    };
    let want = if cfg!(windows) { "windows" } else if cfg!(target_os = "linux") { "linux" } else { "mac" };
    let win = cfg!(windows);
    let score = |a: &Value| -> i64 {
        let n = a["name"].as_str().unwrap_or("").to_lowercase();
        if n.contains("darwin") || n.contains("macos") || (win && n.contains("linux")) {
            return -10;
        }
        let is_os = n.contains(want) || (win && regex::Regex::new(r"(^|[-_.])win(64|32|dows)?([-_.]|$)").unwrap().is_match(&n));
        is_os as i64 * 4 + (n.contains("amd64") || n.contains("x86_64") || n.contains("x64")) as i64 * 2
            + (n.ends_with(".zip") || n.ends_with(".exe") || n.ends_with(".tar.gz")) as i64 - n.contains("arm") as i64 * 3
    };
    let mut assets = rel["assets"].as_array().cloned().unwrap_or_default();
    assets.sort_by_key(|a| std::cmp::Reverse(score(a)));
    let Some(a) = assets.first().filter(|a| score(a) >= 4) else {
        return Err("I couldn't find a Windows download of rmapi. Use 'Download manually' instead.".into());
    };
    let name = a["name"].as_str().unwrap_or("rmapi.zip").to_string();
    let url = a["browser_download_url"].as_str().unwrap_or("").to_string();
    let tmp = rm_dir().join(&name);
    match crate::web::http_get(&url, 120.0) {
        Ok(b) => std::fs::write(&tmp, b).map_err(|e| e.to_string())?,
        Err(_) => {
            ps_get(&url, Some(&tmp), 300).map_err(|e| format!("The download was blocked ({}). Use 'Download manually' instead.",
                                                               e.chars().take(120).collect::<String>()))?;
        }
    }
    if name.to_lowercase().ends_with(".tar.gz") {
        let gz = std::fs::read(&tmp).map_err(|e| e.to_string())?;
        let tar = gunzip(&gz).ok_or("The rmapi download didn't contain rmapi.")?;
        let data = untar_find(&tar, "rmapi").ok_or("The rmapi download didn't contain rmapi.")?;
        std::fs::write(rm_tool_path(), data).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(rm_tool_path(), std::fs::Permissions::from_mode(0o755));
        }
    } else {
        rm_install_from_file(&tmp)?;
    }
    let _ = std::fs::remove_file(&tmp);
    Ok(rel["tag_name"].as_str().unwrap_or("").to_string())
}

fn gunzip(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < 18 || b[0] != 0x1f || b[1] != 0x8b {
        return None;
    }
    let flg = b[3];
    let mut i = 10;
    if flg & 4 != 0 {
        i += 2 + u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    }
    for bit in [8u8, 16] {
        if flg & bit != 0 {
            i += b[i..].iter().position(|&c| c == 0)? + 1;
        }
    }
    if flg & 2 != 0 {
        i += 2;
    }
    miniz_oxide::inflate::decompress_to_vec(b.get(i..b.len() - 8)?).ok()
}

fn untar_find(t: &[u8], base: &str) -> Option<Vec<u8>> {
    let mut i = 0;
    while i + 512 <= t.len() {
        let h = &t[i..i + 512];
        if h.iter().all(|&c| c == 0) {
            break;
        }
        let name = String::from_utf8_lossy(&h[..100]).trim_end_matches('\0').to_string();
        let size = usize::from_str_radix(String::from_utf8_lossy(&h[124..136]).trim_matches(|c: char| c == '\0' || c == ' '), 8).unwrap_or(0);
        let start = i + 512;
        if name.rsplit('/').next() == Some(base) {
            return t.get(start..start + size).map(|s| s.to_vec());
        }
        i = start + size.div_ceil(512) * 512;
    }
    None
}

/// rm_run(args, code, timeout, cwd): the helper's output, or a friendly error ("NEED_CODE" when it wants one)
pub fn rm_run(args: &[&str], code: Option<&str>, timeout: u64, cwd: Option<&Path>) -> Result<String, String> {
    let tool = rm_tool().ok_or("rmapi isn't installed yet (Notes > Set up).")?;
    let _ = std::fs::create_dir_all(rm_dir());
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let input = code.map(|c| format!("{c}\n"));
    let r = match run_hidden(&tool, &args, input.as_deref(), timeout, Some(cwd.unwrap_or(&rm_dir()))) {
        Ok(r) => r,
        Err(e) if e == "WRONG_EXE" => {
            let _ = std::fs::remove_file(&tool);
            return Err("The helper was the wrong version for Windows, so I removed it. Press Download again (fixed now), or Download manually.".into());
        }
        Err(e) if e == "TIMEOUT" => return Err("reMarkable didn't answer in time. Check your internet and try again.".into()),
        Err(e) => return Err(e),
    };
    let (so, se) = (String::from_utf8_lossy(&r.1).replace("\r\n", "\n"), String::from_utf8_lossy(&r.2).replace("\r\n", "\n"));
    let out = format!("{so}{se}");
    if out.to_lowercase().contains("one-time code") && code.is_none() {
        return Err("NEED_CODE".into());
    }
    if r.0 != 0 {
        let msg = if out.trim().is_empty() { "unknown error".to_string() } else { out.trim().lines().last().unwrap_or("").to_string() };
        return Err(format!("reMarkable: {}", msg.chars().take(160).collect::<String>()));
    }
    Ok(so)
}

/// rm_pair(code)
pub fn rm_pair(code: &str) -> Result<(), String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.chars().count() < 6 {
        return Err("That code looks too short. Get a fresh one at my.remarkable.com/device/desktop/connect".into());
    }
    rm_run(&["ls"], Some(&code), 120, None).map(|_| ())
}

/// rm_ls's parse of the helper's listing: folders first, then by name
pub fn ls_parse(out: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r"^\s*\[(d|f)\]\s+(.*\S)\s*$").unwrap();
    let mut items: Vec<(String, String)> = out.lines().filter_map(|l| re.captures(l).map(|m| (m[1].to_string(), m[2].to_string()))).collect();
    items.sort_by_key(|x| (x.0 != "d", x.1.to_lowercase()));
    items
}

pub fn rm_ls(path: &str) -> Result<Vec<(String, String)>, String> {
    Ok(ls_parse(&rm_run(&["ls", path], None, 90, None)?))
}

/// rm_safe(name)
pub fn rm_safe(name: &str) -> String {
    let s = regex::Regex::new(r#"[\\/:*?"<>|]+"#).unwrap().replace_all(name, "_").trim().to_string();
    if s.is_empty() { "note".into() } else { s }
}

/// rm_download(path): one document as .rmdoc into the notes folder; the local file
pub fn rm_download(path: &str) -> Result<PathBuf, String> {
    let _ = std::fs::create_dir_all(rm_notes());
    let tmp = rm_notes().join("_dl");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    rm_run(&["get", path], None, 180, Some(&tmp))?;
    let files: Vec<PathBuf> = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    let Some(src) = files.iter().max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).cloned() else {
        return Err(format!("Nothing was downloaded for \u{201c}{path}\u{201d}."));
    };
    let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dst = rm_notes().join(format!("{}{ext}", rm_safe(&path.trim_matches('/').replace('/', " - "))));
    let _ = std::fs::remove_file(&dst);
    std::fs::rename(&src, &dst).or_else(|_| std::fs::copy(&src, &dst).map(|_| ())).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(dst)
}

/// rm_pages(doc): [(page index, .rm bytes)] in reading order (the .content's cPages / pages, then the rest by name)
pub fn rm_pages(zip: &[u8]) -> Result<Vec<(usize, Vec<u8>)>, String> {
    let z = crate::unzip::entries(zip)?;
    let mut order: Vec<String> = vec![];
    if let Some((_, c)) = z.iter().find(|(n, _)| n.ends_with(".content"))
        && let Ok(c) = serde_json::from_slice::<Value>(c) {
        if let Some(cp) = c.get("cPages").filter(|v| v.is_object()) {
            let mut pg: Vec<&Value> = cp["pages"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
            pg.retain(|p| !crate::plan::truthy(&p["deleted"]));
            pg.sort_by(|a, b| a["idx"]["value"].as_str().unwrap_or("").cmp(b["idx"]["value"].as_str().unwrap_or("")));
            order = pg.iter().map(|p| p["id"].as_str().unwrap_or("").to_string()).collect();
        } else if let Some(p) = c.get("pages").and_then(|v| v.as_array()) {
            order = p.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        }
    }
    let stem = |n: &str| {
        let b = n.rsplit('/').next().unwrap_or(n);
        b.rsplit_once('.').map(|x| x.0).unwrap_or(b).to_string()
    };
    let mut rms: Vec<(String, &str)> = vec![];
    for (n, _) in &z {
        if n.ends_with(".rm") {
            let k = stem(n);
            match rms.iter_mut().find(|(kk, _)| *kk == k) {
                Some(e) => e.1 = n,
                None => rms.push((k, n)),
            }
        }
    }
    let mut seq: Vec<&str> = order.iter().filter_map(|i| rms.iter().find(|(k, _)| k == i).map(|(_, n)| *n)).collect();
    let mut rest: Vec<&str> = rms.iter().filter(|(k, _)| !order.contains(k)).map(|(_, n)| *n).collect();
    rest.sort();
    seq.extend(rest);
    Ok(seq.into_iter().enumerate().map(|(i, n)| (i, z.iter().find(|(k, _)| k == n).map(|(_, d)| d.clone()).unwrap_or_default())).collect())
}

// ---- rmscene's v6 reader: just what rm_page_content uses -----------------------------------------------------------
const HEADER_V6: &[u8] = b"reMarkable .lines file, version=6          ";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct Id(u8, u64);

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
    /// the end of the block being read (has_subblock looks no further)
    end: usize,
}

type R<T> = Result<T, ()>;

impl Rd<'_> {
    fn bytes(&mut self, n: usize) -> R<&[u8]> {
        let s = self.d.get(self.p..self.p + n).ok_or(())?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> R<u8> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> R<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> R<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> R<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn f64(&mut self) -> R<f64> {
        let b = self.bytes(8)?;
        Ok(f64::from_le_bytes(b.try_into().unwrap()))
    }
    fn varuint(&mut self) -> R<u64> {
        let (mut r, mut sh) = (0u64, 0);
        loop {
            let i = self.u8()?;
            if sh < 64 {
                r |= ((i & 0x7f) as u64) << sh;
            }
            sh += 7;
            if i & 0x80 == 0 {
                return Ok(r);
            }
        }
    }
    fn tag_peek(&mut self) -> Option<(u64, u8)> {
        let p = self.p;
        let r = self.varuint().ok().map(|x| (x >> 4, (x & 0xf) as u8));
        self.p = p;
        r.filter(|t| matches!(t.1, 0xf | 0xc | 0x8 | 0x4 | 0x1))
    }
    fn tag(&mut self, idx: u64, ty: u8) -> R<()> {
        match self.tag_peek() {
            Some((i, t)) if i == idx && t == ty => {
                self.varuint()?;
                Ok(())
            }
            _ => Err(()),
        }
    }
    fn check_tag(&mut self, idx: u64, ty: u8) -> bool {
        self.tag_peek() == Some((idx, ty))
    }
    fn id(&mut self, idx: u64) -> R<Id> {
        self.tag(idx, 0xf)?;
        Ok(Id(self.u8()?, self.varuint()?))
    }
    fn int(&mut self, idx: u64) -> R<u32> {
        self.tag(idx, 0x4)?;
        self.u32()
    }
    fn float(&mut self, idx: u64) -> R<f32> {
        self.tag(idx, 0x4)?;
        self.f32()
    }
    fn double(&mut self, idx: u64) -> R<f64> {
        self.tag(idx, 0x8)?;
        self.f64()
    }
    /// read_subblock(index): (its start, its length)
    fn sub(&mut self, idx: u64) -> R<(usize, usize)> {
        self.tag(idx, 0xc)?;
        let n = self.u32()? as usize;
        Ok((self.p, n))
    }
    /// leave a subblock: past its end (an overflow is an error, as in rmscene)
    fn leave(&mut self, (s, n): (usize, usize)) -> R<()> {
        if self.p > s + n {
            return Err(());
        }
        self.p = s + n;
        Ok(())
    }
    fn has_sub(&mut self, idx: u64) -> bool {
        self.end > self.p && self.check_tag(idx, 0xc)
    }
    /// read_string_with_format(index): (text, format code)
    fn string_fmt(&mut self, idx: u64) -> R<(String, Option<u32>)> {
        let sb = self.sub(idx)?;
        let n = self.varuint()? as usize;
        if self.u8()? != 1 || n + 2 > sb.1 {
            return Err(());
        }
        let s = std::str::from_utf8(self.bytes(n)?).map_err(|_| ())?.to_string();
        let f = if self.check_tag(2, 0x4) { Some(self.int(2)?) } else { None };
        self.leave(sb)?;
        Ok((s, f))
    }
}

/// a text item: its id, neighbours, deleted length and value (Ok(text) or Err(format code))
struct TItem {
    id: Id,
    left: Id,
    right: Id,
    del: u32,
    val: Result<String, u32>,
}

/// SceneLineItemBlock's line, if it is one rm_page_content keeps: [(x, y, width)]
fn line_block(r: &mut Rd, version: u8) -> R<Option<Vec<(f64, f64, f64)>>> {
    r.id(1)?;
    r.id(2)?;
    r.id(3)?;
    r.id(4)?;
    r.int(5)?;
    if !r.has_sub(6) {
        return Ok(None);
    }
    let sb = r.sub(6)?;
    if r.u8()? != 3 {
        return Err(());
    }
    let tool = r.int(1)?;
    if !matches!(tool, 0..=8 | 12..=18 | 21 | 23) {
        return Err(());
    }
    let color = r.int(2)?;
    if color > 13 {
        return Err(());
    }
    r.double(3)?;
    r.float(4)?;
    let ps = r.sub(5)?;
    let size = match version { 1 => 0x18, 2 => 0x0e, _ => return Err(()) };
    if ps.1 % size != 0 {
        return Err(());
    }
    let mut pts = vec![];
    for _ in 0..ps.1 / size {
        let (x, y) = (r.f32()? as f64, r.f32()? as f64);
        let w = if version == 1 {
            r.f32()?;
            r.f32()?;
            let w = (r.f32()? as f64 * 4.0).round_ties_even();
            r.f32()?;
            w
        } else {
            r.u16()?;
            let w = r.u16()? as f64;
            r.u8()?;
            r.u8()?;
            w
        };
        pts.push((x, y, (w / 4.0).max(1.0)));
    }
    r.leave(ps)?;
    r.id(6)?;
    r.leave(sb)?;
    if pts.is_empty() || tool == 6 || tool == 8 {
        return Ok(None);
    }
    Ok(Some(pts))
}

fn text_block(r: &mut Rd) -> R<Vec<TItem>> {
    if r.id(1)? != Id(0, 0) {
        return Err(());
    }
    let s2 = r.sub(2)?;
    let s21 = r.sub(1)?;
    let s211 = r.sub(1)?;
    let n = r.varuint()?;
    let mut items = vec![];
    for _ in 0..n {
        let sb = r.sub(0)?;
        let id = r.id(2)?;
        let left = r.id(3)?;
        let right = r.id(4)?;
        let del = r.int(5)?;
        let val = if r.has_sub(6) {
            let (t, f) = r.string_fmt(6)?;
            match f { Some(f) => Err(f), None => Ok(t) }
        } else {
            Ok(String::new())
        };
        r.leave(sb)?;
        items.push(TItem { id, left, right, del, val });
    }
    r.leave(s211)?;
    r.leave(s21)?;
    // the formatting and the last section aren't needed for the words; rmscene still reads them
    let s22 = r.sub(2)?;
    r.leave(s22)?;
    r.leave(s2)?;
    let s3 = r.sub(3)?;
    r.f64()?;
    r.f64()?;
    r.leave(s3)?;
    r.float(4)?;
    Ok(items)
}

/// toposort_items: the order of the expanded characters (Kahn's algorithm, ready ids by (-part1, part2))
fn toposort(items: &[(Id, Id, Id)]) -> Vec<Id> {
    use std::collections::{BinaryHeap, HashMap, HashSet};
    use std::cmp::Reverse;
    // nodes: 0 = start, 2 = end, (1, -part1, part2) = items
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    enum N { Start, It(Reverse<u8>, u64), End }
    let known: HashSet<Id> = items.iter().map(|i| i.0).collect();
    let nid = |i: Id| N::It(Reverse(i.0), i.1);
    let side = |s: Id, left: bool| if s == Id(0, 0) || !known.contains(&s) { if left { N::Start } else { N::End } } else { nid(s) };
    let mut indeg: HashMap<N, i64> = HashMap::new();
    let mut deps: HashMap<N, Vec<N>> = HashMap::new();
    let mut all: HashSet<N> = [N::Start, N::End].into_iter().collect();
    let mut seen = HashSet::new();
    for &(id, l, r) in items {
        if !seen.insert(id) {
            continue;
        }
        let (me, ln, rn) = (nid(id), side(l, true), side(r, false));
        all.extend([me, ln, rn]);
        *indeg.entry(me).or_default() += 1;
        deps.entry(ln).or_default().push(me);
        *indeg.entry(rn).or_default() += 1;
        deps.entry(me).or_default().push(rn);
    }
    let mut ready: BinaryHeap<Reverse<N>> = all.iter().filter(|n| indeg.get(n).copied().unwrap_or(0) == 0).map(|n| Reverse(*n)).collect();
    let back: HashMap<N, Id> = items.iter().map(|i| (nid(i.0), i.0)).collect();
    let mut out = vec![];
    while let Some(Reverse(n)) = ready.pop() {
        if let Some(id) = back.get(&n) {
            out.push(*id);
        }
        if n == N::End {
            break;
        }
        for d in deps.get(&n).cloned().unwrap_or_default() {
            let e = indeg.entry(d).or_default();
            *e -= 1;
            if *e == 0 {
                ready.push(Reverse(d));
            }
        }
    }
    out
}

/// TextDocument.from_scene_item(root_text): the paragraphs' words, one per line (empty ones left out)
fn typed_text(items: &[TItem]) -> String {
    // expand_text_items: one entry per character, each with an explicit id
    let mut chars: Vec<(Id, Id, Id, Result<String, u32>)> = vec![];
    for it in items {
        let vals: Vec<Result<String, u32>> = if it.del > 0 {
            vec![Ok(String::new()); it.del as usize]
        } else {
            match &it.val {
                Err(f) => {
                    chars.push((it.id, it.left, it.right, Err(*f)));
                    continue;
                }
                Ok(s) => s.chars().map(|c| Ok(c.to_string())).collect(),
            }
        };
        if vals.is_empty() {
            continue;
        }
        let (mut id, mut left) = (it.id, it.left);
        let n = vals.len();
        for (k, v) in vals.into_iter().enumerate() {
            if k + 1 < n {
                let right = Id(id.0, id.1 + 1);
                chars.push((id, left, right, v));
                left = id;
                id = right;
            } else {
                chars.push((id, left, it.right, v));
            }
        }
    }
    // CrdtSequence keeps the last item for an id
    let mut by: std::collections::HashMap<Id, Result<String, u32>> = std::collections::HashMap::new();
    let mut order_items: Vec<(Id, Id, Id)> = vec![];
    for (id, l, r, v) in &chars {
        if let Some(p) = order_items.iter().position(|x| x.0 == *id) {
            order_items[p] = (*id, *l, *r);
        } else {
            order_items.push((*id, *l, *r));
        }
        by.insert(*id, v.clone());
    }
    let keys = toposort(&order_items);
    let mut paras: Vec<String> = vec![];
    let mut i = 0;
    while i < keys.len() {
        if by[&keys[i]].as_ref().ok().map(|s| s.as_str()) == Some("\n") {
            i += 1;
        }
        let mut s = String::new();
        while i < keys.len() {
            match &by[&keys[i]] {
                Err(_) => {}
                Ok(c) if c == "\n" => break,
                Ok(c) => s += c,
            }
            i += 1;
        }
        paras.push(s);
    }
    paras.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

/// rm_page_content(rm_bytes): (typed text, strokes [[(x, y, width)]])
pub fn rm_page_content(b: &[u8]) -> (String, Vec<Vec<(f64, f64, f64)>>) {
    if !b.starts_with(HEADER_V6) {
        return (String::new(), vec![]);
    }
    let mut r = Rd { d: b, p: HEADER_V6.len(), end: b.len() };
    let (mut strokes, mut text): (Vec<Vec<(f64, f64, f64)>>, Option<Vec<TItem>>) = (vec![], None);
    loop {
        let Ok(len) = r.u32() else { break };
        let Ok(hd) = r.bytes(4).map(|h| h.to_vec()) else { return (String::new(), vec![]) };
        if hd[0] != 0 || hd[1] > hd[2] {
            return (String::new(), vec![]);
        }
        let start = r.p;
        if start + len as usize > b.len() {
            return (String::new(), vec![]);
        }
        r.end = start + len as usize;
        match hd[3] {
            0x05 => {
                if let Ok(Some(l)) = line_block(&mut r, hd[2]) {
                    if r.p > r.end {
                        return (String::new(), vec![]);
                    }
                    strokes.push(l);
                }
            }
            0x07 => {
                if let Ok(t) = text_block(&mut r) {
                    if r.p > r.end {
                        return (String::new(), vec![]);
                    }
                    text = Some(t);
                }
            }
            _ => {}
        }
        r.p = start + len as usize;
    }
    (text.map(|t| typed_text(&t)).unwrap_or_default(), strokes)
}

/// render_strokes_png(strokes, max_w=900): handwriting in black on white (grayscale PNG)
pub fn render_strokes_png(strokes: &[Vec<(f64, f64, f64)>], max_w: f64) -> Option<Vec<u8>> {
    let pts: Vec<(f64, f64)> = strokes.iter().flatten().map(|p| (p.0, p.1)).collect();
    if pts.is_empty() {
        return None;
    }
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let pad = 20.0;
    let sc = ((max_w - 2.0 * pad) / (x1 - x0).max(1.0)).min(1.0);
    let w = ((x1 - x0) * sc) as i64 + 2 * pad as i64;
    let h = (((y1 - y0) * sc) as i64 + 2 * pad as i64).min(3000);
    let (wu, hu) = (w.max(0) as usize, h.max(0) as usize);
    let mut buf = vec![0xffu8; wu * hu];
    let mut dot = |cx: f64, cy: f64, r: f64| {
        let ri = r as i64;
        let (cxi, cyi) = (cx as i64, cy as i64);
        for yy in (cyi - ri).max(0)..(cyi + ri + 1).min(h) {
            for xx in (cxi - ri).max(0)..(cxi + ri + 1).min(w) {
                buf[yy as usize * wu + xx as usize] = 0;
            }
        }
    };
    for s in strokes {
        let mut prev: Option<(f64, f64)> = None;
        for &(x, y, wd) in s {
            let (px, py) = ((x - x0) * sc + pad, (y - y0) * sc + pad);
            let r = (wd * sc * 0.5).clamp(0.8, 3.0);
            match prev {
                Some((ax, ay)) => {
                    let (dx, dy) = (px - ax, py - ay);
                    let n = dx.abs().max(dy.abs()) as i64 + 1;
                    for k in 0..n {
                        dot(ax + dx * k as f64 / n as f64, ay + dy * k as f64 / n as f64, r);
                    }
                }
                None => dot(px, py, r),
            }
            prev = Some((px, py));
        }
    }
    // a grayscale PNG (colour type 0)
    let mut raw = Vec::with_capacity((wu + 1) * hu);
    for y in 0..hu {
        raw.push(0);
        raw.extend_from_slice(&buf[y * wu..(y + 1) * wu]);
    }
    let chunk = |out: &mut Vec<u8>, t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut td = t.to_vec();
        td.extend_from_slice(d);
        out.extend_from_slice(&td);
        out.extend_from_slice(&crate::eyes::crc32(&td).to_be_bytes());
    };
    let mut ihdr = (wu as u32).to_be_bytes().to_vec();
    ihdr.extend_from_slice(&(hu as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    chunk(&mut out, b"IEND", b"");
    Some(out)
}

/// rm_read_doc(doc, vision_model, progress): typed text + handwriting read by the vision model, as Markdown
pub fn rm_read_doc(doc: &[u8], vision_model: &str, progress: &mut dyn FnMut(String)) -> Result<String, String> {
    let pages = rm_pages(doc)?;
    let n = pages.len();
    let mut out = vec![];
    for (i, data) in pages {
        let (typed, strokes) = rm_page_content(&data);
        let mut part = vec![];
        if !typed.is_empty() {
            part.push(typed);
        }
        if !strokes.is_empty()
            && let Some(png) = render_strokes_png(&strokes, 900.0) {
            progress(format!("Reading handwriting, page {} of {n}...", i + 1));
            let txt = match brain::ollama_vision("Transcribe ALL the handwriting in this image exactly, keeping line breaks. \
Medical/pathology terms are likely. Output only the text.", &[png], vision_model, 240.0, None, None) {
                Ok(t) => t,
                Err(e) if e == "NO_OLLAMA" => "[handwriting not read: Ollama isn't running]".into(),
                Err(e) if e.starts_with("NO_VISION") => format!("[handwriting not read: run  ollama pull {vision_model}]"),
                Err(e) => return Err(e),
            };
            part.push(txt);
        }
        if !part.is_empty() {
            out.push(format!("## Page {}\n\n{}", i + 1, part.join("\n\n")));
        }
    }
    Ok(if out.is_empty() { "(No writing found in this notebook.)".into() } else { out.join("\n\n") })
}

/// notes_render's read(): download, read and save the notebook as Markdown; its name
pub fn rm_read_notebook(full: &str, title: &str, vision_model: &str, progress: &mut dyn FnMut(String)) -> Result<String, String> {
    progress(format!("Downloading \u{201c}{title}\u{201d}..."));
    let docp = rm_download(full)?;
    progress("Reading pages...".into());
    let doc = std::fs::read(&docp).map_err(|e| e.to_string())?;
    let md = rm_read_doc(&doc, vision_model, progress)?;
    let name = rm_safe(title);
    std::fs::write(rm_notes().join(format!("{name}.md")), format!("# {title}\n\n{md}\n")).map_err(|e| e.to_string())?;
    Ok(name)
}
