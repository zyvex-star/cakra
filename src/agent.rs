//! Jembatan ke proses Python (JSON lines lewat stdio).
use crate::{
    app::AppEvent,
    config::{config_dir, Config},
    embedded,
};
use anyhow::anyhow;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::mpsc,
};

pub struct AgentHandle {
    tx: mpsc::UnboundedSender<String>,
}

impl AgentHandle {
    pub fn send(&self, v: Value) -> bool {
        self.tx.send(v.to_string()).is_ok()
    }
}

/// Urutan: config global > CAKRA_AGENT_DIR (pengembangan) > agent bawaan yang tertanam.
/// Sengaja TIDAK mencari `./agent` di folder proyek (repo tak tepercaya bisa menyelipkan kode).
fn find_agent_dir(cfg: &Config) -> anyhow::Result<PathBuf> {
    let custom = if !cfg.agent.agent_dir.is_empty() {
        Some(PathBuf::from(&cfg.agent.agent_dir))
    } else {
        std::env::var("CAKRA_AGENT_DIR").ok().map(PathBuf::from)
    };
    if let Some(p) = custom {
        if p.join("cakra_agent").is_dir() {
            return Ok(p);
        }
        return Err(anyhow!("agent_dir '{}' tidak berisi folder cakra_agent", p.display()));
    }
    embedded::agent_dir().map_err(|e| anyhow!("gagal menyiapkan agent bawaan: {e}"))
}

/// Python 3.9+ : (program, argumen awal).
pub fn find_python(cfg: &Config) -> anyhow::Result<(String, Vec<String>)> {
    let cands: Vec<(String, Vec<String>)> = if !cfg.agent.python.is_empty() {
        vec![(cfg.agent.python.clone(), vec![])]
    } else if cfg!(windows) {
        vec![("python".into(), vec![]), ("py".into(), vec!["-3".into()]), ("python3".into(), vec![])]
    } else {
        vec![("python3".into(), vec![]), ("python".into(), vec![])]
    };
    for (prog, args) in &cands {
        let ok = std::process::Command::new(prog)
            .args(args)
            .args(["-c", "import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Ok((prog.clone(), args.clone()));
        }
    }
    Err(anyhow!(
        "Python 3.9+ tidak ditemukan. Pasang dari python.org (centang \"Add to PATH\") atau set agent.python di {}",
        config_dir().join("cakra.toml").display()
    ))
}

pub fn spawn(cfg: &Config, cwd: &Path, ev: mpsc::UnboundedSender<AppEvent>) -> anyhow::Result<AgentHandle> {
    let dir = find_agent_dir(cfg)?;
    let (prog, pre_args) = find_python(cfg)?;
    let skills = std::env::join_paths([cwd.join(".cakra").join("skills"), config_dir().join("skills")])?;

    let mut cmd = Command::new(&prog);
    cmd.args(&pre_args)
        .args(["-u", "-m", "cakra_agent"])
        .current_dir(cwd)
        .env("PYTHONPATH", &dir)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("CAKRA_SKILLS_DIRS", skills)
        .env("CAKRA_CWD", cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| anyhow!("gagal menjalankan '{prog}': {e}"))?;

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if stdin.write_all(line.as_bytes()).await.is_err() || stdin.write_all(b"\n").await.is_err() {
                break;
            }
            let _ = stdin.flush().await;
        }
    });

    let ev_err = ev.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            let _ = ev_err.send(AppEvent::AgentLog(l));
        }
    });

    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            match serde_json::from_str::<Value>(&l) {
                Ok(v) => {
                    let _ = ev.send(AppEvent::Agent(v));
                }
                Err(_) => {
                    let _ = ev.send(AppEvent::AgentLog(l));
                }
            }
        }
        let _ = child.wait().await;
        let _ = ev.send(AppEvent::AgentExit);
    });

    Ok(AgentHandle { tx })
}
