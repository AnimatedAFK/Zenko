//! ollama.rs against an Ollama that answers as version 0.40 does (texts copied from a real one)
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use zenko_desktop::{brain, ollama, web};

static UP: AtomicUsize = AtomicUsize::new(1); // 0 closed, 1 running, 2 not installed
static LOG: Mutex<Vec<Value>> = Mutex::new(vec![]);

fn starter() -> bool {
    if UP.load(SeqCst) == 2 {
        return false;
    }
    UP.store(1, SeqCst);
    true
}

/// `max`: the model's own limit
fn serve(max: i64, tags: Value) {
    LOG.lock().unwrap().clear();
    ollama::modern(starter);
    web::set_fetch(Arc::new(move |r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| {
        if UP.load(SeqCst) != 1 {
            return Err("<urlopen error 12029>".into());
        }
        let mut say = |st: u32, v: Value| {
            chunk(v.to_string().as_bytes(), 0);
            if st >= 400 { Err(format!("HTTP Error {st}")) } else { Ok(st) }
        };
        if r.url.ends_with("/api/tags") {
            return say(200, tags.clone());
        }
        let p: Value = serde_json::from_slice(&r.body).unwrap();
        LOG.lock().unwrap().push(p.clone());
        let name = p["model"].as_str().unwrap();
        if !tags["models"].as_array().unwrap().iter().any(|m| m["name"] == name) {
            return say(404, json!({"error": format!("model '{name}' not found")}));
        }
        if name.contains("big") {
            return say(500, json!({"error": "model requires more system memory (9.1 GiB) than is available (3.2 GiB)"}));
        }
        let ctx = p["options"]["num_ctx"].as_i64().unwrap_or(4096).min(max);
        let n: i64 = p["messages"].as_array().unwrap().iter().map(|m| m["content"].as_str().unwrap().chars().count() as i64).sum();
        if n > ctx {
            return say(400, json!({"error": format!("request ({n} tokens) exceeds the available context size ({ctx} tokens), try increasing it")}));
        }
        say(200, json!({"message": {"role": "assistant", "content": "kon"}}))
    }));
}

fn tags(n: &[&str]) -> Value {
    json!({"models": n.iter().map(|n| json!({"name": n, "capabilities": if n.contains("embed") { json!(["embedding"]) } else { json!(["completion"]) }})).collect::<Vec<_>>()})
}

fn ask(model: &str, chars: usize) -> Result<Value, String> {
    brain::ollama_json("/api/chat", Some(json!({"model": model, "stream": false, "options": {"num_predict": 300},
        "messages": [{"role": "system", "content": "s"}, {"role": "user", "content": "old"}, {"role": "assistant", "content": "old"},
                     {"role": "user", "content": "a".repeat(chars)}]})), 5.0)
}

#[test]
fn todays_ollama() {
    let _l = web::test_lock();
    UP.store(1, SeqCst);
    serve(131072, tags(&["nomic-embed-text:latest", "gpt-oss:120b-cloud", "llama3.2:3b"]));
    // embedding models never answer, cloud ones come last
    assert_eq!(brain::ollama_models().unwrap(), ["llama3.2:3b", "gpt-oss:120b-cloud"]);
    // a short question keeps Ollama's own window; one that's too long gets a bigger one, or is cut to the biggest
    assert_eq!(ask("llama3.2:3b", 100).unwrap()["message"]["content"], "kon");
    assert!(LOG.lock().unwrap()[0]["options"].get("num_ctx").is_none());
    for n in [6000, 9000, 60000] {
        assert_eq!(ask("llama3.2:3b", n).unwrap()["message"]["content"], "kon", "{n}");
    }
    // a model with a small limit of its own
    serve(4096, tags(&["llama3.2:3b"]));
    assert!(ask("llama3.2:3b", 20000).is_ok());
    // a model that isn't there: the one that is
    assert!(ask("qwen3:8b", 10).is_ok());
    assert_eq!(LOG.lock().unwrap().last().unwrap()["model"], "llama3.2:3b");
    // no memory: said plainly, never "HTTP Error"
    serve(4096, tags(&["big:70b"]));
    let e = ask("big:70b", 10).unwrap_err();
    assert!(e.contains("enough free memory") && !e.contains("HTTP"), "{e}");
    // closed: opened, then asked; no model; not installed
    serve(4096, tags(&["llama3.2:3b"]));
    UP.store(0, SeqCst);
    assert_eq!(brain::models_now(false), None);
    assert_eq!(UP.load(SeqCst), 0);
    assert_eq!(brain::ollama_models().unwrap(), ["llama3.2:3b"]);
    serve(4096, tags(&[]));
    assert_eq!(brain::ollama_models().unwrap().len(), 0);
    assert_eq!(ollama::why(), ollama::NO_MODEL);
}

#[test]
fn host_from_the_environment() {
    for (h, u) in [("0.0.0.0", "http://127.0.0.1:11434"), ("0.0.0.0:5000", "http://127.0.0.1:5000"), ("127.0.0.1:11435", "http://127.0.0.1:11435"),
                   (":11434", "http://127.0.0.1:11434"), ("http://192.168.1.4:11434/", "http://192.168.1.4:11434")] {
        assert_eq!(ollama::host_url(h).as_deref(), Some(u), "{h}");
    }
    assert_eq!(ollama::host_url(" "), None);
}
