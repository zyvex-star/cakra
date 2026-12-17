"""Tes agent Python dengan server LLM palsu lokal. Hanya stdlib; jalan di Linux/macOS/Windows.
Jalankan dari root repo:  python -m unittest discover -s agent/tests -v
"""
import json
import os
import tempfile
import subprocess
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

AGENT_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Fake(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, obj, code=200):
        b = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        if "models" in self.path:
            self._send({"data": [{"id": "fake-1"}, {"id": "models/fake-2"}]})
        else:
            self._send({}, 404)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if self.path.startswith("/boom"):
            return self._send({"error": "server error"}, 500)
        if self.path.endswith("/chat/completions"):
            last = body["messages"][-1]
            text = str(last.get("content", ""))
            if last["role"] == "tool":
                msg = {"role": "assistant", "content": "OPENAI-OK " + last["content"]}
            elif text.startswith("run:"):
                call = {"id": "c1", "type": "function",
                        "function": {"name": "bash", "arguments": json.dumps({"command": text[4:].strip()})}}
                msg = {"role": "assistant", "content": None, "tool_calls": [call]}
            elif "siapa" in text:
                sysm = body["messages"][0]["content"]
                msg = {"role": "assistant", "content": f"zyvex={'Zyvex' in sysm} indonesia={'Indonesia' in sysm}"}
            elif "SKILL-BODY-MARKER" in text:
                msg = {"role": "assistant", "content": "skill-injected"}
            else:
                msg = {"role": "assistant", "content": "unicode ✓ é 漢"}
            self._send({"choices": [{"message": msg}]})
        elif self.path.endswith("/v1/messages"):
            c = body["messages"][-1]["content"]
            if isinstance(c, list) and c[0].get("type") == "tool_result":
                self._send({"content": [{"type": "text", "text": "ANTHROPIC-OK " + c[0]["content"]}]})
            elif isinstance(c, str) and c.startswith("run:"):
                self._send({"content": [{"type": "tool_use", "id": "t1", "name": "bash",
                                         "input": {"command": c[4:].strip()}}]})
            else:
                self._send({"content": [{"type": "text", "text": "hai"}]})
        else:
            self._send({}, 404)


