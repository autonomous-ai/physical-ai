#!/usr/bin/env python3
"""Arm 2: EverOS 1.8.0 as shipped, `hybrid` search, one session a talk. Its Markdown and indexes are in FOLDER alone.

    everos.py FOLDER     EVEROS is its program; BENCH_MODEL_URL the broker; EMBED_URL and EMBED_MODEL serve its own embedding model

It needs an embedding server for the model it recommends, Qwen3-Embedding-4B (here Ollama's `qwen3-embedding:4b`). It is run
under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if the outside answers.
A memory is one person's: a question is asked of the memory of who asks it. Where many talk and anybody may ask about anybody,
three names set what its makers do in their own run over groups (benchmarks/ of their repository at v1.8.0):
  EVEROS_OWNER=NAME            every line under that one owner, who said it as its name, and that owner is asked (adapters/evermembench.py, owner_of)
  EVEROS_SESSION=group         one session is a group's day, in pieces of 50 lines (run.py, run_add_phase). `who` is then groupmem.py's
                               "author / role / group / …"; a session is closed once its group has a later day, or before a question
  EVEROS_METHOD=llm_multiround its way of searching there (configs/evermembench.toml); `hybrid`, its default, asks no model
EverOS says which talk a memory came from, not which line, so `ids` is empty. A forget deletes the talk's session and gives the
talk again without the lines. What it couldn't take in after five tries is told on the error output."""
import contextlib, json, os, sqlite3, subprocess, sys, time, urllib.error, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

PORT = int(os.environ.get("EVEROS_PORT", "18790"))
HOST, HERE = f"http://127.0.0.1:{PORT}", {"app_id": "default", "project_id": "lamp"}
TOP = int(os.environ.get("EVEROS_TOP", "20"))
METHOD, OWNER = os.environ.get("EVEROS_METHOD", "hybrid"), os.environ.get("EVEROS_OWNER", "")
BY_GROUP, ZONE, BATCH, TRIES = os.environ.get("EVEROS_SESSION") == "group", os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"), 50, 5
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
                     "EVEROS_MEMORY__TIMEZONE": ZONE}
        if METHOD == "llm_multiround":  # what its makers' run over groups gives the server; the decider is the one model of this bench
            settings |= {"EVEROS_LLMMR_DECIDER_FULL_TEXT": "1", "EVEROS_LLM__DECIDER__TIMEOUT_SECONDS": "600"}
        given = {name: value for name, value in os.environ.items() if name.startswith("EVEROS_") and "__" in name}  # its own settings, by its own names
        env = {"PATH": os.environ["PATH"], **settings, **given}
        root, program = os.path.join(folder, "everos"), os.environ["EVEROS"]
        subprocess.run([*shut, program, "init", "--root", root], env=env, check=True, stdout=subprocess.DEVNULL)
        self.root = root
        self.queues = os.path.join(root, ".index", "sqlite")
        self.log = open(os.path.join(folder, "everos.log"), "w")
        self.program = subprocess.Popen([*shut, program, "server", "start", "--root", root, "--port", str(PORT)], env=env, stdout=self.log, stderr=self.log)
        self.talks, self.open, self.lost, until = {}, {}, 0, time.time() + 120
        while True:
            try:
                call("GET", "/health")
                return
            except OSError:
                if time.time() > until or self.program.poll() is not None:
                    raise
                time.sleep(0.5)

    def keep(self, name):
        messages = [{"sender_id": OWNER or x["who"], "sender_name": x["who"], "role": "assistant" if x["who"] == "lamp" else "user",
                     "timestamp": x["at_ms"], "content": x["text"]} for x in self.talks[name]]
        for at in range(0, len(messages), BATCH):
            self.send("/api/v2/memory/add", {**HERE, "session_id": name, "messages": messages[at:at + BATCH]})
        if messages:
            self.send("/api/v2/memory/flush", {**HERE, "session_id": name})

    def send(self, path, body):
        """Again after a failure of the server's or the model's, and after the last try on without it, as its makers do; what is lost is told."""
        for tried in range(TRIES):
            try:
                return call("POST", path, body)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    raise
            except OSError:
                if self.program.poll() is not None:
                    raise
            time.sleep(2 ** tried)
        self.lost += 1
        print(f"everos: {self.lost} request(s) lost after {TRIES} tries each", file=sys.stderr, flush=True)

    def load(self, lines):
        if not BY_GROUP:
            name = "talk-" + lines[0]["id"]
            self.talks[name] = lines
            return self.keep(name)
        for line in lines:
            group, day = line["who"].split(" / ")[2], datetime.fromtimestamp(line["at_ms"] / 1000, ZoneInfo(ZONE)).date().isoformat()
            if self.open.setdefault(group, day) != day:
                self.keep(f"{group}_{self.open[group]}")
                self.open[group] = day
            self.talks.setdefault(f"{group}_{day}", []).append(line)

    def waiting(self):
        """How much it still has to write or index: its own two queues, a failed step it will try again (a retry is a new row, and
        may come half an hour later), and each of its notes the index doesn't hold as it stands on the disk. That last one is
        needed: where no file event arrives it finds new notes by a walk every 30 s, and till then both queues are empty."""
        left, seen = 0, {}
        for name, count in (("system.db", "SELECT count(*) FROM md_change_state WHERE status IN ('pending', 'processing')"),
                            ("ome.db", "SELECT count(*) FROM run_record WHERE status = 'running'"),
                            ("ome.db", "SELECT count(*) FROM (SELECT event_id, strategy_name FROM run_record GROUP BY 1, 2 HAVING "
                                       "sum(status IN ('success', 'running')) = 0 AND max(attempt) < max(max_retries_snapshot))")):
            path = os.path.join(self.queues, name)
            if os.path.exists(path):
                with contextlib.closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=30)) as db:
                    left += db.execute(count).fetchone()[0]
                    if name == "system.db":
                        seen = dict(db.execute("SELECT md_path, mtime FROM md_change_state"))
        for folder, _, names in os.walk(self.root):
            for name in names:
                path = os.path.join(folder, name)
                if name.endswith(".md") and os.path.getmtime(path) > seen.get(os.path.relpath(path, self.root), 0) + 0.001:
                    left += 1
        return left

    def settle(self):
        """Empty on two looks in a row, three seconds apart, as its own benchmark waits."""
        while self.open:
            self.keep("_".join(self.open.popitem()))
        quiet = 0
        while quiet < 2:
            time.sleep(3)
            quiet = 0 if self.waiting() else quiet + 1

    def ask(self, asked):
        found = call("POST", "/api/v2/memory/search", {**HERE, "user_id": OWNER or asked["who"], "query": asked["text"], "method": METHOD, "top_k": TOP})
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
                answer = {"name": "everos", "version": "1.8.0", "settings": {"method": METHOD, "one_owner": bool(OWNER), "session": "a group's day" if BY_GROUP else "a talk", "top_k": TOP, "embedding": os.environ["EMBED_MODEL"], "dim": 1024}}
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
