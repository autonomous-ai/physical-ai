#!/usr/bin/env python3
"""Tests for the dashboard's parts that run without a lamp: the Turns rows (turns.py), the Brain view
(boxes.py), the journal rules (journal_filter.py), the lamp side's field lists (lamp_loop.py), how the lamp is reached (serve.py), and that
no word can reach the page.

    python3 -B -I dash-test.py
"""
import http.client
import os
import re
import sys
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import boxes  # noqa: E402
import journal_filter  # noqa: E402
import lamp_loop  # noqa: E402
import serve  # noqa: E402
import turns  # noqa: E402

T0 = 1_766_300_000_000        # a lamp time, in ms
# What a string on the page may look like: an id, a code, a name, an act. No spaces: a sentence can't pass.
SAFE = re.compile(r"^[A-Za-z0-9_.:@/-]{0,64}$")


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for k, v in value.items():
            yield k
            yield from strings(v)
    elif isinstance(value, (list, tuple)):
        for v in value:
            yield from strings(v)


def a_called_line(t):
    """A line said to the lamp by its name, which the mind answers, nods to, and is cut in on."""
    t.journal({"k": "woke", "at": T0 + 300, "score": 0.91})
    t.field("name/heard", T0 + 320, {"score": 0.874})
    t.field("hearing/line", T0, {"line": "v-7", "final": False, "called": {"open": False, "why": None}, "start_us": 1})
    t.field("hearing/line", T0 + 400, {"line": "v-7", "final": False, "called": {"open": True, "why": "name"}})
    t.field("hearing/line", T0 + 2000, {"line": "v-7", "final": True, "called": {"open": True, "why": "name"}})
    t.journal({"k": "heard", "at": T0 + 2100, "request": 41, "words": 6, "last_ms": 80})
    t.journal({"k": "verdict", "at": T0 + 2110, "request": 41, "played": True, "reason": "hey_lamp"})
    # the mind names the line by its own id, h-3: it came 2150 ms after the line began
    t.journal({"k": "mline", "at": T0 + 2150 + 2600, "line": "h-3", "ended": "cut", "first_ms": 700, "end_ms": 2600, "acts": 1})
    t.field("mind/decision", T0 + 2900, {"id": "d-3", "cause": "line", "cause_id": "h-3",
                                         "acts": [{"actor": "body", "verb": "move", "setting": "nod"}], "said": True})
    t.field("robot/outcome", T0 + 3300, {"ask": "d-3-1", "cause": "d-3", "who": "body", "what": "move.nod", "outcome": "did", "took_ms": 380})
    t.field("robot/outcome", T0 + 4700, {"ask": "d-3-say", "cause": "d-3", "who": "voice", "what": "say", "outcome": "cut", "by": "person"})
    t.journal({"k": "first", "at": T0 + 2900, "request": 41, "ms": 640, "fixed": False})


