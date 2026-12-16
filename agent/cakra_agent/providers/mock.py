"""Provider palsu untuk uji tanpa API key. Ketik `run: ls` untuk memicu tool bash."""
from .base import Reply


class Mock:
    name = "mock"
    model = "offline"

    def list_models(self) -> list:
        return ["offline"]

    def chat(self, system, messages, tools) -> Reply:
        last = messages[-1]
        c = last["content"]
        if isinstance(c, list) and c and c[0].get("type") == "tool_result":
            txt = "Command selesai. Output:\n" + str(c[0]["content"])[:600]
            return Reply(txt, [], [{"type": "text", "text": txt}])
        text = c if isinstance(c, str) else ""
        if text.startswith("run:"):
            cmd = text[4:].strip()
            call = {"id": "mock_1", "name": "bash", "input": {"command": cmd}}
            msg = f"Menjalankan: {cmd}"
            return Reply(
                msg,
                [call],
                [{"type": "text", "text": msg}, {"type": "tool_use", **call}],
            )
        txt = (
            "[mode mock: set ANTHROPIC_API_KEY atau OPENAI_API_KEY untuk LLM sungguhan]\n"
            f"Kamu bilang: {text}\nCoba ketik: run: ls"
        )
        return Reply(txt, [], [{"type": "text", "text": txt}])
