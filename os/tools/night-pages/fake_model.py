#!/usr/bin/env python3
"""Stands in for the model on 127.0.0.1:PORT, to try the whole way with none: a day's first statements become facts, word for word."""
import json, re, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Door(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
        day = json.loads(re.search(r"<data>\n(.*)\n</data>", asked["messages"][-1]["content"], re.S)[1])
        said = [r for r in day.get("records", []) if r.get("heard", "").startswith(("I ", "My ", "We "))][:5]
        facts = [{"kind": "other", "claim": r["heard"], "cites": [r["id"]], "strength": "said"} for r in said]
        told = {"facts": facts}
        if day.get("items"):
            told = {"chapter": {"text": " ".join(item["text"] for item in day["items"][:3]), "cites": [item["id"] for item in day["items"][:3]]}}
        rows = [{"choices": [{"index": 0, "delta": {"content": json.dumps(told)}, "finish_reason": None}]},
                {"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}]
        body = "".join(f"data: {json.dumps(row)}\n\n" for row in rows).encode() + b"data: [DONE]\n\n"
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Door).serve_forever()