class Agent:
    def __init__(self, skills_dir=""):
        env = dict(os.environ, PYTHONPATH=AGENT_DIR, CAKRA_CWD=os.getcwd(), PYTHONUTF8="1", CAKRA_SKILLS_DIRS=skills_dir)
        self.p = subprocess.Popen(
            [sys.executable, "-u", "-m", "cakra_agent"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, encoding="utf-8",
        )

    def send(self, obj):
        self.p.stdin.write(json.dumps(obj) + "\n")
        self.p.stdin.flush()

    def recv(self):
        return json.loads(self.p.stdout.readline())

    def turn(self, text, tool_output="hasil-tool", skills=None):
        """Kirim pesan, balas tool.call dengan tool_output; kembalikan (teks, tool_calls, history)."""
        self.send({"method": "session.send", "params": {"text": text, "mode": "build", "skills": skills or []}})
        out, calls, hist = "", [], None
        while True:
            m = self.recv()
            if m["method"] == "stream.delta":
                out += m["params"]["text"]
            elif m["method"] == "tool.call":
                calls.append(m["params"])
                self.send({"jsonrpc": "2.0", "id": m["id"], "result": {"ok": True, "output": tool_output}})
            elif m["method"] == "history":
                hist = m["params"]["messages"]
            elif m["method"] == "error":
                out += "ERR:" + m["params"]["message"]
            elif m["method"] == "session.done":
                return out, calls, hist

    def close(self):
        self.p.stdin.close()
        self.p.wait(timeout=10)


class AgentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 0), Fake)
        cls.port = cls.srv.server_address[1]
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()
        cls.srv.server_close()

    def agent(self, kind="openai", base=None, model="fake-1", key="k", skills_dir=""):
        a = Agent(skills_dir)
        self.addCleanup(a.close)
        base = base or f"http://127.0.0.1:{self.port}" + ("/v1" if kind == "openai" else "")
        a.send({"method": "provider.set", "params": {"id": "t", "kind": kind, "base_url": base, "api_key": key, "model": model}})
        self.assertEqual(a.recv()["method"], "info")
        return a

    def test_mock_provider_runs_without_network(self):
        a = Agent()
        self.addCleanup(a.close)
        a.send({"method": "provider.set", "params": {"id": "mock", "kind": "mock", "model": "offline"}})
        a.recv()
        out, calls, _ = a.turn("run: echo hi")
        self.assertEqual(calls[0]["args"]["command"], "echo hi")
        self.assertIn("Command selesai", out)

    def test_openai_tool_roundtrip(self):
        out, calls, hist = self.agent().turn("run: ls")
        self.assertEqual(calls[0]["name"], "bash")
        self.assertIn("OPENAI-OK hasil-tool", out)
        self.assertEqual(len(hist), 4)

    def test_anthropic_tool_roundtrip(self):
        out, calls, _ = self.agent("anthropic").turn("run: ls")
        self.assertEqual(calls[0]["args"]["command"], "ls")
        self.assertIn("ANTHROPIC-OK", out)

    def test_models_list_strips_prefix(self):
        a = self.agent()
        a.send({"id": "m", "method": "models.list", "params": {}})
        r = a.recv()["result"]
        self.assertTrue(r["ok"])
        self.assertEqual(r["models"], ["fake-1", "fake-2"])

    def test_identity_in_system_prompt(self):
        out, _, _ = self.agent().turn("siapa pencipta mu")
        self.assertEqual(out, "zyvex=True indonesia=True")

    def test_at_skill_injects_skill_body_only_when_mentioned(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "demo"))
            with open(os.path.join(d, "demo", "SKILL.md"), "w", encoding="utf-8") as f:
                f.write("---\nname: demo\ndescription: skill uji\n---\nSKILL-BODY-MARKER\n")
            a = self.agent(skills_dir=d)
            out, _, hist = a.turn("kerjakan tugas @demo", skills=["demo"])
            self.assertEqual(out, "skill-injected")
            self.assertIn("SKILL-BODY-MARKER", hist[0]["content"])
            self.assertIn('<skill name="demo"', hist[0]["content"])
            out2, _, hist2 = a.turn("tanpa mention")  # tidak disuntik
            self.assertNotEqual(out2, "skill-injected")
            self.assertNotIn("SKILL-BODY-MARKER", hist2[-2]["content"])
            out3, _, _ = a.turn("skill tidak ada", skills=["tidak-ada"])  # nama asing diabaikan, tidak error
            self.assertNotIn("ERR:", out3)

    def test_unicode_roundtrip(self):
        out, _, _ = self.agent().turn("halo")
        self.assertEqual(out, "unicode ✓ é 漢")

    def test_restore_history(self):
        a = self.agent()
        _, _, hist = a.turn("halo")
        a.send({"method": "session.reset", "params": {}})
        a.send({"method": "session.restore", "params": {"messages": hist}})
        _, _, hist2 = a.turn("lagi")
        self.assertEqual(len(hist2), len(hist) + 2)

    def test_http_error_is_reported_not_fatal(self):
        a = self.agent(base=f"http://127.0.0.1:{self.port}/boom")
        out, _, _ = a.turn("halo")
        self.assertIn("ERR:", out)
        self.assertIn("500", out)
        out2, _, _ = a.turn("halo lagi")  # proses tetap hidup
        self.assertIn("ERR:", out2)

    def test_connection_refused_message(self):
        a = self.agent(base="http://127.0.0.1:1/v1")
        out, _, _ = a.turn("halo")
        self.assertIn("gagal terhubung", out)


if __name__ == "__main__":
    unittest.main()
