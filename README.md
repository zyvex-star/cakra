<h1 align="center">☸ Cakra</h1>
<p align="center"><i>roda berputar, kode berjalan</i></p>
<p align="center">
An AI coding agent for your terminal. Rust TUI, Python agent loop, 25 LLM providers.<br>
<a href="README.id.md">Bahasa Indonesia</a>
</p>

Cakra was created by **Zyvex**, an independent developer from Indonesia. It is a full-screen terminal UI with
tools to read/write/edit files and run shell commands (with a permission system), skills, sessions you can resume,
and support for Anthropic, OpenAI, Gemini, OpenRouter, Ollama and many more.

## Install

| Platform | Command |
|---|---|
| Linux / macOS / Termux | `curl -fsSL https://raw.githubusercontent.com/zyvex-star/cakra/main/install.sh \| sh` |
| Windows (PowerShell) | `irm https://raw.githubusercontent.com/zyvex-star/cakra/main/install.ps1 \| iex` |
| npm | `npm install -g cakra-cli` (**known problems for now, prefer another method**) |
| pip / pipx / uv | `pipx install cakra-cli` (or `pip install cakra-cli`, `uv tool install cakra-cli`) |
| From source | `cargo install --git https://github.com/zyvex-star/cakra` |

All of them install one command: **`cakra`**. Requirements: **Python 3.9+** on your `PATH` (the agent loop uses only
the standard library, no `pip install` needed) and `git` if you want to install skills from URLs.
Run `cakra doctor` to verify your setup.

<details><summary>Platform notes</summary>

- **Linux**: prebuilt binaries are static (musl), so they run on any distro. x86_64 and aarch64.
- **macOS**: no prebuilt binary in release 0.1.0 yet; install from source (`cargo install --git https://github.com/zyvex-star/cakra`). Intel and Apple Silicon both compile. If Python gives certificate errors, run the "Install Certificates" command that
  ships with python.org installers, or use Homebrew Python.
- **Windows 10/11**: use Windows Terminal. Shell commands run in PowerShell (`pwsh` if installed, otherwise Windows
  PowerShell). Config lives in `%USERPROFILE%\.config\cakra`.
- **Termux (Android)**: `pkg install python git`, then the curl installer (static aarch64 binary) or
  `pkg install rust && cargo install --git https://github.com/zyvex-star/cakra`.
- Pin a version: `CAKRA_VERSION=0.1.0 sh install.sh` / `$env:CAKRA_VERSION="0.1.0"`.
- If no prebuilt binary exists for your platform, `install.sh` builds from source when `cargo` is installed.
</details>

## Quick start

```sh
cd your-project
cakra
```
Type `/connect`, pick a provider, paste your API key, pick a model, and start chatting. Keys are also read from
environment variables such as `ANTHROPIC_API_KEY` or `OPENAI_API_KEY`.

## Features

- **Full-screen TUI**: home screen, chat view, sidebar on wide terminals, mouse-wheel scrolling, markdown rendering.
- **`/` command palette**: scrollable, filterable, Tab to complete. Dialogs for providers, models, themes, sessions.
- **Tools**: `read`, `write`, `edit`, `bash`. All run in Rust behind a permission prompt (`y` once / `a` for session / `n`).
- **PLAN / BUILD modes** (Tab): PLAN is read-only.
- **Providers**: Anthropic (native) and everything OpenAI-compatible: OpenAI, Google Gemini, OpenRouter, DeepSeek,
  Groq, xAI, Mistral, Together, Fireworks, Cerebras, Moonshot, Z.AI, Qwen, SiliconFlow, NVIDIA NIM, Hugging Face,
  GitHub Models, DeepInfra, Hyperbolic, Ollama, LM Studio, llama.cpp/vLLM, and Custom endpoints.
  `/models` lists models live from the provider's API.
- **Sessions**: saved automatically. `cakra -c` continues the last session in this folder, `cakra -s <id>` a specific
  one, `/sessions` picks from a list. On exit Cakra prints the session and how to continue it.
