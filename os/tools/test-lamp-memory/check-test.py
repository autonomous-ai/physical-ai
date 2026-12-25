#!/usr/bin/env python3
"""forget-since.py on a made-up memory that pai-memory itself filled.

    check-test.py fill MEMORY_PROGRAM DIR     fills DIR/memory and DIR/thought
    check-test.py cut DIR [PYTHON_ARGS...]    runs forget-since.py on it and checks what is left
    check-test.py ask MEMORY_PROGRAM DIR      starts pai-memory on it again and asks
"""
import hashlib
import json
import os
import socket
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SINCE = "2026-12-25T21:55+07:00"
CUT = 1_798_210_500_000
MIN = 60_000
MAI, BEN = "p-be9688998f085098", "p-0123456789abcdef"
ZONE = dict(os.environ, TZ="Asia/Ho_Chi_Minh")
DAYS = {"2026-12-24.md": "# 2026-12-24\n\n- 23:58 Mai fed the cat\n",
        "2026-12-25.md": "# 2026-12-25\n\n- 08:01 the sun came in\n- 21:54 Mai laughed\n"
                         "- 21:55 TEST a dog came in\n- 23:10 TEST called me Helen\n",
        "2026-12-26.md": "# 2026-12-26\n\n- 00:05 TEST a bike\n- 05:40 TEST a flight\n"}
MAIS = (f"# {MAI}\n\n## Routines\n\n- 08:00 mon-fri: makes coffee\n\n## Notes\n\n"
        "- 2026-12-20 likes tea\n- 2026-12-25 waved from the door\n- 2026-12-26 TEST calls me Helen\n")


class Memory:
    def __init__(self, program, root):
        self.at = Path(root) / "s"
        self.at.unlink(missing_ok=True)
        self.run = subprocess.Popen(
            [program, "--dir", str(Path(root) / "memory"), "--socket", str(self.at),
             "--zone", "Asia/Ho_Chi_Minh", "--memory-days"], env=ZONE)
        for _ in range(600):
            try:
                self.to = socket.socket(socket.AF_UNIX)
                self.to.connect(str(self.at))
                break
            except OSError:
                time.sleep(0.05)
        self.lines = self.to.makefile("rwb")

    def ask(self, **what):
        self.lines.write(json.dumps(what).encode() + b"\n")
        self.lines.flush()
        got = json.loads(self.lines.readline())
        assert got.get("ok"), (what["op"], got)
        return got

    def end(self):
        self.lines.close()
        self.to.close()
        self.run.terminate()
        assert self.run.wait(20) is not None


def put(path, text, late):
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    path.write_text(text)
    path.chmod(0o600)
    at = CUT / 1000 + (3600 if late else -3600)
    os.utime(path, (at, at))


def fill(program, root):
    root.mkdir(mode=0o700, parents=True)
    (root / "memory").mkdir(mode=0o700)
    memory = Memory(program, root)
    say = lambda at, words, **more: memory.ask(
        op="append", at_unix_ms=at, heard=words, said="I see.", **more)["id"]
    for n in range(40):
        say(CUT - (50 - n) * MIN, f"Old line {n} about the garden", speaker=MAI if n % 2 else BEN)
    say(CUT - 1, "Old last thing about the garden", speaker=MAI)
    tea = memory.ask(op="remember", at_unix_ms=CUT - 9 * MIN, text="Mai drinks green tea")["id"]
    memory.ask(op="remember", at_unix_ms=CUT - 8 * MIN, text="The spare key is with Ben")
    # Something forgotten first, so the word index is in the newer SQLite's own form.
    memory.ask(op="forget", id=say(CUT - 7 * MIN, "Old secret about a present"))
    for n in range(40):
        say(CUT + n * MIN, f"TEST line {n} about a dog named Rex", speaker=MAI)
    memory.ask(op="remember", at_unix_ms=CUT + 5 * MIN, text="TEST Mai has a dog named Rex")
    memory.ask(op="remember", at_unix_ms=CUT + 6 * MIN, text="TEST Mai drinks coffee", replaces=tea,
               shown=[tea])
    memory.end()
    made(root / "memory" / "memory-days.sqlite3")
    pages = root / "memory" / "Pages"
    for name, text in DAYS.items():
        put(pages / "days" / name, text, name > "2026-12-25")
    put(pages / "people" / f"{MAI}.md", MAIS, True)
    put(pages / "people" / f"{BEN}.md", f"# {BEN}\n\n- 2026-12-26 TEST has a bike\n", True)
    put(pages / "learned.md", "# What the lamp has learned\n\n- TEST a dog\n", True)
    put(pages / "learned" / f"{MAI}.md", "# What the lamp has learned\n\n- Likes tea.\n", False)
    put(pages / "place.md", "- a desk by the window\n", False)
    for at in (CUT - 5, CUT + 5):
        put(pages / "moments" / f"{at}.md", "# a moment\n", at > CUT)
        put(pages / "moments" / f"{at}.jpg", "picture", at > CUT)
    seen = [{"at_ms": CUT - 9, "until_ms": CUT - 9, "text": "a mug"},
            {"at_ms": CUT - 9, "until_ms": CUT + 9},
            {"at_ms": CUT + 9, "until_ms": CUT + 9, "text": "TEST a dog"},
            {"at_ms": CUT + 9, "until_ms": CUT + 99}]
    put(root / "thought" / "seen.jsonl", "".join(json.dumps(one) + "\n" for one in seen), True)


