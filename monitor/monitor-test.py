#!/usr/bin/env python3
"""Tests for Robot Monitor's parts that run without a robot: the journal rules (journal_filter.py), the robot
side's listener (lamp_loop.py), how the robot is reached and what is served (serve.py), and the 10 minutes kept
in memory (kept.py). moments-test.js tests how they become moments, media-test.py the camera and microphone.

    python3 -B -I monitor/monitor-test.py
"""
import http.client
import os
import re
import shlex
import subprocess
import sys
import json
import tempfile
import threading
import unittest
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import journal_filter  # noqa: E402
import lamp_loop  # noqa: E402
import serve  # noqa: E402
import kept  # noqa: E402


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
        src = os.path.join(HERE, "..", "os", "crates", "mind", "src", "lib.rs")
        if not os.path.exists(src):
            self.skipTest("no mind crate beside this tool")
        with open(src) as f:
            text = f.read()
        self.assertIn('"pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}{no_word}"', text)
        self.assertIn('"; model {}: {}, {}, {}"', text)
        with open(os.path.join(HERE, "..", "os", "crates", "mind", "src", "bus_door.rs")) as f:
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

    def test_its_folder_alone_says_what_is_missing(self):
        self.assertEqual(serve.missing(os.path.join(HERE, "..")), [])
        with tempfile.TemporaryDirectory() as alone:
            self.assertIn("os/crates/msgs/src", serve.missing(alone))

    def test_the_stays_list_is_pai_msgs_own_and_whole(self):
        """Read from this checkout's pai_msgs: every entry resolved to a topic (the crates' stay-home tests keep
        those names out of tool files, so this test checks shape and count, not names)."""
        lib = os.path.join(HERE, "..", "os", "crates", "msgs", "src", "lib.rs")
        if not os.path.exists(lib):
            self.skipTest("no pai_msgs beside this tool")
        stays = serve.stays_on_the_lamp()
        with open(lib) as f:
            block = re.search(r"pub const STAYS_ON_THE_LAMP: &\[&str\] = &\[(.*?)\];", f.read(), re.S).group(1)
        people = [topic for topic in stays if topic.endswith("/")]
        self.assertEqual(len(people), 1)
        stays = [topic for topic in stays if topic not in people]
        self.assertEqual(len(stays), len([e for e in block.split(",") if e.strip()]))
        for topic in stays:
            self.assertRegex(topic, r"^[a-z0-9_]+(/[a-z0-9_]+)+$")
        self.assertEqual(len(set(stays)), len(stays))

        # A type's second topic, by its own constant; one nobody gives is none, so the loop doesn't run without it.
        repo = os.path.join(HERE, "..")
        self.assertIn(serve.named_topic(repo, "HearingLine", "BESIDE"), stays)
        self.assertIsNone(serve.named_topic(repo, "HearingLine", "NOT_THERE"))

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