- **Skills**: install from any git/GitHub URL, `owner/repo[/subfolder]` or a local folder, then load one into a
  message by typing `@` and picking it from the list (see below).
- **Shell safety**: timeout, whole-process-tree kill, live output streaming, output truncation, scrubbed environment
  (API keys never leak into commands), allow/ask/deny policy evaluated per command segment (`&&`, `;`, `|`).

## Commands

| | |
|---|---|
| `/models` · `/connect` · `/disconnect` | choose model · connect/switch provider · remove stored key |
| `/new` · `/sessions` | new session · resume an old one |
| `/plan` · `/build` · Tab | switch mode |
| `/theme` | cakra, ocean, emerald, rose, violet, mono |
| `/skills` · `/skill install <source>` · `/skill remove <name>` | manage skills |
| `/init` · `/export` · `/status` · `/help` · `/quit` | AGENTS.md, export transcript, info, help, exit |
| `@skill` | type `@` for a scrollable list of installed skills; Tab/Enter inserts `@name` |
| `!command` | run a shell command directly (still subject to the deny list) |

CLI: `cakra [-c | -s <id>]`, `cakra session list|delete`, `cakra skill list|install|remove`, `cakra doctor`.

## Skills

A skill is a folder with a `SKILL.md` (frontmatter `name`, `description`) plus any helper files. The agent sees names
and descriptions, and reads a skill's `SKILL.md` when it is relevant.

```sh
cakra skill install https://github.com/nextlevelbuilder/ui-ux-pro-max-skill.git
cakra skill install owner/repo --skill name        # only some skills
cakra skill install https://github.com/o/r/tree/main/path/to/skill
cakra skill install ./my-skill --list              # preview, don't install
```
**Using a skill:** type `@` anywhere in your message. A list of installed skills appears (↑↓ / PgUp / PgDn / mouse
wheel to scroll, keep typing to filter, Tab or Enter to insert). Mentioned skills are highlighted, and their full
`SKILL.md` is attached to that message, e.g. `build a landing page with @ui-ux-pro-max`. Skills you don't mention are
only advertised by name and description.

Discovery is recursive (hidden folders such as `.claude/skills/` included). Installed to `~/.config/cakra/skills/` or
`./.cakra/skills/` (per project). Skills influence the agent: install only from sources you trust. Private repos are
not supported (Cakra does not log in to GitHub).

## Configuration

Optional `~/.config/cakra/cakra.toml` (see [`config/cakra.example.toml`](config/cakra.example.toml)): shell policy,
timeouts, `base_url` for the Custom provider, Python path. API keys saved by `/connect` live in
`~/.config/cakra/auth.json` (chmod 600, **plaintext**).

**Security model.** A `cakra.toml` inside a project folder is untrusted: it may only select provider/model, raise the
timeout (max 600s) and *add* `ask`/`deny` rules. `python`, `agent_dir`, `base_url` and `allow` are ignored there (Cakra
tells you when this happens), so opening a random repository cannot run code or redirect your API key.
Project-level skills and `AGENTS.md` are instructions to the model, not code, but still treat unknown repos with care.

## Development

```sh
cargo build && cargo test
python -m unittest discover -s agent/tests -v      # agent tests (stdlib only)
CAKRA_AGENT_DIR=$PWD/agent cargo run               # use the working-tree agent instead of the embedded one
```
The agent in `agent/cakra_agent` is embedded into the binary at build time and extracted to
`~/.config/cakra/runtime/` on first run. Releasing is documented in [RELEASING.md](RELEASING.md).

## Limitations (v0.1.0)

Responses are not token-streamed yet. No MCP, LSP, subagents or OS-level sandbox (the permission prompt and policy are
the protection). Provider integrations are covered by tests against a local mock server; real-API coverage comes from
users: please report issues.

## License

MIT © Zyvex
