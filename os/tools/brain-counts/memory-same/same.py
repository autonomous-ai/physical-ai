#!/usr/bin/env python3
"""Does memory still know the same, word for word, after a restart, a crash, a power cut mid-write, an update and the
way back? Bars and what is not covered: README.md beside this file.

    python3 -I same.py --new NEW_BINARY --old OLD_BINARY [--model DIR] [--rounds 10] [--out FILE]
    python3 -I same.py --self-test

Talks to `pai-memory --memory-days` on its own socket (one JSON line per request), as tests/release_pair.rs does.
Every name and word is invented. No network, no lamp. With --model DIR (model.onnx and tokenizer.json of the product's
MiniLM) meaning search runs on that model; without it memory says it has no model and serves by words.
"""
import argparse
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
ORLA, BRAM, CYRUS, BURST = ("p-" + pair * 8 for pair in ("a1", "b2", "c3", "d4"))
ROOM = "everyone"
PEOPLE = (ORLA, BRAM, CYRUS, ROOM)
# The product unit's switches that touch what is kept or read (os/deploy/product/pai-memory.service); --model adds the
# model's directory and its two pinned SHA-256s (the same unit's lines).
MODEL_SHA256 = "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452"
TOKENIZER_SHA256 = "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"
ENV = {"PAI_MEMORY_TIERS": "shadow", "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_ABOUT_ME_MORE": "on",
       "PAI_MEMORY_ABOUT_ME_THREADS": "on"}
TOPICS = ["lantern", "kayak", "marmalade", "violin", "greenhouse", "comet"]


def rules(person):
    return "r-" + person.removeprefix("p-")


class Memory:
    """One store folder, served by one binary at a time."""

    def __init__(self, root):
        self.root = pathlib.Path(root)
        self.sock = self.root / "m.sock"
        self.proc = None
        self.starts = 0

    def start(self, binary):
        self.starts += 1
        err = open(self.root / f"start-{self.starts}.stderr", "wb")
        args = [str(binary), "--dir", str(self.root / "store"), "--socket", str(self.sock), "--keep-days", "30",
                "--utc-offset-minutes", "0", "--memory-days"]
        self.proc = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err,
                                     env={**os.environ, **ENV})
        until = time.monotonic() + 20
        while True:
            if self.proc.poll() is not None:
                raise RuntimeError(f"{binary} exited {self.proc.returncode}: {self.stderr()}")
            try:
                self.ask({"op": "status"})
                return
            except OSError:
                if time.monotonic() > until:
                    raise RuntimeError(f"{binary} not ready in 20 s: {self.stderr()}")
                time.sleep(0.02)

    def semantic_line(self):
        """What this start said of meaning search: `semantic backend=local`, or why it is off."""
        text = (self.root / f"start-{self.starts}.stderr").read_text(errors="replace")
        return next((line for line in text.splitlines() if "semantic" in line), None)

    def stderr(self):
        return (self.root / f"start-{self.starts}.stderr").read_text(errors="replace")[-600:]

    def send(self, request):
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(10)
        s.connect(str(self.sock))
        s.sendall(json.dumps(request).encode() + b"\n")
        return s

    @staticmethod
    def reply(s):
        data = b""
        while not data.endswith(b"\n"):
            got = s.recv(65536)
            if not got:
                raise ConnectionError("closed before an answer")
            data += got
        s.close()
        return json.loads(data)

    def ask(self, request):
        return self.reply(self.send(request))

    def must(self, request):
        answer = self.ask(request)
        if answer.get("ok") is not True:
            raise RuntimeError(f"refused {request}: {answer}")
        return answer

    def stop(self, sig):
        self.proc.send_signal(sig)
        self.proc.wait(10)
        self.proc = None