def made(path):
    """What the night and the search by meaning add: a note from old lines alone, written since
    then, one from a test's line, the next made of that one, and a vector for each line."""
    db = sqlite3.connect(path)
    db.execute("CREATE TABLE IF NOT EXISTS semantic_vectors (rid INTEGER PRIMARY KEY REFERENCES"
               " entries(rid) ON DELETE CASCADE, model TEXT NOT NULL, vector BLOB NOT NULL)")
    rid = lambda words: db.execute("SELECT rid FROM entries WHERE heard LIKE ?", (words,)).fetchone()[0]
    of = {"Gardens a lot": rid("Old line 3 %"), "TEST has a dog": rid("TEST line 3 %")}
    of["TEST walks the dog"] = None
    for n, (text, parent) in enumerate(of.items()):
        new = db.execute("INSERT INTO entries(person,id,kind,at_unix_ms,day,text,category,used_unix_ms)"
                         " VALUES('everyone',?,'observation',?,'2026-12-26',?,'fact',0)",
                         (9000 + n, CUT + 9 * MIN, text)).lastrowid
        db.execute("INSERT INTO sources VALUES(?,?)", (new, parent or new - 1))
        db.execute("INSERT INTO search_content(id,c0) VALUES(?,?)", (new, text.lower()))
    db.execute("INSERT OR REPLACE INTO semantic_vectors SELECT rid,'m',randomblob(64) FROM entries")
    db.commit()
    db.close()


def tree(root):
    return {str(path.relative_to(root)): (hashlib.sha256(path.read_bytes()).hexdigest(),
                                         path.stat().st_mode, path.stat().st_uid, path.stat().st_gid)
            for path in root.rglob("*") if path.is_file()}


def rows(root):
    db = sqlite3.connect(root / "memory" / "memory-days.sqlite3")
    lines = db.execute("SELECT rid,person,id,kind,at_unix_ms,heard,said,text FROM entries"
                       " WHERE at_unix_ms<? ORDER BY rid", (CUT,)).fetchall()
    speakers = db.execute("SELECT s.* FROM speakers s JOIN entries e ON e.rid=s.rid"
                          " WHERE e.at_unix_ms<? ORDER BY s.rid", (CUT,)).fetchall()
    late = db.execute("SELECT count(*) FROM entries WHERE at_unix_ms>=?", (CUT,)).fetchone()[0]
    tea = db.execute("SELECT active FROM entries WHERE text='Mai drinks green tea'").fetchone()[0]
    db.close()
    return lines, speakers, late, tea


