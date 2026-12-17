from . import rpc
from .prompts import build_system
from .skills import scan, skill_context
from .tools import tools_for

MAX_STEPS = 30


def run_turn(provider, messages: list, text: str, mode: str, cwd: str, skills_env: str, use_skills=None) -> None:
    """Satu giliran: LLM -> (tool call -> Rust -> hasil -> LLM)* -> selesai."""
    skills = scan(skills_env)  # dibangun ulang tiap giliran: skill baru langsung terbaca
    system = build_system(mode, cwd, skills, getattr(provider, "name", ""), getattr(provider, "model", ""))
    text = text + skill_context(use_skills or [], skills)  # isi SKILL.md untuk @skill yang disebut pengguna
    tools = tools_for(mode)
    start = len(messages)
    messages.append({"role": "user", "content": text})
    try:
        for _ in range(MAX_STEPS):
            reply = provider.chat(system, messages, tools)
            if reply.text:
                rpc.notify("stream.delta", text=reply.text)
            if reply.blocks:
                messages.append({"role": "assistant", "content": reply.blocks})
            if not reply.tool_calls:
                break
            results = []
            for tc in reply.tool_calls:
                res = rpc.call("tool.call", name=tc["name"], args=tc["input"])
                results.append(
                    {
                        "type": "tool_result",
                        "tool_use_id": tc["id"],
                        "content": res.get("output") or "(kosong)",
                        "is_error": not res.get("ok", False),
                    }
                )
            messages.append({"role": "user", "content": results})
        else:
            rpc.notify("error", message=f"berhenti: melewati batas {MAX_STEPS} langkah")
    except EOFError:
        raise
    except Exception as e:  # noqa: BLE001
        del messages[start:]  # buang giliran gagal agar riwayat tetap valid
        rpc.notify("error", message=f"{type(e).__name__}: {e}")
    finally:
        try:
            rpc.notify("history", messages=messages)  # Rust menyimpannya ke file sesi
            rpc.notify("session.done")
        except (BrokenPipeError, ValueError):
            pass
