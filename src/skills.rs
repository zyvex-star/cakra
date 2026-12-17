//! Skill = folder berisi SKILL.md (frontmatter: name, description).
//! Dipasang ke ~/.config/cakra/skills/<nama>. Agent Python membaca daftar
//! skill dan memuat isi SKILL.md lewat tool `read` saat dibutuhkan.
use crate::config::config_dir;
use anyhow::{anyhow, bail, Result};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

#[derive(Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub scope: &'static str,
}

pub fn global_dir() -> PathBuf {
    config_dir().join("skills")
}

fn project_dir(cwd: &Path) -> PathBuf {
    cwd.join(".cakra").join("skills")
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches('"').trim_matches('\'').to_string()
}

/// (name, description) dari frontmatter sederhana.
pub fn frontmatter(text: &str) -> (Option<String>, Option<String>) {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return (None, None);
    }
    let body: Vec<&str> = lines.take_while(|l| l.trim() != "---").collect();
    let (mut name, mut desc) = (None, None);
    let mut i = 0;
    while i < body.len() {
        let l = body[i];
        if let Some(v) = l.strip_prefix("name:") {
            name = Some(unquote(v));
        } else if let Some(v) = l.strip_prefix("description:") {
            let v = v.trim();
            if v.is_empty() || v.starts_with('>') || v.starts_with('|') {
                let mut parts = vec![];
                while i + 1 < body.len() && body[i + 1].starts_with(char::is_whitespace) {
                    i += 1;
                    parts.push(body[i].trim());
                }
                desc = Some(parts.join(" "));
            } else {
                desc = Some(unquote(v));
            }
        }
        i += 1;
    }
    (name, desc)
}

fn scan(dir: &Path, scope: &'static str, out: &mut Vec<Skill>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let md = e.path().join("SKILL.md");
        if let Ok(text) = std::fs::read_to_string(&md) {
            let (n, d) = frontmatter(&text);
            let dirname = e.file_name().to_string_lossy().to_string();
            out.push(Skill { name: n.unwrap_or(dirname), description: d.unwrap_or_default(), scope });
        }
    }
}

