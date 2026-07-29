//! Deprecated entrypoint — the map now lives inside `riddle-web`.

fn main() {
    eprintln!("marauder-web has been merged into riddle-web.");
    eprintln!("Run:  cargo build --release --bin riddle-web && ./target/release/riddle-web");
    eprintln!("Open: http://127.0.0.1:9314  → choose 日记 or 活点地图");
    std::process::exit(0);
}
