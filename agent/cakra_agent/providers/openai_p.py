"""OpenAI-compatible: OpenAI, Ollama, LM Studio, vLLM, OpenRouter, dll."""
import json

from .. import http
from .base import Reply


def _convert(system, messages):
    out = [{"role": "system", "content": system}]
    for m in messages:
        c = m["content"]
        if m["role"] == "user":
            if isinstance(c, str):
                out.append({"role": "user", "content": c})
            else:
                for b in c:
                    if b.get("type") == "tool_result":
                        out.append({"role": "tool", "tool_call_id": b["tool_use_id"], "content": b["content"]})
        else:
            text = "".join(b["text"] for b in c if b["type"] == "text")
            calls = [
                {
                    "id": b["id"],
                    "type": "function",
                    "function": {"name": b["name"], "arguments": json.dumps(b["input"])},
                }
                for b in c
                if b["type"] == "tool_use"
            ]
            msg = {"role": "assistant", "content": text or None}
            if calls:
                msg["tool_calls"] = calls
            out.append(msg)
    return out


class OpenAICompat:
    """Dipakai semua provider kompatibel OpenAI (OpenAI, Gemini, OpenRouter, Groq, Ollama, ...)."""

    def __init__(self, model: str, base_url: str = "", api_key: str = "", name: str = "openai"):
        if not base_url:
            raise ValueError("base_url kosong (provider custom butuh base_url di cakra.toml)")
        self.name = name
        self.model = model
        self.url = base_url.rstrip("/")
        self.key = api_key

    def _headers(self):
        return {"Authorization": f"Bearer {self.key or 'sk-no-key'}"}

    def list_models(self) -> list:
        status, text = http.request("GET", self.url + "/models", self._headers(), timeout=20)
        if status >= 400:
            raise RuntimeError(f"HTTP {status}: {text[:200]}")
        data = json.loads(text)
        rows = data.get("data") if isinstance(data, dict) else data
        ids = []
        for m in rows or []:
            mid = m.get("id") if isinstance(m, dict) else str(m)
            if mid:
                ids.append(mid[7:] if mid.startswith("models/") else mid)
        return sorted(set(ids))

    def chat(self, system, messages, tools) -> Reply:
        if not self.model:
            raise RuntimeError("model belum dipilih: pakai /models atau /model <id>")
        body = {"model": self.model, "messages": _convert(system, messages)}
        if tools:
            body["tools"] = [
                {
                    "type": "function",
                    "function": {"name": t["name"], "description": t["description"], "parameters": t["input_schema"]},
                }
                for t in tools
            ]
        status, text_body = http.request("POST", self.url + "/chat/completions", self._headers(), body)
        if status >= 400:
            raise RuntimeError(f"{self.name} {status}: {text_body[:500]}")
        msg = json.loads(text_body)["choices"][0]["message"]
        text, calls = msg.get("content") or "", []
        for tc in msg.get("tool_calls") or []:
            try:
                args = json.loads(tc["function"].get("arguments") or "{}")
            except json.JSONDecodeError:
                args = {}
            calls.append({"id": tc["id"], "name": tc["function"]["name"], "input": args})
        blocks = ([{"type": "text", "text": text}] if text.strip() else []) + [
            {"type": "tool_use", "id": c["id"], "name": c["name"], "input": c["input"]} for c in calls
        ]
        return Reply(text, calls, blocks)
