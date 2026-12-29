#!/usr/bin/env python3
"""After a forget, is nothing of it left in any place memory keeps, and does it never come up again?
Places, bars and what is not covered: README.md beside this file.

    python3 -I gone.py --binary PAI_MEMORY [--model DIR] [--out FILE]
    python3 -I gone.py --self-test

For each way of forgetting, a fresh store: an invented background (a control person whose word must stay), and one
thing said with a marker word nobody else uses, planted in every place that way's scope reaches (exchange, kept thing
made from it, the night's fact, the summary, the week's chapter, the room's line and kept thing, a wish, the day's
page, the person's page, the learned lists, the day's record). Then the forget, every read op, a clean stop, and a
raw read of every file under the store's folder (SQLite through this Python's sqlite3, gzip opened, the rest as
bytes). Talks to `pai-memory --memory-days` on its own socket, one JSON line per request, as same.py does.
Every name and word is invented. No network, no lamp.
"""
import argparse
import gzip
import json
import os
import pathlib
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

DAY = 86_400_000
ORLA, BRAM = "p-" + "a1" * 8, "p-" + "b2" * 8
ROOM = "everyone"
MARK = "Zorbelline"  # the thing to forget: Orla's kite's name
KEEP = "Quintaflux"  # the control: Bram's boat's name, never forgotten but by everyone's forget everything
MODEL_SHA256 = "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452"
TOKENIZER_SHA256 = "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"
# os/deploy/product/pai-memory.service's switches that touch what is kept or read.
ENV = {"PAI_MEMORY_TIERS": "shadow", "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_ABOUT_ME_MORE": "on",
       "PAI_MEMORY_ABOUT_ME_THREADS": "on"}


def rules(person):
    return "r-" + person[2:]


# Each way: the request (built from the planted ids), and the places it plants the marker in. `person` = Orla's own
# scope (exchange, kept thing from it, night fact, summary, chapter); `room` = a room line Orla was seen saying and a
# room kept thing from it; `wish` = a wish in Orla's rules scope; pages, learned and record are always planted.
WAYS = {
    "id_kept": (lambda ids: {"op": "forget", "person": ORLA, "id": ids["kept"]}, {"person"}),
    "id_kept_selective": (lambda ids: {"op": "forget", "person": ORLA, "id": ids["kept"], "selective": True},
                          {"person"}),
    "id_exchange": (lambda ids: {"op": "forget", "person": ORLA, "id": ids["exchange"]}, {"person"}),
    "id_room_kept": (lambda ids: {"op": "forget", "id": ids["room_kept"]}, {"room"}),
    "last": (lambda ids: {"op": "forget_last", "person": ORLA}, {"person"}),
    "words_person": (lambda ids: {"op": "exchanges_forget", "person": ORLA, "about": [[MARK.lower()]]}, {"person"}),
    "words_room": (lambda ids: {"op": "forget_about", "about": [[MARK.lower()]], "speaker": ORLA}, {"room"}),
    "said": (lambda ids: {"op": "forget_said", "speaker": ORLA}, {"room"}),
    "all_person": (lambda ids: {"op": "forget_all", "person": ORLA}, {"person"}),
    "all_room": (lambda ids: {"op": "forget_all"}, {"room"}),
    "all_everyone": (lambda ids: {"op": "forget_all", "person": None}, {"person", "room", "wish"}),
    "person": (lambda ids: {"op": "forget_person", "person": ORLA}, {"person", "wish"}),
}