class TurnRows(unittest.TestCase):
    def test_a_called_line_has_every_column(self):
        t = turns.Turns()
        a_called_line(t)
        rows = t.snapshot(T0 + 5000)["lines"]
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual(r["at"], T0)
        self.assertEqual(r["wake"], 0.91)                   # the highest score near the line, bus or journal
        self.assertEqual(r["call"], "name")
        self.assertEqual(r["mind"]["said"], True)
        self.assertEqual(r["mind"]["join"], "time")         # h-3 is not v-7: joined by time, and it says so
        self.assertEqual(r["first"], {"ms": 640, "from": "voice", "fixed": False})
        self.assertEqual([(a["what"], a["outcome"]) for a in r["acts"]], [("move.nod", "done"), ("say", "cut")])
        self.assertTrue(r["cut"])
        self.assertEqual(r["cut_why"], "person")              # the voice's outcome names who cut it

    def test_the_mind_by_id_when_the_ids_carry_over(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-9", "final": True, "called": {"open": True, "why": "window"}})
        t.field("mind/decision", T0 + 900, {"id": "d-9", "cause": "line", "cause_id": "v-9", "acts": [], "said": False, "quiet": "model_empty"})
        r = t.snapshot()["lines"][0]
        self.assertEqual(r["call"], "window")
        self.assertEqual(r["mind"], {"id": "d-9", "said": False, "quiet": "model_empty", "join": "id"})
        self.assertEqual(r["join"], "id")

    def test_a_line_not_said_to_the_lamp(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-1", "final": True, "called": {"open": False, "why": None}})
        t.journal({"k": "heard", "at": T0 + 100, "request": 5, "words": 3, "last_ms": 50})
        t.journal({"k": "verdict", "at": T0 + 120, "request": 5, "played": False, "reason": "not_called"})
        r = t.snapshot()["lines"][0]
        self.assertEqual(r["call"], "none")
        self.assertEqual(r["mind"], {"held": "not_called"})
        self.assertIsNone(r["wake"])
        self.assertEqual(r["acts"], [])
        self.assertIsNone(r["cut"])

    def test_called_by_the_words(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-2", "final": True, "called": {"open": False}})
        t.journal({"k": "heard", "at": T0 + 100, "request": 6, "words": 4, "last_ms": 50})
        t.journal({"k": "verdict", "at": T0 + 120, "request": 6, "played": True, "reason": "text_called"})
        self.assertEqual(t.snapshot()["lines"][0]["call"], "words")

    def test_a_line_still_being_said(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-3", "final": False, "called": {"open": False}})
        r = t.snapshot()["lines"][0]
        self.assertFalse(r["final"])
        self.assertIsNone(r["call"])                        # not "none" until the line is over

    def test_newest_first_and_bounded(self):
        t = turns.Turns()
        for n in range(turns.KEEP_LINES + 5):
            t.field("hearing/line", T0 + n * 1000, {"line": "v-%d" % n, "final": True, "called": {"open": False}})
        rows = t.snapshot()["lines"]
        self.assertEqual(len(rows), turns.KEEP_LINES)
        self.assertEqual(rows[0]["line"], "v-%d" % (turns.KEEP_LINES + 4))
        self.assertEqual([r["at"] for r in rows], sorted((r["at"] for r in rows), reverse=True))

    def test_a_re_read_adds_nothing(self):
        t = turns.Turns()
        a_called_line(t)
        a_called_line(t)                                    # a new session reads the last 15 minutes again
        r = t.snapshot()["lines"][0]
        self.assertEqual(len(r["acts"]), 2)


class OwnStarts(unittest.TestCase):
    def test_an_own_start_waits_then_goes_and_acts(self):
        t = turns.Turns()
        t.kept({"impulses": {"impulses": [{"id": "i-4", "skill": "stretch", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-4", "verdict": "wait", "why": "someone_speaking", "to": "skill"})
        t.field("policy/decisions", T0 + 1000, {"impulse": "i-4", "verdict": "wait", "why": "someone_speaking", "to": "skill"})
        t.field("policy/decisions", T0 + 9000, {"impulse": "i-4", "verdict": "go", "why": "open", "to": "skill"})
        t.field("robot/outcome", T0 + 12000, {"ask": "s-4", "cause": "i-4", "who": "skills", "what": "stretch", "outcome": "dropped", "by": "person"})
        own = t.snapshot()["own"]
        self.assertEqual(len(own), 1)
        o = own[0]
        self.assertEqual((o["skill"], o["kind"], o["from"]), ("stretch", "own", "skills"))
        self.assertEqual((o["verdict"], o["went_at"], o["verdicts"]), ("go", T0 + 9000, 2))   # a repeated wait is one
        self.assertEqual([(a["what"], a["outcome"]) for a in o["acts"]], [("stretch", "refused")])

    def test_a_moment_the_mind_words(self):
        t = turns.Turns()
        t.kept({"mood_impulses": {"impulses": [{"id": "i-5", "skill": "company", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-5", "verdict": "go", "why": "open", "to": "mind"})
        t.field("mind/decision", T0 + 800, {"id": "d-5", "cause": "moment", "cause_id": "i-5", "acts": [], "said": True})
        t.field("robot/outcome", T0 + 2500, {"ask": "d-5-say", "cause": "d-5", "who": "voice", "what": "say", "outcome": "did"})
        o = t.snapshot()["own"][0]
        self.assertEqual(o["from"], "mood")
        self.assertEqual(o["mind"], {"id": "d-5", "said": True, "quiet": None})
        self.assertEqual([a["outcome"] for a in o["acts"]], ["done"])


class NoWords(unittest.TestCase):
    def test_every_string_on_the_turns_page_is_an_id_or_a_code(self):
        t = turns.Turns()
        a_called_line(t)
        t.kept({"impulses": {"impulses": [{"id": "i-4", "skill": "stretch", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-4", "verdict": "go", "why": "open", "to": "skill"})
        for s in strings(t.snapshot(T0)):
            self.assertRegex(s, SAFE)

    def test_the_lamp_side_never_reads_who_or_words(self):
        for topic, rules in lamp_loop.FIELDS.items():
            for key in rules:
                self.assertNotIn(key, ("words", "text", "line_text", "said_text"), topic)
        # hearing/line's `who` is a person's slot: never read. robot/outcome's `who` is the actor, a closed list.
        self.assertNotIn("who", lamp_loop.FIELDS["hearing/line"])
        self.assertIsNone(lamp_loop.FIELDS["robot/outcome"]["who"]("someone"))
        self.assertNotIn("mind/thread", lamp_loop.FIELDS)
        for name in ("hearing/line", "name/heard", "mind/decision", "robot/outcome", "policy/decisions"):
            self.assertIn(name, lamp_loop.FIELDS)
        self.assertIn("mood/impulses", lamp_loop.STATUS_TOPICS)
        self.assertIsNone(lamp_loop._id("a sentence with words"))

    def test_a_journal_line_gives_codes_and_numbers_never_its_text(self):
        r = journal_filter.reduce
        self.assertIsNone(r("1766300000.5 pai-voice: the person said: turn on the light please"))
        v = r("1766300000.5 pai-voice: request 41: its answer is held back: something nobody wrote a rule for")
        self.assertEqual((v["played"], v["reason"]), (False, "other"))
        for ev in (v, r("1766300000.5 pai-name: heard its name: score=0.874")):
            for s in strings(ev):
                self.assertRegex(s, SAFE)


class MindJournal(unittest.TestCase):
    def test_a_line_with_the_models_rounds(self):
        ev = journal_filter.reduce("1766300000.5 pai-mind: line h-12: whole; first words 640 ms, the end 2100 ms "
                                   "after it came; 2 acts; model 1: asked at 40 ms, begun at 400 ms, done at 2000 ms; "
                                   "model 2: asked at 2010 ms, not begun, not done")
        self.assertEqual((ev["k"], ev["line"], ev["ended"], ev["first_ms"], ev["end_ms"], ev["acts"]),
                         ("mline", "h-12", "whole", 640, 2100, 2))
        self.assertEqual(ev["rounds"], [[40, 400, 2000], [2010, None, None]])

    def test_a_line_with_no_words(self):
        ev = journal_filter.reduce("1766300000.5 pai-mind: line h-13: no_words; first words none, the end 3 ms after it came; 0 acts")
        self.assertEqual((ev["ended"], ev["first_ms"], ev["rounds"]), ("no_words", None, []))

    def test_the_minds_own_format_is_what_the_rule_reads(self):
        """The mind's format string, read from its source, still has the parts the rule reads."""
        src = os.path.join(HERE, "..", "..", "crates", "mind", "src", "lib.rs")
        if not os.path.exists(src):
            self.skipTest("no mind crate beside this tool")
        with open(src) as f:
            text = f.read()
        self.assertIn('"pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}"', text)
        self.assertIn('"; model {}: {}, {}, {}"', text)
        with open(os.path.join(HERE, "..", "..", "crates", "mind", "src", "bus_door.rs")) as f:
            self.assertIn('"pai-mind: decision {} for {}: said {}, quiet {}"', f.read())


class Reaching(unittest.TestCase):
    def test_lamp_locks_settings(self):
        argv = serve.ssh_argv("lamp-XXXX", env={})
        self.assertEqual(argv[0], "ssh")
        self.assertIn("BatchMode=yes", argv)
        self.assertEqual(argv[-1], "orangepi@lamp-XXXX.local")
        argv = serve.ssh_argv("lamp-XXXX", env={"PAI_SSH": "ssh -q", "PAI_SSH_OPTS": "-J gate", "PAI_USER": "pi"})
        self.assertEqual(argv, ["ssh", "-q", "-J", "gate", "pi@lamp-XXXX.local"])

    def test_a_whole_command(self):
        self.assertEqual(serve.ssh_argv("lamp-XXXX", "ssh -i key me@host"), ["ssh", "-i", "key", "me@host"])

    def test_the_host_never_reaches_a_page_or_a_log(self):
        serve.ssh_argv("lamp-XXXX", "ssh me@192.0.2.7")
        self.assertNotIn("192.0.2.7", serve.redact("ssh: connect to host 192.0.2.7 port 22: timed out"))

    def test_the_remote_command_leaves_the_voice_alone(self):
        serve.STAYS = ["a/b"]
        cmd = serve.remote_command()
        self.assertIn("sudo -n -u pai /usr/bin/python3 -u - --exclude voice/ --exclude mic2/ --stay a/b", cmd)

    def test_no_loop_without_the_stays_list(self):
        serve.STAYS = []
        with self.assertRaises(ValueError):
            serve.remote_command()

    def test_the_stays_list_is_pai_msgs_own_and_whole(self):
        """Read from this checkout's pai_msgs: every entry resolved to a topic (the crates' stay-home tests keep
        those names out of tool files, so this test checks shape and count, not names)."""
        lib = os.path.join(HERE, "..", "..", "crates", "msgs", "src", "lib.rs")
        if not os.path.exists(lib):
            self.skipTest("no pai_msgs beside this tool")
        stays = serve.stays_on_the_lamp()
        with open(lib) as f:
            block = re.search(r"pub const STAYS_ON_THE_LAMP: &\[&str\] = &\[(.*?)\];", f.read(), re.S).group(1)
        self.assertEqual(len(stays), len([e for e in block.split(",") if e.strip()]))
        for topic in stays:
            self.assertRegex(topic, r"^[a-z0-9_]+(/[a-z0-9_]+)+$")
        self.assertEqual(len(set(stays)), len(stays))


    def test_the_lock_decides(self):
        with tempfile.TemporaryDirectory() as d:
            lock = os.path.join(d, "lamp-lock.sh")
            old = serve.LOCK_SCRIPT
            serve.LOCK_SCRIPT = lock
            try:
                for rc, state in ((0, "free"), (1, "held"), (3, "unknown")):
                    with open(lock, "w") as f:
                        f.write("exit %d\n" % rc)
                    self.assertEqual(serve.lock_state("lamp-XXXX"), state)
            finally:
                serve.LOCK_SCRIPT = old


class Serving(unittest.TestCase):
    def test_only_the_loopback_names(self):
        server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for host, code in (("127.0.0.1:%d" % serve.PORT, 404), ("localhost:%d" % serve.PORT, 404),
                               ("rebound.example:%d" % serve.PORT, 403), ("127.0.0.1:1", 403)):
                c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
                c.request("GET", "/nothing", headers={"Host": host})
                self.assertEqual(c.getresponse().status, code, host)
                c.close()
        finally:
            server.shutdown()
            server.server_close()

    def test_the_turns_rows_are_never_saved(self):
        with tempfile.TemporaryDirectory() as d:
            hub = serve.Hub.__new__(serve.Hub)
            hub.cond, hub.saved_at = threading.Condition(), 0
            hub.snapshot = {"topics": [1], "turns": {"lines": [{"at": 1}]}}
            old = serve.STATE, serve.REPLAY
            serve.STATE, serve.REPLAY = d, None
            try:
                hub.save_last(force=True)
            finally:
                serve.STATE, serve.REPLAY = old
            with open(os.path.join(d, "last.json")) as f:
                self.assertNotIn("turns", f.read())


# A small design in the doc's own form: three boxes, a topic arrow, an ask arrow and one going back.
SMALL = """# x

## 2. How the parts work together

```mermaid
flowchart LR
    S["Senses: pai-eyes"] -->|features| W["The world: pai-world"]
    W -.->|asks| X["Actors: pai-body"]
    X -->|how it went| W
```
"""


def a_snapshot(links=(), asks=(), senders=None, programs=None):
    return {"links": [dict({"flag": "design", "rate": None, "age": None}, **l) for l in links],
            "asks": [dict({"flag": "design", "n": 0, "age": None}, **a) for a in asks],
            "topics": senders or {}, "programs": programs or {}}


class TheDiagram(unittest.TestCase):
    def test_the_boxes_and_arrows_are_the_designs_and_every_program_has_a_box(self):
        repo = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
        sys.path.insert(0, os.path.join(repo, "os", "tools", "brain-v3-design"))
        try:
            import brain_design
            programs = list(brain_design.design(repo)["programs"])
        finally:
            sys.path.pop(0)
        with open(os.path.join(repo, "os", "docs", "brain-v3.md")) as f:
            d = boxes.drawing(f.read(), programs)
        self.assertEqual(d["unplaced"], [], "a program of the design is in no box: place it in boxes.PLACED")
        held = {p for b in d["boxes"] for p in b["programs"]}
        self.assertTrue(set(programs) <= held)
        self.assertGreaterEqual(len(d["boxes"]), 5)
        self.assertTrue(any(e["dashed"] for e in d["edges"]) and any(not e["dashed"] for e in d["edges"]))
        self.assertTrue(all({e["from"], e["to"]} <= {b["id"] for b in d["boxes"]} for e in d["edges"]))

    def test_a_small_design_is_read_with_its_columns_and_its_arrow_back(self):
        d = boxes.drawing(SMALL, ["pai-eyes", "pai-world", "pai-body"], {}, [])
        self.assertEqual([(b["id"], b["title"], b["col"], b["programs"]) for b in d["boxes"]],
                         [("S", "Senses", 0, ["pai-eyes"]), ("W", "The world", 1, ["pai-world"]),
                          ("X", "Actors", 2, ["pai-body"])])
        self.assertEqual([(e["from"], e["to"], e["dashed"], e["back"]) for e in d["edges"]],
                         [("S", "W", False, False), ("W", "X", True, False), ("X", "W", False, True)])
        self.assertEqual(d["unplaced"], [])
        self.assertEqual(boxes.drawing(SMALL, ["pai-eyes", "pai-new"], {}, [])["unplaced"], ["pai-new"])

    def test_a_line_it_cannot_read_is_an_error_not_a_box_dropped(self):
        line = '    X -->|how it went| W'
        for broken in ('    X ~~>|how it went| W', '    X -->|how it went| W["The world', '    X -->|how it went| W -->',
                       '    X -->|how it went|', '    end'):
            with self.assertRaises(ValueError, msg=broken):
                boxes.parse(SMALL.replace(line, broken))
        with self.assertRaises(ValueError):
            boxes.parse(SMALL.replace("flowchart LR", "flowchart LR\n    subgraph lamp"))
        with self.assertRaises(ValueError):
            boxes.parse("# no diagram here")

    def test_a_redrawn_diagram_in_mermaids_other_ways_reads_the_same(self):
        # the design may be redrawn (parallel parts, groups, styling): what it says is read the same way
        redrawn = """# x

## 2. How the parts work together

```mermaid
flowchart TB
    %% a comment
    classDef live fill:#000
    subgraph lamp["On the lamp"]
        direction LR
        S(["Senses: pai-eyes"]):::live
        W{{The world: pai-world}}
    end
    X[Actors: pai-body];
    S -- features --> W
    W -. asks .-> X --> Y("Learning: pai-learn")
    X & Y ==> W
    style X stroke:#f00
    linkStyle 0 stroke:#0f0
```
"""
        d = boxes.parse(redrawn)
        self.assertEqual([(b["id"], b["title"], b["named"], b["group"]) for b in d["boxes"]],
                         [("S", "Senses", ["pai-eyes"], "On the lamp"), ("W", "The world", ["pai-world"], "On the lamp"),
                          ("X", "Actors", ["pai-body"], None), ("Y", "Learning", ["pai-learn"], None)])
        self.assertEqual([(e["from"], e["to"], e["words"], e["dashed"]) for e in d["edges"]],
                         [("S", "W", "features", False), ("W", "X", "asks", True), ("X", "Y", "", False),
                          ("X", "W", "", False), ("Y", "W", "", False)])
        self.assertEqual(boxes.parse(SMALL)["edges"], boxes.parse(SMALL.replace("\n    X", ";\n    X"))["edges"])

    def test_a_box_named_like_a_styling_word_and_arrows_without_spaces_are_read(self):
        # Reviewer 4 on #12225: `graphs` and `directions` were dropped as styling lines; `A-->B` was one id
        head = "## 2. How the parts work together\n\n```mermaid\nflowchart LR\n%s\n```\n"
        for line, edge in [('graphs["g"] --> B["b"]', ("graphs", "B", False)),
                           ('directions["d"] -.-> B["b"]', ("directions", "B", True)),
                           ('A["a"]-->B["b"]', ("A", "B", False)), ('A["a"]-.->B["b"]', ("A", "B", True)),
                           ('A["a"]---B["b"]', ("A", "B", False)), ('A["a"]==>B["b"]', ("A", "B", False)),
                           ('A["a"] ----> B["b"]', ("A", "B", False)), ('my-box["a"] --> B["b"]', ("my-box", "B", False)),
                           ('A["a"]\n    B["b"]\n    A-->B', ("A", "B", False))]:
            d = boxes.parse(head % line)
            self.assertEqual([(e["from"], e["to"], e["dashed"]) for e in d["edges"]], [edge], line)


class LiveBoxes(unittest.TestCase):
    def setUp(self):
        self.d = boxes.drawing(SMALL, ["pai-eyes", "pai-world", "pai-body"], {}, [])

    def edge(self, live, a, b):
        return next(e for e in live["edges"] if (e["from"], e["to"]) == (a, b))

    def test_an_arrow_is_green_amber_or_red_by_its_names(self):
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 9.5, "age": 80},
                 {"t": "room", "w": "pai-eyes", "r": "pai-world", "state": "silent"}]
        live = boxes.live(self.d, a_snapshot(links))
        self.assertEqual(self.edge(live, "S", "W")["colour"], "amber")
        self.assertEqual(self.edge(live, "S", "W")["rate"], 9.5)
        links[1]["state"] = "flowing"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(links)), "S", "W")["colour"], "green")
        for l in links:
            l["state"] = "nopub"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(links)), "S", "W")["colour"], "red")
        # an ask with a live server is good, one with none is not
        asks = [{"s": "act", "c": "pai-world", "p": "pai-body", "state": "idle"}]
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(asks=asks)), "W", "X")["colour"], "green")
        asks[0]["state"] = "notserved"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(asks=asks)), "W", "X")["colour"], "red")

    def test_not_yet_and_not_listened_are_shown_and_never_judged(self):
        today = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 1.0},
                 {"t": "old", "w": "pai-eyes", "r": "pai-world", "state": "nopub", "flag": "today"}]
        e = self.edge(boxes.live(self.d, a_snapshot(today)), "S", "W")
        self.assertEqual((e["colour"], e["judged"]), ("green", 1), "today's way is listed, never judged")
        self.assertTrue(next(n for n in e["names"] if n["n"] == "old")["today"])
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "awaited"},
                 {"t": "hidden/x", "w": "pai-eyes", "r": "pai-world", "state": "nopub", "rate": 3.0, "age": 5}]
        e = self.edge(boxes.live(self.d, a_snapshot(links), private=["hidden/"]), "S", "W")
        self.assertEqual((e["colour"], e["judged"]), ("none", 0))
        self.assertEqual({n["n"]: (n["state"], n["rate"], n["age"]) for n in e["names"]},
                         {"faces": ("awaited", None, None), "hidden/x": ("unseen", None, None)})

    def test_a_box_lights_for_two_seconds_after_its_program_publishes(self):
        senders = {"faces": {"senders": {"pai-eyes": {"rate": 2.0, "age": 1500, "n": 9}}}}
        progs = {"pai-eyes": {"unit": "pai-eyes.service", "a": "active", "s": "running"}}
        live = boxes.live(self.d, a_snapshot(senders=senders, programs=progs))
        s = next(b for b in live["boxes"] if b["id"] == "S")
        self.assertTrue(s["lit"])
        self.assertEqual(s["chips"][0]["run"], "running")
        senders["faces"]["senders"]["pai-eyes"]["age"] = 2500
        s = next(b for b in boxes.live(self.d, a_snapshot(senders=senders))["boxes"] if b["id"] == "S")
        self.assertFalse(s["lit"])
        self.assertEqual(s["chips"][0]["run"], "not on this lamp")

    def test_a_box_lists_what_goes_in_and_out_and_nothing_a_message_says(self):
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 2.0, "age": 40,
                  "why": "a sentence that must not reach the page"}]
        live = boxes.live(self.d, a_snapshot(links))
        w = next(b for b in live["boxes"] if b["id"] == "W")
        self.assertEqual([(x["n"], x["from"], x["box"], x["rate"]) for x in w["in"]], [("faces", "pai-eyes", "Senses", 2.0)])
        self.assertEqual(next(b for b in live["boxes"] if b["id"] == "S")["out"][0]["to"], "pai-world")
        # two readers in one box: one line in, the sender's
        two = links + [dict(links[0], r="pai-other", state="silent", rate=None, age=None)]
        d = boxes.drawing(SMALL.replace('"The world: pai-world"', '"The world: pai-world, pai-other"'),
                          ["pai-eyes", "pai-world", "pai-other", "pai-body"], {}, [])
        w = next(b for b in boxes.live(d, a_snapshot(two))["boxes"] if b["id"] == "W")
        self.assertEqual([(x["n"], x["from"], x["state"], x["rate"], x["age"]) for x in w["in"]],
                         [("faces", "pai-eyes", "flowing", 2.0, 40)])
        words = [s for s in strings(live) if not SAFE.match(s)]
        # the design's own words (box titles, arrow labels) are the only strings with spaces
        allowed = {b["title"] for b in self.d["boxes"]} | {b["detail"] for b in self.d["boxes"]} | \
                  {e["words"] for e in self.d["edges"]} | {"not on this lamp", "not running"}
        self.assertEqual([s for s in words if s not in allowed], [])


if __name__ == "__main__":
    unittest.main()
