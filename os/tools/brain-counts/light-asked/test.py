#!/usr/bin/env python3
"""asked.py against a model of our own on loopback, and its two texts against the code's. No key, no network."""
import contextlib
import http.server
import io
import json
import pathlib
import re
import sys
import tempfile
import threading
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import asked  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[4]


class Model(http.server.BaseHTTPRequestHandler):
    """Marks when it reads the old text, and calls when it reads the new one."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        messages = body["messages"]
        back = "nothing was called" in messages[-1]["content"]
        assert not back or messages[-2] == {"role": "assistant", "content": "Okay."}, messages
        words, new = messages[1]["content"], asked.NEW in messages[0]["content"]
        case = next(case for case in asked.json.loads((asked.HERE / "cases.json").read_text()) if case["words"] == words)
        message = {"content": "[feel calm] [warm] There."}
        if case["kind"] == "asked" and new:
            message = {"content": "Okay. [light to: warm] There. Better?"}
        if back:
            message = {"content": "", "tool_calls": [{"function": {"name": "light", "arguments": json.dumps(case["right"][0])}}]}
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps({"choices": [{"message": message}]}).encode())

    def log_message(self, *_):
        pass


class Asked(unittest.TestCase):
    def test_each_text_gets_its_own_row(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            key, request = pathlib.Path(folder, "key"), pathlib.Path(folder, "request")
            key.write_text("k-1\n")
            request.write_text(json.dumps({"messages": [{"role": "system", "content": f"You are Lamp. {asked.OLD} The lights:"},
                                                        {"role": "user", "content": "x"}], "tools": [{"function": {"name": "light"}}]}))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = asked.main(["--request", str(request), "--base", f"http://127.0.0.1:{server.server_port}/v1",
                                   "--key-file", str(key), "--model", "m", "--times", "1", "--at-once", "8"])
        told = told.getvalue()
        self.assertEqual(code, 0, told)
        self.assertIn("asked, old: 20 answers, {'only marked': 20}", told)
        self.assertIn("asked, new: 20 answers, {'nothing': 20}", told)
        self.assertIn("asked, told: 20 answers, {'right': 20}", told)
        self.assertIn("wrote a call as words: {'old': 0, 'new': 20, 'told': 20}", told)
        self.assertIn("not asked, new: 4 answers, {'left alone': 4}", told)
        self.assertIn("its own, new: 20 answers, {'marked a light': 20}", told)
        self.assertNotIn("k-1", told)

    def test_the_new_text_is_the_codes(self):
        code = (ROOT / "os/crates/mind/src/marks.rs").read_text()
        code = re.sub(r"\\\n\s*", "", code).replace('\\"', '"')
        self.assertEqual(code.count(asked.NEW), 1)
        mind = re.sub(r"\\\n\s*", "", (ROOT / "os/crates/mind/src/lib.rs").read_text())
        self.assertEqual(mind.count(asked.TOLD), 1)


if __name__ == "__main__":
    unittest.main()
