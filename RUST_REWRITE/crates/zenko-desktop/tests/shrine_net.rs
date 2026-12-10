//! The shrine sync server end to end on 127.0.0.1: a preflight, hello, pairing through the bubble's "Link them",
//! then state, all answered by the app's own pump (as the window timer does every 60 ms).
use serde_json::{Value, json};
use std::io::{Read, Write};
use zenko_desktop::{Cfg, Companion};

fn http(port: u16, req: String, fox: &mut Companion) -> (u16, String, Value) {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_millis(20))).unwrap();
    let mut out = Vec::new();
    let mut buf = [0u8; 65536];
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < end {
        fox.shrine_pump();
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(_) => {}
        }
    }
    let t = String::from_utf8_lossy(&out).to_string();
    let (head, body) = t.split_once("\r\n\r\n").unwrap();
    let code = head.split(' ').nth(1).unwrap().parse().unwrap();
    (code, head.to_string(), serde_json::from_str(body).unwrap_or(Value::Null))
}

#[test]
fn server_pairs_and_serves() {
    let dir = std::env::temp_dir().join(format!("zk_shrine_net_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::set_var("APPDATA", &dir) };
    std::fs::create_dir_all(zenko_desktop::data_dir()).unwrap();
    let mut fox = Companion::new(Cfg::from(json!({})), 1.0, 1000.0);
    fox.shrine_start();
    let port = zenko_desktop::shrine::port();
    assert!(port != 0);
    let o = "http://localhost:8099";
    let (c, h, _) = http(port, format!("OPTIONS /zenko/pair HTTP/1.1\r\nOrigin: {o}\r\nAccess-Control-Request-Private-Network: true\r\n\r\n"), &mut fox);
    assert_eq!(c, 204);
    assert!(h.contains("Access-Control-Allow-Private-Network: true") && h.contains(&format!("Access-Control-Allow-Origin: {o}")));
    let (c, h, b) = http(port, format!("GET /zenko/hello HTTP/1.1\r\nOrigin: {o}\r\n\r\n"), &mut fox);
    assert_eq!((c, b["paired"].clone()), (200, json!(false)));
    assert!(h.contains(&format!("Access-Control-Allow-Origin: {o}")));
    let (c, _, _) = http(port, format!("GET /zenko/state HTTP/1.1\r\nOrigin: {o}\r\n\r\n"), &mut fox);
    assert_eq!(c, 401);
    let (_, _, b) = http(port, format!("POST /zenko/pair HTTP/1.1\r\nOrigin: {o}\r\nContent-Length: 2\r\n\r\n{{}}"), &mut fox);
    assert_eq!(b["pending"], json!(true));
    let cmd = fox.events.iter().find_map(|e| match e {
        zenko_desktop::Ev::Say { choices, .. } => choices.iter().find(|c| c.0 == "Link them").map(|c| c.1.clone()),
        _ => None,
    }).expect("the Link them bubble");
    assert!(fox.shrine_command(&cmd));
    let body = json!({"ops": [{"p": ["blocks", "#b1"], "o": "set", "v": {"id": "b1", "title": "From the web", "cat": "study", "start": 600, "dur": 50, "repeat": "none", "date": "2030-01-01", "done": {}}}]}).to_string();
    let (c, _, b) = http(port, format!("POST /zenko/state HTTP/1.1\r\nOrigin: {o}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()), &mut fox);
    assert_eq!(c, 200);
    assert!(b["doc"]["blocks"].as_array().unwrap().iter().any(|x| x["title"] == "From the web"));
    assert!(fox.tt.iter().any(|t| t["task"] == "From the web" && t["start"] == "10:00"));
    let (c, _, _) = http(port, "GET /zenko/hello HTTP/1.1\r\n\r\n".into(), &mut fox);
    assert_eq!(c, 403);
    let _ = std::fs::remove_dir_all(&dir);
}