def plant(m, today):
    """The invented month. Returns the days the reads name."""
    first = today - 24 * DAY
    lines = {
        ORLA: ["I repainted the {t} shed blue", "the {t} club meets on Thursdays", "my cousin Pell loves the {t}"],
        BRAM: ["the {t} needs a new strap", "I sold the old {t} at the fair", "Wren says the {t} is too loud"],
        CYRUS: ["we lost the {t} key again", "the {t} smells of rain", "my niece Ilsa drew the {t}"],
        ROOM: ["someone left the {t} by the door", "the {t} timer went off", "who moved the {t}"],
    }
    for d in range(24):
        for n, person in enumerate(PEOPLE):
            at = first + d * DAY + (9 + n) * 3_600_000
            heard = lines[person][d % 3].format(t=TOPICS[(d + n) % len(TOPICS)])
            ask = {"op": "append", "at_unix_ms": at, "heard": heard, "said": f"Noted, day {d + 1}."}
            if person != ROOM:
                ask["person"] = person
            m.must(ask)
    kept = {}
    for person, texts in ((ORLA, ["Orla's sister is called Tamsin", "Orla bakes marmalade on Sundays",
                                  "Orla's bike is green"]),
                          (BRAM, ["Bram plays the violin in a quartet", "Bram is allergic to kiwi"]),
                          (CYRUS, ["Cyrus keeps a greenhouse of chillies", "Cyrus's dog is called Pebble"]),
                          (ROOM, ["The spare lantern is in the hall cupboard"])):
        for i, text in enumerate(texts):
            kept[text] = m.must({"op": "remember", "person": person, "at_unix_ms": first + (3 + i) * DAY,
                                 "text": text, "source_ids": []})["id"]
    # A correction: Orla's bike is red now, in place of green.
    old = kept["Orla's bike is green"]
    m.must({"op": "remember", "person": ORLA, "at_unix_ms": first + 15 * DAY, "text": "Orla's bike is red now",
            "source_ids": [], "replaces": old, "shown": [old]})
    # One forget: Bram's kiwi allergy goes.
    m.must({"op": "forget", "person": BRAM, "id": kept["Bram is allergic to kiwi"]})
    # A wish asked of the lamp from then on, and one of the room's.
    m.must({"op": "asked", "person": rules(CYRUS), "at_unix_ms": first + 10 * DAY,
            "text": "Call me Captain from now on."})
    m.must({"op": "asked", "person": rules(ROOM), "at_unix_ms": first + 11 * DAY,
            "text": "Keep answers short in the evening."})
    return [day(first + d * DAY) for d in (0, 7, 15, 23)]


def day(ms):
    return time.strftime("%Y-%m-%d", time.gmtime(ms / 1000))


def reads(days):
    """The fixed list of reads, each named."""
    out = []
    span = {"day_from": days[1], "day_to": days[2], "recall_v2": True}
    for p in PEOPLE:
        out += [(f"status {p}", {"op": "status", "person": p}),
                (f"kept {p}", {"op": "kept", "person": p, "max_bytes": 16384}),
                (f"wishes {p}", {"op": "kept", "person": rules(p), "max_bytes": 16384}),
                (f"recall {p}", {"op": "recall", "person": p, "limit": 50, "max_bytes": 16384}),
                (f"span {p}", {"op": "recall", "person": p, "limit": 50, "max_bytes": 16384, **span}),
                (f"session {p}", {"op": "session_open", "person": p, "session": "same-count", "max_bytes": 1200})]
        out += [(f"day {d} {p}", {"op": "recall", "person": p, "day": d, "limit": 50, "max_bytes": 16384})
                for d in days]
        for word in ("lantern", "violin", "bike", "greenhouse"):
            out += [(f"words {word} {p}", {"op": "recall", "person": p, "query": word, "limit": 50, "max_bytes": 16384}),
                    (f"search {word} {p}", {"op": "search", "person": p, "query": word, "limit": 50,
                                            "max_bytes": 16384}),
                    (f"room {word} {p}", {"op": "recall", "person": p, "query": word, "with_room": True, "limit": 50,
                                          "max_bytes": 16384}),
                    (f"meaning {word} {p}", {"op": "recall", "person": p, "query": word, "with_room": True,
                                             "fused": True, "limit": 50, "max_bytes": 16384})]
        if p != ROOM:
            out.append((f"about_me {p}", {"op": "about_me", "person": p}))
    out.append(("status", {"op": "status"}))
    return out


def snapshot(m, days, timed=None):
    snap = {name: m.ask(request) for name, request in reads(days)}
    # How long a read waited for the model's vector moves every time and is not what memory knows: dropped, and the
    # reads that had one named in `timed` (only a read the model served has one).
    for name, answer in snap.items():
        if answer.pop("vector_wait_us", None) is not None and timed is not None:
            timed.append(name)
    # The burst person is case c's alone; drop it from the store-wide status so a burst never shows here.
    whole = snap["status"]
    if isinstance(whole.get("people"), list):
        whole["people"] = [one for one in whole["people"] if BURST.removeprefix("p-") not in str(one.get("person"))]
    return snap