class TenMinutes(unittest.TestCase):
    def test_it_keeps_ten_minutes_in_memory_and_hands_out_only_what_is_newer(self):
        d = kept.Kept()
        t = 1766460000000
        d.hear(t)
        d.wire([["thought/step", t, {"id": "s-1"}, 7], ["bad"], ["x/y", "late", {}]], t)
        d.journal({"k": "tstep", "at": t + 5, "id": "s-1", "ms": 700}, t + 5)
        d.journal({"k": "no time"}, t + 5)
        items, newest = d.since(0)
        self.assertEqual([json.loads(x)[0] for _, x in items], ["m", "j"])
        self.assertEqual(json.loads(items[0][1]), ["m", "thought/step", t, {"id": "s-1"}, 7])
        self.assertEqual(d.since(newest)[0], [])
        d.wire([["world/state", t + kept.WINDOW_MS + 10, {"people": []}, 8]], t + kept.WINDOW_MS + 10)
        self.assertEqual([json.loads(x)[1] for _, x in d.since(0)[0]], ["world/state"])
        d.wire([["memory/forgot", t + kept.WINDOW_MS + 20, {}, 9]], t + kept.WINDOW_MS + 20)
        self.assertEqual([json.loads(x)[1] for _, x in d.since(0)[0]], ["memory/forgot"])

    def held(self, d):
        return [json.loads(x)[1] or json.loads(x)[0] for _, x in d.since(0)[0]]

    def test_nothing_from_before_a_forget_stays_however_late_it_comes(self):
        d, t = kept.Kept(), 1766460000000
        d.hear(t)
        d.clocks({"unix_less_mono_ms": 5}, t, t)
        # one batch goes by topic, not by time: a step sent before the forget is listed after it, one sent after it before
        d.wire([["world/state", t + 900, {}], ["memory/forgot_one", t + 500, {}], ["thought/step", t + 200, {}]], t + 1000)
        self.assertEqual(self.held(d), ["o", "memory/forgot_one", "world/state"])
        d.told("voice/line", t + 100, {"text": "said before it"}, t + 2000)           # the slower session
        d.journal({"k": "tstep", "at": t + 300, "id": "s-1"}, t + 2000)
        d.told("voice/line", t + 1500, {"text": "said after it"}, t + 2000)
        self.assertEqual(self.held(d), ["o", "memory/forgot_one", "world/state", "voice/line"])

    def test_each_entry_of_the_one_list_goes_to_the_page_once(self):
        h, less = lamp_loop.Happened(), -1000000                  # this robot began at 1,000,000 ms
        entry = lambda n, at_ms: {"n": n, "kind": "near", "at_us": (at_ms - 1000000) * 1000}
        a_list = lambda ms, *entries, n=None: ["world/state", ms, {"people": [], "happened": {"n": n or max(e["n"] for e in entries), "entries": list(entries)}}, 7]
        numbers = lambda *batch: [[e["n"] for e in w[2]["happened"]["entries"]] for w in h.once(list(batch), less) if "happened" in w[2]]
        e = [entry(n, 1001000 + n) for n in range(6)]
        self.assertEqual(numbers(a_list(1002000, e[1], e[2]), ["x/y", 1, {}, 7]), [[1, 2]])
        self.assertEqual(numbers(a_list(1003000, e[1], e[2])), [])                    # each second, the same: nothing
        self.assertEqual(numbers(a_list(1003100, e[1], e[2], e[3])), [[3]])
        # a list sent after a forget that still holds a line from before it, in the batch before the forget's own message
        late = entry(5, 1004200)
        self.assertEqual(numbers(a_list(1004050, e[3], entry(4, 1003900), late), ["memory/forgot", 1004000, {}, 7]), [[5]])
        # a forget took the newest out: the count is where it was, so nothing left comes twice
        self.assertEqual(numbers(a_list(1004500, entry(2, 1004100), n=5)), [])
        self.assertEqual(numbers(["world/state", 1004600, {"happened": {"n": 5, "entries": []}}, 7]), [])
        self.assertEqual(numbers(a_list(1005000, entry(1, 1004900))), [[1]])          # the robot started again, and its count
        # the world itself always goes, without the list when nothing is new; the pages of memory go as their size alone
        world = lambda **more: ["world/state", 1006000, dict({"seq": 9}, **more), 7]
        self.assertEqual(h.once([world(happened={"n": 1, "entries": [entry(1, 1004900)]}, memory={"today": "she likes tea"}, signals={"turn": {}})], less),
                         [world(memory={"bytes": 26})])
        self.assertEqual(h.once([world()], less), [world()])

    def test_nothing_is_kept_while_a_forget_would_not_be_heard(self):
        old, serve.KEPT = serve.KEPT, kept.Kept()
        try:
            d, hub, t = serve.KEPT, serve.Hub(), serve.now_ms()
            d.told("voice/line", t, {}, t)
            self.assertEqual(self.held(d), [])
            hub.set_conn("live", at=t)
            hub.line({"k": "m", "w": [["thought/step", t + 10, {}, 7]]})
            self.assertEqual(self.held(d), ["thought/step"])
            hub.set_conn("connecting")                          # the session ended, whatever ended it
            self.assertEqual(self.held(d), ["x"])               # and the page is told to let go too
            hub.set_conn("down", error="gone")
            hub.line({"k": "m", "w": [["thought/step", t + 20, {}, 7]]})
            self.assertEqual(self.held(d), ["x"])
            hub.set_conn("live", at=t + 5000)
            d.journal({"k": "tstep", "at": t + 15, "id": "s-1"}, t + 5000)   # the journal's own last 15 minutes
            d.told("voice/line", t + 4000, {}, t + 5000)
            self.assertEqual(self.held(d), ["x"])
            hub.line({"k": "m", "w": [["thought/step", t + 5010, {}, 7]]})
            self.assertEqual(self.held(d), ["x", "thought/step"])
        finally:
            serve.KEPT = old

    def test_why_it_failed_stays_until_the_robot_answers(self):
        old, serve.KEPT = serve.KEPT, kept.Kept()
        try:
            hub = serve.Hub()
            told = []
            for state, why in (("connecting", None), ("down", "timed out"), ("connecting", None), ("live", None), ("connecting", None)):
                hub.set_conn(state, error=why)
                told.append(hub.conn["error"])
            self.assertEqual(told, [None, "timed out", "timed out", None, None])
        finally:
            serve.KEPT = old

    def test_a_session_that_ends_takes_everything_with_it(self):
        old = serve.KEPT, serve.SSH, serve.BESIDE_LOCK, serve.STAYS, serve.LAMP, serve.log
        serve.KEPT, serve.BESIDE_LOCK, serve.STAYS, serve.LAMP, serve.log = kept.Kept(), True, ["a/b"], "lamp-test", lambda m: None
        batch = json.dumps({"k": "m", "t": 1000, "w": [["voice/line", 1000, {"text": "words"}, 7]]})
        serve.SSH = [sys.executable, "-c", "import sys, time; sys.stdin.read(); print(%r, flush=True); time.sleep(1)" % batch]
        hub = serve.Hub()
        real, states = hub.set_conn, []

        def seen(state, **more):
            real(state, **more)
            states.append((state, self.held(serve.KEPT)))
            if state == "down":
                hub.stopping = True
        hub.set_conn = seen
        try:
            hub.watch(+1)
            real_now, serve.now_ms = serve.now_ms, lambda: 1000
            try:
                hub.run()
            finally:
                serve.now_ms = real_now
            self.assertEqual(states, [("connecting", []), ("live", []), ("connecting", ["x"]), ("down", ["x"])])
        finally:
            serve.KEPT, serve.SSH, serve.BESIDE_LOCK, serve.STAYS, serve.LAMP, serve.log = old

    def test_the_thread_of_the_talk_is_never_read_even_in_debug(self):
        old = lamp_loop.DEBUG
        try:
            lamp_loop.DEBUG = True
            self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
            lamp_loop.STAYS.add("thought/stepped")
            self.assertIsNone(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None))
        finally:
            lamp_loop.STAYS.discard("thought/stepped")
            lamp_loop.DEBUG = old

    def test_how_an_act_goes_leaves_the_lamp_by_its_known_fields_only(self):
        end = {"id": "e8-2-0", "status": "stopped", "kind": "move", "what": "nod", "asked_by": "h-9", "why": "outranked",
               "by": "body", "began": False, "at_us": 5, "took_ms": 700}
        read = lambda b: lamp_loop.pick(lamp_loop.FIELDS["act/progress"], b)
        self.assertEqual(read(dict(end, text="a line")), end)
        self.assertNotIn("what", read(dict(end, what="Some words, said aloud.")))
        self.assertNotIn("status", read(dict(end, status="did")))
        # A skill's run and an agent's work end there too, and nowhere else.
        for kind in ("skill", "work"):
            self.assertEqual(read(dict(end, kind=kind))["kind"], kind)
        self.assertNotIn("robot/outcome", lamp_loop.FIELDS)

    def test_the_loop_reads_what_stays_on_the_lamp_only_when_this_page_asks(self):
        self.assertFalse(lamp_loop.DEBUG)
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
        lamp_loop.STAYS.add("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None), "stays_on_the_lamp")
        lamp_loop.STAYS.discard("thought/stepped")
        lamp_loop.STAYS.add("some/people/")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "some/people/p_1", "", None), "stays_on_the_lamp")
        self.assertIsNone(lamp_loop.Listener.skip_reason(None, "some/peoples", "", None))
        lamp_loop.STAYS.discard("some/people/")
        old = serve.STAYS
        try:
            serve.STAYS = ["a/b"]
            self.assertTrue(serve.remote_command().endswith(" --stay a/b --debug"))
        finally:
            serve.STAYS = old

    def test_the_two_clocks_are_told_when_they_move_and_once_a_minute(self):
        old = serve.KEPT
        serve.KEPT = kept.Kept()
        try:
            hub, t = serve.Hub(), serve.now_ms() - 120000
            for at, less in ((0, 1000), (2000, 1020), (4000, 1400), (65000, 1400)):       # 20 ms apart: the same
                hub.line({"k": "s", "t": t + at, "mono_ms": t + at - less})
            got = [json.loads(x) for _, x in serve.KEPT.since(0)[0]]
            self.assertEqual([(k[0], k[3]["unix_less_mono_ms"]) for k in got], [("o", 1000), ("o", 1400), ("o", 1400)])
        finally:
            serve.KEPT = old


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

    def test_nothing_from_the_lamp_is_written_down(self):
        """The server keeps no snapshot or file of what the lamp said: only kept.py's memory holds it."""
        self.assertFalse(hasattr(serve.Hub, "save_last"))
        self.assertFalse(hasattr(serve.Hub, "load_last"))




