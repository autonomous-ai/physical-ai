#!/usr/bin/env python3
"""The lamp's own memory as the lamp uses it from contract 0.239: `pai-memory`, kept and asked as `pai-mind` does.

    pai_memory_room.py FOLDER     PAI_MEMORY the program; its PAI_MEMORY_* settings are passed on as they are

A person's line and the lamp's answer are one exchange of the room's, with `speaker`, memory's id of who said it
(`mind/src/lib.rs`, `journal`). An ask is `pai-mind`'s (`bus_door.rs`, `recall_ask`), and its answer is worded as the talk's
model gets it (`recalled_lines`, `said_day`): never a name, only "from the person here now" or "from somebody else"."""
import hashlib, json, os, socket, sqlite3, subprocess, sys, tempfile, time
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
LIMIT, BYTES = int(os.environ.get("ASK_LIMIT", "200")), int(os.environ.get("ASK_BYTES", "32768"))
FUSED, MEANING = os.environ.get("ASK_FUSED", "1") == "1", os.environ.get("PAI_MEMORY_SEMANTIC") == "on"
PACE = float(os.environ.get("LINE_MS", "42")) / 1000 if MEANING else 0  # a vector takes about so long; faster, and lines are dropped from its queue of 64


def person(name):
    return "p-" + hashlib.sha256(name.encode()).hexdigest()[:16]


def said_day(now_ms, at_ms):
    today = datetime.fromtimestamp(now_ms / 1000, ZONE).date()
    day = min(datetime.fromtimestamp(at_ms / 1000, ZONE).date(), today)

    def named(one):
        return f"{one:%A} {one.day} {one:%B}" + ("" if one.year == today.year else f" {one.year}")
    after = f"; the day after was {named(day + timedelta(1))}" if day < today else ""
    return f"{named(day)} (the day before was {named(day - timedelta(1))}{after})"


def worded(entry, now_ms):
    whose = {"this": ", from the person here now", "other": ", from somebody else"}.get(entry.get("speaker"), "")
    heard, said = entry.get("heard"), entry.get("said")
    sides = f"they said: {heard} (you answered then: {said})" if heard and said else f"they said: {heard}" if heard else f"you said: {said}"
    return f"earlier{whose}, on {said_day(now_ms, entry['at_unix_ms'])}, {sides}"


class Memory:
    def __init__(self, folder):
        self.kept = os.path.join(folder, "kept")
        os.makedirs(self.kept, mode=0o700)
        door = os.path.join(tempfile.mkdtemp(prefix="pm-", dir="/tmp"), "s")  # a socket's path is short
        self.program = subprocess.Popen([os.environ["PAI_MEMORY"], "--dir", self.kept, "--socket", door, "--keep-days", "4000", "--utc-offset-minutes", "420",
                                         "--memory-days"], stderr=open(os.path.join(folder, "log"), "w"), stdout=subprocess.DEVNULL)
        self.door = door
        self.connect()

    def connect(self):
        for _ in range(900):
            try:
                self.line = socket.socket(socket.AF_UNIX)
                self.line.connect(self.door)
                break
            except OSError:
                time.sleep(0.1)
        self.read = self.line.makefile("r", encoding="utf-8")

    def do(self, **asked):
        for left in (1, 0):
            try:
                self.line.sendall(json.dumps(asked).encode() + b"\n")
                answer = json.loads(self.read.readline())
                break
            except (OSError, ValueError):  # the store lets go of a line that is quiet for minutes
                if not left or asked["op"] == "append":
                    raise
                self.connect()
        if not answer.get("ok"):
            raise RuntimeError(f"pai-memory: {asked['op']}: {answer.get('error')}")
        return answer

    def missing(self):
        store = sqlite3.connect(f"file:{self.kept}/memory-days.sqlite3?mode=ro", uri=True, timeout=5)
        try:
            return store.execute("SELECT count(*) FROM entries e WHERE e.heard!='' AND NOT EXISTS (SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid)").fetchone()[0]
        finally:
            store.close()

    def settle(self):
        """Until every line is findable by meaning. On the lamp a line gets its vector as it is kept, and what is left over while
        nobody asks, on a tick that needs the bus; here an ask, which makes up for 16, stands in for that tick."""
        while MEANING and (left := self.missing()):
            # vectors made are written with the next line kept: one of a point, forgotten at once
            self.do(op="forget", person="everyone", id=self.do(op="append", at_unix_ms=1893456000000, heard=".", said="")["id"])
            print("lines without a vector:", left, file=sys.stderr, flush=True)
            for _ in range(min(left // 16 + 1, 50)):
                self.do(op="recall", person=person("nobody"), query="ready", with_room=True, fused=True, limit=1, recall_v2=True)
                time.sleep(16 * PACE)


def main(folder):
    memory, open_line, count = Memory(folder), None, 0

    def keep(line, said):
        memory.do(op="append", at_unix_ms=line["at_ms"], heard=line["text"], said=said, speaker=person(line["who"]))
        time.sleep(PACE)
    for asked in map(json.loads, sys.stdin):
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            for line in asked["lines"]:
                if line["who"] == "lamp" and open_line:
                    keep(open_line, line["text"])
                    open_line = None
                    continue
                if open_line:
                    keep(open_line, "")
                open_line = line if line["who"] != "lamp" else None
                if line["who"] == "lamp":
                    memory.do(op="append", at_unix_ms=line["at_ms"], heard="", said=line["text"])
            count += 1
        elif op == "settle":
            if open_line:
                keep(open_line, "")
                open_line = None
            memory.settle()
        elif op == "ask":
            days = {key: asked[key] for key in ("day_from", "day_to") if asked.get(key)}
            if asked["text"]:
                days["query"] = asked["text"]
            try:
                told = memory.do(op="recall", person=person(asked["who"]), **days, with_room=True, fused=FUSED, limit=asked.get("limit", LIMIT), max_bytes=BYTES,
                                 recall_v2=True, stem=True, told_first=True)["entries"]
            except RuntimeError as error:  # a day it can't read: told to who asks
                print(json.dumps({"cannot": str(error)}), flush=True)
                continue
            answer = {"found": "\n".join(worded(entry, asked["at_ms"]) for entry in told), "ids": [entry["id"] for entry in told]}
            if os.environ.get("ASK_ENTRIES"):
                answer["entries"] = told
            if os.environ.get("ASK_TODAY"):  # `pai-mind`'s `with_today`: everything of today beside it, each once
                day, begun = f"{datetime.fromtimestamp(asked['at_ms'] / 1000, ZONE):%Y-%m-%d}", time.time()
                today = memory.do(op="recall", person=person(asked["who"]), with_room=True, fused=True, limit=LIMIT, max_bytes=BYTES, recall_v2=True, stem=True,
                                  told_first=True, day_from=day, day_to=day)
                answer |= {"entries": told, "today": today["entries"], "today_more": today.get("more"), "today_ms": (time.time() - begun) * 1000}
        elif op == "forget":  # as the talk's `forget`: by the words of the thing
            answer = {"removed": memory.do(op="forget_about", about=[asked["words"]])}
        elif op == "about":
            answer = {"name": "pai-memory, as the lamp asks it", "version": os.environ.get("PAI_MEMORY_COMMIT", "?"),
                      "settings": {"limit": LIMIT, "bytes": BYTES, "fused": FUSED, "semantic": MEANING}}
        else:
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer, ensure_ascii=False), flush=True)
    memory.program.terminate()


main(sys.argv[1])
