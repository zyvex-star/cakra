<h1 align="center">☸ Cakra</h1>
<p align="center"><i>roda berputar, kode berjalan</i></p>
<p align="center">AI coding agent untuk terminal. TUI Rust, agent Python, 25 provider LLM.<br><a href="README.md">English</a></p>

Cakra diciptakan oleh **Zyvex**, developer independen asal Indonesia. TUI full-layar dengan tool baca/tulis/edit file
dan shell (dengan sistem izin), skill, sesi yang bisa dilanjutkan, serta dukungan Anthropic, OpenAI, Gemini,
OpenRouter, Ollama, dan banyak lagi.

## Pasang

| Platform | Perintah |
|---|---|
| Linux / macOS / Termux | `curl -fsSL https://raw.githubusercontent.com/zyvex-star/cakra/main/install.sh \| sh` |
| Windows (PowerShell) | `irm https://raw.githubusercontent.com/zyvex-star/cakra/main/install.ps1 \| iex` |
| npm | `npm install -g cakra-cli` (**masih bermasalah, pakai cara lain dulu**) |
| pip / pipx / uv | `pipx install cakra-cli` |
| Dari source | `cargo install --git https://github.com/zyvex-star/cakra` |

Semuanya memasang satu perintah: **`cakra`**. Butuh **Python 3.9+** di `PATH` (agent hanya memakai stdlib, tidak perlu
`pip install`) dan `git` bila ingin memasang skill dari URL. Jalankan `cakra doctor` untuk memeriksa instalasi.

Catatan: binary macOS siap pakai belum ada di rilis 0.1.0, jadi di macOS pasang dari source (`cargo install`). Di Windows perintah shell berjalan di PowerShell; di Termux jalankan `pkg install python git` dulu.

## Mulai

```sh
cd proyek-kamu
cakra
```
Ketik `/connect`, pilih provider, tempel API key, pilih model, lalu mulai. Key juga dibaca dari environment variable
(mis. `ANTHROPIC_API_KEY`).

## Fitur singkat

- TUI full-layar, palette `/` yang bisa di-scroll, dialog provider/model/tema/sesi, mouse wheel.
- Tool `read`/`write`/`edit`/`bash` dengan popup izin (`y` / `a` / `n`); mode **PLAN** (read-only) dan **BUILD** (Tab).
- 25 provider; `/models` mengambil daftar model langsung dari API provider.
- Sesi otomatis tersimpan: `cakra -c` (terakhir di folder ini), `cakra -s <id>`, `/sessions`. Saat keluar tampil
  ringkasan + cara melanjutkan.
- **`@skill`**: ketik `@` untuk daftar skill (bisa di-scroll & difilter), Tab/Enter menyisipkan; isi `SKILL.md` ikut
  terkirim bersama pesan itu, mis. `buatkan landing page pakai @ui-ux-pro-max`.
- Skill dari URL git/GitHub, `owner/repo[/subfolder]`, atau folder lokal: `cakra skill install <sumber> [--list] [--skill nama]`.
- Shell aman: timeout, kill pohon proses, streaming, env bersih, policy allow/ask/deny per segmen.

## Keamanan

`cakra.toml` di folder proyek dianggap tidak tepercaya: hanya boleh memilih provider/model, menaikkan timeout (maks 600
dtk), dan **menambah** aturan `ask`/`deny`. `python`, `agent_dir`, `base_url`, `allow` diabaikan (Cakra memberi tahu),
sehingga membuka repo asing tidak bisa menjalankan kode atau membelokkan API key. API key tersimpan **plaintext**
di `~/.config/cakra/auth.json` (chmod 600).

## Batasan v0.1.0

Belum streaming per token; belum ada MCP, LSP, subagent, atau sandbox tingkat OS. Integrasi provider diuji dengan
server palsu lokal; laporkan masalah bila ada perbedaan dengan API asli.

Lisensi MIT © Zyvex
