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
    """Says back what it is asked with; fails for "fail"."""

    def do_POST(self):
        words = json.loads(self.rfile.read(int(self.headers["content-length"])))["messages"][-1]["content"]
        if words == "fail":
            self.send_error(500)
            return
        self.send_response(200)
        self.end_headers()
        self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': words}}]})}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def test_quiet_words_and_failures_are_told_apart(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            asks, key = pathlib.Path(folder, "asks"), pathlib.Path(folder, "key")
            key.write_text("k-1\n")
            asks.write_text("".join(json.dumps({"body": {"model": "lamp-mind", "messages": [
                {"role": "user", "content": words}]}, "case": {"why": "name", "for_ms": 400}}) + "\n"
                for words in ("[quiet]", "Say that again?", "fail")))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(asks), "--base", f"http://127.0.0.1:{server.server_port}/v1",
                                   "--key-file", str(key), "--model", "real", "--times", "2"])
        told = told.getvalue()
        self.assertEqual(code, 1)
        self.assertIn("| name | 0.4 s | 2 | 2 |  |", told)
        self.assertIn("| name | 0.4 s | 2 | 0 | Say that again? (2) |", told)
        self.assertIn("not counted: 2 status 500", told)
        self.assertNotIn("k-1", told)


if __name__ == "__main__":
    unittest.main()