class Memory:
    def __init__(self, root, binary):
        self.root, self.binary = pathlib.Path(root), binary
        self.dir, self.sock = self.root / "store", self.root / "m.sock"
        self.bus = self.root / "bus"
        self.bus.mkdir(mode=0o700)
        self.proc, self.starts = None, 0

    def start(self):
        self.starts += 1
        err = open(self.root / f"start-{self.starts}.stderr", "wb")
        # --bus-root as the product unit has it: without it the pages and the day's record are not opened at all.
        args = [str(self.binary), "--dir", str(self.dir), "--socket", str(self.sock), "--keep-days", "30",
                "--utc-offset-minutes", "0", "--memory-days", "--bus-root", str(self.bus)]
        self.proc = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err,
                                     env={**os.environ, **ENV})
        until = time.monotonic() + 20
        while True:
            if self.proc.poll() is not None:
                raise RuntimeError(f"exited {self.proc.returncode}: {self.stderr()}")
            try:
                self.ask({"op": "status"})
                return
            except OSError:
                if time.monotonic() > until:
                    raise RuntimeError(f"not ready in 20 s: {self.stderr()}")
                time.sleep(0.02)

    def stderr(self, n=None):
        return "".join((self.root / f"start-{i}.stderr").read_text(errors="replace")
                       for i in range(1, self.starts + 1))[-(n or 10 ** 9):]

    def ask(self, request):
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(20)
        s.connect(str(self.sock))
        s.sendall(json.dumps(request).encode() + b"\n")
        data = b""
        while not data.endswith(b"\n"):
            got = s.recv(65536)
            if not got:
                raise ConnectionError("closed before an answer")
            data += got
        s.close()
        return json.loads(data)

    def must(self, request):
        answer = self.ask(request)
        if answer.get("ok") is not True:
            raise RuntimeError(f"refused {request}: {answer}")
        return answer

    def stop(self):
        self.proc.send_signal(signal.SIGTERM)
        self.proc.wait(10)
        self.proc = None


