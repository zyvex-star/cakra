# Cakra - instruksi untuk agent

- Rust (`src/`) = TUI, eksekusi tool, shell, izin, skill, sesi. Python (`agent/cakra_agent/`) = otak (LLM + loop), hanya stdlib.
- Agent Python ditanam ke binary lewat `src/embedded.rs` (daftar file ada di sana: tambah file baru ke `FILES`).
- Protokol: JSON lines lewat stdio (lihat README). Tool SELALU dieksekusi di Rust, bukan Python.
- Lintas OS: Linux, macOS, Windows. Jangan memakai API khusus Unix tanpa `#[cfg(unix)]` dan padanan `#[cfg(windows)]`.
- Sebelum commit: `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test` dan
  `python -m unittest discover -s agent/tests`.
