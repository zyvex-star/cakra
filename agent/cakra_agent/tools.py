"""Skema tool untuk LLM. Eksekusinya terjadi di Rust (izin + sandbox terpusat)."""

BASH = {
    "name": "bash",
    "description": "Jalankan command shell di root proyek. Output dipotong jika panjang. "
    "Setiap command dicek policy izin; command berbahaya diblokir.",
    "input_schema": {
        "type": "object",
        "properties": {"command": {"type": "string", "description": "command shell"}},
        "required": ["command"],
    },
}
READ = {
    "name": "read",
    "description": "Baca file (diberi nomor baris) atau daftar isi folder.",
    "input_schema": {
        "type": "object",
        "properties": {
            "path": {"type": "string"},
            "offset": {"type": "integer", "description": "baris awal (mulai 1)"},
            "limit": {"type": "integer", "description": "jumlah baris maksimum"},
        },
        "required": ["path"],
    },
}
WRITE = {
    "name": "write",
    "description": "Tulis file baru atau timpa file yang ada dengan isi lengkap.",
    "input_schema": {
        "type": "object",
        "properties": {"path": {"type": "string"}, "content": {"type": "string"}},
        "required": ["path", "content"],
    },
}
EDIT = {
    "name": "edit",
    "description": "Ganti teks persis `old_string` dengan `new_string` di sebuah file. "
    "old_string harus unik kecuali replace_all=true.",
    "input_schema": {
        "type": "object",
        "properties": {
            "path": {"type": "string"},
            "old_string": {"type": "string"},
            "new_string": {"type": "string"},
            "replace_all": {"type": "boolean"},
        },
        "required": ["path", "old_string", "new_string"],
    },
}


def tools_for(mode: str) -> list:
    if mode == "plan":
        return [READ, BASH]  # bash dibatasi lagi oleh Rust (hanya command read-only)
    return [READ, BASH, WRITE, EDIT]
