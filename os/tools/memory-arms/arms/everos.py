#!/usr/bin/env python3
"""Arm 2: EverOS 1.8.0 as shipped, `hybrid` search, one session a talk. Its Markdown and indexes are in FOLDER alone.

    everos.py FOLDER     EVEROS is its program; BENCH_MODEL_URL the broker; EMBED_URL and EMBED_MODEL serve its own embedding model

It needs an embedding server for the model it recommends, Qwen3-Embedding-4B (here Ollama's `qwen3-embedding:4b`). It is run
under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if the outside answers.
A memory is one person's: a question is asked of the memory of who asks it. EverOS says which talk a memory came from, not
which line, so `ids` is empty. A forget deletes the talk's session and gives the talk again without the lines."""
import contextlib, json, os, sqlite3, subprocess, sys, time, urllib.error, urllib.request

PORT = int(os.environ.get("EVEROS_PORT", "18790"))
HOST, HERE = f"http://127.0.0.1:{PORT}", {"app_id": "default", "project_id": "lamp"}
TOP = int(os.environ.get("EVEROS_TOP", "20"))
OUTSIDE = "import socket; socket.create_connection(('1.1.1.1', 443), 4)"


def call(method, path, body=None):
    ask = urllib.request.Request(HOST + path, None if body is None else json.dumps(body).encode(), {"content-type": "application/json"}, method=method)
    with urllib.request.urlopen(ask, timeout=900) as answer:
        return json.loads(answer.read() or b"{}")


class EverOS:
    def __init__(self, folder):
        shut = ["sandbox-exec", "-f", os.environ["SANDBOX"]]
        if subprocess.run([*shut, sys.executable, "-c", OUTSIDE], stderr=subprocess.DEVNULL).returncode == 0:
            raise SystemExit("everos: the sandbox lets it reach the outside")
        model = {"LLM": (os.environ["BENCH_MODEL_URL"], os.environ.get("BENCH_MODEL", "stand-in")),
                 "EMBEDDING": (os.environ["EMBED_URL"], os.environ["EMBED_MODEL"])}
        settings = {f"EVEROS_{name}__{key}": value for name, (url, which) in model.items()
                    for key, value in (("BASE_URL", url), ("MODEL", which), ("API_KEY", "none"))}
        settings |= {"EVEROS_EMBEDDING__DIMENSIONS": "1024", "EVEROS_API__PORT": str(PORT), "HOME": folder,
                     "EVEROS_MEMORY__TIMEZONE": os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh")}
        env = {"PATH": os.environ["PATH"], **settings}
        root, program = os.path.join(folder, "everos"), os.environ["EVEROS"]
        subprocess.run([*shut, program, "init", "--root", root], env=env, check=True, stdout=subprocess.DEVNULL)
        self.root = root
        self.queues = os.path.join(root, ".index", "sqlite")
        self.log = open(os.path.join(folder, "everos.log"), "w")
        self.program = subprocess.Popen([*shut, program, "server", "start", "--root", root, "--port", str(PORT)], env=env, stdout=self.log, stderr=self.log)
        self.talks, until = {}, time.time() + 120
        while True:
            try:
                call("GET", "/health")
                return
            except OSError:
                if time.time() > until or self.program.poll() is not None:
                    raise
                time.sleep(0.5)

    def keep(self, name):
        messages = [{"sender_id": x["who"], "sender_name": x["who"], "role": "assistant" if x["who"] == "lamp" else "user",
                     "timestamp": x["at_ms"], "content": x["text"]} for x in self.talks[name]]
        if messages:
            call("POST", "/api/v2/memory/add", {**HERE, "session_id": name, "messages": messages})
            call("POST", "/api/v2/memory/flush", {**HERE, "session_id": name})

    def load(self, lines):
        name = "talk-" + lines[0]["id"]
        self.talks[name] = lines
        self.keep(name)

    def waiting(self):
        """How much it still has to write or index, from its own two queues, as its benchmark reads them."""
        left = 0
        for name, count in (("system.db", "SELECT count(*) FROM md_change_state WHERE status IN ('pending', 'processing')"),
                            ("ome.db", "SELECT count(*) FROM run_record WHERE status = 'running'")):
            path = os.path.join(self.queues, name)
            if os.path.exists(path):
                with contextlib.closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=30)) as db:
                    left += db.execute(count).fetchone()[0]
        return left

    def settle(self):
        """Empty on two looks in a row, three seconds apart, as its own benchmark waits."""
        quiet = 0
        while quiet < 2:
            time.sleep(3)
            quiet = 0 if self.waiting() else quiet + 1

    def ask(self, asked):
        found = call("POST", "/api/v2/memory/search", {**HERE, "user_id": asked["who"], "query": asked["text"], "method": "hybrid", "top_k": TOP})
        told = []
        for episode in found["data"]["episodes"]:
            facts = "".join(f"\n  fact: {fact['content']}" for fact in episode["atomic_facts"])
            told.append(f"[{episode['timestamp']}] {episode['subject']}: {episode['episode']}{facts}")
        return "\n".join(told)

    def forget(self, ids):
        for name, lines in self.talks.items():
            left = [line for line in lines if line["id"] not in ids]
            if len(left) < len(lines):
                self.talks[name] = left
                call("POST", "/api/v2/memory/delete", {**HERE, "session_id": name})
                self.keep(name)
        self.settle()

    def look(self, words):
        """`places`: its own memories, the Markdown; `files`: all of its folder, its log of what came in too. And the talks with no episode."""
        kept, wanted = [], words.lower().encode()
        for folder, _, names in os.walk(self.root):
            for name in names:
                with open(os.path.join(folder, name), "rb") as file:
                    kept.append((name, file.read()))
        episodes = b"".join(body for name, body in kept if name.startswith("episode"))
        held = [name for name, body in kept if words and wanted in body.lower()]
        return {"places": sum(name.endswith(".md") for name in held), "files": len(held), "talks": len(self.talks),
                "empty": sum(name.encode() not in episodes for name, lines in self.talks.items() if lines)}

    def stop(self):
        self.program.terminate()
        self.program.wait(60)


def main(folder):
    arm = None
    try:
        for asked in map(json.loads, sys.stdin):
            arm = arm or EverOS(os.path.abspath(folder))
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "everos", "version": "1.8.0", "settings": {"method": "hybrid", "top_k": TOP, "embedding": os.environ["EMBED_MODEL"], "dim": 1024}}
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


main(sys.argv[1])
