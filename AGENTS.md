# Magical Diary (riddle)

An interactive "Tom Riddle's Diary" app. You write on a blank page with a pen; the
diary transcribes it with a vision model, replies in Tom Riddle's voice, and writes
the answer back in handwriting. Ported from [MaximeRivest/riddle](https://github.com/MaximeRivest/riddle).

## Cursor Cloud specific instructions

### Toolchain
- Requires Rust **1.85+** (edition 2024). A transitive dependency (`idna_adapter`, pinned in
  `Cargo.lock`) fails to build on older toolchains. If a build errors with
  "feature `edition2024` is required", run `rustup default stable` to move off any pinned old toolchain.
- Always build/test with `--locked` to respect the committed `Cargo.lock`.

### Binaries (two, one workspace)
- `riddle-web` (`src/bin/riddle-web.rs`) — the **dev/cloud target**. A self-contained pure-Rust
  HTTP server (no external services/DB) serving a browser canvas UI. This is what you run and test here.
- `riddle` (`src/main.rs`) — targets reMarkable Paper Pro e-ink hardware (framebuffer/quill).
  It compiles here but **cannot run** in the cloud VM (needs the device). The `takeover` feature
  and `build-takeover.sh` need the reMarkable SDK and are not usable here.

### Running riddle-web without an API key (mock mode)
The oracle normally calls a Kimi / OpenAI-compatible vision endpoint (needs `RIDDLE_OPENAI_KEY`).
For local dev/testing with **no API cost or key**, set `RIDDLE_MOCK=1`, which returns a canned reply:

```bash
RIDDLE_MOCK=1 RIDDLE_OPENAI_KEY=sk-local-test cargo run --locked --bin riddle-web
```

Then open http://127.0.0.1:9314 . Write on the page with the mouse/pen; ~2.8s after you stop, the
ink is "absorbed" and the diary writes back. Override the port/bind with `RIDDLE_WEB_BIND`.

For real replies, supply a real key via `RIDDLE_OPENAI_KEY` (or an `oracle.env` next to the binary;
see `oracle.env.example`). The first-run browser setup screen also saves a Kimi key to
`~/.config/riddle/oracle.env`.

### Lint / test / build
- Lint: `cargo clippy --locked` (currently emits only pre-existing dead-code/style warnings, no errors).
- Format check: `cargo fmt --check`.
- Tests: `cargo test --locked` (unit tests in `src/`).
