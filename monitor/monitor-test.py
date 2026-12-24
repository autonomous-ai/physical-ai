#!/usr/bin/env python3
"""Tests for Robot Monitor's parts that run without a robot: the journal rules (journal_filter.py), the robot
side's listener (lamp_loop.py), how the robot is reached and what is served (serve.py), and the 10 minutes kept
in memory (kept.py). moments-test.js tests how they become moments, media-test.py the camera and microphone.

    python3 -B -I monitor/monitor-test.py
"""
import http.client
import os
import re
import subprocess
import sys
import json
import tempfile
import threading
import unittest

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
        self.assertIn('"pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}"', text)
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

    def test_the_stays_list_is_pai_msgs_own_and_whole(self):
        """Read from this checkout's pai_msgs: every entry resolved to a topic (the crates' stay-home tests keep
        those names out of tool files, so this test checks shape and count, not names)."""
        lib = os.path.join(HERE, "..", "os", "crates", "msgs", "src", "lib.rs")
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


class TenMinutes(unittest.TestCase):
    def test_it_keeps_ten_minutes_in_memory_and_hands_out_only_what_is_newer(self):
        d = kept.Kept()
        t = 1766460000000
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

    def test_the_loop_reads_what_stays_on_the_lamp_only_when_this_page_asks(self):
        self.assertFalse(lamp_loop.DEBUG)
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
        lamp_loop.STAYS.add("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None), "stays_on_the_lamp")
        lamp_loop.STAYS.discard("thought/stepped")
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

    def test_the_line_goes_to_pai_voice_as_one_quoted_word_and_stays_out_of_the_log(self):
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
            for path in re.findall(r'(?:src|href)="([^"]+)"', page.decode()):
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


if __name__ == "__main__":
    unittest.main()
