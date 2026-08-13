//! Local-first browser edition for HarmonyOS/Android tablets running Termux.
//!
//! One server, two parchments: open `/` to choose Magical Diary or Marauder's Map.

use riddle::marauder::{self, Action, Expect, PresenceBook};
use riddle::memory::{MemoryStore, Strokes};
use riddle::oracle::{Event, Oracle, TurnContext};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const GATE: &[u8] = include_bytes!("../../web/index.html");
const GATE_CSS: &[u8] = include_bytes!("../../web/gate.css");
const GATE_JS: &[u8] = include_bytes!("../../web/gate.js");
const DIARY_HTML: &[u8] = include_bytes!("../../web/diary/index.html");
const DIARY_JS: &[u8] = include_bytes!("../../web/diary/app.js");
const DIARY_CSS: &[u8] = include_bytes!("../../web/diary/style.css");
const MAP_HTML: &[u8] = include_bytes!("../../web/map/index.html");
const MAP_CAMPUS_DATA: &[u8] = include_bytes!("../../web/map/campus-data.js");
const MAP_JS: &[u8] = include_bytes!("../../web/map/app.js");
const MAP_CSS: &[u8] = include_bytes!("../../web/map/style.css");
const FONT: &[u8] = include_bytes!("../../fonts/DancingScript.ttf");
const CJK_FONT: &[u8] = include_bytes!("../../fonts/ZhiMangXing-Regular.ttf");

struct Job {
    events: Vec<(String, String)>,
    created: Instant,
}

struct AppState {
    memory: Mutex<Option<MemoryStore>>,
    jobs: Mutex<HashMap<String, Job>>,
    wanderers: Mutex<PresenceBook>,
}

fn main() {
    load_env();
    if std::env::var_os("RIDDLE_MEMORY_DIR").is_none() {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        std::env::set_var(
            "RIDDLE_MEMORY_DIR",
            format!("{home}/.local/share/riddle/memories"),
        );
    }
    let bind = std::env::var("RIDDLE_WEB_BIND").unwrap_or_else(|_| "127.0.0.1:9314".into());
    let state = Arc::new(AppState {
        memory: Mutex::new(MemoryStore::open()),
        jobs: Mutex::new(HashMap::new()),
        wanderers: Mutex::new(PresenceBook::new()),
    });
    let listener = TcpListener::bind(&bind).unwrap_or_else(|e| {
        eprintln!("riddle-web: cannot listen on {bind}: {e}");
        std::process::exit(1);
    });
    println!("Magical Works waiting at http://{bind}");
    println!("  diary → http://{bind}/diary/");
    println!("  map   → http://{bind}/map/");
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                std::thread::spawn(move || {
                    if let Err(e) = handle(stream, state) {
                        if e.kind() != std::io::ErrorKind::BrokenPipe {
                            eprintln!("riddle-web: {e}");
                        }
                    }
                });
            }
            Err(e) => eprintln!("riddle-web: connection failed: {e}"),
        }
    }
}

