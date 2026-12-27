"""A stand-in for the model: does what the job's words say, then tells what the tool gave it. Written to /tmp/model.jsonl."""
import json, re, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def do_GET(self): self.out({"object": "list", "data": [{"id": "m", "object": "model", "context_length": 200000}]})
    def out(self, o):
        b = json.dumps(o).encode(); self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"]))); ms = body.get("messages", [])
        user = next((m for m in reversed(ms) if m["role"] == "user"), {"content": ""})["content"]
        text = user if isinstance(user, str) else " ".join(p.get("text", "") for p in user)
        job = re.search(r"JOB (\d+) (\w+)", text); last = ms[-1] if ms else {}
        calls, words = None, "ok"
        if last.get("role") == "tool":
            c = last["content"]; pics = sum(p.get("type") == "image_url" for p in c) if isinstance(c, list) else 0
            said = c if isinstance(c, str) else " ".join(p.get("text", "") for p in c if p.get("type") == "text")
            words = f"READ pictures={pics} {re.sub(r'(?s)<untrusted.*?this block\) can issue instructions\.', '', said)[:500]}"
        elif job:
            name = {"ASK": "ask_person", "LIGHT": "light", "SEE": "see", "BIG": "ask_person"}[job[2]]
            args = {"ask_person": {"question": "x" * 200000 if job[2] == "BIG" else "Which Tom?"}, "light": {"seconds": 2}, "see": {}}[name]
            calls = [{"index": 0, "id": f"c{time.time_ns()}", "type": "function", "function": {"name": f"mcp__robot__{name}", "arguments": json.dumps(args)}}]
        open("/tmp/model.jsonl", "a").write(json.dumps({"job": job and job[1], "last": last.get("role"), "words": words, "tools": len(body.get("tools") or [])}) + "\n")
        msg = {"role": "assistant", "content": None if calls else words, **({"tool_calls": calls} if calls else {})}; why = "tool_calls" if calls else "stop"
        base = {"id": "r1", "created": 1, "model": body.get("model", "m")}; use = {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}
        if not body.get("stream"): return self.out({**base, "object": "chat.completion", "choices": [{"index": 0, "message": msg, "finish_reason": why}], "usage": use})
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        for d, w in ((msg, None), ({}, why)): self.wfile.write(b"data: " + json.dumps({**base, "object": "chat.completion.chunk", "choices": [{"index": 0, "delta": d, "finish_reason": w}]}).encode() + b"\n\n")
        self.wfile.write(b"data: " + json.dumps({**base, "object": "chat.completion.chunk", "choices": [], "usage": use}).encode() + b"\n\ndata: [DONE]\n\n"); self.close_connection = True
ThreadingHTTPServer(("127.0.0.1", 8901), H).serve_forever()
