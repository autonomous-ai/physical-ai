#!/usr/bin/env python3
"""A model for trying the arm with none: `stand_in.py PORT COUNTS`. It makes each line of a talk a memory through the server's own tool, then says so."""
import json, re, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Door(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
        words, say = str(asked["messages"][1]["content"]), {"role": "assistant", "content": "done"}
        if not any(m["role"] == "tool" for m in asked["messages"]):
            lines = re.findall(r"\[\d{4}-\d\d-\d\d \d\d:\d\d\] ([^:\[]+: .+?)(?= \[\d{4}-|\n|$)", words.split("All chunks:")[-1])
            say = {"role": "assistant", "content": None, "tool_calls": [{"id": f"c{n}", "type": "function", "function": {"name": "CreateMemory", "arguments": json.dumps({"memory": line})}} for n, line in enumerate(lines)]}
        body = json.dumps({"id": "x", "object": "chat.completion", "created": int(time.time()), "model": "stand-in", "usage": {"prompt_tokens": len(words) // 4, "completion_tokens": 9, "total_tokens": len(words) // 4 + 9},
                           "choices": [{"index": 0, "message": say, "finish_reason": "tool_calls" if say.get("tool_calls") else "stop"}]}).encode()
        with open(sys.argv[2], "a") as rows:
            rows.write(json.dumps({"memories": len(say.get("tool_calls") or []), "told_the_kind_of_talk": "one place by the people there" in words}) + "\n")
        self.send_response(200), self.send_header("content-type", "application/json"), self.send_header("content-length", str(len(body))), self.end_headers(), self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Door).serve_forever()
