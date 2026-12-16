"""JSON lines lewat stdio. stdout asli dipakai khusus untuk protokol."""
import itertools
import json
import sys

for _s in (sys.stdin, sys.stdout):
    try:
        _s.reconfigure(encoding="utf-8", newline="\n")
    except (AttributeError, ValueError):
        pass
_OUT = sys.stdout
_ids = itertools.count(1)


def send(obj: dict) -> None:
    _OUT.write(json.dumps(obj, ensure_ascii=False) + "\n")
    _OUT.flush()


def notify(method: str, **params) -> None:
    send({"jsonrpc": "2.0", "method": method, "params": params})


def read():
    """Baca satu pesan; None jika host menutup stdin."""
    line = sys.stdin.readline()
    if not line:
        return None
    try:
        return json.loads(line)
    except json.JSONDecodeError:
        return {}


def call(method: str, **params) -> dict:
    """Kirim request ke Rust lalu blok sampai balasannya datang."""
    rid = f"p{next(_ids)}"
    send({"jsonrpc": "2.0", "id": rid, "method": method, "params": params})
    while True:
        msg = read()
        if msg is None:
            raise EOFError("host menutup koneksi")
        if msg.get("id") == rid and "method" not in msg:
            return msg.get("result") or {"ok": False, "output": str(msg.get("error", "balasan kosong"))}
