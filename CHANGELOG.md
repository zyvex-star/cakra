# Changelog

## 0.1.0

Rilis publik pertama.

- TUI full-layar (ratatui): home dengan logo, chat penuh, sidebar, palette `/` yang bisa di-scroll, dialog pemilih.
- Agent loop Python (hanya stdlib) tertanam di binary; tool `read`/`write`/`edit`/`bash` dieksekusi di Rust.
- 25 provider: Anthropic native + semua yang kompatibel OpenAI (OpenAI, Gemini, OpenRouter, DeepSeek, Groq, xAI,
  Mistral, Together, Fireworks, Cerebras, Moonshot, Z.AI, Qwen, SiliconFlow, NVIDIA NIM, Hugging Face, GitHub Models,
  DeepInfra, Hyperbolic, Ollama, LM Studio, llama.cpp/vLLM, Custom) + Mock. `/connect`, `/models` (daftar live).
- Shell aman: timeout, kill process tree, streaming, truncate, env bersih, policy allow/ask/deny per segmen.
- `@skill`: ketik `@` untuk daftar skill yang bisa di-scroll; skill yang disebut dimuat ke pesan.
- Skill: instal dari URL git/GitHub, `owner/repo[/subfolder]`, atau folder lokal; pencarian rekursif; `--list`, `--skill`.
- Sesi tersimpan otomatis: `cakra -s <id>`, `cakra -c`, `/sessions`; ringkasan + logo saat keluar.
- Mode PLAN (read-only) dan BUILD; tema warna; `/init`, `/export`, `/status`, `cakra doctor`.
- Lintas platform: Linux, macOS (Intel + Apple Silicon), Windows (PowerShell), Termux.
- Masalah yang diketahui: pemasangan lewat npm masih bermasalah (sedang diperbaiki); binary macOS belum tersedia di rilis ini (pasang dari source).
- Distribusi: GitHub Releases, `curl | sh`, PowerShell, npm (`cakra-cli`), PyPI (`cakra-cli`).
