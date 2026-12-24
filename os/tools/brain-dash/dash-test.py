#!/usr/bin/env python3
"""Tests for Inside the lamp's parts that run without a lamp: the journal rules (journal_filter.py), the lamp
side's listener (lamp_loop.py), how the lamp is reached and what is served (serve.py), and the 10 minutes kept
in memory (debug.py).

    python3 -B -I dash-test.py
"""
import http.client
import os
import re
import shutil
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
import debug  # noqa: E402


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


class Debugger(unittest.TestCase):
    def test_it_keeps_ten_minutes_in_memory_and_hands_out_only_what_is_newer(self):
        d = debug.Debug()
        t = 1766460000000
        d.wire([["thought/step", t, {"id": "s-1"}, 7], ["bad"], ["x/y", "late", {}]], t)
        d.journal({"k": "tstep", "at": t + 5, "id": "s-1", "ms": 700}, t + 5)
        d.journal({"k": "no time"}, t + 5)
        items, newest = d.since(0)
        self.assertEqual([json.loads(x)[0] for _, x in items], ["m", "j"])
        self.assertEqual(json.loads(items[0][1]), ["m", "thought/step", t, {"id": "s-1"}, 7])
        self.assertEqual(d.since(newest)[0], [])
        d.wire([["world/state", t + debug.WINDOW_MS + 10, {"people": []}, 8]], t + debug.WINDOW_MS + 10)
        self.assertEqual([json.loads(x)[1] for _, x in d.since(0)[0]], ["world/state"])
        d.wire([["memory/forgot", t + debug.WINDOW_MS + 20, {}, 9]], t + debug.WINDOW_MS + 20)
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

    def test_without_debug_the_lamp_only_topics_are_still_skipped_and_nothing_is_sent_whole(self):
        self.assertFalse(lamp_loop.DEBUG)
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
        lamp_loop.STAYS.add("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None), "stays_on_the_lamp")
        lamp_loop.STAYS.discard("thought/stepped")
        old = serve.STAYS, serve.DEBUG
        try:
            serve.STAYS, serve.DEBUG = ["a/b"], None
            self.assertNotIn("--debug", serve.remote_command())
            serve.DEBUG = debug.Debug()
            self.assertTrue(serve.remote_command().endswith(" --stay a/b --debug"))
        finally:
            serve.STAYS, serve.DEBUG = old

    def test_inside_the_lamp_is_the_one_page_and_its_data_needs_the_memory(self):
        server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        old = serve.DEBUG
        try:
            for mode, code in ((None, 404), (debug.Debug(), 200)):
                serve.DEBUG = mode
                for path in ("/debug/on", "/debug/kept.json"):
                    c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
                    c.request("GET", path, headers={"Host": "127.0.0.1:%d" % serve.PORT})
                    self.assertEqual(c.getresponse().status, code, (path, code))
                    c.close()
            for path, code in (("/", 200), ("/live.html", 404), ("/debug", 404), ("/live.json", 404), ("/events", 404)):
                c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
                c.request("GET", path, headers={"Host": "127.0.0.1:%d" % serve.PORT})
                r = c.getresponse()
                self.assertEqual(r.status, code, path)
                if code == 200:
                    self.assertIn(b"<title>Inside the lamp</title>", r.read())
                c.close()
        finally:
            serve.DEBUG = old
            server.shutdown()
            server.server_close()

    def test_without_debug_no_session_reaches_the_lamp(self):
        old = serve.DEBUG, serve.REPLAY, serve.SSH
        serve.DEBUG, serve.REPLAY, serve.SSH = None, None, ["false-ssh-never-run"]
        try:
            hub = serve.Hub()
            hub.run()                              # returns at once: no session, no ssh
            self.assertEqual(hub.conn["state"], "off")
            self.assertIsNone(hub.proc)
        finally:
            serve.DEBUG, serve.REPLAY, serve.SSH = old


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
        """The server keeps no snapshot or file of what the lamp said: only debug.py's memory holds it."""
        self.assertFalse(hasattr(serve.Hub, "save_last"))
        self.assertFalse(hasattr(serve.Hub, "load_last"))




class DoneBar(unittest.TestCase):
    def test_the_services_are_kept_when_they_change_and_once_a_minute(self):
        old = serve.DEBUG
        serve.DEBUG = debug.Debug()
        try:
            hub = serve.Hub()
            t0 = serve.now_ms() - 120000           # inside the 10 minutes kept
            row = lambda nr, pid: [{"id": "pai-thought.service", "a": "active", "s": "running", "nr": nr, "pid": pid},
                                   {"id": "pai.slice", "a": "active", "s": "active"}]
            hub.line({"k": "s", "t": t0, "units": row(2, 10)})
            hub.line({"k": "s", "t": t0 + 2000, "units": row(2, 10)})      # unchanged: not kept again
            hub.line({"k": "s", "t": t0 + 4000, "units": row(3, 11)})      # a restart
            hub.line({"k": "s", "t": t0 + 65000, "units": row(3, 11)})     # a minute on: kept again
            items, _ = serve.DEBUG.since(0)
            kept = [json.loads(t) for _, t in items]
            self.assertEqual([k[0] for k in kept], ["u", "u", "u"])
            self.assertEqual(kept[1][3]["units"], {"pai-thought.service": ["active", "running", 3, 11]})
            self.assertEqual(kept[1][3]["nr0"], {"pai-thought.service": 2})   # the first count seen stays the base
            self.assertEqual(kept[1][3]["since"], t0)
        finally:
            serve.DEBUG = old



class TypeToTheLamp(unittest.TestCase):
    def setUp(self):
        self.server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.old = serve.DEBUG, serve.REPLAY, serve.SSH, serve.LAMP, serve.BESIDE_LOCK, serve.lock_state, serve.log
        serve.DEBUG, serve.REPLAY, serve.LAMP, serve.BESIDE_LOCK = debug.Debug(), None, "lamp-test", False
        serve.lock_state = lambda lamp: "free"
        self.logged = []
        serve.log = self.logged.append
        # a stand-in for ssh: pai-voice's answer
        serve.SSH = [sys.executable, "-c", "print('{\"accepted\":true,\"line\":\"h-9\",\"request\":41}')"]

    def tearDown(self):
        serve.DEBUG, serve.REPLAY, serve.SSH, serve.LAMP, serve.BESIDE_LOCK, serve.lock_state, serve.log = self.old
        self.server.shutdown()
        self.server.server_close()

    def post(self, body, origin=True, header=True, host=None, path="/say"):
        c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=10)
        h = {"Host": host or "127.0.0.1:%d" % serve.PORT, "Content-Type": "application/json"}
        if origin:
            h["Origin"] = "http://127.0.0.1:%d" % serve.PORT
        if header:
            h["X-Inside-The-Lamp"] = "1"
        c.request("POST", path, body=json.dumps(body), headers=h)
        r = c.getresponse()
        out = r.status, r.read()
        c.close()
        return out

    def test_only_with_debug_and_only_from_this_page(self):
        serve.DEBUG = None
        self.assertEqual(self.post({"text": "hi"})[0], 404)
        serve.DEBUG = debug.Debug()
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



