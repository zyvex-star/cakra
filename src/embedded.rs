//! Agent Python ditanam di binary, lalu diekstrak ke ~/.config/cakra/runtime/agent-<versi>/.
//! Dengan begitu satu binary cukup (butuh Python 3.9+ saja, tanpa pip install).
use crate::config::config_dir;
use anyhow::Result;
use std::path::PathBuf;

const FILES: &[(&str, &str)] = &[
    ("cakra_agent/__init__.py", include_str!("../agent/cakra_agent/__init__.py")),
    ("cakra_agent/__main__.py", include_str!("../agent/cakra_agent/__main__.py")),
    ("cakra_agent/main.py", include_str!("../agent/cakra_agent/main.py")),
    ("cakra_agent/loop.py", include_str!("../agent/cakra_agent/loop.py")),
    ("cakra_agent/rpc.py", include_str!("../agent/cakra_agent/rpc.py")),
    ("cakra_agent/http.py", include_str!("../agent/cakra_agent/http.py")),
    ("cakra_agent/prompts.py", include_str!("../agent/cakra_agent/prompts.py")),
    ("cakra_agent/skills.py", include_str!("../agent/cakra_agent/skills.py")),
    ("cakra_agent/tools.py", include_str!("../agent/cakra_agent/tools.py")),
    ("cakra_agent/providers/__init__.py", include_str!("../agent/cakra_agent/providers/__init__.py")),
    ("cakra_agent/providers/base.py", include_str!("../agent/cakra_agent/providers/base.py")),
    ("cakra_agent/providers/anthropic_p.py", include_str!("../agent/cakra_agent/providers/anthropic_p.py")),
    ("cakra_agent/providers/openai_p.py", include_str!("../agent/cakra_agent/providers/openai_p.py")),
    ("cakra_agent/providers/mock.py", include_str!("../agent/cakra_agent/providers/mock.py")),
];

/// Pastikan agent terekstrak untuk versi ini; kembalikan foldernya (untuk PYTHONPATH).
pub fn agent_dir() -> Result<PathBuf> {
    let runtime = config_dir().join("runtime");
    let name = format!("agent-{}", env!("CARGO_PKG_VERSION"));
    let dir = runtime.join(&name);
    if dir.join(".complete").is_file() {
        return Ok(dir);
    }
    std::fs::create_dir_all(&runtime)?;
    // tulis ke folder sementara lalu rename (aman bila dua cakra start bersamaan)
    let tmp = runtime.join(format!(".tmp-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    for (rel, text) in FILES {
        let p = tmp.join(rel);
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(p, text)?;
    }
    std::fs::write(tmp.join(".complete"), "ok")?;
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::rename(&tmp, &dir).is_err() {
        let _ = std::fs::remove_dir_all(&tmp); // kalah balapan: pakai hasil proses lain
    }
    // bersihkan versi lama (best effort)
    if let Ok(rd) = std::fs::read_dir(&runtime) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("agent-") && n != name {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(dir)
}
