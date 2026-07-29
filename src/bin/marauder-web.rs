//! Local-first Marauder's Map (活点地图) for HarmonyOS / Android tablets.

use riddle::marauder::{self, Action, Expect};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

const INDEX: &[u8] = include_bytes!("../../marauder/web/index.html");
const APP_JS: &[u8] = include_bytes!("../../marauder/web/app.js");
const STYLE: &[u8] = include_bytes!("../../marauder/web/style.css");
const FONT: &[u8] = include_bytes!("../../fonts/DancingScript.ttf");
const CJK_FONT: &[u8] = include_bytes!("../../fonts/ChenYuluoyan-2.0-Thin.ttf");

fn main() {
    load_env();
    let bind = std::env::var("MARAUDER_WEB_BIND").unwrap_or_else(|_| "127.0.0.1:9315".into());
    let listener = TcpListener::bind(&bind).unwrap_or_else(|e| {
        eprintln!("marauder-web: cannot listen on {bind}: {e}");
        std::process::exit(1);
    });
    println!("The Marauder's Map is waiting at http://{bind}");
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                std::thread::spawn(move || {
                    if let Err(e) = handle(stream) {
                        if e.kind() != std::io::ErrorKind::BrokenPipe {
                            eprintln!("marauder-web: {e}");
                        }
                    }
                });
            }
            Err(e) => eprintln!("marauder-web: connection failed: {e}"),
        }
    }
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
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
        if lower.starts_with("x-marauder-setup: 1") {
            setup_header = true;
        }
        if let Some(v) = lower.strip_prefix("x-marauder-expect:") {
            if let Some(parsed) = Expect::parse(v.trim()) {
                expect = parsed;
            }
        }
    }
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            asset(&mut stream, "text/html; charset=utf-8", INDEX)
        }
        ("GET", "/app.js") => asset(&mut stream, "text/javascript; charset=utf-8", APP_JS),
        ("GET", "/style.css") => asset(&mut stream, "text/css; charset=utf-8", STYLE),
        ("GET", "/DancingScript.ttf") => asset(&mut stream, "font/ttf", FONT),
        ("GET", "/ChenYuluoyan-2.0-Thin.ttf") => asset(&mut stream, "font/ttf", CJK_FONT),
        ("GET", "/api/health") => asset(&mut stream, "application/json", br#"{"ok":true}"#),
        ("GET", "/api/config") => config_status(&mut stream),
        ("POST", "/api/config") if setup_header && content_len > 0 && content_len <= 1024 => {
            let mut body = vec![0u8; content_len];
            reader.read_exact(&mut body)?;
            save_config(&mut stream, &body)
        }
        ("POST", "/api/incantation") if content_len > 0 && content_len <= 8 * 1024 * 1024 => {
            let mut png = vec![0u8; content_len];
            reader.read_exact(&mut png)?;
            incantation(&mut stream, &png, expect)
        }
        _ => response(&mut stream, "404 Not Found", "text/plain", b"Not found"),
    }
}

fn mock_enabled() -> bool {
    matches!(std::env::var("MARAUDER_MOCK").as_deref(), Ok("1"))
        || matches!(std::env::var("RIDDLE_MOCK").as_deref(), Ok("1"))
}

fn key_ready() -> bool {
    std::env::var("RIDDLE_OPENAI_KEY")
        .or_else(|_| std::env::var("MARAUDER_OPENAI_KEY"))
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

fn config_status(stream: &mut TcpStream) -> std::io::Result<()> {
    let ready = key_ready();
    let mock = mock_enabled();
    let body = if ready {
        br#"{"ready":true,"mock":false}"#.as_slice()
    } else if mock {
        br#"{"ready":true,"mock":true}"#.as_slice()
    } else {
        br#"{"ready":false,"mock":false}"#.as_slice()
    };
    asset(stream, "application/json", body)
}

fn save_config(stream: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    let key = String::from_utf8_lossy(body).trim().to_string();
    if key.len() < 12 || key.contains(['\r', '\n', '\0']) {
        return response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"ok":false,"error":"invalid API key"}"#,
        );
    }
    let path = saved_config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let contents = format!(
        "# Saved by marauder-web first-run setup.\nRIDDLE_OPENAI_KEY={key}\nRIDDLE_OPENAI_BASE=https://api.moonshot.cn/v1\nRIDDLE_OPENAI_MODEL=kimi-k2.6\nRIDDLE_OPENAI_MAX_TOKENS=120\nRIDDLE_OPENAI_THINKING=disabled\n"
    );
    std::fs::write(&path, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    std::env::set_var("RIDDLE_OPENAI_KEY", key);
    std::env::set_var("RIDDLE_OPENAI_BASE", "https://api.moonshot.cn/v1");
    std::env::set_var("RIDDLE_OPENAI_MODEL", "kimi-k2.6");
    std::env::set_var("RIDDLE_OPENAI_MAX_TOKENS", "120");
    std::env::set_var("RIDDLE_OPENAI_THINKING", "disabled");
    response(stream, "200 OK", "application/json", br#"{"ok":true}"#)
}

fn incantation(stream: &mut TcpStream, png: &[u8], expect: Expect) -> std::io::Result<()> {
    eprintln!(
        "marauder-web: incantation expect={} page={} bytes",
        expect_label(expect),
        png.len()
    );

    if mock_enabled() {
        let action = match expect {
            Expect::Open => Action::Open,
            Expect::Close => Action::Close,
        };
        let body = format!(
            "{{\"matched\":true,\"action\":{},\"transcript\":{},\"mock\":true}}",
            quote(action.as_str()),
            quote("(mock parchment)")
        );
        return response(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes());
    }

    if !key_ready() {
        return response(
            stream,
            "503 Service Unavailable",
            "application/json",
            br#"{"ok":false,"error":"API key required","matched":false,"action":"none"}"#,
        );
    }

    let transcript = match marauder::transcribe_png(png) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("marauder-web: transcribe failed: {e}");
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

    let action = marauder::match_incantation(&transcript, expect);
    let matched = matches!(
        (expect, action),
        (Expect::Open, Action::Open) | (Expect::Close, Action::Close)
    );
    eprintln!(
        "marauder-web: transcript={:?} action={} matched={}",
        transcript,
        action.as_str(),
        matched
    );
    let body = format!(
        "{{\"matched\":{},\"action\":{},\"transcript\":{}}}",
        if matched { "true" } else { "false" },
        quote(action.as_str()),
        quote(&transcript)
    );
    response(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes())
}

fn expect_label(expect: Expect) -> &'static str {
    match expect {
        Expect::Open => "open",
        Expect::Close => "close",
    }
}

fn asset(stream: &mut TcpStream, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    response(stream, "200 OK", content_type, body)
}

fn response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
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

fn load_env() {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("marauder-web"));
    let candidates = [
        exe.parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("oracle.env"),
        PathBuf::from("oracle.env"),
        saved_config_path(),
        PathBuf::from("marauder.env"),
        saved_marauder_config_path(),
    ];
    for path in candidates {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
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
        eprintln!("marauder-web: loaded env from {}", path.display());
        break;
    }
}

fn saved_config_path() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/riddle/oracle.env")
}

fn saved_marauder_config_path() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/marauder/oracle.env")
}
