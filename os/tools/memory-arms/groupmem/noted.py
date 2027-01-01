#!/usr/bin/env python3
"""Stands where the model stands while "ours" searches on a Mac that may ask none: it answers from replies already given, and notes each question it has no reply for.

    noted.py PORT RECORDS OUT.jsonl [REPLIES.jsonl…]

RECORDS/DOMAIN/lines.jsonl as groupmem.py writes them; the domain is the path's first part. A question is noted by its id, the ids of the lines it was shown
and its checksum, so no words of the data are in the file: `looks.py` puts them together again from the public data. One without a reply is told: nothing more to search."""
import hashlib, json, os, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from looks import heads, rebuilt, told_lines

PORT, RECORDS, OUT = int(sys.argv[1]), sys.argv[2], sys.argv[3]
KNOWN = {row["sum"]: row["reply"] for path in sys.argv[4:] for row in map(json.loads, open(path, encoding="utf-8"))}
LOCK, IDS, ABOVE, NOTED = threading.Lock(), {}, {}, set()


class Door(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_POST(self):
        messages = json.loads(self.rfile.read(int(self.headers["content-length"])))["messages"]
        domain, name = self.path.split("/")[1], hashlib.sha256(json.dumps(messages, ensure_ascii=False).encode()).hexdigest()
        with LOCK:
            if name not in KNOWN and name not in NOTED:
                if domain not in IDS:
                    IDS[domain], ABOVE[domain] = {}, heads(RECORDS, domain)
                    for key, line in told_lines(RECORDS, domain).items():
                        IDS[domain].setdefault(line, key)
                before, shown = messages[1]["content"].split("\n\nLines found:\n", 1)
                shown, after = shown.rsplit("\n\n", 1)
                row = {"domain": domain, "sum": name, "question": next(key for key, words in ABOVE[domain].items() if words == before), "ids": [] if shown == "(none)" else [IDS[domain][line] for line in shown.split("\n")], "after": after}
                if rebuilt(row, {key: line for line, key in IDS[domain].items()}, ABOVE[domain]) != messages:
                    sys.exit(f"noted: {name} can't be put together again")
                NOTED.add(name)
                with open(OUT, "a", encoding="utf-8") as rows:
                    rows.write(json.dumps(row, ensure_ascii=False) + "\n")
        body = json.dumps({"choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": KNOWN.get(name, '{"search": []}')}}]}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", PORT), Door).serve_forever()
