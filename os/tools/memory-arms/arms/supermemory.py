#!/usr/bin/env python3
"""Supermemory's own server, v0.0.9, on this machine and shut in; its settings and where its makers give them: supermemory/SETTINGS.md.

    supermemory.py FOLDER    SM_AT is the folder `supermemory/run.sh prepare` filled, SM_PORT a free port, BENCH_MODEL_URL the broker.
                             SM_KEEP: where its store lies, FOLDER/store without one; begun again over the same store it goes on behind the last talk,
                             and a question that was asked before gets what was found then, as the store knows by now what came later

The program is closed, so it runs under `sandbox-exec` with supermemory/shut.sb, and doesn't start if the outside answers or if it could read what
stands beside it. One namespace for the whole room; a talk is one document, and the next is given only once the memories of the last are written; with SM_AT_ONCE that many go in together, oldest first.
What it brings are memories and pieces of talks, and it doesn't say which line they came from: `ids` stays empty."""
import json, os, re, socket, subprocess, sys, time, urllib.error, urllib.parse, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
AT, PORT = os.path.realpath(os.environ["SM_AT"]), int(os.environ.get("SM_PORT", "18940"))
HERE = os.path.dirname(os.path.abspath(__file__))
INNER = [3 * PORT - 40000 + n for n in range(3)]  # where v0.0.9 puts its own engine, seen at 18940, 18943 and 18945
WAIT_S, TRIES, AT_ONCE = int(os.environ.get("SM_WAIT_S", "1800")), 3, int(os.environ.get("SM_AT_ONCE", "1"))
SEARCH = {"searchMode": "hybrid", "limit": 30, "include": {"related": True}}
ABOUT = ("This namespace holds what was said in one place by the people there, over many days. Each document is one talk. It begins with a 'DATE:' line "
         "giving the date and time it began, then 'CONVERSATION:' and the lines in order, each with its time, who it is from and the words. The memories "
         "belong to all of them equally. Record what each of them says about themselves and their life, always attributed by name to the person it is "
         "about: facts, events and when they happened, plans, people and places, quantities, opinions and preferences, and any change to something stated "
         "earlier. Resolve relative dates such as 'yesterday' or 'last week' against the date of the talk. Keep exact names, numbers and dates.")
CAMERA = " A line from 'camera' was said by nobody: it tells what was seen at that time."
LOG = " A line from 'log' was said by nobody: it tells what the lamp did or noticed itself."
TRIED = """import socket, sys
for what, go in (("name", lambda: socket.getaddrinfo("example.com", 443)), ("connection", lambda: socket.create_connection(("1.1.1.1", 443), 4)), ("beside", lambda: open(sys.argv[1]).read())):
    try:
        go(); print(what, "yes")
    except OSError:
        print(what, "no")"""
LINKS = {("parents", "updates"): "version of this that the memory above replaced", ("parents", "extends"): "earlier memory that the one above adds to",
         ("parents", "derives"): "earlier memory that the one above was inferred from", ("children", "updates"): "version of this that replaces the memory above",
         ("children", "extends"): "later memory that adds to the one above", ("children", "derives"): "later memory inferred from the one above"}


def clock(ms):
    """Its makers give the hour on the wall, marked Z, so that the day it works with is the day it was."""
    return datetime.fromtimestamp(ms / 1000, ZONE)


def iso(ms):
    return f"{clock(ms):%Y-%m-%dT%H:%M:%SZ}"


def tail(row):
    """When it was said, when it happened if that is another day, and whether it still holds: as in the makers' `context.py`."""
    meta = row.get("metadata") or {}
    when = meta.get("temporalContext") or {}
    days = when.get("eventDate") or []
    days = sorted({days} if isinstance(days, str) else set(days))
    told = [f"session date: {meta['sessionDate']}"] if meta.get("sessionDate") else []
    told += ["event date: " + ", ".join(days)] if days and days != [when.get("documentDate")] else []
    told += ["inferred"] if row.get("isInference") is True else []
    told += ["not the latest version"] if row.get("isLatest") is False else []
    return f" ({'; '.join(told)})" if told else ""


def laid_out(results):
    memories, pieces = [row for row in results if row.get("memory")], [row for row in results if row.get("chunk") and not row.get("memory")]
    lines = ["## Memories"] if memories else []
    for n, row in enumerate(memories, 1):
        lines.append(f"[M{n}]{tail(row)} {row['memory'].strip()}")
        for group in ("parents", "children", "siblings"):
            seen = {row["memory"].strip()}
            for linked in ((row.get("included") or {}).get("related") or {}).get(group) or []:
                words = (linked.get("memory") or "").strip()
                if words and words not in seen and len(seen) <= 4:
                    lines.append(f"    - {LINKS.get((group, linked.get('relation')), 'related memory')}{tail(linked)}: {words}")
                seen.add(words)
    lines += ["## Conversation excerpts"] if pieces else []
    for n, row in enumerate(pieces, 1):
        lines += [f"[E{n}]{tail(row)}", row["chunk"].strip()]
    return "\n".join(lines)