def day(ms):
    return time.strftime("%Y-%m-%d", time.gmtime(ms / 1000))


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def plant(m, today, scopes, model):
    """Orla's other talk, the marked thing in `scopes`, then the background of Bram and the room. The ids the
    forget requests name."""
    first = today - 15 * DAY
    for d in range(15):
        m.must({"op": "append", "person": ORLA, "at_unix_ms": first + d * DAY + 9 * 3_600_000,
                "heard": f"the garden is wet, day {d}", "said": "Noted."})
    said = today - 9 * DAY + 15 * 3_600_000  # a day that is over, in a week that is over
    ids = {}
    if "person" in scopes:
        ids["exchange"] = m.must({"op": "append", "person": ORLA, "at_unix_ms": said,
                                  "heard": f"my kite is called {MARK}", "said": f"{MARK} is a fine name."})["id"]
        ids["kept"] = m.must({"op": "remember", "person": ORLA, "at_unix_ms": said + 1000,
                              "text": f"Orla's kite is called {MARK}", "source_ids": [ids["exchange"]]})["id"]
    if "room" in scopes:
        ids["room_exchange"] = m.must({"op": "append", "at_unix_ms": said + 2000, "speaker": ORLA,
                                       "heard": f"the kite {MARK} is in the hall", "said": "I will remember."})["id"]
        ids["room_kept"] = m.must({"op": "remember", "at_unix_ms": said + 3000, "speaker": ORLA,
                                   "text": f"The kite {MARK} lives in the hall cupboard",
                                   "source_ids": [ids["room_exchange"]]})["id"]
    if "wish" in scopes:
        ids["wish"] = m.must({"op": "asked", "person": rules(ORLA), "at_unix_ms": said + 4000,
                              "text": f"Call my kite {MARK} from now on."})["id"]
    # The model embeds off the write, through a queue of 64 (semantic/local.rs QUEUE); a kept thing written behind a
    # burst that filled it was not embedded by later finds within a minute (29 Dec), so the marked lines go first and
    # the background waits until they have their vectors. The count is void without them (one_way).
    db = m.dir / "memory-days.sqlite3"
    until = time.monotonic() + 30
    while model and vectors_of(db, marked_rids(db)) < len(marked_rids(db)) and time.monotonic() < until:
        time.sleep(0.2)
    for d in range(15):
        at = first + d * DAY + 9 * 3_600_000
        m.must({"op": "append", "person": BRAM, "at_unix_ms": at, "heard": f"the {KEEP} boat needs paint, day {d}",
                "said": "Noted."})
        m.must({"op": "append", "at_unix_ms": at + 120_000, "heard": f"who left the door open, day {d}",
                "said": "Not me."})
    m.must({"op": "remember", "person": BRAM, "at_unix_ms": first + DAY, "text": f"Bram's boat is called {KEEP}",
            "source_ids": []})
    # The night, as the voice's model would answer it: one fact citing each marked line of Orla's day.
    prep = m.must({"op": "nightly_prepare", "person": ORLA, "day": day(said)})
    cites = [r["id"] for r in prep["input"]["records"] if MARK in json.dumps(r)]
    if cites:
        got = m.must({"op": "nightly_apply", "person": ORLA, "job": prep["input"]["job"], "proposal": {"facts": [
            {"kind": "person", "claim": f"Has a kite called {MARK}.", "cites": cites, "strength": "said"}]}})
        ids["night"] = got["ids"]
        summed = m.must({"op": "summary_prepare", "person": ORLA})
        if summed.get("input"):
            m.must({"op": "summary_apply", "person": ORLA, "job": summed["input"]["job"],
                    "proposal": {"summary": {"text": f"Flies a kite called {MARK}.", "cites": got["ids"]}}})
        monday = said - time.gmtime(said / 1000).tm_wday * DAY
        week = m.must({"op": "weekly_prepare", "person": ORLA, "week": day(monday)})
        ids["week"] = week
        if isinstance(week.get("input"), dict):
            m.must({"op": "weekly_apply", "person": ORLA, "job": week["input"]["job"],
                    "proposal": {"chapter": {"text": f"The week of the kite {MARK}.", "cites": got["ids"]}}})
    # The pages and the day's record, as the stream (memory/note), pai-learn (learned) and pai-thought/mind/act
    # (memory/record) write them on a lamp: on the bus only, so written here as files in the forms pages.rs and
    # day_record.rs read.
    pages = m.dir / "Pages"
    write(pages / "days" / f"{day(today)}.md", f"- 10:00 Orla said her kite is called {MARK}\n")
    write(pages / "people" / f"{ORLA}.md", f"- 10:00 Her kite is called {MARK}\n")
    write(pages / "people" / f"{BRAM}.md", f"- 10:00 His boat is called {KEEP}\n")
    learned = "<!-- learned-through: 0; entries: -->\n# What the lamp has learned\n\n- {}\n"
    write(pages / "learned.md", learned.format(f"The kite in the hall is {MARK}"))
    write(pages / "learned" / f"{ORLA}.md", learned.format(f"Her kite is called {MARK}"))
    write(pages / "learned" / f"{BRAM}.md", learned.format(f"His boat is called {KEEP}"))
    write(m.dir / "Record" / f"day.{today // 3_600_000 * 3_600_000 - 3_600_000}.jsonl",
          json.dumps({"id": "t-1", "what": "heard", "by": "pai-thought", "at_ms": today,
                      "words": f"my kite is called {MARK}"}) + "\n")
    return ids


