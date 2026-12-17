"""Pindai skill (folder berisi SKILL.md dengan frontmatter name/description)."""
import os
import re


def _frontmatter(text: str) -> dict:
    m = re.match(r"^---\s*\n(.*?)\n---", text, re.S)
    out = {}
    if not m:
        return out
    lines = m.group(1).splitlines()
    i = 0
    while i < len(lines):
        k, sep, v = lines[i].partition(":")
        if sep and not lines[i].startswith((" ", "\t")):
            v = v.strip()
            if v == "" or v[0] in ">|":
                parts = []
                while i + 1 < len(lines) and lines[i + 1].startswith((" ", "\t")):
                    i += 1
                    parts.append(lines[i].strip())
                v = " ".join(parts)
            out[k.strip()] = v.strip("\"'")
        i += 1
    return out


def scan(dirs_env: str) -> list:
    skills, seen = [], set()
    for base in filter(None, dirs_env.split(os.pathsep)):
        try:
            names = sorted(os.listdir(base))
        except OSError:
            continue
        for d in names:
            md = os.path.join(base, d, "SKILL.md")
            if not os.path.isfile(md):
                continue
            try:
                with open(md, encoding="utf-8") as f:
                    meta = _frontmatter(f.read())
            except OSError:
                continue
            name = meta.get("name") or d
            if name in seen:  # project menimpa global
                continue
            seen.add(name)
            skills.append({"name": name, "description": meta.get("description", ""), "path": md})
    return skills


MAX_SKILL_CHARS = 60000
MAX_TOTAL_CHARS = 150000


def skill_context(names: list, skills: list) -> str:
    """Isi SKILL.md untuk skill yang disebut pengguna lewat @nama (ditambahkan ke pesan)."""
    by_name = {s["name"].lower(): s for s in skills}
    blocks, total = [], 0
    for n in names:
        s = by_name.get(str(n).lower())
        if not s:
            continue
        try:
            with open(s["path"], encoding="utf-8") as f:
                body = f.read()[:MAX_SKILL_CHARS]
        except OSError:
            continue
        total += len(body)
        if total > MAX_TOTAL_CHARS:
            break
        blocks.append(f'<skill name="{s["name"]}" dir="{os.path.dirname(s["path"])}">\n{body}\n</skill>')
    if not blocks:
        return ""
    return (
        "\n\n---\nPengguna memuat skill berikut secara eksplisit dengan @. Ikuti instruksinya untuk tugas ini. "
        "Path relatif di dalam skill (script, data, referensi) merujuk ke folder `dir` masing-masing.\n\n"
        + "\n\n".join(blocks)
    )
