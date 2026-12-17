mod agent;
mod app;
mod commands;
mod config;
mod embedded;
mod logo;
mod mentions;
mod providers;
mod sessions;
mod shell;
mod skills;
mod tools;
mod ui;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "cakra", version, about = "Cakra - AI coding agent untuk terminal")]
struct Cli {
    /// Lanjutkan sesi tertentu (id atau awalan id)
    #[arg(short = 's', long = "session")]
    session: Option<String>,
    /// Lanjutkan sesi terakhir di folder ini
    #[arg(short = 'c', long = "continue")]
    cont: bool,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Periksa instalasi (Python, git, config, provider)
    Doctor,
    /// Kelola sesi (list / delete)
    Session {
        #[command(subcommand)]
        action: SessionCmd,
    },
    /// Kelola skill (list / install / remove)
    Skill {
        #[command(subcommand)]
        action: SkillCmd,
    },
}

#[derive(Subcommand)]
enum SessionCmd {
    /// Tampilkan semua sesi
    List,
    /// Hapus sesi berdasarkan id
    Delete { id: String },
}

#[derive(Subcommand)]
enum SkillCmd {
    /// Tampilkan skill terpasang
    List,
    /// Pasang skill dari folder lokal, URL git/GitHub, atau owner/repo[/subfolder]
    Install {
        source: String,
        /// Pasang hanya skill ini (boleh diulang)
        #[arg(short = 'k', long = "skill")]
        skill: Vec<String>,
        /// Hanya tampilkan skill yang ditemukan, tanpa memasang
        #[arg(long)]
        list: bool,
    },
    /// Hapus skill berdasarkan nama
    Remove { name: String },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cfg = config::Config::load()?;
    if cli.cmd.is_some() {
        reset_sigpipe(); // `cakra doctor | head` tidak boleh panik (TUI sengaja tidak memakai ini)
    }
    match cli.cmd {
        Some(Cmd::Doctor) => doctor(&cfg),
        Some(Cmd::Skill { action }) => skill_cmd(action).await,
        Some(Cmd::Session { action }) => session_cmd(action),
        None => {
            let cwd = std::env::current_dir()?.display().to_string();
            let resume = if let Some(s) = &cli.session {
                Some(sessions::resolve(s)?)
            } else if cli.cont {
                Some(sessions::last_for_cwd(&cwd).ok_or_else(|| anyhow::anyhow!("belum ada sesi di folder ini"))?)
            } else {
                None
            };
            app::run(cfg, resume).await
        }
    }
}

async fn skill_cmd(action: SkillCmd) -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;
    match action {
        SkillCmd::List => {
            let list = skills::list(&cwd);
            if list.is_empty() {
                println!("(belum ada skill) pasang dengan: cakra skill install <sumber>");
            }
            for s in list {
                println!("{:<24} [{}] {}", s.name, s.scope, s.description);
            }
        }
        SkillCmd::Install { source, skill, list } => {
            let opts = skills::InstallOpts { only: skill, list_only: list };
            let out = skills::install(&source, &opts, |m| eprintln!("… {m}")).await?;
            println!("{}", skills::summarize(&out));
        }
        SkillCmd::Remove { name } => {
            skills::remove(&name, &cwd)?;
            println!("dihapus: {name}");
        }
    }
    Ok(())
}

fn session_cmd(action: SessionCmd) -> anyhow::Result<()> {
    match action {
        SessionCmd::List => {
            let all = sessions::list();
            if all.is_empty() {
                println!("(belum ada sesi)");
            }
            for s in all {
                let t = if s.title.is_empty() { "(tanpa judul)" } else { &s.title };
                println!("{}  {:<12} {}  [{}]", s.id, sessions::ago(s.updated), t, s.cwd);
            }
        }
        SessionCmd::Delete { id } => {
            sessions::delete(&id)?;
            println!("sesi dihapus: {id}");
        }
    }
    Ok(())
}

fn doctor(cfg: &config::Config) -> anyhow::Result<()> {
    let ok = |b: bool| if b { "OK " } else { "GAGAL" };
    println!("cakra {}  ({} / {})", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    match agent::find_python(cfg) {
        Ok((p, a)) => println!("[{}] python: {} {}", ok(true), p, a.join(" ")),
        Err(e) => println!("[{}] python: {e}", ok(false)),
    }
    let git = std::process::Command::new("git").arg("--version").output();
    match git {
        Ok(o) if o.status.success() => println!("[{}] git: {}", ok(true), String::from_utf8_lossy(&o.stdout).trim()),
        _ => println!("[{}] git: tidak ditemukan (dibutuhkan untuk /skill install dari URL)", ok(false)),
    }
    match embedded::agent_dir() {
        Ok(d) => println!("[{}] agent bawaan: {}", ok(true), d.display()),
        Err(e) => println!("[{}] agent bawaan: {e}", ok(false)),
    }
    println!("config: {}", config::config_dir().display());
    for w in &cfg.warnings {
        println!("[PERINGATAN] {w}");
    }
    let (def, _) = providers::initial(&cfg.agent.provider, &providers::load_state());
    println!("provider aktif: {} ({})", def.name, if providers::is_ready(def) { "siap" } else { "belum ada API key" });
    println!("skill terpasang: {}", skills::list(&std::env::current_dir()?).len());
    Ok(())
}

#[cfg(unix)]
fn reset_sigpipe() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}
#[cfg(not(unix))]
fn reset_sigpipe() {}
