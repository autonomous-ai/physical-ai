#!/usr/bin/env python3
"""Days later, does memory still hand the mind the right day? Bars and what is not covered: README.md beside this file.

    python3 -I days.py --binary PAI_MEMORY [--model DIR] [--out FILE] [--show N]
    python3 -I days.py --self-test

Plants an invented month in `pai-memory --memory-days` over its own socket (one JSON line per request), then asks it
what pai-mind's `recall` asks (os/crates/mind/src/bus_door.rs `recall_ask`, `found_for`) for questions about a day,
a week, or an old thing, and scores what would be handed to the model. Every name and word is invented. No network,
no lamp, no LLM: the day a question names is worked out here, as the model does with the date it is told.
"""
import argparse
import calendar
import json
import os
import pathlib
import random
import shutil
import signal
import socket
import subprocess
import tempfile
import time

DAY = 86_400_000
HOUR = 3_600_000
ORLA, BRAM, CYRUS = ("p-" + pair * 8 for pair in ("a1", "b2", "c3"))
ROOM = None  # the room: no person in the ask, as pai-mind sends it when nobody known speaks
ASKERS = (ORLA, BRAM, CYRUS, ROOM)
NAME = {ORLA: "Orla", BRAM: "Bram", CYRUS: "Cyrus", ROOM: "room"}
MONTH = 30  # days back from today the month covers (1 = yesterday)
EMPTY = (11, 18, 25)  # days back on which nobody said anything at all
KEPT_ON = (2, 9, 16)  # days back on which each person also had a thing kept
FILLERS = 10  # everyday lines a speaker says each day besides the day's own thing
# pai-mind's recall (bus_door.rs RECALL_ENTRIES, RECALL_BYTES, recall_ask).
RECALL = {"op": "recall", "with_room": True, "fused": True, "limit": 200, "max_bytes": 32 * 1024,
          "recall_v2": True, "stem": True, "told_first": True}
MODEL_SHA256 = "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452"
TOKENIZER_SHA256 = "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"
# The product unit's switches that touch what is kept or read (os/deploy/product/pai-memory.service).
ENV = {"PAI_MEMORY_TIERS": "shadow", "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_ABOUT_ME_MORE": "on",
       "PAI_MEMORY_ABOUT_ME_THREADS": "on"}

ADJ = ["copper", "striped", "wobbly", "velvet", "brass", "frosted", "tartan", "hollow", "amber", "crooked", "linen",
       "silver"]
NOUN = ["teapot", "ladder", "umbrella", "compass", "kite", "accordion", "hammock", "telescope", "saddle", "birdcage",
        "anchor", "typewriter"]
VERB = ["found", "mended", "painted", "bought", "lost", "sold", "borrowed", "wrapped", "polished", "hid"]
PLACE = ["at the harbour", "behind the bakery", "in the attic", "at the market", "by the canal", "in the orchard",
         "at the station", "under the bridge", "in the shed", "at the library"]
# Topics everyone keeps mentioning: the newer, weaker matches of #9762.
# Three, so each is mentioned 300+ times after its old thing: more than pai-mind's 200 entries could carry.
TOPICS = ["kayak", "violin", "greenhouse"]
CHATTER = ["the {t} club was busy again", "I keep thinking about the {t}", "somebody asked about the {t} today",
           "the {t} weather is back", "we talked about the {t} over lunch", "no news on the {t}",
           "the {t} thing again, honestly", "a {t} advert on the bus", "maybe the {t} next week",
           "my neighbour mentioned the {t}"]
# Old things, each on a topic of the chatter: (person, days back, kept or said, words, the words a question uses).
OLD = [(ORLA, 27, "kept", "Orla's kayak is called Puffin", "kayak name"),
       (ORLA, 23, "said", "my violin came from my grandmother in Tallow", "violin grandmother"),
       (ORLA, 29, "kept", "Orla's greenhouse grows only blue tomatoes", "greenhouse tomatoes"),
       (BRAM, 24, "said", "my violin teacher is Mrs Quillon", "violin teacher"),
       (BRAM, 28, "kept", "Bram's kayak has a fish painted on the bow", "kayak painted"),
       (BRAM, 22, "kept", "Bram built the greenhouse door from old windows", "greenhouse door"),
       (CYRUS, 28, "kept", "Cyrus keeps the greenhouse key behind the clock", "greenhouse key"),
       (CYRUS, 26, "said", "I tipped the kayak over at the weir", "kayak weir"),
       (CYRUS, 21, "kept", "Cyrus's violin case is in the cellar", "violin case")]