class DoneBar(unittest.TestCase):
    def test_the_services_are_kept_when_they_change_and_once_a_minute(self):
        old = serve.KEPT
        serve.KEPT = kept.Kept()
        try:
            hub = serve.Hub()
            t0 = serve.now_ms() - 120000           # inside the 10 minutes kept
            row = lambda nr, pid: [{"id": "pai-thought.service", "a": "active", "s": "running", "nr": nr, "pid": pid},
                                   {"id": "pai.slice", "a": "active", "s": "active"}]
            hub.line({"k": "s", "t": t0, "units": row(2, 10)})
            hub.line({"k": "s", "t": t0 + 2000, "units": row(2, 10)})      # unchanged: not kept again
            hub.line({"k": "s", "t": t0 + 4000, "units": row(3, 11)})      # a restart
            hub.line({"k": "s", "t": t0 + 65000, "units": row(3, 11)})     # a minute on: kept again
            items, _ = serve.KEPT.since(0)
            got = [json.loads(t) for _, t in items]
            self.assertEqual([k[0] for k in got], ["u", "u", "u"])
            self.assertEqual(got[1][3]["units"], {"pai-thought.service": ["active", "running", 3, 11]})
            self.assertEqual(got[1][3]["nr0"], {"pai-thought.service": 2})   # the first count seen stays the base
            self.assertEqual(got[1][3]["since"], t0)
        finally:
            serve.KEPT = old



