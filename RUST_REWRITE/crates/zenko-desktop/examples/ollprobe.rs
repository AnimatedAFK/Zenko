//! the app's own network code against the Ollama running on this machine (cross-compile, run under Wine or on Windows)
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../src/net.rs"]
mod net;
#[cfg(windows)]
fn main() {
    use zenko_desktop::brain::*;
    net::register();
    println!("models {:?} why {:?}", ollama_models(), zenko_desktop::ollama::why());
    for (m, n) in [("llama3.2:3b", 100), ("nope", 100), ("llama3.2:3b", 3000), ("llama3.2:3b", 6000), ("llama3.2:3b", 40000), ("gpt-oss:120b-cloud", 10)] {
        let t = std::time::Instant::now();
        let r = ollama_json("/api/chat", Some(serde_json::json!({"model": m, "stream": false, "format": "json", "options": {"num_predict": 60},
            "messages": [{"role": "system", "content": "s"}, {"role": "user", "content": "hello world ".repeat(n / 12)}]})), 180.0);
        println!("{m} {n}: {} {:?}", r.map(|v| format!("ok, read {} tokens", v["prompt_eval_count"])).unwrap_or_else(|e| format!("ERR {e}")), t.elapsed());
    }
}
#[cfg(not(windows))]
fn main() {}