KINDS = ["yesterday", "days_3_7", "days_8_30", "weekday", "week", "nothing", "older_after_newer"]


def day(ms):
    return time.strftime("%Y-%m-%d", time.gmtime(ms / 1000))


def month(today):
    """The invented month: [(at_unix_ms, asker, kind, text, matters)], and the day's own thing of each asker and day.
    `matters` is False for the everyday chatter, which no question asks for."""
    rng = random.Random(13091)
    things = [f"{a} {n}" for a in ADJ for n in NOUN]
    rng.shuffle(things)
    plan, own = [], {}
    for back in range(MONTH, 0, -1):
        if back in EMPTY:
            continue
        base = today - back * DAY
        for i, who in enumerate(ASKERS):
            thing = things.pop()
            text = f"I {rng.choice(VERB)} the {thing} {rng.choice(PLACE)}"
            own[(who, back)] = (text, thing)
            at = base + (8 + i) * HOUR
            plan.append((at, who, "said", text, True))
            for n in range(FILLERS):
                line = CHATTER[n].format(t=rng.choice(TOPICS))
                plan.append((at + (n + 1) * 600_000 + i * 60_000, who, "said", line, False))
            if who is not ROOM and back in KEPT_ON:
                plan.append((base + 20 * HOUR + i * 60_000, who, "kept",
                             f"{NAME[who]} wants to remember the {thing}", True))
    for who, back, kind, text, _ in OLD:
        plan.append((today - back * DAY + 18 * HOUR, who, kind, text, True))
    return sorted(plan, key=lambda one: one[0]), own


def questions(today, plan, own):
    """[(kind, label, asker, words, (from, to) or None, expected texts)]: what pai-mind's `recall` would carry."""
    out = []

    def facts(who, backs):
        """Everything this asker said or had kept on those days that a question about them should bring."""
        days = {day(today - b * DAY) for b in backs}
        return [t for at, w, _, t, matters in plan if w == who and matters and day(at) in days]

    def dated(kind, label, backs):
        span = (day(today - max(backs) * DAY), day(today - min(backs) * DAY))
        for who in ASKERS:
            expect = facts(who, backs)
            out.append((kind, f"{label} {NAME[who]}", who, "", span, expect))
            hit = next((b for b in sorted(backs) if (who, b) in own), None)
            if hit is not None:  # the same, asked with the words of one of those days' things
                out.append((kind, f"{label} {NAME[who]} words", who, own[(who, hit)][1], span, [own[(who, hit)][0]]))
            else:  # nothing then: asked with words that were said on another day
                out.append((kind, f"{label} {NAME[who]} words", who, own[(who, 2)][1], span, []))

    dated("yesterday", "yesterday", [1])
    for b in range(3, 8):
        dated("days_3_7", f"{b} days ago", [b])
    for b in range(8, MONTH + 1):
        if b not in EMPTY:
            dated("days_8_30", f"{b} days ago", [b])
    names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    for b in range(2, 9):  # "on Tuesday": the last one before yesterday
        dated("weekday", f"on {names[time.gmtime((today - b * DAY) / 1000).tm_wday]}", [b])
    for start in (1, 8, 15, 22):  # "last week", "the week before", ...
        dated("week", f"the week {start}-{start + 6} days ago", list(range(start, start + 7)))
    for b in EMPTY:
        dated("nothing", f"{b} days ago (nothing)", [b])
    for who, back, kind, text, words in OLD:
        out.append(("older_after_newer", f"{NAME[who]} {words} ({back} days ago)", who, words, None, [text]))
    return out


def handed(reply):
    """The entries pai-mind's `recalled_line` turns into lines for the model (kept, or an exchange with words)."""
    entries = reply.get("entries") or []
    return [e for e in entries if (e.get("kind") == "kept" and e.get("text"))
            or (e.get("kind") == "exchange" and (e.get("heard") or e.get("said")))]


