#!/usr/bin/env python3
"""count.py against a model of our own on loopback: no key, no network."""
import contextlib
import http.server
import importlib.util
import io
import json
import pathlib
import tempfile
import threading
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)


class Model(http.server.BaseHTTPRequestHandler):
    """Says stop to "Be quiet." and to a bus, fails for "fail", and is cut for "cut"."""
    seen = []

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        Model.seen.append((self.path, body["model"], self.headers["authorization"]))
        words = body["messages"][-1]["content"]
        if words == "fail":
            self.send_error(500)
            return
        self.send_response(200)
        self.end_headers()
        say = {"content": "Sure."}
        if words in ("Be quiet.", "the bus stopped"):
            say = {"tool_calls": [{"function": {"name": "stop", "arguments": "{}"}}]}
        self.wfile.write(f"data: {json.dumps({'choices': [{'delta': say}]})}\n\n".encode())
        if words != "cut":
            self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def test_it_counts_both_ways_and_keeps_failures_apart(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        cases = [("Be quiet.", True), ("the bus stopped", False), ("hello", False), ("fail", False), ("cut", True)]
        with tempfile.TemporaryDirectory() as folder:
            asks, key = pathlib.Path(folder, "asks"), pathlib.Path(folder, "key")
            key.write_text("k-1\n")
            asks.write_text("".join(json.dumps({"by": "talker", "body": {"model": "lamp-mind", "messages": [
                {"role": "user", "content": words}]}, "case": {
                    "id": words[:4], "stops": stops, "over": ["words"], "stop_sound": False}}) + "\n"
                for words, stops in cases))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(asks), "--base", f"http://127.0.0.1:{server.server_port}/v1/",
                                   "--key-file", str(key), "--model", "real", "--times", "2"])
        told = told.getvalue()
        self.assertEqual(code, 1)
        self.assertIn("A stop asked for was said 2 times in 2; nobody asked, and it was said 2 times in 4.", told)
        self.assertIn("not counted: 2 cut, 2 status 500", told)
        self.assertNotIn("k-1", told)
        self.assertEqual(set(Model.seen), {("/v1/chat/completions", "real", "Bearer k-1")})

    def test_a_call_in_parts_is_read_whole(self):
        parts = [{"index": 0, "function": {"name": "watching", "arguments": ""}},
                 {"index": 0, "function": {"arguments": "{\"do\": "}},
                 {"index": 0, "function": {"arguments": "\"stop\"}"}},
                 {"index": 1, "function": {"name": "move", "arguments": "not json"}}]
        lines = [f"data: {json.dumps({'choices': [{'delta': {'tool_calls': [part]}}]})}".encode() for part in parts]
        self.assertEqual(count.read(lines + [b"data: [DONE]"]), ("", ["watching stop", "move"], True))

    def test_only_what_a_case_wants_is_as_wanted(self):
        for wants, calls, right in (
                ("watching stop", ["watching stop"], True), ("watching stop", ["watching start"], False),
                ("watching stop", [], False), ("watching stop", ["watching stop", "reports stop"], False),
                ("watching stop", ["watching stop", "move"], True), ("", ["move"], True), ("", ["watching stop"], False),
                ("stop", ["stop"], True), ("stop", ["stop", "watching stop"], False), ("stop", [], False)):
            self.assertEqual(count.as_wanted(wants, calls), right, (wants, calls))

    def test_a_wanted_table_names_what_was_called_instead(self):
        rows = [{"case": {"id": "a", "wants": "watching stop"}}, {"case": {"id": "b", "wants": ""}}]
        answers = [(("", ["watching stop"]), None), (("Sure.", []), None),
                   (("", ["reports tell"]), None), (None, "cut")]
        told, failed = io.StringIO(), {}
        with contextlib.redirect_stdout(told):
            count.wanted(rows, answers, 2, failed)
        self.assertIn("| `a` | watching stop | 1 | 2 | 1 only words |", told.getvalue())
        self.assertIn("| `b` | neither | 0 | 1 | 1 reports tell |", told.getvalue())
        self.assertIn("called 1 times in 2; not asked for, it was left alone 0 times in 1.", told.getvalue())
        self.assertEqual(failed, {"cut": 1})

    def test_the_watching_cases_are_whole(self):
        cases = json.loads((HERE / "watching.json").read_text())
        self.assertEqual(len({case["id"] for case in cases}), len(cases))
        for case in cases:
            self.assertEqual(set(case), {"id", "words", "wants", "over", "stop_sound"})
            self.assertIn(case["wants"],
                          {"watching stop", "watching start", "reports stop", "reports tell", "stop", ""})

    def test_the_cases_are_whole(self):
        cases = json.loads((HERE / "cases.json").read_text())
        self.assertEqual(len({case["id"] for case in cases}), len(cases))
        for case in cases:
            self.assertEqual(set(case), {"id", "words", "stops", "over", "stop_sound"})
            self.assertLessEqual(set(case["over"]), {"words", "move"})


if __name__ == "__main__":
    unittest.main()