pub fn list(cwd: &Path) -> Vec<Skill> {
    let mut out = vec![];
    scan(&project_dir(cwd), "project", &mut out);
    scan(&global_dir(), "global", &mut out);
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn sanitize(name: &str) -> Option<String> {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
        .collect();
    let s = s.trim_matches(|c| c == '.' || c == '-').to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

// ---------- sumber ----------
enum Src {
    Local(PathBuf),
    Git { url: String, branch: Option<String>, subpath: Option<String> },
}

fn valid_seg(s: &str) -> bool {
    !s.is_empty()
        && s != ".."
        && s != "."
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn github(owner: &str, repo: &str, branch: Option<String>, sub: Vec<&str>) -> Result<Src> {
    if sub.iter().any(|p| *p == ".." || p.is_empty()) {
        bail!("subpath tidak valid");
    }
    let repo = repo.trim_end_matches(".git");
    Ok(Src::Git {
        url: format!("https://github.com/{owner}/{repo}.git"),
        branch,
        subpath: if sub.is_empty() { None } else { Some(sub.join("/")) },
    })
}

/// Mengenali: folder lokal, URL git (https/ssh/file), URL GitHub (termasuk /tree/<branch>/<path>),
/// `github.com/o/r`, dan `owner/repo[/subfolder]`.
fn parse_source(raw: &str) -> Result<Src> {
    let mut s = raw.trim().to_string();
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(h) = dirs::home_dir() {
            s = h.join(rest).display().to_string();
        }
    }
    let p = PathBuf::from(&s);
    if p.exists() {
        return Ok(Src::Local(std::fs::canonicalize(p)?));
    }
    if s.starts_with("git@") || s.starts_with("ssh://") || s.starts_with("file://") {
        return Ok(Src::Git { url: s, branch: None, subpath: None });
    }
    let bare = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(&s).trim_end_matches('/');
    if let Some(path) = bare.strip_prefix("github.com/").or_else(|| bare.strip_prefix("www.github.com/")) {
        let segs: Vec<&str> = path.split('/').filter(|x| !x.is_empty()).collect();
        if segs.len() < 2 {
            bail!("URL GitHub tidak lengkap: {raw}");
        }
        if segs.len() >= 4 && (segs[2] == "tree" || segs[2] == "blob") {
            let mut sub: Vec<&str> = segs[4..].to_vec();
            if segs[2] == "blob" && sub.last().map(|x| x.eq_ignore_ascii_case("SKILL.md")).unwrap_or(false) {
                sub.pop();
            }
            return github(segs[0], segs[1], Some(segs[3].to_string()), sub);
        }
        return github(segs[0], segs[1], None, segs[2..].to_vec());
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return Ok(Src::Git { url: s, branch: None, subpath: None });
    }
    let segs: Vec<&str> = s.split('/').collect();
    if segs.len() >= 2 && segs.iter().all(|x| valid_seg(x)) {
        return github(segs[0], segs[1], None, segs[2..].to_vec());
    }
    bail!("sumber tidak dikenali: '{raw}' (pakai folder lokal, URL git/GitHub, atau owner/repo[/subfolder])")
}

// ---------- pencarian ----------
pub struct Found {
    pub name: String,
    pub description: String,
    pub rel: String,
    dir: PathBuf,
}

const SKIP_DIRS: &[&str] =
    &[".git", "node_modules", "target", "__pycache__", ".venv", "venv", ".next", "dist", "build"];

fn walk(dir: &Path, root: &Path, depth: usize, budget: &mut usize, fallback: &str, out: &mut Vec<Found>) {
    if depth > 8 || *budget == 0 {
        return;
    }
    *budget -= 1;
    let md = dir.join("SKILL.md");
    if md.is_file() {
        if let Ok(text) = std::fs::read_to_string(&md) {
            let (n, d) = frontmatter(&text);
            let base =
                if dir == root { fallback.to_string() } else { dir.file_name().unwrap().to_string_lossy().to_string() };
            out.push(Found {
                name: n.filter(|x| !x.trim().is_empty()).unwrap_or(base),
                description: d.unwrap_or_default(),
                rel: dir.strip_prefix(root).map(|p| p.display().to_string()).unwrap_or_default(),
                dir: dir.to_path_buf(),
            });
        }
        return; // jangan turun ke dalam skill (hindari contoh/template bersarang)
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut subs: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| !SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
        .map(|e| e.path())
        .collect();
    subs.sort();
    for s in subs {
        walk(&s, root, depth + 1, budget, fallback, out);
    }
}

/// Makin kecil makin diutamakan saat ada salinan skill dengan nama sama.
fn score(rel: &str) -> u8 {
    let parts: Vec<String> = rel.split(['/', '\\']).map(|p| p.to_lowercase()).collect();
    let noisy = [
        "assets",
        "templates",
        "template",
        "examples",
        "example",
        "fixtures",
        "test",
        "tests",
        "docs",
        "cli",
        "dist",
        "vendor",
    ];
    if parts.iter().any(|p| noisy.contains(&p.as_str())) {
        return 2;
    }
    if parts.iter().any(|p| p == "skills" || p == "skill") {
        return 0;
    }
    1
}

fn discover(root: &Path, fallback: &str) -> Vec<Found> {
    let mut all = vec![];
    let mut budget = 20_000;
    walk(root, root, 0, &mut budget, fallback, &mut all);
    all.sort_by(|a, b| {
        (score(&a.rel), a.rel.split(['/', '\\']).count(), &a.rel).cmp(&(
            score(&b.rel),
            b.rel.split(['/', '\\']).count(),
            &b.rel,
        ))
    });
    let mut seen = std::collections::HashSet::new();
    all.retain(|f| seen.insert(f.name.to_lowercase())); // satu skill per nama
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

// ---------- salin ----------
const MAX_FILE: u64 = 50 * 1024 * 1024;

#[derive(Default)]
struct Stats {
    bytes: u64,
}

fn copy_tree(src: &Path, dst: &Path, root: &Path, depth: usize, st: &mut Stats) -> Result<()> {
    if depth > 12 {
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let name = e.file_name();
        let n = name.to_string_lossy();
        if n == ".git" || n == "node_modules" || n == "__pycache__" || n == ".DS_Store" {
            continue;
        }
        let ft = e.file_type()?;
        let mut from = e.path();
        if ft.is_symlink() {
            // ikuti symlink hanya bila tujuannya masih di dalam repo sumber
            match std::fs::canonicalize(&from) {
                Ok(t) if t.starts_with(root) => from = t,
                _ => continue,
            }
        }
        let to = dst.join(&name);
        let meta = std::fs::metadata(&from)?;
        if meta.is_dir() {
            copy_tree(&from, &to, root, depth + 1, st)?;
        } else if meta.is_file() && meta.len() <= MAX_FILE {
            std::fs::copy(&from, &to)?;
            st.bytes += meta.len();
        }
    }
    Ok(())
}

#[derive(Default, Clone)]
pub struct InstallOpts {
    pub only: Vec<String>,
    pub list_only: bool,
}

pub struct Installed {
    pub name: String,
    pub updated: bool,
    pub bytes: u64,
}

pub enum Outcome {
    Listed(Vec<(String, String, String)>), // (nama, deskripsi, lokasi)
    Installed(Vec<Installed>),
}

pub fn human(b: u64) -> String {
    if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1 << 20) as f64)
    } else {
        format!("{} KB", b.div_ceil(1024))
    }
}

pub fn summarize(o: &Outcome) -> String {
    match o {
        Outcome::Listed(v) => {
            let mut s = format!("{} skill ditemukan:", v.len());
            for (n, d, rel) in v {
                let d: String = d.chars().take(70).collect();
                s.push_str(&format!("\n• {n}  ({rel})  {d}"));
            }
            s
        }
        Outcome::Installed(v) => {
            let total: u64 = v.iter().map(|i| i.bytes).sum();
            let names = v
                .iter()
                .map(|i| if i.updated { format!("{}*", i.name) } else { i.name.clone() })
                .collect::<Vec<_>>()
                .join(", ");
            let upd = if v.iter().any(|i| i.updated) { "  (* = diperbarui)" } else { "" };
            format!("skill terpasang ({}): {names} · {}{upd}", v.len(), human(total))
        }
    }
}

pub async fn install<F>(source: &str, opts: &InstallOpts, progress: F) -> Result<Outcome>
where
    F: Fn(String) + Send + Sync,
{
    let src = parse_source(source)?;
    let mut tmp: Option<PathBuf> = None;
    let (base, fallback) = match &src {
        Src::Local(p) => (p.clone(), p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
        Src::Git { url, branch, subpath } => {
            progress(format!("mengunduh {url}{} …", branch.as_ref().map(|b| format!(" ({b})")).unwrap_or_default()));
            let t = std::env::temp_dir().join(format!(
                "cakra-skill-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()
            ));
            let mut cmd = Command::new("git");
            cmd.args(["clone", "--depth", "1", "--single-branch", "--no-tags", "--quiet"]);
            if let Some(b) = branch {
                cmd.args(["--branch", b]);
            }
            cmd.arg("--").arg(url).arg(&t).env("GIT_TERMINAL_PROMPT", "0").kill_on_drop(true);
            let out = tokio::time::timeout(Duration::from_secs(300), cmd.output())
                .await
                .map_err(|_| anyhow!("git clone melebihi 5 menit (cek koneksi)"))?
                .map_err(|e| anyhow!("git tidak bisa dijalankan: {e} (pasang git dulu)"))?;
            if !out.status.success() {
                let _ = std::fs::remove_dir_all(&t);
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let hint = if err.contains("could not read Username") || err.contains("not found") {
                    " → repo tidak ada, salah ketik, atau privat (Cakra tidak login ke GitHub)"
                } else {
                    ""
                };
                bail!("git clone gagal: {err}{hint}");
            }
            tmp = Some(t.clone());
            let fb =
                url.trim_end_matches('/').rsplit('/').next().unwrap_or("skill").trim_end_matches(".git").to_string();
            match subpath {
                Some(sp) => {
                    let p = t.join(sp);
                    if !p.is_dir() {
                        let _ = std::fs::remove_dir_all(&t);
                        bail!("subfolder '{sp}' tidak ada di repo");
                    }
                    let fb = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(fb);
                    (p, fb)
                }
                None => (t, fb),
            }
        }
    };

    let result = (|| -> Result<Outcome> {
        let mut found = discover(&base, &fallback);
        if found.is_empty() {
            bail!("tidak ada SKILL.md di sumber ini (sudah dicari sampai 8 level folder)");
        }
        progress(format!("ditemukan {} skill", found.len()));
        if !opts.only.is_empty() {
            let want: Vec<String> = opts.only.iter().map(|s| s.to_lowercase()).collect();
            let avail = found.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ");
            found.retain(|f| {
                let dn = f.dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                want.contains(&f.name.to_lowercase()) || want.contains(&dn)
            });
            if found.is_empty() {
                bail!("skill yang diminta tidak ada. Tersedia: {avail}");
            }
        }
        if opts.list_only {
            return Ok(Outcome::Listed(
                found
                    .into_iter()
                    .map(|f| (f.name, f.description, if f.rel.is_empty() { ".".into() } else { f.rel }))
                    .collect(),
            ));
        }
        let root = std::fs::canonicalize(&base)?;
        let dest_root = global_dir();
        std::fs::create_dir_all(&dest_root)?;
        let mut done = vec![];
        for f in found {
            let name = sanitize(&f.name).ok_or_else(|| anyhow!("nama skill tidak valid: {}", f.name))?;
            progress(format!("menyalin {name} …"));
            let dest = dest_root.join(&name);
            let updated = dest.exists();
            let staging = dest_root.join(format!(".{name}.cakra-tmp"));
            let _ = std::fs::remove_dir_all(&staging);
            let mut st = Stats::default();
            copy_tree(&std::fs::canonicalize(&f.dir)?, &staging, &root, 0, &mut st)?;
            if updated {
                std::fs::remove_dir_all(&dest)?;
            }
            std::fs::rename(&staging, &dest)?;
            done.push(Installed { name, updated, bytes: st.bytes });
        }
        Ok(Outcome::Installed(done))
    })();

    if let Some(t) = tmp {
        let _ = std::fs::remove_dir_all(t);
    }
    result
}

pub fn remove(name: &str, cwd: &Path) -> Result<()> {
    let safe = sanitize(name).filter(|s| s == name).ok_or_else(|| anyhow!("nama skill tidak valid"))?;
    for base in [global_dir(), project_dir(cwd)] {
        let p = base.join(&safe);
        if p.join("SKILL.md").is_file() {
            std::fs::remove_dir_all(p)?;
            return Ok(());
        }
    }
    bail!("skill '{name}' tidak ditemukan")
}