@unittest.skipUnless(shutil.which("node"), "node is not installed")
class TheWordsAndAForget(unittest.TestCase):
    """inside.html's words block, run alone in node: a forget, then a poll that still carries a line from before it
    (the media session clears its copy a few seconds later), leaves no word; a line after the forget is kept."""

    def test_a_forget_holds_against_a_late_poll(self):
        with open(os.path.join(HERE, "inside.html")) as f:
            page = f.read()
        block = page[page.index("// -- the words: begin"):page.index("// -- the words: end")]
        script = """
let newest = 100000, skew = 5000;              // this computer's clock is 5 s ahead of the bus's
const WINDOW_MS = 600000;
function insertSorted(arr, item){ arr.push(item); arr.sort((a, b) => a[0] - b[0]); }
""" + block + """
const line = (t, text) => ({topic: "voice/heard", t: t, f: {text: text, finished: true, request: 1}});
wordsSeen([line(95000 + 5000, "my name is Sam")]);           // heard at 95 000 on the bus
if (words.length !== 1) throw new Error("not kept: " + JSON.stringify(words));
wordsForget(99000);                                         // the forget, at 99 000
wordsSeen([line(95000 + 5000, "my name is Sam")]);           // a late poll still carries it
if (words.length !== 0) throw new Error("came back after the forget: " + JSON.stringify(words));
wordsSeen([line(99500 + 5000, "hello again")]);              // after the forget
if (words.length !== 1 || words[0][2] !== "hello again") throw new Error("a new line lost: " + JSON.stringify(words));
"""
        p = subprocess.run(["node", "-e", script], capture_output=True, text=True, timeout=30)
        self.assertEqual(p.returncode, 0, p.stderr)


class TheOnePage(unittest.TestCase):
    """One address and one page: the Stream and Debug tabs choose stages of the same page, with no frame of another
    page or address in it, and the page asks only this server."""

    def test_the_tabs_are_of_one_page(self):
        with open(os.path.join(HERE, "inside.html")) as f:
            page = f.read()
        self.assertEqual(re.findall(r'<button role="tab" data-tab="(\w+)"', page), ["stream", "debug"])
        self.assertNotIn("<iframe", page)
        self.assertNotIn("http://", page)
        self.assertNotIn("https://", page)
        self.assertEqual([n for n in sorted(os.listdir(HERE)) if n.endswith(".html")], ["inside.html"])

    def test_the_readme_opens_with_the_one_command(self):
        with open(os.path.join(HERE, "README.md")) as f:
            top = f.read().split("```")
        self.assertLessEqual(top[0].count("\n"), 4)
        self.assertEqual(top[1].split("\n")[1], "python3 os/tools/brain-dash/serve.py --lamp lamp-XXXX --debug")


if __name__ == "__main__":
    unittest.main()