fn handle(mut stream: TcpStream, state: Arc<AppState>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(15)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");
    let mut content_len = 0usize;
    let mut setup_header = false;
    let mut logout_header = false;
    let mut expect = Expect::Open;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            content_len = v.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("x-riddle-setup: 1") || lower.starts_with("x-marauder-setup: 1") {
            setup_header = true;
        }
        if lower.starts_with("x-riddle-logout: 1") {
            logout_header = true;
        }
        if let Some(v) = lower.strip_prefix("x-marauder-expect:") {
            if let Some(parsed) = Expect::parse(v.trim()) {
                expect = parsed;
            }
        }
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            asset(&mut stream, "text/html; charset=utf-8", GATE)
        }
        ("GET", "/gate.css") => asset(&mut stream, "text/css; charset=utf-8", GATE_CSS),
        ("GET", "/gate.js") => asset(&mut stream, "text/javascript; charset=utf-8", GATE_JS),
        ("GET", "/diary") => redirect(&mut stream, "/diary/"),
        ("GET", "/diary/") | ("GET", "/diary/index.html") => {
            asset(&mut stream, "text/html; charset=utf-8", DIARY_HTML)
        }
        ("GET", "/diary/app.js") => asset(&mut stream, "text/javascript; charset=utf-8", DIARY_JS),
        ("GET", "/diary/style.css") => asset(&mut stream, "text/css; charset=utf-8", DIARY_CSS),
        ("GET", "/map") => redirect(&mut stream, "/map/"),
        ("GET", "/map/") | ("GET", "/map/index.html") => {
            asset(&mut stream, "text/html; charset=utf-8", MAP_HTML)
        }
        ("GET", "/map/campus-data.js") => {
            asset(&mut stream, "text/javascript; charset=utf-8", MAP_CAMPUS_DATA)
        }
        ("GET", "/map/app.js") => asset(&mut stream, "text/javascript; charset=utf-8", MAP_JS),
        ("GET", "/map/style.css") => asset(&mut stream, "text/css; charset=utf-8", MAP_CSS),
        ("GET", "/DancingScript.ttf") => asset(&mut stream, "font/ttf", FONT),
        ("GET", "/ZhiMangXing-Regular.ttf") => asset(&mut stream, "font/ttf", CJK_FONT),
        ("GET", "/api/health") => asset(
            &mut stream,
            "application/json",
            br#"{"ok":true,"gate":true}"#,
        ),
        ("GET", "/api/diary/config") | ("GET", "/api/config") => diary_config_status(&mut stream),
        ("GET", "/api/map/config") => map_config_status(&mut stream),
        ("GET", "/api/setup") => setup_status(&mut stream),
        ("GET", p) if p.starts_with("/api/diary/job/") => {
            poll_job(&mut stream, p.trim_start_matches("/api/diary/job/"), &state)
        }
        ("GET", p) if p.starts_with("/api/job/") => {
            poll_job(&mut stream, p.trim_start_matches("/api/job/"), &state)
        }
        ("POST", "/api/diary/config") | ("POST", "/api/config")
            if setup_header && content_len > 0 && content_len <= 4096 =>
        {
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            save_diary_config(&mut stream, &body)
        }
        ("POST", "/api/map/config") if setup_header && content_len > 0 && content_len <= 8192 => {
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            save_map_config(&mut stream, &body)
        }
        ("POST", "/api/setup") if setup_header && content_len > 0 && content_len <= 8192 => {
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            save_map_config(&mut stream, &body)
        }
        ("POST", "/api/logout") if logout_header => logout(&mut stream),
        ("POST", "/api/diary/ask") | ("POST", "/api/ask")
            if content_len > 0 && content_len <= 8 * 1024 * 1024 =>
        {
            let mut png = vec![0u8; content_len];
            reader.read_exact(&mut png)?;
            start_job(&mut stream, png, state)
        }
        ("POST", "/api/map/incantation") if content_len > 0 && content_len <= 8 * 1024 * 1024 => {
            let mut png = vec![0u8; content_len];
            reader.read_exact(&mut png)?;
            map_incantation(&mut stream, &png, expect)
        }
        ("POST", "/api/map/presence") if content_len > 0 && content_len <= 1024 => {
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            map_presence(&mut stream, &body, &state)
        }
        _ => response(&mut stream, "404 Not Found", "text/plain", b"Not found"),
    }
}

