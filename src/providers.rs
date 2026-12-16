//! Registry provider LLM + penyimpanan API key (auth.json) + state (state.json).
use crate::config::config_dir;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, io::Write, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Anthropic,
    OpenAI,
    Mock,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Anthropic => "anthropic",
            Kind::OpenAI => "openai",
            Kind::Mock => "mock",
        }
    }
}

pub struct ProviderDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub base_url: &'static str,
    pub env: &'static str,
    pub default_model: &'static str,
    pub local: bool,
    /// Cadangan jika daftar model live gagal diambil.
    pub models: &'static [&'static str],
}

#[allow(clippy::too_many_arguments)]
const fn p(
    id: &'static str,
    name: &'static str,
    kind: Kind,
    base_url: &'static str,
    env: &'static str,
    default_model: &'static str,
    local: bool,
    models: &'static [&'static str],
) -> ProviderDef {
    ProviderDef { id, name, kind, base_url, env, default_model, local, models }
}

use Kind::{Anthropic as A, Mock as M, OpenAI as O};

#[rustfmt::skip]
pub const PROVIDERS: &[ProviderDef] = &[
    p("anthropic", "Anthropic", A, "https://api.anthropic.com", "ANTHROPIC_API_KEY", "claude-sonnet-5-5", false,
        &["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]),
    p("openai", "OpenAI", O, "https://api.openai.com/v1", "OPENAI_API_KEY", "gpt-4o", false, &["gpt-4o", "gpt-4o-mini", "gpt-4.1"]),
    p("gemini", "Google Gemini", O, "https://generativelanguage.googleapis.com/v1beta/openai", "GEMINI_API_KEY", "gemini-2.0-flash", false,
        &["gemini-2.0-flash", "gemini-2.5-flash", "gemini-2.5-pro"]),
    p("openrouter", "OpenRouter", O, "https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "openai/gpt-4o", false,
        &["openai/gpt-4o", "anthropic/claude-sonnet-4.5", "google/gemini-2.5-pro", "deepseek/deepseek-chat"]),
    p("deepseek", "DeepSeek", O, "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "deepseek-chat", false, &["deepseek-chat", "deepseek-reasoner"]),
    p("groq", "Groq", O, "https://api.groq.com/openai/v1", "GROQ_API_KEY", "llama-3.3-70b-versatile", false,
        &["llama-3.3-70b-versatile", "llama-3.1-8b-instant"]),
    p("xai", "xAI (Grok)", O, "https://api.x.ai/v1", "XAI_API_KEY", "grok-3", false, &["grok-3", "grok-3-mini"]),
    p("mistral", "Mistral AI", O, "https://api.mistral.ai/v1", "MISTRAL_API_KEY", "mistral-large-latest", false,
        &["mistral-large-latest", "codestral-latest", "mistral-small-latest"]),
    p("together", "Together AI", O, "https://api.together.xyz/v1", "TOGETHER_API_KEY", "meta-llama/Llama-3.3-70B-Instruct-Turbo", false,
        &["meta-llama/Llama-3.3-70B-Instruct-Turbo", "Qwen/Qwen2.5-Coder-32B-Instruct"]),
    p("fireworks", "Fireworks AI", O, "https://api.fireworks.ai/inference/v1", "FIREWORKS_API_KEY", "accounts/fireworks/models/llama-v3p3-70b-instruct", false,
        &["accounts/fireworks/models/llama-v3p3-70b-instruct"]),
    p("cerebras", "Cerebras", O, "https://api.cerebras.ai/v1", "CEREBRAS_API_KEY", "llama-3.3-70b", false, &["llama-3.3-70b"]),
    p("moonshot", "Moonshot (Kimi)", O, "https://api.moonshot.ai/v1", "MOONSHOT_API_KEY", "kimi-k2-0905-preview", false, &["kimi-k2-0905-preview"]),
    p("zai", "Z.AI (GLM)", O, "https://api.z.ai/api/paas/v4", "ZAI_API_KEY", "glm-4.6", false, &["glm-4.6", "glm-4.5"]),
    p("qwen", "Alibaba Qwen (DashScope)", O, "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "DASHSCOPE_API_KEY", "qwen-plus", false,
        &["qwen-plus", "qwen-max", "qwen3-coder-plus"]),
    p("siliconflow", "SiliconFlow", O, "https://api.siliconflow.com/v1", "SILICONFLOW_API_KEY", "Qwen/Qwen2.5-72B-Instruct", false,
        &["Qwen/Qwen2.5-72B-Instruct", "deepseek-ai/DeepSeek-V3"]),
    p("nvidia", "NVIDIA NIM", O, "https://integrate.api.nvidia.com/v1", "NVIDIA_API_KEY", "meta/llama-3.3-70b-instruct", false,
        &["meta/llama-3.3-70b-instruct"]),
    p("huggingface", "Hugging Face", O, "https://router.huggingface.co/v1", "HF_TOKEN", "meta-llama/Llama-3.3-70B-Instruct", false,
        &["meta-llama/Llama-3.3-70B-Instruct"]),
    p("github", "GitHub Models", O, "https://models.github.ai/inference", "GITHUB_TOKEN", "openai/gpt-4o", false, &["openai/gpt-4o"]),
    p("deepinfra", "DeepInfra", O, "https://api.deepinfra.com/v1/openai", "DEEPINFRA_API_KEY", "meta-llama/Llama-3.3-70B-Instruct", false,
        &["meta-llama/Llama-3.3-70B-Instruct"]),
    p("hyperbolic", "Hyperbolic", O, "https://api.hyperbolic.xyz/v1", "HYPERBOLIC_API_KEY", "meta-llama/Llama-3.3-70B-Instruct", false,
        &["meta-llama/Llama-3.3-70B-Instruct"]),
    p("ollama", "Ollama (lokal)", O, "http://localhost:11434/v1", "", "llama3.1", true, &["llama3.1", "qwen2.5-coder"]),
    p("lmstudio", "LM Studio (lokal)", O, "http://localhost:1234/v1", "", "local-model", true, &[]),
    p("llamacpp", "llama.cpp / vLLM (lokal)", O, "http://localhost:8080/v1", "", "local", true, &[]),
    p("custom", "Custom (OpenAI-compatible)", O, "", "CAKRA_API_KEY", "", false, &[]),
    p("mock", "Mock (offline)", M, "", "", "offline", true, &["offline"]),
];

pub fn find(id: &str) -> Option<&'static ProviderDef> {
    PROVIDERS.iter().find(|d| d.id == id)
}

// ---------- auth.json (API key) ----------
fn auth_path() -> PathBuf {
    config_dir().join("auth.json")
}

fn write_private(path: &PathBuf, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::File::create(path)?;
    f.write_all(text.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn load_auth() -> Map<String, Value> {
    std::fs::read_to_string(auth_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn save_key(id: &str, key: &str) -> std::io::Result<()> {
    let mut m = load_auth();
    m.insert(id.to_string(), Value::String(key.to_string()));
    write_private(&auth_path(), &serde_json::to_string_pretty(&Value::Object(m)).unwrap())
}

pub fn remove_key(id: &str) -> std::io::Result<bool> {
    let mut m = load_auth();
    let had = m.remove(id).is_some();
    write_private(&auth_path(), &serde_json::to_string_pretty(&Value::Object(m)).unwrap())?;
    Ok(had)
}

/// Prioritas: auth.json, lalu environment variable.
pub fn key_for(def: &ProviderDef) -> Option<String> {
    if let Some(k) = load_auth().get(def.id).and_then(|v| v.as_str()) {
        if !k.is_empty() {
            return Some(k.to_string());
        }
    }
    if !def.env.is_empty() {
        if let Ok(k) = std::env::var(def.env) {
            if !k.is_empty() {
                return Some(k);
            }
        }
    }
    None
}

pub fn is_ready(def: &ProviderDef) -> bool {
    def.local || def.kind == Kind::Mock || key_for(def).is_some()
}

// ---------- state.json ----------
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub provider: String,
    pub theme: String,
    pub models: BTreeMap<String, String>,
}

fn state_path() -> PathBuf {
    config_dir().join("state.json")
}

pub fn load_state() -> State {
    std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_state(s: &State) {
    if let Some(dir) = state_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(state_path(), serde_json::to_string_pretty(s).unwrap_or_default());
}

/// Provider awal: config > state terakhir > provider cloud pertama yang punya key > mock.
pub fn initial(cfg_provider: &str, state: &State) -> (&'static ProviderDef, bool) {
    if cfg_provider != "auto" {
        if let Some(d) = find(cfg_provider) {
            return (d, true);
        }
    }
    if let Some(d) = find(&state.provider) {
        if is_ready(d) {
            return (d, false);
        }
    }
    for d in PROVIDERS {
        if !d.local && d.kind != Kind::Mock && d.id != "custom" && key_for(d).is_some() {
            return (d, false);
        }
    }
    (find("mock").unwrap(), false)
}
