#!/usr/bin/env python3
"""The one way out to a model for every arm: it holds the key, puts in the one model, and counts calls and tokens.

    broker.py PORT COUNTS            BENCH_RELAY_URL (…/v1), BENCH_MODEL, BENCH_MODEL_KEY_FILE
    broker.py PORT COUNTS --stand-in answers with made-up facts, to try an arm with no model at all

It listens on this machine alone, and takes the OpenAI chat form on any path that ends in /chat/completions. An arm needs
no key. COUNTS gets one JSON object a call: when, how long, the tokens, the state it ended in, never a word of it."""
import json, os, re, sys, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, COUNTS, STAND_IN = int(sys.argv[1]), sys.argv[2], "--stand-in" in sys.argv
MODEL = os.environ.get("BENCH_MODEL", "stand-in")
RELAY = os.environ.get("BENCH_RELAY_URL", "").rstrip("/")
KEY = "" if STAND_IN else open(os.environ["BENCH_MODEL_KEY_FILE"], encoding="utf-8").read().strip()
TRIES, LOCK = 3, threading.Lock()


def made_up_reply(asked):
    """Each line said in the last message as a fact of its own, in Hindsight's shape; an empty answer for any other ask."""
    last = asked["messages"][-1]["content"]
    last = last if isinstance(last, str) else " ".join(part.get("text", "") for part in last)
    shape = json.dumps(asked.get("response_format") or {}) + " ".join(str(m["content"]) for m in asked["messages"][:1])
    if '"facts"' not in shape:
        return "{}"
    said = re.findall(r"^\[[^\]]+\] ([\w-]+): (.+)$", last, re.M)
    return json.dumps({"facts": [{"what": f"{who} said: {words}", "when": "N/A", "where": "N/A", "who": who, "why": "N/A",
                                  "fact_type": "world", "fact_kind": "conversation", "entities": [{"text": who}]} for who, words in said]})


class Door(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def reply(self, status, body):
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.reply(200, json.dumps({"object": "list", "data": [{"id": MODEL, "object": "model"}]}).encode())

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if not self.path.endswith("/chat/completions"):
            return self.reply(404, b'{"error":{"message":"the broker takes chat completions alone"}}')
        begun, streamed = time.time(), asked.pop("stream", False)
        asked.pop("stream_options", None)
        asked["model"] = MODEL
        status, body = self.stand_in(asked) if STAND_IN else self.relay(asked)
        try:
            answer = json.loads(body)
        except ValueError:
            answer = {}
        used = answer.get("usage") or {}
        with LOCK, open(COUNTS, "a", encoding="utf-8") as rows:
            rows.write(json.dumps({"at": round(begun, 3), "s": round(time.time() - begun, 3), "status": status, "for": self.path.split("/")[1],
                                   "in": used.get("prompt_tokens"), "out": used.get("completion_tokens"),
                                   "ended": [choice.get("finish_reason") for choice in answer.get("choices", [])]}) + "\n")
        if streamed and status == 200:
            return self.as_a_stream(answer)
        self.reply(status, body)

    def stand_in(self, asked):
        words = made_up_reply(asked)
        size = sum(len(str(m["content"])) for m in asked["messages"]) // 4
        return 200, json.dumps({"id": "stand-in", "object": "chat.completion", "created": int(time.time()), "model": MODEL,
                                "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": words}}],
                                "usage": {"prompt_tokens": size, "completion_tokens": len(words) // 4, "total_tokens": size + len(words) // 4}}).encode()

    def relay(self, asked):
        for left in reversed(range(TRIES)):
            ask = urllib.request.Request(RELAY + "/chat/completions", json.dumps(asked).encode(),
                                         {"content-type": "application/json", "authorization": "Bearer " + KEY})
            try:
                with urllib.request.urlopen(ask, timeout=600) as answer:
                    return answer.status, answer.read()
            except urllib.error.HTTPError as error:
                status, body = error.code, error.read()
                if left == 0 or status not in (429, 500, 502, 503, 504):
                    return status, body
            except OSError as error:
                if left == 0:
                    return 502, json.dumps({"error": {"message": type(error).__name__}}).encode()
            time.sleep(2 ** (TRIES - left))

    def as_a_stream(self, answer):
        """The whole answer in one piece, for a client that asked for a stream."""
        choices = [{"index": c["index"], "delta": c["message"], "finish_reason": None} for c in answer["choices"]]
        ends = [{"index": c["index"], "delta": {}, "finish_reason": c.get("finish_reason")} for c in answer["choices"]]
        head = {key: answer.get(key) for key in ("id", "created", "model")} | {"object": "chat.completion.chunk"}
        rows = [{**head, "choices": choices}, {**head, "choices": ends}, {**head, "choices": [], "usage": answer.get("usage")}]
        body = "".join(f"data: {json.dumps(row)}\n\n" for row in rows).encode() + b"data: [DONE]\n\n"
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", PORT), Door).serve_forever()