def first_diff(a, b, path="$"):
    """The first path where a and b differ, with both values; None when identical."""
    if type(a) is not type(b):
        return path, a, b
    if isinstance(a, dict):
        for key in sorted(set(a) | set(b)):
            if key not in a or key not in b:
                return f"{path}.{key}", a.get(key, "<missing>"), b.get(key, "<missing>")
            found = first_diff(a[key], b[key], f"{path}.{key}")
            if found:
                return found
        return None
    if isinstance(a, list):
        for i, (x, y) in enumerate(zip(a, b)):
            found = first_diff(x, y, f"{path}[{i}]")
            if found:
                return found
        return (f"{path}.length", len(a), len(b)) if len(a) != len(b) else None
    return None if a == b else (path, a, b)


def burst_check(acked, in_flight, present):
    """acked: {text: id} answered ok; in_flight: the one text sent and not answered; present: {text: id} found after.
    The fault, or None: nothing acknowledged lost or changed, nothing there that was never sent."""
    for text, id_ in acked.items():
        if present.get(text) != id_:
            return f"acknowledged write lost or changed: {text!r} id {id_} -> {present.get(text)}"
    extra = set(present) - set(acked) - {in_flight}
    return f"never sent, yet there: {sorted(extra)}" if extra else None


def integrity(root):
    try:
        db = sqlite3.connect(f"file:{root / 'store/memory-days.sqlite3'}?mode=ro", uri=True)
        return db.execute("PRAGMA integrity_check").fetchone()[0]
    except sqlite3.Error as error:
        return f"not checked here: {error}"


def count(args):
    new, old = pathlib.Path(args.new).resolve(), pathlib.Path(args.old).resolve()
    today = int(time.time() * 1000) // DAY * DAY
    result = {"new": str(new), "old": str(old), "rounds": args.rounds, "model": args.model, "cases": {}}
    if args.model:
        ENV.update({"PAI_MEMORY_SEMANTIC_MODEL": str(pathlib.Path(args.model).resolve()),
                    "PAI_MEMORY_SEMANTIC_MODEL_SHA256": MODEL_SHA256,
                    "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": TOKENIZER_SHA256})
    work = []

    def fresh(binary):
        root = pathlib.Path(tempfile.mkdtemp(prefix="ms-", dir="/tmp"))
        work.append(root)
        m = Memory(root)
        m.start(binary)
        said = m.semantic_line()
        result.setdefault("semantic", {})[str(binary)] = said
        if args.model and said != "pai-memory: semantic backend=local":
            raise SystemExit(f"VOID: --model given, yet {binary} says {said!r}")
        days = plant(m, today)
        timed = []
        base = snapshot(m, days, timed)
        result.setdefault("model_served_reads", {})[str(binary)] = len(timed)
        again = snapshot(m, days)
        if first_diff(base, again):
            raise SystemExit(f"VOID: one process answers two ways: {first_diff(base, again)}")
        refused = sorted(name for name, answer in base.items() if answer.get("ok") is not True)
        if refused:  # a refused read is the same every time and would count as kept
            raise SystemExit(f"VOID: reads refused: {[(name, base[name]) for name in refused]}")
        result.setdefault("reads", {"count": len(base), "bytes": len(json.dumps(base))})
        if os.environ.get("SAME_DUMP"):
            pathlib.Path(os.environ["SAME_DUMP"]).write_text(json.dumps(base, indent=1, ensure_ascii=False))
        return m, days, base

    def tally(name, base, rounds):
        same, misses = 0, []
        for i, (snap, fault) in enumerate(rounds):
            d = first_diff(base, snap) if snap is not None else None
            if d is None and fault is None:
                same += 1
            elif not misses:
                misses.append({"round": i + 1, "first_diff": d and {"path": d[0], "before": d[1], "after": d[2]},
                               "fault": fault})
        result["cases"][name] = {"same": same, "of": len(rounds), "first_miss": misses[0] if misses else None}
        print(name, f"{same}/{len(rounds)}", misses[0] if misses else "", flush=True)

    try:
        for name, sig in (("a_clean_stop", signal.SIGTERM), ("b_kill9_idle", signal.SIGKILL)):
            m, days, base = fresh(new)
            rounds = []
            for _ in range(args.rounds):
                m.stop(sig)
                m.start(new)
                rounds.append((snapshot(m, days), None))
            m.stop(signal.SIGTERM)
            tally(name, base, rounds)

        m, days, base = fresh(new)
        rounds, flights = [], []
        for r in range(args.rounds):
            acked, k = {}, 5 + (r * 7) % 26  # 5..30 acknowledged before the cut, a different number each round
            for n in range(k):
                text = f"Burst{r:02d} line {n} zephyr"
                acked[text] = m.must({"op": "remember", "person": BURST, "at_unix_ms": today + r * 1000 + n,
                                      "text": text, "source_ids": []})["id"]
            in_flight = f"Burst{r:02d} line {k} zephyr"
            s = m.send({"op": "remember", "person": BURST, "at_unix_ms": today + r * 1000 + k, "text": in_flight,
                        "source_ids": []})
            time.sleep((r % 5) * 0.003)  # 0 to 12 ms after the send, so some cuts land inside the write
            m.proc.kill()  # the power goes with that write sent and not yet answered
            m.proc.wait(10)
            m.proc = None
            s.close()
            m.start(new)
            found = m.must({"op": "search", "person": BURST, "query": f"burst{r:02d}", "limit": 50,
                            "max_bytes": 16384})["entries"]
            present = {e["text"]: e["id"] for e in found}
            fault = burst_check(acked, in_flight, present)
            flights.append({"round": r + 1, "acked": k, "in_flight_kept": in_flight in present})
            rounds.append((snapshot(m, days), fault))
        m.stop(signal.SIGTERM)
        tally("c_kill9_mid_write", base, rounds)
        result["cases"]["c_kill9_mid_write"]["writes"] = flights
        result["cases"]["c_kill9_mid_write"]["integrity"] = integrity(m.root)

        m, days, base = fresh(old)  # the store as the lamp's build leaves it
        m.stop(signal.SIGTERM)
        on_new, back, marks = [], [], []
        mark_on = None
        for _ in range(args.rounds):
            m.start(new)
            snap_b = snapshot(m, days)
            if mark_on is None:  # one of Orla's exchanges, by its number in the whole store
                mark_on = next(e for e in base[f"day {days[0]} {ORLA}"]["entries"])
            marks.append(m.ask({"op": "left_there", "speaker": ORLA, "number": mark_on["id"],
                                "at_unix_ms": mark_on["at_unix_ms"]}))
            on_new.append((snap_b, None))
            m.stop(signal.SIGTERM)
            m.start(old)
            back.append((snapshot(m, days), None))
            m.stop(signal.SIGTERM)
        tally("d_update_new_reads_old", base, on_new)
        tally("d_way_back_old_reads_after_new", base, back)
        result["cases"]["d_update_new_reads_old"]["left_there_marks"] = marks[:1]
        result["cases"]["d_way_back_old_reads_after_new"]["integrity"] = integrity(m.root)
        if day(int(time.time() * 1000)) != day(today):
            result["void"] = "the UTC day changed during the run"
    finally:
        for root in work:
            shutil.rmtree(root, ignore_errors=True)
    text = json.dumps(result, indent=1, ensure_ascii=False)
    pathlib.Path(args.out).write_text(text + "\n") if args.out else print(text)


