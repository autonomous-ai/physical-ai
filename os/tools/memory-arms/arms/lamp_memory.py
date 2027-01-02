#!/usr/bin/env python3
"""The lamp's own memory, S+B's `pai-memory` itself, unchanged: what a bench record gives every other arm, this one is given too. It asks no model.

    lamp_memory.py FOLDER     LAMP_MEMORY is the folder of `os/tools/memory-exam` with what `mem.py` starts beside it: `bin`, `semantic`, `clock.dylib`

- Each line is one entry, as the lamp keeps a line somebody said to it: `who: words`. The program has no field for a name it can't tie to a face, so it stands in
  the words. A line of the lamp's own goes with the line before it, as its answer.
- The program's clock stands at each line's own time, and at the question's time when it is asked. `--keep-days 30`, as on the lamp:
  that is for what a guest said and nobody else (`days.rs`, `maintain`). These records have no guest, so no line goes by its age.
- `found` is what the talk would be told: the last days as they stand before every line, then what it looks back for by the question's words, with the whole
  ask, words and meaning. Worded by `pai-mind`'s own functions (`exam_caller`).
- It makes each line's meaning by itself, behind the lines: `settle` waits until every line has one, seen in its own file, which is only read.
- A forget isn't tried: "cannot"."""
import collections, contextlib, glob, json, os, shutil, sqlite3, sys, tempfile, time

sys.path.insert(0, os.environ["LAMP_MEMORY"])
import mem

STUCK_S = float(os.environ.get("LAMP_STUCK_S", "180"))  # no line more in so long: it is asked as it is, and the count is told
MEMORY, RUN, IDS, LOST, WAITING = None, None, {}, collections.Counter(), None


def keep(line, said=""):
    MEMORY.at(line["at_ms"])
    got = MEMORY.remember({"op": "append", "at_unix_ms": line["at_ms"], "heard": f"{line['who']}: {line['text']}", "said": said})
    if got.get("failed") or got.get("ok", got.get("taken")) is False or "id" not in got:
        LOST[str(got.get("failed") or got.get("error") or got.get("why") or "no id")[:60]] += 1
    else:
        IDS[got["id"]] = line["id"]


def load(lines):
    global MEMORY, RUN, WAITING
    if MEMORY is None:
        RUN = tempfile.mkdtemp(prefix="lm", dir="/private/tmp")  # its sockets need a short path
        MEMORY = mem.Memory(os.path.join(sys.argv[1], "memory"), RUN, lines[0]["at_ms"] - 1000)
    for line in lines:
        if line["who"] == "lamp" and WAITING:
            keep(WAITING, line["text"])
            WAITING = None
            continue
        if WAITING:
            keep(WAITING)
        WAITING = line
    if WAITING:  # a talk's last line is never answered by the next talk's first
        keep(WAITING)
        WAITING = None


def without_meaning():
    """How many of its lines have no meaning yet."""
    left = 0
    for path in glob.glob(os.path.join(sys.argv[1], "memory", "**", "*"), recursive=True):
        if os.path.isfile(path) and open(path, "rb").read(15) == b"SQLite format 3":
            with contextlib.closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=30)) as db:
                if {"entries", "semantic_vectors"} <= {name for name, in db.execute("SELECT name FROM sqlite_master")}:
                    left += db.execute("SELECT count(*) FROM entries e WHERE e.active=1 AND (e.kind='kept' OR e.heard!='') AND NOT EXISTS "
                                       "(SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid)").fetchone()[0]
    return left


def settle():
    if MEMORY is None:
        return
    least, since, begun = None, time.time(), time.time()
    while left := without_meaning():
        if least is None or left < least:
            least, since = left, time.time()
        if time.time() - since > STUCK_S:
            LOST["lines left without a meaning"] = left
            break
        time.sleep(min(0.05, STUCK_S / 4))
    print(f"lamp_memory: settled in {time.time() - begun:.0f} s", file=sys.stderr, flush=True)


def ask(asked):
    got = MEMORY.find(asked["text"], None, asked["at_ms"])
    if got.get("failed"):
        raise SystemExit(f"lamp_memory: a question failed: {got['failed']}")
    if got.get("whole_ok") is False:
        LOST["asked by words alone, no meaning in time"] += 1
    ids = [IDS[entry["id"]] for entry in got["raw"].get("entries") or [] if entry.get("kind") == "exchange" and entry.get("id") in IDS]
    return {"found": "\n".join(part for part in (got["standing"].strip(), *got["thinking_back"]) if part), "ids": ids}


try:
    for asked in map(json.loads, sys.stdin):
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            load(asked["lines"])
        elif op == "ask":
            answer = ask(asked)
        elif op == "about":
            answer = {"name": "lamp_memory", "version": "pai-memory of c68beb989972d1a87510a1639d670f2f2d5045d2", "settings": mem.SWITCHES | {"keep_days": 30}}
        elif op == "look":
            answer = {"cannot": "no look", "lost": dict(LOST)}
            print("lamp_memory: kept", len(IDS), "| not kept or not whole", dict(LOST), file=sys.stderr, flush=True)
        elif op == "settle":
            settle()
        else:
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer, ensure_ascii=False), flush=True)
    print("lamp_memory: kept", len(IDS), "| not kept or not whole", dict(LOST), file=sys.stderr, flush=True)
finally:
    if MEMORY:
        MEMORY.end()
        shutil.rmtree(RUN, ignore_errors=True)