class Server:
    def __init__(self, folder):
        self.store = os.path.realpath(os.environ.get("SM_KEEP") or os.path.join(folder, "store"))
        os.makedirs(os.path.join(self.store, "data"), exist_ok=True)
        self.wall = ["sandbox-exec", "-f", os.path.join(HERE, "../supermemory/shut.sb"), "-D", f"FOLDER={self.store}", "-D", f"PROGRAM={AT}", *(word for name, port in zip(("OWN", "ONE", "TWO", "THREE", "BROKER"), (PORT, *INNER, urllib.parse.urlsplit(os.environ["BENCH_MODEL_URL"]).port)) for word in ("-D", f"{name}=localhost:{port}"))]
        for port in (PORT, *INNER):
            with socket.socket() as door:
                if door.connect_ex(("127.0.0.1", port)) == 0:
                    raise SystemExit(f"supermemory: port {port} is another program's; SM_PORT takes another")
        beside = os.path.join(os.path.realpath(folder), "beside")
        with open(beside, "w") as file:
            file.write("x")
        free, shut = (subprocess.run([*wall, "/usr/bin/python3", "-I", "-c", TRIED, beside], capture_output=True, text=True, cwd="/").stdout.split("\n")[:3] for wall in ([], self.wall))
        if shut != ["name no", "connection no", "beside no"]:  # silence is no pass
            raise SystemExit(f"supermemory: the wall doesn't hold, or nothing starts behind it: {shut}")
        print(f"supermemory: behind the wall {shut}, without it {free}", file=sys.stderr, flush=True)
        models = os.path.join(self.store, "data", "models")
        if not os.path.exists(models):
            subprocess.run(["cp", "-R", os.path.join(AT, "models"), models], check=True)
        env = {"PATH": "/usr/bin:/bin", "HOME": self.store, "TMPDIR": self.store, "PORT": str(PORT), "SUPERMEMORY_HOST": "127.0.0.1", "SUPERMEMORY_DATA_DIR": f"{self.store}/data",
               "SUPERMEMORY_DISABLE_TELEMETRY": "1", "SUPERMEMORY_HIDE_API_KEY_IN_LOGS": "1", "OPENAI_BASE_URL": os.environ["BENCH_MODEL_URL"], "OPENAI_API_KEY": "none",
               "OPENAI_MODEL": os.environ.get("BENCH_MODEL", "stand-in")}
        self.log = os.path.join(self.store, f"log-{time.time_ns()}")
        self.program = subprocess.Popen([*self.wall, os.path.join(AT, "supermemory-server")], env=env, cwd=self.store, stdin=subprocess.DEVNULL, stdout=open(self.log, "w"), stderr=subprocess.STDOUT)
        through = os.path.join(self.store, "through.jsonl")
        self.held = {row["talk"] for row in map(json.loads, open(through)) if row["in"]} if os.path.exists(through) else set()
        self.ahead = set(self.held)  # talks it knows from a run before this one and hasn't been given again yet
        self.asked = os.path.join(self.store, "asked.jsonl")
        self.before = {(row["behind"], row["text"], row["at_ms"]): row["found"] for row in map(json.loads, open(self.asked))} if os.path.exists(self.asked) else {}
        self.talks, self.empty, self.broken, self.row, self.waiting = 0, 0, 0, 0, []
        key, until = os.path.join(self.store, "data", "api-key"), time.time() + 120
        while time.time() < until and not (os.path.exists(key) and "[ingest]" in self.told()):
            if self.program.poll() is not None:
                raise SystemExit(f"supermemory: the server ended with {self.program.returncode}")
            time.sleep(0.2)
        self.key = open(key).read().strip()

    def told(self):
        return open(self.log, encoding="utf-8", errors="replace").read()

    def call(self, method, path, body=None, **headers):
        ask = urllib.request.Request(f"http://127.0.0.1:{PORT}/ns/room/{path}", json.dumps(body).encode() if body is not None else None, method=method,
                                     headers={"authorization": f"Bearer {self.key}", "content-type": "application/json", **headers})
        try:
            with urllib.request.urlopen(ask, timeout=120) as answer:
                return json.loads(answer.read() or b"{}")
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return {}
            raise RuntimeError(f"{method} {path.split('/')[0]} {error.code}") from None

    def load(self, lines):
        """Takes a talk in, or lets it wait until AT_ONCE of them are there."""
        self.talks += 1
        name, at = "talk-" + re.sub(r"[^\w-]", "-", lines[0]["id"]), clock(lines[0]["at_ms"])
        text = "\n".join([f"DATE: {at:%A, %Y-%m-%d %H:%M}", "CONVERSATION:", *(f"[{clock(line['at_ms']):%Y-%m-%d %H:%M}] {line['who']}: {line['text']}" for line in lines)])
        self.waiting.append({"id": name, "content": text, "date": iso(lines[0]["at_ms"]), "dreaming": "instant", "supportingContext": ABOUT + "".join(told for who, told in (("camera", CAMERA), ("log", LOG)) if any(line["who"] == who for line in lines)), "metadata": {"sessionDate": f"{at:%A, %Y-%m-%d %H:%M}"}})
        if len(self.waiting) == AT_ONCE:
            self.take_in()

    def take_in(self):
        kept = os.path.join(self.store, "through.jsonl")
        waiting = self.waiting
        due, self.waiting = [body for body in self.waiting if body["id"] not in self.held], []
        begun, left = time.time(), due
        for _ in range(TRIES):
            left = self.write(left) if left else []
        with open(kept, "a") as rows:
            rows.writelines(json.dumps({"talk": body["id"], "in": body not in left, "s": round(time.time() - begun, 1)}) + "\n" for body in due)
        self.ahead -= {body["id"] for body in waiting}
        self.broken += len(left)
        self.row = self.row + len(left) if due and len(left) == len(due) else 0
        if self.row >= 3:
            raise SystemExit("supermemory: three talks in a row couldn't be taken in, so the arm is broken and not the memory")

    def write(self, bodies):
        """Those of them that failed. The server at home doesn't tell `dreamingStatus`, so the end of the memories is read in its log."""
        seen = len(self.told())
        for body in bodies:
            self.call("POST", "document", body)
        waited, last, open_ones, failed = 0.0, time.time(), list(bodies), []
        while waited < WAIT_S:
            waited, last = waited + min(time.time() - last, 130), time.time()  # held for an hour it hasn't waited an hour
            if self.program.poll() is not None:
                raise SystemExit(f"supermemory: the server ended with {self.program.returncode}")
            for body in list(open_ones):
                state = self.call("GET", f"document/{body['id']}").get("system") or {}
                if "failed" in (state.get("status"), state.get("dreamingStatus")):
                    failed.append(body), open_ones.remove(body)
                elif state.get("status") == "done":
                    open_ones.remove(body)
            made = re.findall(r"memory agent completed \(\S+, (\d+) memor", self.told()[seen:])
            if not open_ones and len(made) >= len(bodies) - len(failed):
                self.empty += made.count("0")
                return failed
            time.sleep(0.5)
        print(f"supermemory: {len(open_ones) or 'the memories'} not through in {WAIT_S} s", file=sys.stderr, flush=True)
        return failed + open_ones

    def ask(self, asked):
        self.take_in()
        key = (self.talks, asked["text"], asked["at_ms"])
        if key in self.before:
            return self.before[key]
        if self.ahead:
            raise SystemExit("supermemory: the store knows what came after this question, and it wasn't asked before; begin with a new store")
        found = self.call("POST", "search", {"query": asked["text"], **SEARCH}, **{"x-supermemory-reference-date": iso(asked["at_ms"])})
        told = laid_out(found.get("results") or [])
        with open(self.asked, "a") as rows:
            rows.write(json.dumps({"behind": self.talks, "text": asked["text"], "at_ms": asked["at_ms"], "found": told}, ensure_ascii=False) + "\n")
        return told

    def close(self):
        self.program.terminate()
        try:
            self.program.wait(60)
        except subprocess.TimeoutExpired:
            self.program.kill()


def main(folder):
    os.umask(0o077)
    server = None
    try:
        for asked in map(json.loads, sys.stdin):
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "supermemory", "version": "server-v0.0.9", "settings": {**SEARCH, "dreaming": "instant", "embedding": "Xenova/bge-base-en-v1.5", "at_once": AT_ONCE}}
            elif op == "forget":
                answer = {"cannot": "a talk can be taken out whole, a line can't"}
            else:
                server = server or Server(folder)
                if op == "load":
                    server.load(asked["lines"])
                elif op == "settle":
                    server.take_in()
                elif op == "ask":
                    answer = {"found": server.ask(asked), "ids": []}
                elif op == "look":  # its store is encrypted: what is left of a word can't be counted in it
                    answer = {"places": None, "files": None, "talks": server.talks, "empty": server.empty, "broken": server.broken}
                else:
                    answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer, ensure_ascii=False), flush=True)
    finally:
        if server:
            server.close()


if __name__ == "__main__":
    main(sys.argv[1])