def self_test():
    assert first_diff({"a": [1, {"b": 2}]}, {"a": [1, {"b": 2}]}) is None
    assert first_diff({"a": [1, {"b": 2}]}, {"a": [1, {"b": 3}]}) == ("$.a[1].b", 2, 3)
    assert first_diff({"a": [1]}, {"a": [1, 2]}) == ("$.a.length", 1, 2)
    assert first_diff({"a": 1}, {"b": 1})[0] == "$.a"
    assert first_diff({"a": 1}, {"a": 1.0}) == ("$.a", 1, 1.0)
    acked = {"x0": 1, "x1": 2}
    assert burst_check(acked, "x2", {"x0": 1, "x1": 2}) is None
    assert burst_check(acked, "x2", {"x0": 1, "x1": 2, "x2": 3}) is None
    assert "lost" in burst_check(acked, "x2", {"x0": 1})
    assert "lost" in burst_check(acked, "x2", {"x0": 1, "x1": 9})
    assert "never sent" in burst_check(acked, "x2", {"x0": 1, "x1": 2, "x9": 4})
    assert len({ORLA, BRAM, CYRUS, BURST}) == 4 and all(len(p) == 18 for p in (ORLA, BRAM, CYRUS, BURST))
    assert rules(ORLA) == "r-" + "a1" * 8 and rules(ROOM) == "r-everyone"
    print("self-test ok")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--new")
    p.add_argument("--old")
    p.add_argument("--model", help="the MiniLM model's directory (model.onnx, tokenizer.json)")
    p.add_argument("--rounds", type=int, default=10)
    p.add_argument("--out")
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    self_test() if a.self_test else count(a) if a.new and a.old else p.error("--new and --old, or --self-test")
