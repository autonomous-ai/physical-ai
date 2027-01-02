#!/usr/bin/env python3
"""Arm 1: Hindsight 1.4.1 from its own image, as shipped. Each talk is one document; the settings are the image's own.

    hindsight.py FOLDER     BENCH_MODEL_URL is the broker's address as the container sees it; DOCKER_CONTEXT picks the machine

It tells each found fact as Hindsight's own answer has it: its words and its dates. Hindsight says which talk a fact came
from, not which line, so `ids` is empty. A forget takes the talk's document away and gives it again without the lines.

It runs in the Docker network `memory-arms`, which must let it reach the broker and nothing else: in the machine Docker runs
on, `iptables` on DOCKER-USER lets that network's answers and the broker's address and port through and refuses the rest.
The arm looks before it takes a line, and won't start if the outside answers."""
import json, os, subprocess, sys, time, urllib.error, urllib.parse, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

IMAGE = os.environ.get("HINDSIGHT_IMAGE", "ghcr.io/vectorize-io/hindsight:1.4.1")
PORT = int(os.environ.get("HINDSIGHT_PORT", "18888"))
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
BANK = f"http://127.0.0.1:{PORT}/v1/default/banks/lamp"
NETWORK = os.environ.get("HINDSIGHT_NETWORK", "memory-arms")
OUTSIDE = "import socket; socket.create_connection(('1.1.1.1', 443), 4)"
CONTEXT = "What was said to a desk robot (`lamp`) and what it answered. Each row: when, who said it, the words."


def call(method, path, body=None, timeout=900):
    ask = urllib.request.Request(BANK + path, None if body is None else json.dumps(body).encode(), {"content-type": "application/json"}, method=method)
    with urllib.request.urlopen(ask, timeout=timeout) as answer:
        return json.loads(answer.read() or b"{}")


def local(at_ms):
    return datetime.fromtimestamp(at_ms / 1000, ZONE)


class Hindsight:
    def __init__(self):
        self.name, self.talks, self.given_again = f"bench-hindsight-{os.getpid()}", {}, 0
        settings = {"HINDSIGHT_API_LLM_PROVIDER": "openai", "HINDSIGHT_API_LLM_BASE_URL": os.environ["BENCH_MODEL_URL"],
                    "HINDSIGHT_API_LLM_MODEL": os.environ.get("BENCH_MODEL", "stand-in"), "HINDSIGHT_API_LLM_API_KEY": "none",
                    "HINDSIGHT_API_LLM_TRACE_DETAIL": "metadata",
                    "HINDSIGHT_API_BANK_STATS_CACHE_TTL_SECONDS": "0",  # `settle` reads these counts; kept for 60 s, they made a forget look that slow
                    "HF_HUB_OFFLINE": "1", "TRANSFORMERS_OFFLINE": "1"}
        subprocess.run(["docker", "run", "-d", "--rm", "--name", self.name, "--network", NETWORK, "-p", f"127.0.0.1:{PORT}:8888",
                        *(f"--env={key}={value}" for key, value in settings.items()), IMAGE], check=True, stdout=subprocess.DEVNULL)
        if subprocess.run(["docker", "exec", self.name, "python3", "-c", OUTSIDE], stderr=subprocess.DEVNULL).returncode == 0:
            self.stop()
            raise SystemExit(f"hindsight: the network {NETWORK} lets it reach the outside; shut it first")
        until = time.time() + 300
        while True:
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{PORT}/health", timeout=5).read()
                break
            except (OSError, urllib.error.HTTPError):
                if time.time() > until:
                    raise
                time.sleep(1)
        call("PUT", "", {})

    def keep(self, name):
        lines = self.talks[name]
        if lines:
            rows = "\n".join(f"[{local(x['at_ms']):%Y-%m-%d %H:%M}] {x['who']}: {x['text']}" for x in lines)
            talk = {"items": [{"content": rows, "timestamp": local(lines[0]["at_ms"]).isoformat(), "context": CONTEXT, "document_id": name}]}
            for left in (2, 1, 0):  # a talk it fails on is given again, as Graphiti's is; the same document takes its own place
                try:
                    return call("POST", "/memories", talk)
                except urllib.error.HTTPError as error:
                    if not left or error.code < 500:
                        raise
                    self.given_again += 1

    def load(self, lines):
        name = "talk-" + lines[0]["id"]
        self.talks[name] = lines
        self.keep(name)

    def settle(self):
        while True:
            stats = call("GET", "/stats")
            if not stats.get("pending_operations") and not stats.get("pending_consolidation"):
                return
            time.sleep(1)

    def ask(self, asked):
        found = call("POST", "/memories/recall", {"query": asked["text"], "query_timestamp": local(asked["at_ms"]).isoformat()})
        told = ("text", "occurred_start", "occurred_end", "mentioned_at")
        return "\n".join(json.dumps({key: fact[key] for key in told if fact.get(key)}, ensure_ascii=False) for fact in found["results"])

    def forget(self, ids):
        for name, lines in self.talks.items():
            left = [line for line in lines if line["id"] not in ids]
            if len(left) < len(lines):
                self.talks[name] = left
                call("DELETE", f"/documents/{name}")
                self.keep(name)
        self.settle()

    def look(self, words):
        """Where the words still are, by its own lists of memories and of whole talks; and the talks it kept nothing of."""
        q = urllib.parse.quote(words)
        places = sum(call("GET", f"/{kind}?limit=1&q={q}")["total"] for kind in ("memories/list", "documents")) if words else 0
        talks, at = [], 0
        while page := call("GET", f"/documents?limit=500&offset={at}")["items"]:
            talks, at = talks + page, at + len(page)
        held = subprocess.run(["docker", "exec", self.name, "grep", "-rliaF", words, "/home/hindsight/.pg0"], capture_output=True, text=True).stdout if words else ""
        return {"places": places, "files": len(held.splitlines()), "talks": len(talks), "empty": sum(not talk["memory_unit_count"] for talk in talks),
                "given_again": self.given_again}

    def stop(self):
        subprocess.run(["docker", "stop", "-t", "5", self.name], stdout=subprocess.DEVNULL)


def main():
    arm = None
    try:
        for asked in map(json.loads, sys.stdin):
            arm = arm or Hindsight()
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "hindsight", "version": IMAGE, "settings": "the image's own; trace without words"}
            elif op == "load":
                arm.load(asked["lines"])
            elif op == "settle":
                arm.settle()
            elif op == "ask":
                answer = {"found": arm.ask(asked), "ids": []}
            elif op == "forget":
                arm.forget(set(asked["ids"]))
            elif op == "look":
                answer = arm.look(asked["words"])
            else:
                answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer), flush=True)
    finally:
        if arm:
            arm.stop()


main()
