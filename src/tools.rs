//! Tool file yang dieksekusi di Rust: read, write, edit (bash ada di shell/).
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

const MAX_READ: usize = 30_000;

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn resolve(cwd: &Path, p: &str) -> PathBuf {
    let pb = PathBuf::from(p);
    normalize(&if pb.is_absolute() { pb } else { cwd.join(pb) })
}

pub fn inside(cwd: &Path, p: &Path) -> bool {
    p.starts_with(normalize(cwd))
}

fn path_arg(args: &Value) -> Result<&str, String> {
    args["path"].as_str().ok_or_else(|| "parameter 'path' wajib diisi".to_string())
}

pub fn target(cwd: &Path, args: &Value) -> Option<PathBuf> {
    args["path"].as_str().map(|p| resolve(cwd, p))
}

pub fn read(cwd: &Path, args: &Value) -> Result<String, String> {
    let p = resolve(cwd, path_arg(args)?);
    if p.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(&p)
            .map_err(|e| format!("gagal membuka {}: {e}", p.display()))?
            .flatten()
            .map(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                if e.path().is_dir() {
                    format!("{n}/")
                } else {
                    n
                }
            })
            .collect();
        names.sort();
        return Ok(names.join("\n"));
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("gagal membaca {}: {e}", p.display()))?;
    let offset = args["offset"].as_u64().unwrap_or(1).max(1) as usize;
    let limit = args["limit"].as_u64().unwrap_or(2000) as usize;
    let mut out = String::new();
    for (i, l) in text.lines().enumerate().skip(offset - 1).take(limit) {
        out.push_str(&format!("{:>5}\t{}\n", i + 1, l));
        if out.len() > MAX_READ {
            out.push_str("[... dipotong, pakai offset/limit untuk bagian lain ...]\n");
            break;
        }
    }
    if out.is_empty() {
        Ok("(file kosong atau offset melewati akhir file)".into())
    } else {
        Ok(out)
    }
}

pub fn write(cwd: &Path, args: &Value) -> Result<String, String> {
    let p = resolve(cwd, path_arg(args)?);
    let content = args["content"].as_str().ok_or("parameter 'content' wajib diisi")?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("gagal membuat folder: {e}"))?;
    }
    std::fs::write(&p, content).map_err(|e| format!("gagal menulis {}: {e}", p.display()))?;
    Ok(format!("ditulis {} byte ke {}", content.len(), p.display()))
}

pub fn edit(cwd: &Path, args: &Value) -> Result<String, String> {
    let p = resolve(cwd, path_arg(args)?);
    let old = args["old_string"].as_str().ok_or("parameter 'old_string' wajib diisi")?;
    let new = args["new_string"].as_str().ok_or("parameter 'new_string' wajib diisi")?;
    let all = args["replace_all"].as_bool().unwrap_or(false);
    if old.is_empty() {
        return Err("old_string tidak boleh kosong (gunakan tool write untuk file baru)".into());
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("gagal membaca {}: {e}", p.display()))?;
    let n = text.matches(old).count();
    if n == 0 {
        return Err("old_string tidak ditemukan di file".into());
    }
    if n > 1 && !all {
        return Err(format!("old_string ditemukan {n} kali; tambah konteks agar unik atau set replace_all=true"));
    }
    let updated = if all { text.replace(old, new) } else { text.replacen(old, new, 1) };
    std::fs::write(&p, updated).map_err(|e| format!("gagal menulis {}: {e}", p.display()))?;
    Ok(format!("{n} penggantian di {}", p.display()))
}

pub fn title(name: &str, args: &Value) -> String {
    match name {
        "bash" => format!("$ {}", args["command"].as_str().unwrap_or("").lines().next().unwrap_or("")),
        n => format!("{n} {}", args["path"].as_str().unwrap_or("?")),
    }
}

/// Ringkasan isi untuk popup izin.
pub fn preview(name: &str, args: &Value) -> String {
    match name {
        "bash" => args["command"].as_str().unwrap_or("").to_string(),
        "write" => {
            let c = args["content"].as_str().unwrap_or("");
            format!("{}\n\n{}", args["path"].as_str().unwrap_or("?"), c.lines().take(6).collect::<Vec<_>>().join("\n"))
        }
        "edit" => {
            let pre = |k: &str, sign: &str| {
                args[k]
                    .as_str()
                    .unwrap_or("")
                    .lines()
                    .take(4)
                    .map(|l| format!("{sign} {l}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            format!("{}\n{}\n{}", args["path"].as_str().unwrap_or("?"), pre("old_string", "-"), pre("new_string", "+"))
        }
        _ => args.to_string(),
    }
}
