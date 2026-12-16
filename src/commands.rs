//! Daftar command untuk palette "/".
pub struct Cmd {
    pub name: &'static str,
    pub args: &'static str,
    pub desc: &'static str,
}

pub const CMDS: &[Cmd] = &[
    Cmd { name: "help", args: "", desc: "Bantuan & shortcut" },
    Cmd { name: "new", args: "", desc: "Sesi baru (bersihkan percakapan)" },
    Cmd { name: "sessions", args: "", desc: "Daftar sesi / lanjutkan sesi lama" },
    Cmd { name: "models", args: "", desc: "Pilih model dari provider aktif" },
    Cmd { name: "connect", args: "", desc: "Hubungkan / ganti provider (API key)" },
    Cmd { name: "disconnect", args: "", desc: "Hapus API key tersimpan provider aktif" },
    Cmd { name: "mode", args: "", desc: "Ganti mode PLAN / BUILD (juga Tab)" },
    Cmd { name: "plan", args: "", desc: "Mode PLAN: read-only" },
    Cmd { name: "build", args: "", desc: "Mode BUILD: boleh edit & jalankan" },
    Cmd { name: "theme", args: "", desc: "Ganti tema warna" },
    Cmd { name: "skills", args: "", desc: "Daftar skill terpasang" },
    Cmd {
        name: "skill install",
        args: "<sumber>",
        desc: "Pasang skill (URL git/GitHub, owner/repo, folder; --list, --skill nama)",
    },
    Cmd { name: "skill remove", args: "<nama>", desc: "Hapus skill" },
    Cmd { name: "init", args: "", desc: "Buat / perbarui AGENTS.md untuk proyek ini" },
    Cmd { name: "export", args: "", desc: "Ekspor percakapan ke file Markdown" },
    Cmd { name: "status", args: "", desc: "Info provider, model, mode, folder" },
    Cmd { name: "quit", args: "", desc: "Keluar dari Cakra" },
];

/// Cocokkan dengan nama (awalan dulu, lalu mengandung). Query kosong = semua.
pub fn matches(q: &str) -> Vec<&'static Cmd> {
    let q = q.to_lowercase();
    let mut pre = vec![];
    let mut con = vec![];
    for c in CMDS {
        if c.name.starts_with(&q) {
            pre.push(c);
        } else if c.name.contains(&q) {
            con.push(c);
        }
    }
    pre.extend(con);
    pre
}