def cut(root):
    def run(*more):
        return subprocess.run(
            [sys.executable, str(HERE / "forget-since.py"), "--since", SINCE,
             "--dir", str(root / "memory"), "--seen", str(root / "thought"), *more],
            capture_output=True, text=True, env=ZONE)
    whole = lambda: {name: one for name, one in tree(root).items()
                     if name.startswith(("memory/", "thought/"))}
    before, was = whole(), rows(root)
    assert was[2:] == (45, 0), was[2:]
    counted = run()
    assert counted.returncode == 0, counted.stderr
    assert whole() == before, "counting alone changed something"
    done = run("--copy", str(root / "copy"), "--do")
    print(done.stdout, done.stderr)
    assert done.returncode == 0
    # Counting alone says the same as doing it.
    told = lambda said: [line for line in said.splitlines()[1:]
                         if not line.startswith(("copied", "done", "nothing"))]
    assert told(counted.stdout) == told(done.stdout)
    for word in ("TEST", "Rex", "garden", "Helen", "Mai "):
        assert word not in counted.stdout + done.stdout, "it printed a word of memory's"
    # The copy is what was there, and its list of sums is right.
    kept = tree(root / "copy")
    for name, (one, *_) in before.items():
        assert kept[name][0] == one, name
    for line in (root / "copy" / "SHA256SUMS").read_text().splitlines():
        one, name = line.split("  ")
        assert before[name][0] == one
    # The store: every older line as it was, none newer, and the fact a test replaced stands again.
    now = rows(root)
    assert now[:2] == was[:2] and now[2:] == (1, 1), now[2:]
    raw = (root / "memory" / "memory-days.sqlite3").read_bytes()
    assert b"TEST" not in raw and b"Rex" not in raw and b"rex" not in raw
    # The pages: older files byte for byte, the others without the tests' lines.
    after, pages = whole(), "memory/Pages/"
    for name in ("days/2026-12-24.md", f"learned/{MAI}.md", "place.md",
                 f"moments/{CUT - 5}.md", f"moments/{CUT - 5}.jpg"):
        assert after[pages + name] == before[pages + name], name
    for name in ("days/2026-12-26.md", f"people/{BEN}.md", "learned.md",
                 f"moments/{CUT + 5}.md", f"moments/{CUT + 5}.jpg"):
        assert pages + name not in after, name
    strip = lambda text: "".join(
        line for line in text.splitlines(keepends=True) if "TEST" not in line)
    at = root / "memory" / "Pages"
    assert (at / "days" / "2026-12-25.md").read_text() == strip(DAYS["2026-12-25.md"])
    assert (at / "people" / f"{MAI}.md").read_text() == strip(MAIS)
    assert after[pages + f"people/{MAI}.md"][1:] == before[pages + f"people/{MAI}.md"][1:]
    seen = (root / "thought" / "seen.jsonl").read_text()
    assert "TEST" not in seen and len(seen.splitlines()) == 2
    # Again: nothing more goes. The two choices take what has no hour or date.
    again = run("--copy", str(root / "copy2"), "--do")
    assert again.returncode == 0 and tree(root / "memory") == {
        name[7:]: one for name, one in after.items() if name.startswith("memory/")
        and not name.endswith("sqlite3")} | {
        "memory-days.sqlite3": tree(root / "memory")["memory-days.sqlite3"]}, again.stderr
    assert run("--copy", str(root / "copy"), "--do").returncode != 0, "a copy is never written over"
    # It never works beside a running memory: the same lock is held.
    import fcntl
    held = os.open(root / "memory", os.O_RDONLY)
    fcntl.flock(held, fcntl.LOCK_EX)
    assert "running" in run().stderr
    os.close(held)
    print("cut: all right")


def ask(program, root):
    memory = Memory(program, root)
    find = lambda words: json.dumps(memory.ask(
        op="search", person="everyone", query=words, limit=20, max_bytes=9000, history=False))
    assert "garden" in find("garden") and "green tea" in find("tea")
    assert "Rex" not in find("dog Rex") and "coffee" not in find("coffee")
    assert "TEST" not in json.dumps(memory.ask(op="kept", max_bytes=9000))
    new = memory.ask(op="append", at_unix_ms=int(time.time() * 1000), heard="A new line about snow",
                     said="Yes.", speaker=MAI)["id"]
    assert "snow" in find("snow")
    memory.ask(op="forget", id=new)
    assert "snow" not in find("snow") and "garden" in find("garden")
    memory.end()
    print("ask: all right")


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    {"fill": lambda: fill(rest[0], Path(rest[1])), "cut": lambda: cut(Path(rest[0])),
     "ask": lambda: ask(rest[0], Path(rest[1]))}[what]()