fn kimi_ready() -> bool {
    std::env::var("RIDDLE_OPENAI_KEY")
        .or_else(|_| std::env::var("MARAUDER_OPENAI_KEY"))
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

fn amap_ready() -> bool {
    let key = std::env::var("AMAP_JS_KEY").unwrap_or_default();
    let sec = std::env::var("AMAP_SECURITY_CODE").unwrap_or_default();
    !key.trim().is_empty() && !sec.trim().is_empty()
}

fn diary_mock() -> bool {
    matches!(std::env::var("RIDDLE_MOCK").as_deref(), Ok("1"))
}

fn map_mock() -> bool {
    matches!(std::env::var("MARAUDER_MOCK").as_deref(), Ok("1"))
        || matches!(std::env::var("RIDDLE_MOCK").as_deref(), Ok("1"))
}

fn diary_config_status(stream: &mut TcpStream) -> std::io::Result<()> {
    let ready = kimi_ready() || diary_mock();
    let body = format!(
        "{{\"ready\":{},\"mock\":{}}}",
        if ready { "true" } else { "false" },
        if diary_mock() { "true" } else { "false" }
    );
    asset(stream, "application/json", body.as_bytes())
}

fn map_config_status(stream: &mut TcpStream) -> std::io::Result<()> {
    let mock = map_mock();
    let ready = mock || kimi_ready();
    let body = format!(
        "{{\"ready\":{},\"mock\":{},\"kimi\":{},\"amap\":{}}}",
        if ready { "true" } else { "false" },
        if mock { "true" } else { "false" },
        if kimi_ready() { "true" } else { "false" },
        if amap_ready() { "true" } else { "false" }
    );
    asset(stream, "application/json; charset=utf-8", body.as_bytes())
}

fn setup_status(stream: &mut TcpStream) -> std::io::Result<()> {
    let kimi = kimi_ready();
    let amap = amap_ready();
    let mock = map_mock();
    let body = format!(
        "{{\"ready\":{},\"configured\":{},\"kimi\":{},\"amap\":{},\"mock\":{}}}",
        if mock || kimi { "true" } else { "false" },
        if kimi || amap { "true" } else { "false" },
        if kimi { "true" } else { "false" },
        if amap { "true" } else { "false" },
        if mock { "true" } else { "false" },
    );
    asset(stream, "application/json; charset=utf-8", body.as_bytes())
}

fn save_diary_config(stream: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    let text = String::from_utf8_lossy(body);
    let key = json_str_field(&text, "kimi")
        .or_else(|| {
            let t = text.trim();
            if t.starts_with('{') {
                None
            } else {
                Some(t.to_string())
            }
        })
        .unwrap_or_default();
    let key = key.trim().to_string();
    if key.len() < 12 || key.contains(['\r', '\n', '\0']) {
        return response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"ok":false,"error":"invalid Kimi API key"}"#,
        );
    }
    let path = diary_config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let contents = format!(
        "# Saved by riddle-web diary setup.\nRIDDLE_OPENAI_KEY={key}\nRIDDLE_OPENAI_BASE=https://api.moonshot.cn/v1\nRIDDLE_OPENAI_MODEL=kimi-k2.6\nRIDDLE_OPENAI_MAX_TOKENS=800\nRIDDLE_OPENAI_THINKING=disabled\n"
    );
    std::fs::write(&path, contents)?;
    harden_file(&path)?;
    apply_kimi_env(&key, 800);
    response(stream, "200 OK", "application/json", br#"{"ok":true}"#)
}

