import os
import sys

from . import rpc
from .loop import run_turn
from .providers import make
from .providers.mock import Mock
from .skills import scan


def main() -> None:
    sys.stdout = sys.stderr  # print() liar tidak boleh merusak protokol (rpc memakai stdout asli)
    cwd = os.environ.get("CAKRA_CWD", os.getcwd())
    skills_env = os.environ.get("CAKRA_SKILLS_DIRS", "")
    provider = Mock()
    messages: list = []

    while True:
        msg = rpc.read()
        if msg is None:
            break
        method, params = msg.get("method"), msg.get("params") or {}
        if method == "provider.set":
            try:
                provider = make(params)
                rpc.notify("info", provider=params.get("id", ""), model=params.get("model", ""), skills=len(scan(skills_env)))
            except Exception as e:  # noqa: BLE001
                provider = Mock()
                rpc.notify("error", message=f"gagal init provider: {e}")
        elif method == "models.list":
            try:
                res = {"ok": True, "models": provider.list_models()}
            except Exception as e:  # noqa: BLE001
                res = {"ok": False, "error": f"{type(e).__name__}: {e}"}
            rpc.send({"jsonrpc": "2.0", "id": msg.get("id"), "result": res})
        elif method == "session.send":
            try:
                run_turn(
                    provider,
                    messages,
                    params.get("text", ""),
                    params.get("mode", "build"),
                    cwd,
                    skills_env,
                    params.get("skills") or [],
                )
            except EOFError:
                break
        elif method == "session.restore":
            msgs = params.get("messages")
            messages[:] = msgs if isinstance(msgs, list) else []
        elif method == "session.reset":
            messages.clear()
        elif method == "shutdown":
            break


if __name__ == "__main__":
    main()