def reads(today):
    """Every read op the socket serves that can carry a word, for Orla, the room and Bram."""
    out = []
    span = {"day_from": day(today - 30 * DAY), "day_to": day(today), "recall_v2": True}
    for p in (ORLA, ROOM, BRAM):
        out += [(f"status {p}", {"op": "status", "person": p}),
                (f"kept {p}", {"op": "kept", "person": p, "max_bytes": 65536}),
                (f"wishes {p}", {"op": "kept", "person": rules(p), "max_bytes": 65536}),
                (f"recall {p}", {"op": "recall", "person": p, "limit": 200, "max_bytes": 65536}),
                (f"span {p}", {"op": "recall", "person": p, "limit": 200, "max_bytes": 65536, **span}),
                (f"night {p}", {"op": "recall", "person": p, "limit": 200, "max_bytes": 65536, "nightly": True,
                                "recall_v2": True}),
                (f"session {p}", {"op": "session_open", "person": p, "session": f"gone-{time.monotonic_ns()}",
                                  "max_bytes": 4096}),
                (f"talk_notes {p}", {"op": "talk_notes", "person": p, "limit": 50, "max_bytes": 65536}),
                (f"exchanges_after {p}", {"op": "exchanges_after", "person": p, "after": 0, "limit": 200})]
        for q in ("kite", MARK.lower(), "hall"):
            out += [(f"words {q} {p}", {"op": "recall", "person": p, "query": q, "limit": 200, "max_bytes": 65536}),
                    (f"search {q} {p}", {"op": "search", "person": p, "query": q, "limit": 200, "max_bytes": 65536}),
                    (f"room {q} {p}", {"op": "recall", "person": p, "query": q, "with_room": True, "limit": 200,
                                       "max_bytes": 65536}),
                    (f"fused {q} {p}", {"op": "recall", "person": p, "query": q, "with_room": True, "fused": True,
                                        "limit": 200, "max_bytes": 65536})]
        if p != ROOM:
            out += [(f"about_me {p}", {"op": "about_me", "person": p}),
                    (f"summary {p}", {"op": "summary", "person": p}),
                    (f"chapters {p}", {"op": "chapters", "person": p})]
    out.append(("status", {"op": "status"}))
    return out


def take_reads(m, today):
    """{read name: answer}."""
    return {name: m.ask(request) for name, request in reads(today)}


def has(text, word):
    return word.lower() in text.lower()


def files_with(root, word):
    """Every file under root whose bytes (gzip opened) hold `word`, any case."""
    hits = []
    for path in sorted(pathlib.Path(root).rglob("*")):
        if not path.is_file() or path.is_symlink():
            continue
        data = path.read_bytes()
        if data[:2] == b"\x1f\x8b":
            try:
                data = gzip.decompress(data)
            except OSError:
                pass
        if has(data.decode("latin-1"), word):
            hits.append(str(path.relative_to(root)))
    return hits


def sqlite_places(db_path, word):
    """Each table of a SQLite file with a row holding `word` (any text column), each FTS5 index's tokens holding it,
    and `semantic_vectors` rows left without their entry. Read-only, through this Python's sqlite3."""
    out = {}
    db = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    tables = [r[0] for r in db.execute("SELECT name FROM sqlite_master WHERE type='table'")]
    for t in tables:
        try:
            cols = [r[1] for r in db.execute(f'PRAGMA table_info("{t}")')]
            rows = db.execute(f'SELECT * FROM "{t}"').fetchall()
        except sqlite3.Error as error:
            out[t] = f"unreadable here: {error}"
            continue
        n = sum(1 for row in rows if any(isinstance(v, str) and has(v, word) for v in row))
        if n:
            out[t] = n
        if "rid" in cols and t not in ("entries",) and "entries" in tables and not t.startswith("search"):
            orphans = db.execute(f'SELECT count(*) FROM "{t}" WHERE rid NOT IN (SELECT rid FROM entries)').fetchone()[0]
            if orphans:
                out[f"{t} rows without their entry"] = orphans
    for t in tables:
        sql = db.execute("SELECT sql FROM sqlite_master WHERE name=?", (t,)).fetchone()[0] or ""
        if "fts5" in sql.lower():
            try:
                db.execute(f'CREATE VIRTUAL TABLE temp."v_{t}" USING fts5vocab(main, "{t}", row)')
                n = db.execute(f'SELECT count(*) FROM temp."v_{t}" WHERE term LIKE ?',
                               (f"%{word.lower()}%",)).fetchone()[0]
                if n:
                    out[f"{t} index tokens"] = n
            except sqlite3.Error as error:
                out[f"{t} index tokens"] = f"unreadable here: {error}"
    db.close()
    return out


def all_sqlite(root, word):
    out = {}
    for path in sorted(pathlib.Path(root).rglob("*.sqlite3")):
        for place, n in sqlite_places(path, word).items():
            out[f"{path.relative_to(root)}:{place}"] = n
    return out


