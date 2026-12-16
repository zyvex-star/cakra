import json

from .. import http
from .base import Reply


class Anthropic:
    def __init__(self, model: str, base_url: str = "", api_key: str = "", name: str = "anthropic"):
        self.name = name
        self.model = model or "claude-sonnet-5-5"
        self.key = api_key
        self.base = (base_url or "https://api.anthropic.com").rstrip("/")

    def _headers(self):
        return {"x-api-key": self.key, "anthropic-version": "2023-06-01", "content-type": "application/json"}

    def list_models(self) -> list:
        status, text = http.request("GET", self.base + "/v1/models?limit=100", self._headers(), timeout=20)
        if status >= 400:
            raise RuntimeError(f"HTTP {status}: {text[:200]}")
        return [m["id"] for m in json.loads(text).get("data", [])]

    def chat(self, system, messages, tools) -> Reply:
        status, body = http.request(
            "POST",
            self.base + "/v1/messages",
            self._headers(),
            {"model": self.model, "max_tokens": 8192, "system": system, "messages": messages, "tools": tools},
        )
        if status >= 400:
            raise RuntimeError(f"Anthropic {status}: {body[:500]}")
        blocks, text, calls = [], "", []
        for b in json.loads(body).get("content", []):
            if b["type"] == "text" and b["text"].strip():
                text += b["text"]
                blocks.append({"type": "text", "text": b["text"]})
            elif b["type"] == "tool_use":
                calls.append({"id": b["id"], "name": b["name"], "input": b["input"]})
                blocks.append({"type": "tool_use", "id": b["id"], "name": b["name"], "input": b["input"]})
        return Reply(text, calls, blocks)
