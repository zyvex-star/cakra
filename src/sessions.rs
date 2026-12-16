//! Penyimpanan sesi: ~/.config/cakra/sessions/<id>.json
use crate::config::config_dir;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub created: u64,
    pub updated: u64,
    pub provider: String,
    pub model: String,
    pub mode: String,
    /// Transkrip untuk UI (user/assistant/tool).
    pub entries: Vec<Value>,
    /// Riwayat pesan LLM (format Anthropic-style) milik agent Python.
    pub messages: Vec<Value>,
}

fn dir() -> PathBuf {
    config_dir().join("sessions")
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn new_id() -> String {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    format!("ses_{:012x}", (n ^ ((std::process::id() as u64) << 40)) & 0xffff_ffff_ffff)
}

fn valid_id(id: &str) -> bool {
    id.starts_with("ses_") && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn save(s: &Session) -> Result<()> {
    if !valid_id(&s.id) {
        bail!("id sesi tidak valid");
    }
    std::fs::create_dir_all(dir())?;
    let path = dir().join(format!("{}.json", s.id));
    let tmp = dir().join(format!("{}.tmp", s.id));
    std::fs::write(&tmp, serde_json::to_string(s)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

pub fn load(id: &str) -> Result<Session> {
    if !valid_id(id) {
        bail!("id sesi tidak valid: {id}");
    }
    let text = std::fs::read_to_string(dir().join(format!("{id}.json")))
        .map_err(|_| anyhow!("sesi '{id}' tidak ditemukan"))?;
    Ok(serde_json::from_str(&text)?)
}

/// Semua sesi, terbaru dulu.
pub fn list() -> Vec<Session> {
    let mut out: Vec<Session> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<Session>(&t).ok())
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.updated));
    out
}

/// id persis, atau awalan yang unik.
pub fn resolve(arg: &str) -> Result<Session> {
    if let Ok(s) = load(arg) {
        return Ok(s);
    }
    let hits: Vec<Session> = list().into_iter().filter(|s| s.id.starts_with(arg)).collect();
    match hits.len() {
        1 => Ok(hits.into_iter().next().unwrap()),
        0 => bail!("sesi '{arg}' tidak ditemukan (lihat: cakra session list)"),
        n => bail!("'{arg}' cocok dengan {n} sesi, tulis id lebih lengkap"),
    }
}

pub fn last_for_cwd(cwd: &str) -> Option<Session> {
    list().into_iter().find(|s| s.cwd == cwd)
}

pub fn delete(id: &str) -> Result<()> {
    let s = resolve(id)?;
    std::fs::remove_file(dir().join(format!("{}.json", s.id)))?;
    Ok(())
}

pub fn ago(ts: u64) -> String {
    let d = now().saturating_sub(ts);
    match d {
        0..=59 => "baru saja".into(),
        60..=3599 => format!("{} mnt lalu", d / 60),
        3600..=86399 => format!("{} jam lalu", d / 3600),
        _ => format!("{} hari lalu", d / 86400),
    }
}
