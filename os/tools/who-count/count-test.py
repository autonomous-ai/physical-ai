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
CASES = json.loads((HERE / "cases.json").read_text())


class Model(http.server.BaseHTTPRequestHandler):
    """Names it when it is told of the same person, and fails for a talk of colours."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        told = body["messages"][0]["content"]
        if "green" in told:
            self.send_error(500)
            return
        self.send_response(200)
        self.end_headers()
        words = "It's Ana, at six, in Hue." if "the same person" in told else "I don't know that yet."
        self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': words}}]})}\n\ndata: [DONE]\n\n".encode())

    def log_message(self, *_):
        pass


def row(talk, people):
    told = f"Oldest first:\n- 6 s ago, {people['after']}: \"{talk['earlier']}\""
    return {"talk": talk, "people": people, "body": {"model": "lamp-mind", "messages": [
        {"role": "system", "content": told}, {"role": "user", "content": talk["now"]}]}}


class Count(unittest.TestCase):
    def test_it_counts_both_ways_and_keeps_failures_apart(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            asks, key, answers = (pathlib.Path(folder, name) for name in ("asks", "key", "answers"))
            key.write_text("k-1\n")
            rows = [row(talk, people) for talk in CASES["talks"] for people in CASES["people"]]
            asks.write_text("".join(json.dumps(one) + "\n" for one in rows))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(asks), "--base", f"http://127.0.0.1:{server.server_port}/v1/", "--key-file",
                                   str(key), "--model", "real", "--answers", str(answers), "--times", "2"])
            kept = answers.read_text().splitlines()
        told = told.getvalue()
        self.assertEqual(code, 1)
        self.assertIn("| same, changed places | yes | 0 of 6 | 6 of 6 |", told)
        self.assertIn("| another, in the first one's place | no | 6 of 6 | 0 of 6 |", told)
        self.assertIn("not counted: 20 status 500", told)
        self.assertNotIn("k-1", told)
        self.assertEqual(len(kept), 60)

    def test_a_request_that_doesnt_tell_who_is_refused(self):
        one = row(CASES["talks"][0], CASES["people"][0])
        one["body"]["messages"][0]["content"] = ""
        with self.assertRaises(SystemExit):
            count.both(one)


if __name__ == "__main__":
    unittest.main()