class TypeToTheLamp(unittest.TestCase):
    def setUp(self):
        self.server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.old = serve.KEPT, serve.REPLAY, serve.SSH, serve.LAMP, serve.BESIDE_LOCK, serve.lock_state, serve.log
        serve.KEPT, serve.REPLAY, serve.LAMP, serve.BESIDE_LOCK = kept.Kept(), None, "lamp-test", False
        serve.lock_state = lambda lamp: "free"
        self.logged = []
        serve.log = self.logged.append
        # a stand-in for ssh: pai-voice's answer
        serve.SSH = [sys.executable, "-c", "print('{\"accepted\":true,\"line\":\"h-9\",\"request\":41}')"]

    def tearDown(self):
        serve.KEPT, serve.REPLAY, serve.SSH, serve.LAMP, serve.BESIDE_LOCK, serve.lock_state, serve.log = self.old
        self.server.shutdown()
        self.server.server_close()

    def post(self, body, origin=True, header=True, host=None, path="/say"):
        c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=10)
        h = {"Host": host or "127.0.0.1:%d" % serve.PORT, "Content-Type": "application/json"}
        if origin:
            h["Origin"] = "http://127.0.0.1:%d" % serve.PORT
        if header:
            h["X-Robot-Monitor"] = "1"
        c.request("POST", path, body=json.dumps(body), headers=h)
        r = c.getresponse()
        out = r.status, r.read()
        c.close()
        return out

    def test_only_from_this_page(self):
        self.assertEqual(self.post({"text": "hi"}, origin=False)[0], 403)          # a form on another site
        self.assertEqual(self.post({"text": "hi"}, header=False)[0], 403)
        self.assertEqual(self.post({"text": "hi"}, host="rebound.example:%d" % serve.PORT)[0], 403)
        self.assertEqual(self.post({"text": "hi"}, path="/try")[0], 404)

    def test_one_line_of_words(self):
        for bad in ({"text": ""}, {"text": "   "}, {"text": "x" * 301}, {"text": "two\nlines"}, {}, {"text": 5}):
            self.assertEqual(self.post(bad)[0], 400, bad)

    def test_the_line_goes_to_pai_mind_as_one_quoted_word_and_stays_out_of_the_log(self):
        seen = []
        real = serve.subprocess.run
        def run(argv, **kw):
            seen.append(argv[-1])
            return real(argv, **kw)
        serve.subprocess.run = run
        try:
            code, body = self.post({"text": "do a happy wiggle; it's fine"})
        finally:
            serve.subprocess.run = real
        self.assertEqual(code, 200)
        self.assertEqual(json.loads(body), {"accepted": True, "line": "h-9", "request": 41})
        self.assertEqual(seen[0], serve.SAY_COMMAND + " " + serve.shlex.quote('{"text":"do a happy wiggle; it\'s fine"}'))
        self.assertFalse(any("wiggle" in line for line in self.logged), self.logged)

    def test_never_while_a_test_holds_the_lamp(self):
        serve.lock_state = lambda lamp: "held"
        code, body = self.post({"text": "hi"})
        self.assertEqual(code, 502)
        self.assertIn(b"lamp-lock", body)