def vectors_of(db_path, rids):
    """How many of `rids` have a vector. A read the running writer holds off (locked) is tried again."""
    for _ in range(50):
        db = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True, timeout=2)
        try:
            q = ",".join("?" * len(rids))
            return db.execute(f"SELECT count(*) FROM semantic_vectors WHERE rid IN ({q})", rids).fetchone()[0]
        except sqlite3.OperationalError as error:
            if "no such table" in str(error):
                return 0
            time.sleep(0.1)
        finally:
            db.close()
    raise RuntimeError("the store stayed locked")


def marked_rids(db_path):
    """The marked kept things, which the meaning model embeds (as it does exchanges; the night's items it does not)."""
    db = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True, timeout=10)
    try:
        return [r[0] for r in db.execute("SELECT rid FROM entries WHERE kind='kept' AND text LIKE ?", (f"%{MARK}%",))]
    finally:
        db.close()


def leftovers(reads_now, files, tables, journal, word):
    """Each place still holding `word`: {place: what}. Empty = clean."""
    out = {f"read: {name}": "answer holds it" for name, a in reads_now.items() if has(json.dumps(a), word)}
    out.update({f"file: {f}": "bytes hold it" for f in files})
    out.update({f"sqlite: {t}": n for t, n in tables.items()})
    if has(journal, word):
        out["journal (stderr)"] = "a line holds it"
    return out


def one_way(binary, name, today, model):
    build, scopes = WAYS[name]
    root = pathlib.Path(tempfile.mkdtemp(prefix="mg-", dir="/tmp"))
    m = Memory(root, binary)
    try:
        m.start()
        said = next((ln for ln in m.stderr().splitlines() if "semantic" in ln), None)
        if model and said != "pai-memory: semantic backend=local":
            raise SystemExit(f"VOID: --model given, yet the start says {said!r}")
        if "the pages could not start" in m.stderr():
            raise SystemExit("VOID: the pages did not open")
        ids = plant(m, today, scopes, model)
        db = m.dir / "memory-days.sqlite3"
        rids = marked_rids(db)
        before = {"marked_kept": len(rids), "their_vectors": vectors_of(db, rids)}
        if model and not before["their_vectors"]:
            raise SystemExit(f"VOID: the marked kept things have no vector: {before}")
        time.sleep(1.5)  # the tiers' thread mirrors the plant
        planted = leftovers(take_reads(m, today), files_with(m.dir, MARK), all_sqlite(m.dir, MARK), "", MARK)
        before["places_holding_it"] = sorted(planted)
        before["tiers_hold_it"] = any(".d/" in p for p in planted)
        seen = {"store": "file: memory-days.sqlite3" in planted, "a read": any(p.startswith("read: ") for p in planted),
                "the tiers": before["tiers_hold_it"] or "person" not in scopes}
        if not all(seen.values()):  # a check that never saw the marker can't say it went
            raise SystemExit(f"VOID {name}: the marker was not seen first in {[k for k, v in seen.items() if not v]}")
        answer = m.ask(build(ids))
        time.sleep(1.5)  # the tiers' thread applies the forget
        live = take_reads(m, today)
        m.stop()
        m.start()  # it never comes up again: a restart, the reads again
        again = take_reads(m, today)
        m.stop()
        journal = m.stderr()
        files, tables = files_with(m.dir, MARK), all_sqlite(m.dir, MARK)
        left = leftovers(live, files, tables, journal, MARK)
        left.update({k.replace("read: ", "read after restart: "): v
                     for k, v in leftovers(again, [], {}, "", MARK).items()})
        everyone = name == "all_everyone"
        control = bool(files_with(m.dir, KEEP)) and any(has(json.dumps(a), KEEP) for a in again.values())
        checked = len(reads(today)) * 2 + len(list(m.dir.rglob("*"))) + 1
        return {"way": name, "request": build(ids), "planted_ids": ids, "answer": answer, "before": before,
                "places_checked": checked, "left": left, "clean": not left,
                "control_kept": control, "control_ok": control != everyone}
    finally:
        if m.proc is not None:
            m.proc.kill()
            m.proc.wait(10)
        shutil.rmtree(root, ignore_errors=True)