fn save_map_config(stream: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    let text = String::from_utf8_lossy(body);
    let kimi = json_str_field(&text, "kimi")
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("RIDDLE_OPENAI_KEY").ok())
        .unwrap_or_default();
    let amap_key = json_str_field(&text, "amapKey")
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("AMAP_JS_KEY").ok())
        .unwrap_or_default();
    let amap_security = json_str_field(&text, "amapSecurity")
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("AMAP_SECURITY_CODE").ok())
        .unwrap_or_default();
    let kimi = kimi.trim().to_string();
    let amap_key = amap_key.trim().to_string();
    let amap_security = amap_security.trim().to_string();

    if kimi.len() < 12 || kimi.contains(['\r', '\n', '\0']) {
        return response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"ok":false,"error":"invalid Kimi API key"}"#,
        );
    }
    let amap_supplied = !amap_key.is_empty() || !amap_security.is_empty();
    let amap_invalid = amap_supplied
        && (amap_key.len() < 8
            || amap_security.len() < 8
            || amap_key.contains(['\r', '\n', '\0', '=', ' '])
            || amap_security.contains(['\r', '\n', '\0', '=', ' ']));
    if amap_invalid {
        return response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"ok":false,"error":"invalid Amap key or security code"}"#,
        );
    }

    let path = map_config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut contents = format!(
        "# Saved by riddle-web map setup.\nRIDDLE_OPENAI_KEY={kimi}\nRIDDLE_OPENAI_BASE=https://api.moonshot.cn/v1\nRIDDLE_OPENAI_MODEL=kimi-k2.6\nRIDDLE_OPENAI_MAX_TOKENS=800\nRIDDLE_OPENAI_THINKING=disabled\n"
    );
    if amap_supplied {
        contents.push_str(&format!(
            "AMAP_JS_KEY={amap_key}\nAMAP_SECURITY_CODE={amap_security}\n"
        ));
    }
    std::fs::write(&path, contents)?;
    harden_file(&path)?;
    // Keep a second Kimi-only copy so the diary remains configured even if
    // the map's settings are later reorganized.
    let diary_path = diary_config_path();
    if let Some(parent) = diary_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let diary_contents = format!(
        "# Saved by riddle-web shared setup.\nRIDDLE_OPENAI_KEY={kimi}\nRIDDLE_OPENAI_BASE=https://api.moonshot.cn/v1\nRIDDLE_OPENAI_MODEL=kimi-k2.6\nRIDDLE_OPENAI_MAX_TOKENS=800\nRIDDLE_OPENAI_THINKING=disabled\n"
    );
    std::fs::write(&diary_path, diary_contents)?;
    harden_file(&diary_path)?;
    apply_kimi_env(&kimi, 800);
    if amap_supplied {
        std::env::set_var("AMAP_JS_KEY", &amap_key);
        std::env::set_var("AMAP_SECURITY_CODE", &amap_security);
    }
    response(stream, "200 OK", "application/json", br#"{"ok":true}"#)
}

fn logout(stream: &mut TcpStream) -> std::io::Result<()> {
    for path in [diary_config_path(), map_config_path()] {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("riddle-web: could not remove {}: {e}", path.display());
                return response(
                    stream,
                    "500 Internal Server Error",
                    "application/json",
                    br#"{"ok":false,"error":"could not remove saved keys"}"#,
                );
            }
        }
    }
    for key in [
        "RIDDLE_OPENAI_KEY",
        "MARAUDER_OPENAI_KEY",
        "AMAP_JS_KEY",
        "AMAP_SECURITY_CODE",
    ] {
        std::env::remove_var(key);
    }
    response(stream, "200 OK", "application/json", br#"{"ok":true}"#)
}

fn apply_kimi_env(key: &str, max_tokens: u32) {
    std::env::set_var("RIDDLE_OPENAI_KEY", key);
    std::env::set_var("RIDDLE_OPENAI_BASE", "https://api.moonshot.cn/v1");
    std::env::set_var("RIDDLE_OPENAI_MODEL", "kimi-k2.6");
    std::env::set_var("RIDDLE_OPENAI_MAX_TOKENS", max_tokens.to_string());
    std::env::set_var("RIDDLE_OPENAI_THINKING", "disabled");
}

fn harden_file(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    let _ = path;
    Ok(())
}