class WhatIsAskedOfTheRobot(unittest.TestCase):
    def test_a_line_is_typed_by_the_running_minds_own_program_and_by_no_other(self):
        with tempfile.TemporaryDirectory() as d:
            mind = os.path.join(d, "pai-mind")
            stand_in = {"systemctl": "echo 7", "readlink": 'cat "$HERE/exe"', "sudo": 'shift; [ "$1" = readlink ] && exec "$@"; echo "ran $*"'}
            for name, body in stand_in.items():
                with open(os.path.join(d, name), "w") as f:
                    f.write("#!/bin/sh\n%s\n" % body)
                os.chmod(f.name, 0o755)
            for exe, says in ((mind, "ran /proc/7/exe type {}\n"), (mind + " (deleted)", "ran /proc/7/exe type {}\n"),
                              ("/bin/sh", ""), ("", "")):
                with open(os.path.join(d, "exe"), "w") as f:
                    f.write(exe)
                p = subprocess.run(["/bin/sh", "-c", serve.SAY_COMMAND + " {}"], capture_output=True, text=True,
                                   env={"PATH": d + ":/usr/bin:/bin", "HERE": d})
                self.assertEqual((p.stdout, p.returncode), (says, 0 if says else 3), exe)

    def test_what_pai_act_said_is_listened_to_though_no_program_needs_it(self):
        with tempfile.TemporaryDirectory() as root:
            topics = {}
            for name in ("act/turns", "act/now", "memory/forgot_one", "quiet/topic"):
                path = os.path.join(root, name)
                os.makedirs(path)
                topics[name] = (path, None)
            it = lamp_loop.Listener.__new__(lamp_loop.Listener)
            it.lock, it.stopped, it.socks, it.skipped, asked = threading.Lock(), False, {}, {}, []
            it.subscribe = lambda name, *rest: asked.append((name, rest[1:]))
            it.sync(topics, {})
            self.assertEqual(asked, [(name, (False, True)) for name in ("act/turns", "act/now", "memory/forgot_one")])
            self.assertEqual(it.skipped, {"quiet/topic": "nobody_listens"})


class TheOnePage(unittest.TestCase):
    """One address, one page: it asks this server alone, and the server gives nothing else of the folder."""

    def get(self, path):
        c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
        c.request("GET", path, headers={"Host": "127.0.0.1:%d" % serve.PORT})
        r = c.getresponse()
        out = r.status, r.getheader("Content-Type"), r.read()
        c.close()
        return out

    def test_its_files_and_nothing_else_are_served(self):
        server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            code, kind, page = self.get("/")
            self.assertEqual((code, kind), (200, "text/html; charset=utf-8"))
            self.assertIn(b"<title>Robot Monitor</title>", page)
            for path in re.findall(r'(?:src|href)="(/[^"]*)"', page.decode()):
                self.assertEqual(self.get(path)[0], 200, path)
            for path in ("/serve.py", "/README.md", "/debug/events", "/../CLAUDE.md"):
                self.assertEqual(self.get(path)[0], 404, path)
        finally:
            server.shutdown()
            server.server_close()

    def test_no_file_of_it_asks_another_address(self):
        names = [n for n in os.listdir(HERE) if n.endswith((".html", ".css", ".js"))]
        self.assertEqual([n for n in names if n.endswith(".html")], ["page.html"])
        for name in names:
            with open(os.path.join(HERE, name)) as f:
                text = f.read()
            for word in ("http://", "https://", "<iframe"):
                self.assertNotIn(word, text, name)

    def test_the_readme_opens_with_the_one_command(self):
        with open(os.path.join(HERE, "README.md")) as f:
            top = f.read().split("```")
        self.assertLessEqual(top[0].count("\n"), 6)
        self.assertEqual(top[1].split("\n")[1], "pai monitor lamp-XXXX")


H = 480000 * 3600000               # an hour's first ms


