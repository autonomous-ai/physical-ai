#!/usr/bin/env python3
"""The lamp's own memory, `pai-memory` itself, asked through its own socket as the lamp's programs ask it.

    pai_memory.py FOLDER     PAI_MEMORY the program; its PAI_MEMORY_* settings are passed on as they are

Every line is kept as an exchange that one known person said ("who: words", as the store has no place for another speaker's
name), because the store finds by meaning for a known person only. ASK_LIMIT and ASK_BYTES are the most lines and bytes asked
for (50 and 16384: the most it gives). ASK_FUSED=0 asks by words alone."""
import json, os, socket, subprocess, sys, tempfile, time
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
PERSON = "p-0123456789abcdef"
LIMIT, BYTES = int(os.environ.get("ASK_LIMIT", "50")), int(os.environ.get("ASK_BYTES", "16384"))
FUSED = os.environ.get("ASK_FUSED", "1") == "1"
MEANING = os.environ.get("PAI_MEMORY_SEMANTIC") == "on"
PACE = float(os.environ.get("LINE_MS", "42")) / 1000 if MEANING else 0  # a line's vector takes so long: faster, and most are dropped from the queue of 64


class Memory:
    def __init__(self, folder):
        self.kept, self.ids = os.path.join(folder, "kept"), {}
        os.makedirs(self.kept, mode=0o700)
        door = os.path.join(tempfile.mkdtemp(prefix="pm-", dir="/tmp"), "s")  # a socket's path is short
        self.log = os.path.join(folder, "log")
        self.program = subprocess.Popen([os.environ["PAI_MEMORY"], "--dir", self.kept, "--socket", door, "--keep-days", "4000", "--utc-offset-minutes", "420",
                                         "--memory-days"], stderr=open(self.log, "w"), stdout=subprocess.DEVNULL)
        for _ in range(300):
            try:
                self.line = socket.socket(socket.AF_UNIX)
                self.line.connect(door)
                break
            except OSError:
                time.sleep(0.1)
        self.read = self.line.makefile("r", encoding="utf-8")

    def do(self, **asked):
        self.line.sendall(json.dumps(asked).encode() + b"\n")
        answer = json.loads(self.read.readline())
        if not answer.get("ok"):
            raise RuntimeError(f"pai-memory: {asked['op']}: {answer.get('error')}")
        return answer

    def settle(self):
        """Until every line has its vector: an ask by meaning queues some that lack one and says how many lack it. Vectors made are
        written with the next line kept, so a line of one point is kept and forgotten each time."""
        while MEANING:
            self.do(op="forget", person=PERSON, id=self.do(op="append", person=PERSON, at_unix_ms=1893456000000, heard=".")["id"])
            at = os.path.getsize(self.log)
            self.do(op="semantic", person=PERSON, query="ready", limit=1)
            with open(self.log, encoding="utf-8") as log:
                log.seek(at)
                said = log.read()
            if "semantic_missing=" not in said:
                return
            time.sleep(0.02 if " queued=0 " in said else 16 * PACE)

    def files(self, words):
        wanted, held = words.lower().encode(), 0
        for at, _, names in os.walk(self.kept) if words else ():
            for name in names:
                with open(os.path.join(at, name), "rb") as file:
                    held += wanted in file.read().lower()
        return held


def main(folder):
    memory, theirs, count = Memory(folder), {}, 0
    for asked in map(json.loads, sys.stdin):
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            for line in asked["lines"]:
                theirs[line["id"]] = memory.do(op="append", person=PERSON, at_unix_ms=line["at_ms"], heard=f"{line['who']}: {line['text']}")["id"]
                time.sleep(PACE)
            count += 1
        elif op == "settle":
            memory.settle()
        elif op == "ask":
            told = memory.do(op="search", person=PERSON, query=asked["text"], recall_v2=True, stem=True, fused=FUSED, limit=LIMIT, max_bytes=BYTES)["entries"]
            ours = {number: name for name, number in theirs.items()}
            rows = sorted((row["at_unix_ms"], row["id"], row["heard"]) for row in told if row.get("heard"))
            answer = {"found": "\n".join(f"[{datetime.fromtimestamp(at / 1000, ZONE):%Y-%m-%d %H:%M}] {words}" for at, _, words in rows),
                      "ids": [ours[number] for _, number, _ in rows if number in ours]}
        elif op == "forget":
            for name in filter(theirs.__contains__, asked["ids"]):
                memory.do(op="forget", person=PERSON, id=theirs.pop(name))
        elif op == "look":
            answer = {"places": 0, "files": memory.files(asked["words"]), "talks": count, "empty": 0}
        elif op == "about":
            answer = {"name": "pai-memory", "version": os.environ.get("PAI_MEMORY_COMMIT", "?"),
                      "settings": {"limit": LIMIT, "bytes": BYTES, "fused": FUSED, **{key: value for key, value in os.environ.items() if key.startswith("PAI_MEMORY_") and "SHA" not in key}}}
        else:
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer, ensure_ascii=False), flush=True)
    memory.program.terminate()


main(sys.argv[1])
