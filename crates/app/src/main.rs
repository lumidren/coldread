//! The demo server.
//!
//!   cargo run --offline --release -p coldread-app            (then open http://127.0.0.1:4747)
//!
//! One background thread steps the rig (ECU, safety core, wires, hidden engine) in
//! real time. HTTP handlers only read snapshots or set what the person at the bench
//! does: invent an engine, hide it, turn the key, press the pedal, pull a plug.
//! Nothing here is scripted: every number on the page is read from the running ECU.

mod json;
mod session;

use session::Session;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const STATIC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app");

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn respond(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    stream.set_read_timeout(Some(Duration::from_millis(2000))).ok()?;
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let head_end;
    loop {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            head_end = i + 4;
            break;
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
    }
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut len = 0usize;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if len > 64 * 1024 {
        return None;
    }
    while buf.len() < head_end + len {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body = String::from_utf8_lossy(&buf[head_end..buf.len().min(head_end + len)]).to_string();
    Some((method, target, body))
}

fn serve_static(stream: &mut TcpStream, path: &str) {
    let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    // Only plain file names under the app folder. No dot-dot, no absolute paths, no drive letters.
    let ok = !rel.is_empty() && rel.split('/').all(|seg| !seg.is_empty() && seg != ".." && seg != "." && !seg.contains('\\') && !seg.contains(':'));
    if !ok {
        return respond(stream, "400 Bad Request", "text/plain", b"bad path");
    }
    let full = std::path::Path::new(STATIC_DIR).join(rel);
    match std::fs::read(&full) {
        Ok(bytes) => respond(stream, "200 OK", mime(rel), &bytes),
        Err(_) => respond(stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn handle(stream: &mut TcpStream, session: &Arc<Mutex<Session>>) {
    let Some((method, target, body)) = read_request(stream) else {
        return;
    };
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };
    if !path.starts_with("/api/") {
        if method != "GET" {
            return respond(stream, "405 Method Not Allowed", "text/plain", b"GET only");
        }
        return serve_static(stream, &path);
    }
    let mut s = session.lock().unwrap();
    let out = match (method.as_str(), path.as_str()) {
        ("GET", "/api/state") => Some(s.state_json()),
        ("GET", "/api/trace") => Some(s.trace_json(query_num(&query, "since").unwrap_or(0.0))),
        ("GET", "/api/blackbox") => Some(s.blackbox_json(query_num(&query, "seq").map(|x| x as u64))),
        ("GET", "/api/design") => Some(s.design_json()),
        ("POST", "/api/design") => Some(s.set_design(&body)),
        ("POST", "/api/hide") => Some(s.hide()),
        ("POST", "/api/reset") => Some(s.reset()),
        ("POST", "/api/crank") => Some(s.crank(json::get_bool(&body, "on").unwrap_or(false))),
        ("POST", "/api/key") => Some(s.key(json::get_bool(&body, "on").unwrap_or(true))),
        ("POST", "/api/pedal") => Some(s.pedal(json::get_num(&body, "v").unwrap_or(0.0))),
        ("POST", "/api/gear") => Some(s.gear(json::get_bool(&body, "on").unwrap_or(false))),
        ("POST", "/api/pull") => Some(s.pull(&body)),
        ("POST", "/api/wear") => Some(s.wear(&body)),
        ("POST", "/api/speed") => Some(s.set_speed(json::get_num(&body, "x").unwrap_or(1.0))),
        ("POST", "/api/reveal") => Some(s.reveal()),
        _ => None,
    };
    drop(s);
    match out {
        Some(j) => respond(stream, "200 OK", "application/json", j.as_bytes()),
        None => respond(stream, "404 Not Found", "application/json", b"{\"error\":\"no such endpoint\"}"),
    }
}

fn query_num(q: &str, key: &str) -> Option<f64> {
    q.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == key).and_then(|(_, v)| v.parse().ok())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(4747);
    let session = Arc::new(Mutex::new(Session::new()));

    // The bench clock: advance the rig by wall time times the chosen speed.
    {
        let session = Arc::clone(&session);
        std::thread::spawn(move || {
            let mut last = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let now = Instant::now();
                let dt = (now - last).as_secs_f64().min(0.05);
                last = now;
                session.lock().unwrap().advance(dt);
            }
        });
    }

    // Local only: this is a bench tool, not a service.
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot listen on 127.0.0.1:{port}: {e}");
            std::process::exit(1);
        }
    };
    println!("COLDREAD demo on http://127.0.0.1:{port}  (simulated engines only)");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let session = Arc::clone(&session);
        std::thread::spawn(move || handle(&mut stream, &session));
    }
}