fn map_incantation(stream: &mut TcpStream, png: &[u8], expect: Expect) -> std::io::Result<()> {
    eprintln!(
        "riddle-web: map incantation expect={} page={} bytes",
        match expect {
            Expect::Open => "open",
            Expect::Close => "close",
        },
        png.len()
    );

    if map_mock() {
        let transcript =
            std::env::var("MARAUDER_MOCK_TRANSCRIPT").unwrap_or_else(|_| "(illegible)".to_string());
        let action = marauder::match_incantation(&transcript, expect);
        let matched = !matches!(action, Action::None);
        let body = format!(
            "{{\"matched\":{},\"action\":{},\"transcript\":{},\"mock\":true}}",
            if matched { "true" } else { "false" },
            quote(action.as_str()),
            quote(&transcript)
        );
        return response(
            stream,
            "200 OK",
            "application/json; charset=utf-8",
            body.as_bytes(),
        );
    }

    if !kimi_ready() {
        return response(
            stream,
            "503 Service Unavailable",
            "application/json",
            br#"{"ok":false,"error":"Kimi API key required","matched":false,"action":"none"}"#,
        );
    }

    let action = match marauder::classify_png(png, expect) {
        Ok(action) => action,
        Err(e) => {
            eprintln!("riddle-web: map classification failed: {e}");
            let body = format!(
                "{{\"matched\":false,\"action\":\"none\",\"error\":{}}}",
                quote(&e)
            );
            return response(
                stream,
                "502 Bad Gateway",
                "application/json; charset=utf-8",
                body.as_bytes(),
            );
        }
    };

    let matched = !matches!(action, Action::None);
    let body = format!(
        "{{\"matched\":{},\"action\":{}}}",
        if matched { "true" } else { "false" },
        quote(action.as_str())
    );
    response(
        stream,
        "200 OK",
        "application/json; charset=utf-8",
        body.as_bytes(),
    )
}