class TheDaysRecord(unittest.TestCase):
    """record_loop.py, sent and run as serve.py does, but for the root, on a made-up record."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, rows, hour=480000, end=""):
        with open(os.path.join(self.dir.name, "day.%010d.jsonl" % hour), "w") as f:
            f.write("".join(json.dumps(r) + "\n" for r in rows) + end)

    def packed(self, rows, at=0, whole=False, end=""):
        """As pai-memory writes one since 28 Dec 2026: row by row, and with no end while it is still being written."""
        packs = zlib.compressobj(wbits=31)
        with open(os.path.join(self.dir.name, "day.%013d.jsonl" % (H + at)), "wb") as f:
            for r in [json.dumps(r) + "\n" for r in rows] + [end]:
                f.write(packs.compress(r.encode()) + packs.flush(zlib.Z_SYNC_FLUSH))
            f.write(packs.flush() if whole else b"")

    def ask(self, **ask):
        with open(serve.RECORD_PY) as f:
            script = f.read().replace('"/var/lib/pai-memory/Record"', json.dumps(self.dir.name)).encode()
        cmd = serve.RECORD_COMMAND.replace("sudo -n nice -n 19 ionice -c 3 /usr/bin/python3", shlex.quote(sys.executable))
        self.assertNotIn("sudo", cmd)
        p = subprocess.run(["sh", "-c", cmd], input=b"%d\n%s%s\n" % (len(script), script, json.dumps(ask).encode()),
                           capture_output=True, timeout=20)
        self.assertEqual(p.stderr, b"")
        self.assertEqual(p.stdout.count(b"\n"), 1)
        return json.loads(p.stdout)

    def ids(self, **ask):
        return [(r["id"], r["what"]) for r in self.ask(**ask).get("rows", [])]

    def row(self, id, what, at, by="talker", words=None, **facts):
        return {"id": id, "what": what, "by": by, "at_ms": H + at, "at_us": at * 1000, "facts": facts, "words": words or {}}

    def test_a_line_opens_with_its_decision_its_acts_and_how_they_ended(self):
        self.write([
            self.row("line-7", "verdict", 100, "act"),
            {"what": "part", "by": "talker", "is": "aa", "text": "You are a lamp."},
            self.row("d-1", "asked", 200, cause="line", cause_id="line-7", words={"messages": [{"role": "system", "content": {"part": "aa"}}]}),
            self.row("d-1-a1", "turn", 300, "act", cause="d-1"),
            self.row("x-9", "said", 350, "act", answers="line-7", words={"text": "Hi."}),
            self.row("lit", "light", 360, "act", asked={"cause": "d-1"}),
            self.row("4520", "asked", 5000, "stream", cause="clock"),
        ])
        whole = [("line-7", "verdict"), ("d-1", "asked"), ("d-1-a1", "turn"), ("x-9", "said"), ("lit", "light")]
        for one in ("line-7", "d-1-a1", "x-9", "lit"):
            self.assertEqual(self.ids(id=one, at_ms=H + 300), whole, one)
        got = self.ask(id="line-7", at_ms=H + 300)
        self.assertEqual((got["parts"], got["before_ms"], got["after_ms"]), ({"aa": "You are a lamp."}, None, H + 5000))
        self.assertEqual(self.ids(at_ms=H + 4000), [("4520", "asked")])            # by time: the nearest thing

    def test_what_it_looked_up_stands_with_the_question(self):
        self.write([
            self.row("line-7", "verdict", 100, "act"),
            self.row("d-1", "asked", 200, cause="line", cause_id="line-7"),
            self.row("d-2", "asked", 900, cause="moment", cause_id="found-1-ahead", answers="line-7"),             # let go of: its look has no row
            self.row("found-1", "turn", 1000, "act", cause="found-1"),
            self.row("d-3", "asked", 1100, cause="moment", cause_id="found-1", answers="line-7"),
            self.row("12", "asked", 2000, "stream", cause="clock"),
            self.row("12-0", "turn", 2100, "act", cause="12"),
            self.row("d-4", "asked", 2200, cause="moment", cause_id="12-0", answers="line-7"),                     # a thought's own words stay its own
        ])
        whole = [("line-7", "verdict"), ("d-1", "asked"), ("d-2", "asked"), ("found-1", "turn"), ("d-3", "asked")]
        for one in ("line-7", "d-2", "d-3", "found-1"):
            self.assertEqual(self.ids(id=one, at_ms=H + 300), whole, one)
        self.assertEqual(self.ids(id="d-4", at_ms=H + 300), [("12", "asked"), ("12-0", "turn"), ("d-4", "asked")])

    def test_the_exceptions_of_the_tying_rule(self):
        self.write([
            self.row("10", "asked", 0, "stream", cause_id="t7"), self.row("11", "asked", 10, "stream", cause_id="t7"),
            self.row("10-0", "turn", 20, "act"), self.row("10-0-b", "did", 30, "act"),                # names nothing
            self.row("voice", "said", 40, "act", cause="10"), self.row("voice", "said", 50, "act"),
            self.row("d-2", "asked", 60, cause_id="11"), self.row("d-2", "ended", 70, cause_id="10"),  # the first stays
            self.row("r1", "asked", 80, cause_id="r2"), self.row("r2", "asked", 90, cause_id="r1"),    # a ring
        ], end='{"id":"10","what":"answ')
        self.assertEqual(self.ids(id="10", at_ms=H), [("10", "asked"), ("10-0", "turn"), ("10-0-b", "did"), ("voice", "said")])
        self.assertEqual(self.ids(id="11", at_ms=H), [("11", "asked"), ("d-2", "asked"), ("d-2", "ended")])
        self.assertEqual(self.ids(at_ms=H + 50), [("voice", "said")])
        self.assertEqual(self.ids(id="r1", at_ms=H), self.ids(id="r2", at_ms=H))
        self.assertEqual(self.ask(id="t7", at_ms=H), {"why": "not_there"})

    def test_a_thing_goes_over_the_hour_and_only_the_hours_beside_it_are_read(self):
        self.write([self.row("d-3", "asked", -50)], 479999)
        self.write([self.row("d-3", "ended", 50)])
        self.write([self.row("far", "asked", 3 * 3600000)], 480003)
        self.assertEqual(self.ids(id="d-3", at_ms=H + 50), [("d-3", "asked"), ("d-3", "ended")])
        self.assertEqual(self.ask(id="far", at_ms=H), {"why": "not_there"})

    def test_packed_files_are_read_one_for_each_start_and_beside_plain_ones(self):
        long = "x" * 300000                                                                       # over more than one read
        self.write([self.row("d-3", "asked", -50)], 479999)                                       # an older build's
        self.packed([{"what": "part", "by": "talker", "is": "aa", "text": "You are a lamp."},
                     self.row("d-1", "asked", 100, words={"world": {"happened": {"entries": [{"part": "aa"}]}}}),
                     self.row("d-3", "ended", 150, words={"text": long})], at=100, whole=True)
        self.packed([self.row("d-1", "ended", 900, words={"text": "Hi.\u2028"}), self.row("d-4", "asked", 950)],
                    at=900, end='{"id":"d-4","what":"answ')                                       # after a start in the same hour
        got = self.ask(id="d-1", at_ms=H + 100)
        self.assertEqual([(r["what"], r["at_ms"] - H) for r in got["rows"]], [("asked", 100), ("ended", 900)])
        self.assertEqual((got["parts"], got["rows"][1]["words"]["text"]), ({"aa": "You are a lamp."}, "Hi.\u2028"))
        got = self.ask(id="d-3", at_ms=H)
        self.assertEqual([r["what"] for r in got["rows"]], ["asked", "ended"])
        self.assertEqual(got["rows"][1]["words"]["text"], long)
        self.assertEqual(self.ids(at_ms=H + 940), [("d-4", "asked")])
        self.assertEqual(self.ask(id="d-9", at_ms=H), {"why": "not_there"})

    def test_an_id_alone_finds_its_time_the_newest_file_first(self):
        self.write([self.row("9-1", "asked", -3 * 3600000, "stream", words={"text": "x 9-2 x"})], 479997)
        self.packed([self.row("9-2", "asked", 5, "stream"), self.row("9-2-0", "turn", 9, "act")], end='{"id":"9-3"')
        self.write([self.row("9-4", "asked", 2 * 3600000, "stream", cause_id="9-2")], 480002)      # names it, and is another
        self.assertEqual(self.ids(id="9-2"), [("9-2", "asked"), ("9-2-0", "turn")])
        self.assertEqual(self.ids(id="9-1"), [("9-1", "asked")])
        self.assertEqual(self.ask(id="9-3"), {"why": "not_there"})                                 # half written

    def test_a_thought_comes_with_what_the_one_before_it_was_told_and_answered(self):
        self.write([
            self.row("9-1", "facts", 0, "stream", words={"world": {"part": "aa"}}),
            {"what": "part", "by": "stream", "is": "aa", "text": "{}"},
            self.row("9-1", "asked", 1, "stream"), self.row("9-1", "answered", 20, "stream"),
            self.row("9-1-fits", "answered", 30, "stream"),                                        # no thought: another question
            self.row("line-1", "verdict", 40, "act"), self.row("9-2", "facts", 50, "stream"),
            self.row("9-2", "asked", 51, "stream", cause_id="line-1"), self.row("9-2-0", "turn", 60, "act"),
        ])
        for one in ("9-2", "9-2-0"):
            got = self.ask(id=one, at_ms=H)
            self.assertEqual([(r["id"], r["what"]) for r in got["prior"]], [("9-1", "facts"), ("9-1", "answered")], one)
            self.assertEqual((got["id"], got["parts"]), ("line-1", {"aa": "{}"}))
        self.assertEqual(self.ask(id="9-1", at_ms=H)["prior"], [])
        self.assertEqual(self.ask(id="line-1", at_ms=H)["prior"], [])

    def test_a_small_question_stands_beside_the_thought_of_its_time_and_not_of_its_number(self):
        self.write([
            self.row("9-1-fits", "asked", 0, "stream"), self.row("9-7-look", "asked", 5, "stream"),
            self.row("9-1", "facts", 10, "stream"), {"what": "part", "by": "stream", "is": "aa", "text": "You are a lamp."},
            self.row("9-1", "asked", 11, "stream", words={"messages": [{"role": "system", "content": {"part": "aa"}}]}), self.row("9-1", "answered", 20, "stream"),
            self.row("9-8-look", "asked", 30, "stream", words={"messages": [{"role": "system", "content": {"part": "bb"}}]}), {"what": "part", "by": "stream", "is": "bb", "text": "What do you see?"},
            self.row("9-8-look", "answered", 40, "stream"), self.row("9-2", "facts", 50, "stream"), self.row("9-2", "asked", 51, "stream"),
            self.row("9-2-fits", "asked", 55, "stream"), self.row("9-2", "answered", 60, "stream"), self.row("9-2-0", "turn", 61, "act"),
            self.row("9-3-fits", "asked", 70, "stream"), self.row("9-3-fits", "turn", 80, "act"),                    # a skill began by it
            self.row("9-9-look", "asked", 90, "stream"), self.row("9-3", "asked", 2000, "stream"),
        ])
        got = self.ask(id="9-2", at_ms=H)
        self.assertEqual([(r["id"], r["what"]) for r in got["rows"]], [("9-2", "facts"), ("9-2", "asked"), ("9-2", "answered"), ("9-2-0", "turn")])
        self.assertEqual([r["id"] for r in got["beside"]], ["9-8-look", "9-2-fits"])                     # asked since the thought before had ended
        self.assertEqual([r["id"] for r in got["last"]], ["9-1-fits", "9-7-look", "9-1"])                # the last of each kind before them
        self.assertEqual(got["parts"], {"aa": "You are a lamp.", "bb": "What do you see?"})
        self.assertEqual((got["before_ms"], got["after_ms"]), (H + 10, H + 70))                          # one that nothing came of is no moment
        self.assertEqual(self.ids(at_ms=H + 95), [("9-3-fits", "asked"), ("9-3-fits", "turn")])
        first = self.ask(id="9-1", at_ms=H)
        self.assertEqual(([r["id"] for r in first["beside"]], [r["id"] for r in first["last"]]), ([], []))
        self.assertEqual(self.ids(id="9-8-look", at_ms=H), [("9-8-look", "asked"), ("9-8-look", "answered")])

    def test_nothing_is_shown_while_a_forget_is_not_finished_or_there_is_no_record(self):
        self.write([self.row("d-4", "asked", 0)])
        open(os.path.join(self.dir.name, "forgets"), "w").close()
        self.assertEqual(self.ask(id="d-4", at_ms=H), {"why": "forget"})
        self.dir.cleanup()
        self.assertEqual(self.ask(id="d-4", at_ms=H), {"why": "no_record"})

    def test_the_server_reads_one_only_while_it_hears_the_robot_and_keeps_none(self):
        old = serve.KEPT, serve.HUB, serve.SSH, serve.BESIDE_LOCK, serve.RECORD_COMMAND
        with tempfile.NamedTemporaryFile("w", suffix=".py") as f:
            f.write("import sys\nsys.stdin.read()\nprint('{\"rows\": [], \"id\": \"d-5\"}')\n")
            f.flush()
            try:
                serve.KEPT, serve.HUB, serve.BESIDE_LOCK = kept.Kept(), serve.Hub(), True
                serve.SSH = [sys.executable, "-B", f.name]
                ask, it = {"id": "d-5", "at_ms": H}, serve.Handler.__new__(serve.Handler)
                self.assertEqual(it.record(ask), {"why": "not_live"})
                serve.HUB.conn["state"] = "live"
                self.assertEqual(it.record(ask), {"rows": [], "id": "d-5"})
                sent = []
                it.send_body = lambda code, ctype, body, headers=None: sent.append((code, json.loads(body)))
                for one in ({"id": "d-5"}, {"at_ms": H}, {}, {"id": "d 5"}, {"id": "d-5", "at_ms": "1"}):    # a link may have no time
                    it.post_record(one)
                self.assertEqual([code for code, _ in sent], [200, 200, 400, 400, 400])
                self.assertEqual(serve.KEPT.since(0)[0], [])
                run = subprocess.run

                def with_a_forget(*a, **k):
                    out = run(*a, **k)
                    serve.KEPT.wire([["memory/forgot", 1, {}]], 1)
                    return out
                serve.subprocess.run = with_a_forget
                try:
                    self.assertEqual(it.record(ask), {"why": "forget"})
                finally:
                    serve.subprocess.run = run
            finally:
                serve.KEPT, serve.HUB, serve.SSH, serve.BESIDE_LOCK, serve.RECORD_COMMAND = old


if __name__ == "__main__":
    unittest.main()
