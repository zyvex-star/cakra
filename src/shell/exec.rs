//! Eksekusi shell: timeout, kill process group, streaming, truncate, env bersih.
use std::{path::Path, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
    sync::{mpsc, Notify},
};

pub struct ExecResult {
    pub code: Option<i32>,
    pub output: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

impl ExecResult {
    pub fn ok(&self) -> bool {
        self.code == Some(0) && !self.timed_out && !self.cancelled
    }
    /// Teks yang dikirim balik ke LLM / ditampilkan.
    pub fn render(&self, secs: u64) -> String {
        let mut s = self.output.clone();
        if self.timed_out {
            s.push_str(&format!("\n[timeout setelah {secs}s, proses dihentikan]"));
        } else if self.cancelled {
            s.push_str("\n[dibatalkan oleh pengguna]");
        } else {
            s.push_str(&format!("\n[exit code: {}]", self.code.unwrap_or(-1)));
        }
        s
    }
}

/// Hanya variabel ini yang diteruskan ke subprocess (API key tidak bocor).
const ENV_KEEP: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "TERM",
    "SHELL",
    "TMPDIR",
    "CARGO_HOME",
    "RUSTUP_HOME",
    // Windows (tanpa ini banyak program gagal jalan setelah env_clear)
    "SystemRoot",
    "SystemDrive",
    "COMSPEC",
    "PATHEXT",
    "USERPROFILE",
    "USERNAME",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramData",
    "HOMEDRIVE",
    "HOMEPATH",
    "windir",
    "OS",
    "PROCESSOR_ARCHITECTURE",
    "PSModulePath",
];

fn pump<R: AsyncRead + Unpin + Send + 'static>(r: R, tx: mpsc::UnboundedSender<String>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
}

#[cfg(unix)]
fn kill_group(pid: Option<u32>) {
    if let Some(p) = pid {
        unsafe {
            libc::killpg(p as i32, libc::SIGKILL);
        }
    }
}

/// Windows: bunuh seluruh pohon proses.
#[cfg(windows)]
fn kill_group(pid: Option<u32>) {
    if let Some(p) = pid {
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &p.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(unix)]
fn shell_command(cmd: &str) -> Command {
    let mut c = Command::new("sh");
    c.arg("-c").arg(cmd);
    c
}

#[cfg(windows)]
fn in_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(format!("{name}.exe")).is_file()))
        .unwrap_or(false)
}

/// Windows: PowerShell 7 (pwsh) bila ada, jika tidak Windows PowerShell; output dipaksa UTF-8.
#[cfg(windows)]
fn shell_command(cmd: &str) -> Command {
    let prog = if in_path("pwsh") { "pwsh" } else { "powershell" };
    let mut c = Command::new(prog);
    c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {cmd}"));
    c
}

pub async fn run(
    cmd: &str,
    cwd: &Path,
    secs: u64,
    max: usize,
    live: Option<mpsc::UnboundedSender<String>>,
    cancel: Arc<Notify>,
) -> anyhow::Result<ExecResult> {
    let mut c = shell_command(cmd);
    c.current_dir(cwd)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for k in ENV_KEEP {
        if let Ok(v) = std::env::var(k) {
            c.env(k, v);
        }
    }
    #[cfg(unix)]
    c.process_group(0);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP

    let mut child = c.spawn()?;
    let pid = child.id();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    pump(child.stdout.take().unwrap(), tx.clone());
    pump(child.stderr.take().unwrap(), tx);

    let sleep = tokio::time::sleep(Duration::from_secs(secs));
    tokio::pin!(sleep);
    let (mut buf, mut truncated) = (String::new(), false);
    let (mut timed_out, mut cancelled) = (false, false);

    loop {
        tokio::select! {
            line = rx.recv() => match line {
                Some(l) => {
                    if let Some(t) = &live { let _ = t.send(l.clone()); }
                    if buf.len() < max { buf.push_str(&l); buf.push('\n'); } else { truncated = true; }
                }
                None => break,
            },
            _ = &mut sleep => { timed_out = true; kill_group(pid); break; }
            _ = cancel.notified() => { cancelled = true; kill_group(pid); break; }
        }
    }
    let status = child.wait().await.ok();

    if buf.len() > max {
        let mut i = max;
        while !buf.is_char_boundary(i) {
            i -= 1;
        }
        buf.truncate(i);
        truncated = true;
    }
    if truncated {
        buf.push_str("\n[... output dipotong ...]");
    }
    Ok(ExecResult { code: status.and_then(|s| s.code()), output: buf, timed_out, cancelled })
}
