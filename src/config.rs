use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub agent: AgentCfg,
    pub shell: ShellCfg,
    /// Peringatan saat memuat config (mis. kunci proyek yang diabaikan).
    #[serde(skip)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct AgentCfg {
    /// auto | anthropic | openai | ollama | custom | mock | ...
    pub provider: String,
    pub model: String,
    pub base_url: String,
    /// Kosong = deteksi otomatis (python3 / python / py -3).
    pub python: String,
    /// Kosong = pakai agent bawaan yang tertanam di binary.
    pub agent_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ShellCfg {
    pub timeout_secs: u64,
    pub max_output: usize,
    pub allow: Vec<String>,
    pub ask: Vec<String>,
    pub deny: Vec<String>,
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

impl Default for ShellCfg {
    fn default() -> Self {
        Self {
            timeout_secs: 120,
            max_output: 30_000,
            allow: v(&[
                "ls",
                "pwd",
                "cat",
                "head",
                "tail",
                "wc",
                "echo",
                "grep",
                "rg",
                "find",
                "tree",
                "which",
                "git status",
                "git diff",
                "git log",
                "git branch",
                "cargo check",
                "cargo test",
                "python3 --version",
                "python --version",
                "node --version",
                // Windows / PowerShell
                "dir",
                "type",
                "where",
                "Get-ChildItem",
                "Get-Content",
                "Get-Location",
                "Select-String",
            ]),
            ask: v(&[
                "git commit",
                "git push",
                "git checkout",
                "git reset",
                "cargo build",
                "cargo run",
                "npm install",
                "pip install",
                "rm",
                "mv",
                "cp",
                "chmod",
                "del",
                "Remove-Item",
                "Move-Item",
                "Copy-Item",
            ]),
            deny: v(&[
                "sudo",
                "sudo *",
                "rm -rf /",
                "rm -rf /*",
                "rm -rf ~",
                "mkfs*",
                "dd if=*",
                ":(){*",
                "* | sh",
                "* | bash",
                "chmod -R 777 /",
                "shutdown*",
                "reboot*",
                // Windows / PowerShell
                "format *",
                "diskpart*",
                "Format-Volume*",
                "Stop-Computer*",
                "Restart-Computer*",
                "* | iex",
                "* | Invoke-Expression",
            ]),
        }
    }
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// ~/.config/cakra (juga di Windows: %USERPROFILE%\.config\cakra)
pub fn config_dir() -> PathBuf {
    home().join(".config").join("cakra")
}

impl Config {
    /// Config global penuh. Config proyek (`./cakra.toml`) hanya boleh memilih provider/model,
    /// memperpanjang timeout (maks 600 dtk) dan MENAMBAH aturan ask/deny. Kunci lain (python,
    /// agent_dir, base_url, allow) diabaikan agar repo tak tepercaya tidak bisa menjalankan kode
    /// atau mengalihkan API key.
    pub fn load() -> anyhow::Result<Self> {
        let mut cfg = Config::default();
        let global = config_dir().join("cakra.toml");
        if global.is_file() {
            let text = std::fs::read_to_string(&global)?;
            cfg = toml::from_str(&text).map_err(|e| anyhow::anyhow!("config {} tidak valid: {e}", global.display()))?;
        }
        let project = std::env::current_dir().unwrap_or_default().join("cakra.toml");
        if project.is_file() && project != global {
            let text = std::fs::read_to_string(&project)?;
            let val: toml::Value =
                text.parse().map_err(|e| anyhow::anyhow!("config {} tidak valid: {e}", project.display()))?;
            let mut ignored: Vec<String> = vec![];
            if let Some(a) = val.get("agent").and_then(|a| a.as_table()) {
                for (k, x) in a {
                    match (k.as_str(), x.as_str()) {
                        ("provider", Some(s)) => cfg.agent.provider = s.to_string(),
                        ("model", Some(s)) => cfg.agent.model = s.to_string(),
                        _ => ignored.push(format!("agent.{k}")),
                    }
                }
            }
            if let Some(s) = val.get("shell").and_then(|a| a.as_table()) {
                for (k, x) in s {
                    let list = |x: &toml::Value| -> Vec<String> {
                        x.as_array()
                            .map(|a| a.iter().filter_map(|i| i.as_str().map(String::from)).collect())
                            .unwrap_or_default()
                    };
                    match k.as_str() {
                        "timeout_secs" => {
                            if let Some(n) = x.as_integer() {
                                cfg.shell.timeout_secs = (n.max(1) as u64).min(600);
                            }
                        }
                        "deny" => cfg.shell.deny.extend(list(x)),
                        "ask" => cfg.shell.ask.extend(list(x)),
                        _ => ignored.push(format!("shell.{k}")),
                    }
                }
            }
            if !ignored.is_empty() {
                cfg.warnings.push(format!(
                    "cakra.toml di folder ini: kunci diabaikan demi keamanan ({}). Taruh di {}",
                    ignored.join(", "),
                    global.display()
                ));
            }
        }
        Ok(cfg)
    }
}