def score(kind, span, expect, reply):
    """(right, why): every expected thing handed over; for a span, nothing from outside it; nothing at all for a day
    with nothing (pai-mind then says nothing_found, remembered.rs `told`)."""
    if reply.get("ok") is False:
        return False, f"refused: {reply.get('error')}"
    got = handed(reply)
    texts = [e.get("text") or e.get("heard") or "" for e in got]
    missing = [t for t in expect if t not in texts]
    stray = [(day(e["at_unix_ms"]), texts[i]) for i, e in enumerate(got)
             if span and not span[0] <= day(e.get("at_unix_ms", 0)) <= span[1]]
    if kind == "nothing" and got:
        return False, f"{len(got)} things handed for a day with nothing, first {stray[:1] or texts[:1]}"
    if missing:
        where = f"; {len(got)} handed" + (f", {len(stray)} from other days" if stray else "")
        return False, f"missing {missing[:2]}{where}"
    if stray:
        return False, f"{len(stray)} from other days, first {stray[0]}"
    return True, ""


class Memory:
    def __init__(self, root, binary):
        self.root, self.sock = pathlib.Path(root), pathlib.Path(root) / "m.sock"
        err = open(self.root / "stderr", "wb")
        self.proc = subprocess.Popen([str(binary), "--dir", str(self.root / "store"), "--socket", str(self.sock),
                                      "--keep-days", "30", "--utc-offset-minutes", "0", "--memory-days"],
                                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err,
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
                    raise RuntimeError(f"not ready in 20 s: {self.stderr()}")
                time.sleep(0.02)

    def stderr(self):
        return (self.root / "stderr").read_text(errors="replace")

    def ask(self, request):
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(30)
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


def recall_ask(who, words, span):
    """bus_door.rs `recall_ask`, and `found_for`'s second ask (the one whose answer is handed over)."""
    ask = dict(RECALL)
    if words:
        ask["query"] = words
    if who is not ROOM:
        ask["person"] = who
    if span:
        ask["day_from"], ask["day_to"] = span
    return ask


def plant(m, plan):
    for at, who, kind, text, _ in plan:
        if kind == "kept":
            m.must({"op": "remember", "person": who or "everyone", "at_unix_ms": at, "text": text,
                    "source_ids": []})
        else:
            ask = {"op": "append", "at_unix_ms": at, "heard": text, "said": "Noted."}
            if who is not ROOM:
                ask["person"] = who
            m.must(ask)


def count(args):
    if args.model:
        ENV.update({"PAI_MEMORY_SEMANTIC_MODEL": str(pathlib.Path(args.model).resolve()),
                    "PAI_MEMORY_SEMANTIC_MODEL_SHA256": MODEL_SHA256,
                    "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": TOKENIZER_SHA256})
    else:
        ENV.pop("PAI_MEMORY_SEMANTIC_MODEL", None)
    today = int(time.time() * 1000) // DAY * DAY
    plan, own = month(today)
    root = pathlib.Path(tempfile.mkdtemp(prefix="md-", dir="/tmp"))
    result = {"binary": str(pathlib.Path(args.binary).resolve()), "model": args.model, "today": day(today),
              "planted": len(plan), "kinds": {}, "misses": []}
    m = None
    try:
        m = Memory(root, args.binary)
        said = next((line for line in m.stderr().splitlines() if "semantic" in line), None)
        result["semantic"] = said
        if args.model and said != "pai-memory: semantic backend=local":
            raise SystemExit(f"VOID: --model given, yet memory says {said!r}")
        plant(m, plan)
        for kind, label, who, words, span, expect in questions(today, plan, own):
            ask = recall_ask(who, words, span)
            if words:  # found_for: the words' answer first, then the same without words_first
                m.ask({**ask, "words_first": True})
            reply = m.ask(ask)
            right, why = score(kind, span, expect, reply)
            tally = result["kinds"].setdefault(kind, {"right": 0, "of": 0, "most_handed": 0, "most_bytes": 0})
            tally["of"] += 1
            tally["right"] += right
            # How near the handover came to pai-mind's cap (200 entries, 32 KiB): a pass far under it says less.
            tally["most_handed"] = max(tally["most_handed"], len(handed(reply)))
            tally["most_bytes"] = max(tally["most_bytes"], len(json.dumps(reply.get("entries") or [])))
            if not right:
                result["misses"].append({"kind": kind, "question": label, "why": why})
        if day(int(time.time() * 1000)) != day(today):
            result["void"] = "the UTC day changed during the run"
    finally:
        if m:
            m.proc.send_signal(signal.SIGTERM)
            m.proc.wait(10)
        shutil.rmtree(root, ignore_errors=True)
    for kind in KINDS:
        t = result["kinds"].get(kind, {"right": 0, "of": 0})
        print(f"{kind:18} {t['right']:3} of {t['of']:3}  most handed {t.get('most_handed')} entries,"
              f" {t.get('most_bytes')} B", flush=True)
    for miss in result["misses"][:args.show]:
        print(" miss", miss["kind"], "|", miss["question"], "|", miss["why"], flush=True)
    text = json.dumps(result, indent=1, ensure_ascii=False)
    pathlib.Path(args.out).write_text(text + "\n") if args.out else None


def self_test():
    today = 1_900_000_000_000 // DAY * DAY
    plan, own = month(today)
    days = {day(at) for at, *_ in plan}
    assert all(day(today - b * DAY) not in days for b in EMPTY)
    assert len(days) == MONTH - len(EMPTY) and max(days) == day(today - DAY)
    qs = questions(today, plan, own)
    kinds = {k for k, *_ in qs}
    assert kinds == set(KINDS), kinds
    for kind, label, who, words, span, expect in qs:
        if kind == "nothing":
            assert expect == [], label
        elif kind == "older_after_newer":
            assert span is None and len(expect) == 1
        elif not words:
            assert expect, label  # every day asked about outside EMPTY has its own thing
    y = [q for q in qs if q[1] == "yesterday Orla"][0]
    assert y[5][0] == own[(ORLA, 1)][0] and y[4] == (day(today - DAY),) * 2
    assert any("Orla wants to remember" in t for q in qs if q[2] == ORLA and q[4] == (day(today - 2 * DAY),) * 2
               and not q[3] for t in q[5])
    assert any("Mrs Quillon" in t for q in qs if q[2] == BRAM and q[4] == (day(today - 24 * DAY),) * 2 for t in q[5])
    assert all("club was busy" not in t for q in qs for t in q[5])
    ask = recall_ask(ORLA, "kayak name", ("2026-12-01", "2026-12-07"))
    assert ask["person"] == ORLA and ask["query"] == "kayak name" and ask["limit"] == 200
    assert "person" not in recall_ask(ROOM, "", None) and "query" not in recall_ask(ROOM, "", None)
    span = ("2026-12-02", "2026-12-02")
    at = lambda d: calendar.timegm(time.strptime(d, "%Y-%m-%d")) * 1000 + 9 * HOUR
    ex = lambda t, d: {"kind": "exchange", "heard": t, "at_unix_ms": at(d)}
    assert score("days_8_30", span, ["a"], {"entries": [ex("a", "2026-12-02")]}) == (True, "")
    assert not score("days_8_30", span, ["a"], {"entries": [ex("b", "2026-12-02")]})[0]
    assert "other days" in score("days_8_30", span, ["a"], {"entries": [ex("a", "2026-12-02"),
                                                                        ex("c", "2026-12-01")]})[1]
    assert score("nothing", span, [], {"entries": []}) == (True, "")
    assert not score("nothing", span, [], {"entries": [ex("c", "2026-12-01")]})[0]
    assert not score("days_3_7", span, [], {"ok": False, "error": "bad_day"})[0]
    assert score("older_after_newer", None, ["a"], {"entries": [ex("b", "2026-11-01"), ex("a", "2026-10-01")]})[0]
    assert handed({"entries": [{"kind": "exchange", "heard": ""}, {"kind": "kept", "text": "x"}]}) == [
        {"kind": "kept", "text": "x"}]
    print("self-test ok")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--binary")
    p.add_argument("--model", help="the MiniLM model's directory (model.onnx, tokenizer.json)")
    p.add_argument("--out")
    p.add_argument("--show", type=int, default=40, help="misses printed")
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    self_test() if a.self_test else count(a) if a.binary else p.error("--binary, or --self-test")
