#!/usr/bin/env python3
"""count.py against a model of our own on loopback: no key, no network."""
import contextlib
import http.server
import importlib.util
import io
import itertools
import json
import pathlib
import tempfile
import threading
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)
NEW = itertools.count()


class Model(http.server.BaseHTTPRequestHandler):
    """Says the same words when it is asked at 0.3, new ones otherwise, and is wrong about its light at 1.3."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        words, temperature = body["messages"][-1]["content"], body["temperature"]
        if words == "fail":
            self.send_error(500)
            return
        self.send_response(200)
        self.end_headers()
        if words == "red":
            to = "blue" if temperature == 1.3 else "red"
            parts = [{"name": "light", "arguments": '{"to"'}, {"arguments": f': "{to}"}}'}]
            deltas = [{"tool_calls": [{"index": 0, "function": part}]} for part in parts]
        else:
            deltas = [{"content": "[feel happy] Hello!" if temperature == 0.3 else f"Hello {next(NEW)}."}]
        for delta in deltas:
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': delta}]})}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def test_same_words_and_wrong_settings_are_counted_by_temperature(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            asks, key, out = (pathlib.Path(folder, name) for name in ("asks", "key", "out"))
            key.write_text("k-1\n")
            cases = [{"id": "hi", "words": "hi"}, {"id": "no", "words": "fail"},
                     {"id": "red", "words": "red", "wants": [{"name": "light", "with": {"to": "red"}}]}]
            asks.write_text("".join(json.dumps({"case": case, "body": {"model": "lamp-mind", "temperature": 0.3,
                "messages": [{"role": "user", "content": case["words"]}]}}) + "\n" for case in cases))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(asks), "--base", f"http://127.0.0.1:{server.server_port}/v1",
                                   "--key-file", str(key), "--model", "real", "--out", str(out)])
            kept = [json.loads(line) for line in out.read_text().splitlines()]
        told = told.getvalue()
        self.assertEqual(code, 1)
        self.assertIn("| hi | 1 of 5 | 5 of 5 | 5 of 5 |", told)
        self.assertIn("| red | 3 of 3 | 3 of 3 | 0 of 3 |", told)
        self.assertIn("not counted: 15 status 500", told)
        self.assertEqual(len(kept), 24)
        self.assertNotIn("k-1", told)

    def test_marks_and_case_make_no_other_words(self):
        self.assertEqual(count.heard("[feel happy] Good evening!"), count.heard("Good evening."))

    def test_a_call_too_many_is_not_right(self):
        red, wants = ["light", {"to": "red"}], [{"name": "light", "with": {"to": "red"}}]
        self.assertTrue(count.right([red], wants))
        for calls in ([], [red, ["look", {"at": "left"}]], [["light", None]]):
            self.assertFalse(count.right(calls, wants))


if __name__ == "__main__":
    unittest.main()
