//! The phone app holds the same document as the Zenko Shrine website (shrine.rs): timetable, deadlines, emas, subjects,
//! study time, check-ins, notes, training. phone.rs has the pairing and sealing; this module keeps the two copies equal
//! over the sealed relay. The phone's half is website/js/relay.js.
//!
//! - phone -> laptop `{t:"sync", n, rev, ops}`: path patches made on the phone (n > 0), or n = 0: "I'm here, anything new?"
//! - laptop -> phone `{t:"doc", n, from, rev, ops}`: what turned document `from` into `rev`, or `full` when the phone holds
//!   something else. `n` is the phone's newest change that is in it.
//! phone_doc.json remembers the document the phone was last sent. ntfy.sh allows 250 messages a day per network, so the
//! laptop only speaks up while a phone is there (it asks when it opens), and long messages travel as `z1p.` pieces.

use crate::phone::{MAX_BODY, seal};
use crate::shrine::{shrine_apply, shrine_rev};
use crate::{Companion, data_dir, read_json};
use serde_json::{Value, json};
use std::collections::HashMap;

/// a phone counts as "there" this long after its last message (it says hello every 8 minutes while open)
pub const PHONE_THERE: f64 = 600.0;
const PIECE: usize = 3800;
const MAX_PIECES: usize = 400;

fn by_id(v: &Value) -> Option<Vec<(String, &Value)>> {
    v.as_array()?.iter().map(|x| {
        let id = match x.get("id")? {
            Value::Null => return None,
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        Some((id, x))
    }).collect()
}

/// the patches that turn `a` into `b`, the same way website/js/sync.js diff() writes them
pub fn diff(a: &Value, b: &Value) -> Vec<Value> {
    let mut out = vec![];
    walk(a, b, &mut vec![], &mut out);
    out
}

fn walk(a: &Value, b: &Value, p: &mut Vec<Value>, out: &mut Vec<Value>) {
    if a == b {
        return;
    }
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for k in x.keys().filter(|k| !y.contains_key(*k)) {
            p.push(json!(k));
            out.push(json!({"p": p, "o": "del"}));
            p.pop();
        }
        for (k, v) in y {
            p.push(json!(k));
            match x.get(k) {
                Some(w) => walk(w, v, p, out),
                None => out.push(json!({"p": p, "o": "set", "v": v})),
            }
            p.pop();
        }
        return;
    }
    if !p.is_empty() {
        if let (Some(x), Some(y)) = (by_id(a), by_id(b)) {
            let old: HashMap<&str, &Value> = x.iter().map(|(i, v)| (i.as_str(), *v)).collect();
            let new: std::collections::HashSet<&str> = y.iter().map(|(i, _)| i.as_str()).collect();
            for (id, _) in x.iter().filter(|(i, _)| !new.contains(i.as_str())) {
                p.push(json!(format!("#{id}")));
                out.push(json!({"p": p, "o": "del"}));
                p.pop();
            }
            for (id, v) in &y {
                p.push(json!(format!("#{id}")));
                match old.get(id.as_str()) {
                    Some(w) => walk(w, v, p, out),
                    None => out.push(json!({"p": p, "o": "set", "v": v})),
                }
                p.pop();
            }
            return;
        }
    }
    out.push(json!({"p": p, "o": "set", "v": b}));
}

/// a sealed message as the ntfy bodies that carry it
pub fn pieces(sealed: String, id: &str) -> Vec<String> {
    if sealed.len() <= MAX_BODY {
        return vec![sealed];
    }
    let n = sealed.len().div_ceil(PIECE);
    // "z1." + base64url is plain ASCII, so byte slices are safe
    (0..n).map(|i| format!("z1p.{id}.{i}.{n}.{}", &sealed[i * PIECE..((i + 1) * PIECE).min(sealed.len())])).collect()
}

/// puts pieces back together; whole messages pass straight through
#[derive(Default)]
pub struct Joiner(HashMap<String, Vec<Option<String>>>);

impl Joiner {
    pub fn take(&mut self, s: &str) -> Option<String> {
        let Some(rest) = s.trim().strip_prefix("z1p.") else { return Some(s.to_string()) };
        let mut it = rest.splitn(4, '.');
        let (id, i, n, body) = (it.next()?, it.next()?.parse::<usize>().ok()?, it.next()?.parse::<usize>().ok()?, it.next()?);
        if n == 0 || n > MAX_PIECES || i >= n {
            return None;
        }
        if self.0.len() > 8 {
            self.0.clear();
        }
        let v = self.0.entry(id.to_string()).or_insert_with(|| vec![None; n]);
        if v.len() != n {
            return None;
        }
        v[i] = Some(body.to_string());
        if v.iter().any(|x| x.is_none()) {
            return None;
        }
        self.0.remove(id).map(|v| v.into_iter().flatten().collect())
    }

    /// true while a long message is only half here
    pub fn waiting(&self) -> bool {
        !self.0.is_empty()
    }
}

pub fn is_sync(v: &Value) -> bool {
    v["t"] == "sync"
}

fn held() -> Value {
    read_json("phone_doc.json")
}

fn hold(rev: &str, doc: &Value) {
    let tmp = data_dir().join("phone_doc.json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&json!({"rev": rev, "doc": doc})).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, data_dir().join("phone_doc.json"));
    }
}

impl Companion {
    /// the phone's messages (one or several that waited while Zenko was closed): its changes go into Zenko's own files,
    /// and the answer carries everything the phone doesn't have yet. None: nothing to tell (the status says hello back)
    pub fn phone_sync(&mut self, msgs: &[Value]) -> Option<Value> {
        if msgs.is_empty() {
            return None;
        }
        let mut doc = self.shrine_doc();
        let before = doc.clone();
        for m in msgs {
            shrine_apply(&mut doc, &m["ops"]);
        }
        if doc != before {
            self.shrine_store(&doc, &before);
            doc = self.shrine_doc();
        }
        let n = msgs.iter().filter_map(|m| m["n"].as_i64()).max().unwrap_or(0);
        let had = held();
        let rev = had["rev"].as_str().unwrap_or("").to_string();
        let knows = !rev.is_empty() && msgs.iter().all(|m| m["rev"] == rev.as_str());
        self.phone_doc_msg(&had, doc, n, !knows)
    }

    /// something changed on the laptop while the phone is open
    pub fn phone_push(&mut self) -> Option<Value> {
        let had = held();
        had["rev"].as_str().filter(|r| !r.is_empty())?;
        let doc = self.shrine_doc();
        self.phone_doc_msg(&had, doc, 0, false)
    }

    fn phone_doc_msg(&self, had: &Value, doc: Value, n: i64, full: bool) -> Option<Value> {
        if !full {
            let ops = diff(&had["doc"], &doc);
            if ops.is_empty() {
                // the phone's change is in already (or changed nothing): just say so
                return (n > 0).then(|| json!({"t": "doc", "n": n, "from": had["rev"], "rev": had["rev"], "ops": []}));
            }
            let rev = shrine_rev(&doc);
            hold(&rev, &doc);
            return Some(json!({"t": "doc", "n": n, "from": had["rev"], "rev": rev, "ops": ops}));
        }
        let rev = shrine_rev(&doc);
        hold(&rev, &doc);
        Some(json!({"t": "doc", "n": n, "rev": rev, "full": doc}))
    }
}

/// seal a message for the phone and cut it to size
pub fn seal_pieces(key: &[u8; 32], v: &Value) -> Vec<String> {
    let s = seal(key, v);
    // the nonce at the front is random, so it names the message
    let id: String = s.bytes().skip(3).take(12).map(|b| b as char).collect();
    pieces(s, &id)
}
