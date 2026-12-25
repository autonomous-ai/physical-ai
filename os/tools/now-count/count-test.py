#!/usr/bin/env python3
"""count.py against a model of our own on loopback: no key, no network."""
import contextlib
import http.server
import io
import json
import pathlib
import sys
import tempfile
import threading
import unittest
import unittest.mock

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402

QUESTIONS = json.loads((HERE / "questions.json").read_text())


class Model(http.server.BaseHTTPRequestHandler):
    """Looks before it answers about the dark, runs a skill when asked to dance, and else answers at once."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        asked, last = body["messages"][1]["content"], body["messages"][-1]
        call = "see" if "dark" in asked and last["role"] != "tool" else "run_skill" if "dance" in asked else None
        words = "It is dark." if last["role"] == "tool" else f"You asked: {last['content']}"
        delta = {"content": words}
        if call:
            delta = {"tool_calls": [{"index": 0, "id": "c-1", "function": {"name": call, "arguments": "{}"}}]}
        self.send_response(200)
        self.end_headers()
        self.wfile.write(f"data: {json.dumps({'choices': [{'delta': delta}]})}\n\ndata: [DONE]\n\n".encode())

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def told(self, name):
        asks = count.asks_of(HERE / name)
        return {question["id"] for question in QUESTIONS if count.is_told(question, asks[question["page"]])}

    def test_sixty_questions_each_on_a_page_that_is_there(self):
        self.assertEqual(len({question["id"] for question in QUESTIONS}), 60)
        self.assertEqual({question["page"] for question in QUESTIONS}, set(count.asks_of(HERE / "asks.jsonl")))

    def test_what_happened_lately_is_told_and_nothing_told_before_is_lost(self):
        before, now = self.told("asks-before.jsonl"), self.told("asks.jsonl")
        self.assertEqual((len(before), len(now)), (38, 55))
        self.assertLess(before, now)
        self.assertEqual(self.told("asks-next.jsonl") - now, {"it-said-4"})
        self.assertLess(now, self.told("asks-next.jsonl"))

    def test_a_list_is_filled_to_all_it_can_hold(self):
        body = count.asks_of(HERE / "asks.jsonl")["at the desk"]
        told = count.filled(body)["messages"][0]["content"]
        told = told[told.index("What was said and what happened lately"):].split("\n\n")[0]
        self.assertEqual(told.count("\n- "), 64)
        self.assertTrue(told.endswith("you did curious"))

    def test_a_count_asks_each_and_answers_a_look(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        seen = unittest.mock.patch.object(count.see_count.pictures, "as_the_lamp_sees", return_value=(b"jpeg", 8))
        pool = unittest.mock.patch.object(
            count.concurrent.futures, "ProcessPoolExecutor", count.concurrent.futures.ThreadPoolExecutor)
        with tempfile.TemporaryDirectory() as folder, seen, pool, contextlib.redirect_stdout(io.StringIO()):
            key, out = pathlib.Path(folder, "key"), pathlib.Path(folder, "out.jsonl")
            key.write_text("not-a-key\n")
            args = [str(out), "--base", f"http://127.0.0.1:{server.server_port}", "--key-file", str(key), "--model",
                    "m", "--only", "gone-dark-1,at-the-desk-1,at-the-desk-6"]
            self.assertEqual(count.main(args), 0)
            self.assertEqual(count.main(["--first-word", "2", *args[1:7]]), 0)
            self.assertNotIn("not-a-key", out.read_text())
            rows = {row["id"]: row for row in map(json.loads, out.read_text().splitlines())}
        self.assertEqual((rows["gone-dark-1"]["said"], rows["gone-dark-1"]["called"]), ("It is dark.", ["see"]))
        self.assertEqual(rows["at-the-desk-1"]["said"], "You asked: Hey Lamp, who's here right now?")
        self.assertEqual(rows["at-the-desk-6"]["called"], ["run_skill"])


if __name__ == "__main__":
    unittest.main()