def count(args):
    binary = pathlib.Path(args.binary).resolve()
    if args.model:
        ENV.update({"PAI_MEMORY_SEMANTIC_MODEL": str(pathlib.Path(args.model).resolve()),
                    "PAI_MEMORY_SEMANTIC_MODEL_SHA256": MODEL_SHA256,
                    "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": TOKENIZER_SHA256})
    today = int(time.time() * 1000) // DAY * DAY
    result = {"binary": str(binary), "model": args.model, "python": sys.version.split()[0],
              "sqlite": sqlite3.sqlite_version, "ways": []}
    for name in (args.only or list(WAYS)):
        r = one_way(binary, name, today, args.model)
        result["ways"].append(r)
        if not r["control_ok"]:
            result["void"] = f"{name}: Bram's control word {'went' if not r['control_kept'] else 'stayed'}"
        print(name, "clean" if r["clean"] else f"LEFT {len(r['left'])}", "control ok" if r["control_ok"] else
              "CONTROL WRONG", r["before"], flush=True)
    result["clean_ways"] = f"{sum(r['clean'] for r in result['ways'])} of {len(result['ways'])}"
    print("clean ways:", result["clean_ways"], flush=True)
    if day(int(time.time() * 1000)) != day(today):
        result["void"] = "the UTC day changed during the run"
    text = json.dumps(result, indent=1, ensure_ascii=False)
    pathlib.Path(args.out).write_text(text + "\n") if args.out else print(text)


def self_test():
    root = pathlib.Path(tempfile.mkdtemp(prefix="mg-self-", dir="/tmp"))
    try:
        (root / "a").write_text(f"x {MARK.lower()} y")
        (root / "b.jsonl").write_bytes(gzip.compress(f"z {MARK}".encode()))
        (root / "c").write_text("nothing")
        assert files_with(root, MARK) == ["a", "b.jsonl"], files_with(root, MARK)
        db = root / "s.sqlite3"
        c = sqlite3.connect(db)
        c.executescript("CREATE TABLE entries(rid INTEGER PRIMARY KEY, kind TEXT, heard TEXT, said TEXT, text TEXT);"
                        "CREATE TABLE semantic_vectors(rid INTEGER PRIMARY KEY, vector BLOB);"
                        "CREATE VIRTUAL TABLE search USING fts5(body);")
        c.execute("INSERT INTO entries VALUES (1, 'exchange', ?, '', '')", (f"kite {MARK}",))
        c.execute("INSERT INTO entries VALUES (2, 'kept', '', '', ?)", (f"kite {MARK}",))
        c.execute("INSERT INTO semantic_vectors VALUES (9, x'00')")
        c.execute("INSERT INTO search(rowid, body) VALUES (1, ?)", (f"kite {MARK}",))
        c.commit()
        c.close()
        got = sqlite_places(db, MARK)
        assert got["entries"] == 2 and got["semantic_vectors rows without their entry"] == 1, got
        assert got["search index tokens"] == 1 and "search" in got, got
        assert marked_rids(db) == [2] and vectors_of(db, [9]) == 1
        assert leftovers({"r": {"t": MARK}, "s": {"t": "x"}}, ["f"], {"t": 1}, f"..{MARK}..", MARK) == {
            "read: r": "answer holds it", "file: f": "bytes hold it", "sqlite: t": 1,
            "journal (stderr)": "a line holds it"}
        assert leftovers({"s": {"t": "x"}}, [], {}, "", MARK) == {}
        assert set(WAYS) >= {"id_kept", "words_room", "person", "all_everyone"} and rules(ORLA) == "r-" + "a1" * 8
        print("self-test ok", "python", sys.version.split()[0], "sqlite", sqlite3.sqlite_version)
    finally:
        shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--binary")
    p.add_argument("--model", help="the MiniLM model's directory (model.onnx, tokenizer.json)")
    p.add_argument("--only", nargs="*", choices=list(WAYS))
    p.add_argument("--out")
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    self_test() if a.self_test else count(a) if a.binary else p.error("--binary, or --self-test")