fn map_presence(stream: &mut TcpStream, body: &[u8], state: &Arc<AppState>) -> std::io::Result<()> {
    let text = String::from_utf8_lossy(body);
    let id = json_str_field(&text, "id").unwrap_or_default();
    let leave = json_bool_field(&text, "leave").unwrap_or(false);
    let Ok(mut book) = state.wanderers.lock() else {
        return response(
            stream,
            "503 Service Unavailable",
            "application/json; charset=utf-8",
            br#"{"ok":false,"error":"The parchment cannot keep the names just now."}"#,
        );
    };
    let now = Instant::now();
    if leave {
        book.leave(&id);
        return response(
            stream,
            "200 OK",
            "application/json; charset=utf-8",
            br#"{"ok":true,"fellows":[]}"#,
        );
    }
    let lat = json_num_field(&text, "lat");
    let lon = json_num_field(&text, "lon");
    let accuracy = json_num_field(&text, "accuracy").unwrap_or(35.0);
    let (Some(lat), Some(lon)) = (lat, lon) else {
        return response(
            stream,
            "400 Bad Request",
            "application/json; charset=utf-8",
            br#"{"ok":false,"error":"The ink cannot find those steps."}"#,
        );
    };
    match book.upsert(id.clone(), lat, lon, accuracy, now) {
        Ok(alias) => {
            let fellows = book.fellows(&id, now);
            let mut body = format!(
                "{{\"ok\":true,\"alias\":{},\"fellows\":[",
                quote(&alias)
            );
            for (index, fellow) in fellows.iter().enumerate() {
                if index > 0 {
                    body.push(',');
                }
                body.push_str(&format!(
                    "{{\"alias\":{},\"lat\":{:.6},\"lon\":{:.6},\"accuracy\":{:.1}}}",
                    quote(&fellow.alias),
                    fellow.lat,
                    fellow.lon,
                    fellow.accuracy
                ));
            }
            body.push_str("]}");
            response(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
        Err(err) => {
            let body = format!(
                "{{\"ok\":false,\"error\":{}}}",
                quote(err.as_hint())
            );
            response(
                stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
    }
}

fn asset(stream: &mut TcpStream, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    response(stream, "200 OK", content_type, body)
}

fn redirect(stream: &mut TcpStream, to: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

fn response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body)
}

fn start_job(stream: &mut TcpStream, png: Vec<u8>, state: Arc<AppState>) -> std::io::Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let job_id = format!("{}-{}", now.as_millis(), std::process::id());
    if let Ok(mut jobs) = state.jobs.lock() {
        jobs.retain(|_, job| job.created.elapsed() < Duration::from_secs(3600));
        jobs.insert(
            job_id.clone(),
            Job {
                events: Vec::new(),
                created: Instant::now(),
            },
        );
    }
    eprintln!("riddle-web: diary job {job_id} page={} bytes", png.len());
    let worker_id = job_id.clone();
    std::thread::spawn(move || run_job(worker_id, png, state));
    response(
        stream,
        "202 Accepted",
        "text/plain; charset=utf-8",
        job_id.as_bytes(),
    )
}

fn poll_job(stream: &mut TcpStream, job_id: &str, state: &Arc<AppState>) -> std::io::Result<()> {
    let jobs = state
        .jobs
        .lock()
        .map_err(|_| std::io::Error::other("job lock poisoned"))?;
    let Some(job) = jobs.get(job_id) else {
        return response(stream, "404 Not Found", "text/plain", b"job not found");
    };
    let mut body = String::new();
    for (kind, text) in &job.events {
        body.push_str(&format!(
            "{{\"type\":{},\"text\":{}}}\n",
            quote(kind),
            quote(text)
        ));
    }
    response(
        stream,
        "200 OK",
        "application/x-ndjson; charset=utf-8",
        body.as_bytes(),
    )
}

fn push_job(state: &Arc<AppState>, job_id: &str, kind: &str, text: &str) {
    if let Ok(mut jobs) = state.jobs.lock() {
        if let Some(job) = jobs.get_mut(job_id) {
            job.events.push((kind.to_string(), text.to_string()));
        }
    }
}

fn run_job(job_id: String, png: Vec<u8>, state: Arc<AppState>) {
    if diary_mock() {
        let _ = png;
        if matches!(std::env::var("RIDDLE_MOCK_OBLIVIATE").as_deref(), Ok("1")) {
            if let Ok(mut guard) = state.memory.lock() {
                if let Some(store) = guard.as_mut() {
                    if let Err(e) = store.clear() {
                        push_job(
                            &state,
                            &job_id,
                            "error",
                            &format!("The diary resisted the spell: {e}"),
                        );
                        push_job(&state, &job_id, "done", "");
                        return;
                    }
                }
            }
            push_job(&state, &job_id, "obliviate", "Memory erased");
            push_job(&state, &job_id, "done", "");
            return;
        }
        std::thread::sleep(Duration::from_millis(700));
        push_job(
            &state,
            &job_id,
            "ink",
            "Ah… so the diary has found a new writer.",
        );
        std::thread::sleep(Duration::from_millis(500));
        push_job(
            &state,
            &job_id,
            "ink",
            "Tell me, what secret brought you to these pages?",
        );
        push_job(&state, &job_id, "done", "");
        return;
    }
    let remember = state.memory.lock().map(|m| m.is_some()).unwrap_or(false);
    let oracle = match Oracle::spawn(remember) {
        Ok(o) => o,
        Err(e) => {
            push_job(
                &state,
                &job_id,
                "error",
                &format!("The diary remains silent: {e}"),
            );
            push_job(&state, &job_id, "done", "");
            return;
        }
    };
    let ctx = build_ctx(&state);
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut path = std::env::temp_dir();
    path.push(format!("riddle-web-{id}-{}.png", std::process::id()));
    if let Err(e) = std::fs::write(&path, png) {
        push_job(
            &state,
            &job_id,
            "error",
            &format!("The page could not be read: {e}"),
        );
        push_job(&state, &job_id, "done", "");
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    oracle.ask(path.to_string_lossy().as_ref(), &ctx, tx);
    let _ = std::fs::remove_file(&path);

    let mut reply = String::new();
    let mut transcript = String::new();
    let mut failed = false;
    let mut obliviated = false;
    for item in rx {
        match item {
            Ok(Event::Ink(text)) => {
                if !reply.is_empty() {
                    reply.push(' ');
                }
                reply.push_str(&text);
                push_job(&state, &job_id, "ink", &text);
            }
            Ok(Event::Transcript(text)) => transcript = text,
            Ok(Event::Obliviate) => {
                obliviated = true;
                let cleared = state
                    .memory
                    .lock()
                    .map_err(|_| "memory lock poisoned".to_string())
                    .and_then(|mut memory| {
                        if let Some(store) = memory.as_mut() {
                            store.clear().map_err(|e| e.to_string())
                        } else {
                            Ok(())
                        }
                    });
                match cleared {
                    Ok(()) => push_job(&state, &job_id, "obliviate", "Memory erased"),
                    Err(e) => {
                        failed = true;
                        push_job(
                            &state,
                            &job_id,
                            "error",
                            &format!("The diary resisted the spell: {e}"),
                        );
                    }
                }
            }
            Ok(Event::Show(id)) => {
                let recalled = state
                    .memory
                    .lock()
                    .ok()
                    .and_then(|m| m.as_ref().and_then(|s| s.get(id)).cloned());
                if let Some(old) = recalled {
                    let text = format!(
                        "You wrote: {}\n\nAnd I answered: {}",
                        old.transcript, old.reply
                    );
                    reply.push_str(&text);
                    push_job(&state, &job_id, "ink", &text);
                }
            }
            Err(e) => {
                failed = true;
                push_job(
                    &state,
                    &job_id,
                    "error",
                    &format!("The diary's ink has gone cold: {e}"),
                );
            }
        }
    }
    if !failed && !obliviated && !reply.trim().is_empty() {
        if let Ok(mut guard) = state.memory.lock() {
            if let Some(store) = guard.as_mut() {
                store.append(id, &transcript, reply.trim(), &Strokes::new());
            }
        }
    }
    push_job(&state, &job_id, "done", "");
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_str_field(s: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let i = s.find(&marker)?;
    let after = s[i + marker.len()..].trim_start();
    let after = after.strip_prefix(':')?.trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    Some(out)
}

fn json_num_field(s: &str, key: &str) -> Option<f64> {
    let marker = format!("\"{key}\"");
    let i = s.find(&marker)?;
    let after = s[i + marker.len()..].trim_start().strip_prefix(':')?.trim_start();
    let end = after
        .find(|c: char| matches!(c, ',' | '}' | ']' | ' ' | '\n' | '\r' | '\t'))
        .unwrap_or(after.len());
    after[..end].parse().ok()
}

fn json_bool_field(s: &str, key: &str) -> Option<bool> {
    let marker = format!("\"{key}\"");
    let i = s.find(&marker)?;
    let after = s[i + marker.len()..].trim_start().strip_prefix(':')?.trim_start();
    if after.starts_with("true") {
        Some(true)
    } else if after.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn build_ctx(state: &Arc<AppState>) -> TurnContext {
    let Ok(guard) = state.memory.lock() else {
        return TurnContext::default();
    };
    let Some(store) = guard.as_ref() else {
        return TurnContext::default();
    };
    let turns = std::env::var("RIDDLE_MEMORY_TURNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let (catalog_lines, catalog_ids) = store.catalog(40);
    TurnContext {
        history: store.recent_dialogue(turns),
        catalog_lines,
        catalog_ids,
    }
}

fn load_env_file(path: &std::path::Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    for raw in text.lines() {
        let line = raw.trim().strip_prefix("export ").unwrap_or(raw.trim());
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if std::env::var_os(key.trim()).is_none() {
                std::env::set_var(key.trim(), value.trim().trim_matches(['\'', '"']));
            }
        }
    }
    eprintln!("riddle-web: loaded env from {}", path.display());
    true
}

fn load_env() {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("riddle-web"));
    let dir = exe
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();
    // Later files fill only missing keys; diary + map configs can coexist.
    let candidates = [
        dir.join("oracle.env"),
        PathBuf::from("oracle.env"),
        PathBuf::from("marauder.env"),
        diary_config_path(),
        map_config_path(),
    ];
    for path in &candidates {
        let _ = load_env_file(path);
    }
}

fn diary_config_path() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/riddle/oracle.env")
}

fn map_config_path() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/marauder/oracle.env")
}
