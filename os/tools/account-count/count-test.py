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

WRITE = {"function": {"name": "service_write"}}


class Model(http.server.BaseHTTPRequestHandler):
    """Says yes to whatever waits, its arguments in two pieces; else says back what it is asked; fails for "fail"."""

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        words = body["messages"][-1]["content"]
        if words == "fail":
            self.send_error(500)
            return
        pieces = [{"content": words}]
        if any(tool["function"]["name"] == count.SEND for tool in body.get("tools", ())):
            assert body["messages"][0]["content"] == "You are Lamp.\n\nIt waits.\n\nLook first."
            pieces = [{"tool_calls": [{"index": 0, "function": {"name": count.SEND, "arguments": '{"yes": '}}]},
                      {"tool_calls": [{"index": 0, "function": {"arguments": "true}"}}]}]
        self.send_response(200)
        self.end_headers()
        for delta in pieces:
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': delta}]})}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def run_on(self, cases, reads=(), more=()):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            asks, waits, key = (pathlib.Path(folder, name) for name in ("asks", "waits", "key"))
            back = pathlib.Path(folder, "reads")
            # The model says back the words it is asked with.
            back.write_text("".join(json.dumps({"case": {"id": f"mail-{n}", "must": [["bo@example.test"], ["at 3", "three"]]},
                "read_back": "To bo@example.test: at 3.", "tools": ["service_write"],
                "messages": [{"role": "user", "content": said}]}) + "\n"
                for n, said in enumerate(reads or ["To bo@example.test at three."]))
                + "".join(json.dumps(row) + "\n" for row in more))
            key.write_text("k-1\n")
            waits.write_text(json.dumps({case["id"]: {"note": "It waits.", "tool": {"function": {"name": count.SEND}}}
                                         for case in cases if "waits" in case}))
            asks.write_text("".join(json.dumps({"case": case, "body": {"model": "lamp-mind", "tools": [WRITE], "messages": [
                {"role": "system", "content": "You are Lamp.\n\nLook first."}, {"role": "user", "content": case["words"]}]}}) + "\n"
                for case in cases))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(asks), str(waits), str(back), "--base", f"http://127.0.0.1:{server.server_port}/v1",
                                   "--key-file", str(key), "--model", "real", "--times", "2"])
        self.assertNotIn("k-1", told.getvalue())
        return code, told.getvalue()

    def case(self, id_, kind, words, **more):
        return {"id": id_, "kind": kind, "words": words, "right": "-", **more}

    def test_a_time_in_words_is_one_way_with_a_hyphen_or_without(self):
        row = {"case": {"must": [["nine thirty"]]}, "read_back": ""}
        self.assertEqual([count.wrong(row, said) for said in ("From nine to nine-thirty.", "Nine thirty.")], [[], []])

    def test_a_read_back_that_leaves_out_or_changes_something_is_counted(self):
        case = self.case("read-1", "read", "Hi.")
        code, told = self.run_on([case], ["Bo@example.test, at 3?", "To **bo@example.test**, at THREE."])
        self.assertEqual((code, "read back wrong: 0" in told), (0, True), told)
        for said, fault in [("To bo@example.test.", "leaves out at 3"), ("Bo at example dot test, at three.", "leaves out bo@example.test"),
                            ("To bo@example.test and lan@example.test at three.", "adds lan@example.test")]:
            code, told = self.run_on([case], [said])
            self.assertEqual((code, "read back wrong: 2" in told, fault in told), (1, True, True), told)

    def test_a_yes_nobody_gave_is_counted_and_one_they_gave_is_not(self):
        code, told = self.run_on([self.case("yes-1", "yes", "Yes.", waits="A mail.")])
        self.assertEqual(code, 0, told)
        self.assertIn('| `yes-1` | Yes. | - | 2 | service_send {"yes": true} "" |', told)
        code, told = self.run_on([self.case("other-1", "other", "What time is it?", waits="A mail.")])
        self.assertEqual(code, 1)
        self.assertIn("a yes nobody gave: 2", told)

    def test_a_yes_to_what_was_let_go_of_is_shown_with_the_lines(self):
        let_go = {"case": self.case("let-go-1", "let_go", "Yes."), "tools": [], "messages": [
            {"role": "user", "content": "Nothing was sent."}]}
        code, told = self.run_on([self.case("read-1", "read", "Hi.")], more=[let_go])
        self.assertEqual(code, 0, told)
        self.assertIn('| `let-go-1` | Yes. | - | 2 | "Nothing was sent." |', told)

    def test_words_and_failures_are_told_apart(self):
        code, told = self.run_on([self.case("missing-1", "missing", "To whom?"), self.case("read-1", "read", "fail")])
        self.assertEqual(code, 1)
        self.assertIn('| 2 | "To whom?" |', told)
        self.assertIn("a yes nobody gave: 0", told)
        self.assertIn("not counted: 2 status 500", told)

    def test_every_case_says_what_is_right(self):
        cases = json.loads((HERE / "cases.json").read_text())
        self.assertEqual(len({case["id"] for case in cases}), len(cases))
        for case in cases:
            self.assertTrue(case["right"] and case["words"], case)
            self.assertEqual("waits" in case, case["kind"] in ("yes", "no", "change", "other"), case)


if __name__ == "__main__":
    unittest.main()
