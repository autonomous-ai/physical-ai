#!/usr/bin/env python3
"""count.py against a model of our own on loopback and a picture made here: no key, no network. On macOS (`sips`)."""
import contextlib
import hashlib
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

pictures = count.pictures
CATALOG = HERE.parents[2] / "sdk/python/src/pai/catalog.json"
QUESTIONS = json.loads((HERE / "questions.json").read_text())
ASKS = [json.loads(line) for file in sorted(HERE.glob("asks*.jsonl")) for line in file.read_text().splitlines()]


class Model(http.server.BaseHTTPRequestHandler):
    """Calls `see` first, in pieces as a stream does, and then says "Blue."; never looks at a "teapot"."""

    asked = []

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.asked.append(body)
        if "phone" in body["messages"][1]["content"]:
            self.send_error(500)
            return
        self.send_response(200)
        self.end_headers()
        if body["messages"][-1]["role"] == "tool" or "pot" in body["messages"][-1]["content"]:
            deltas = [{"content": "It's "}, {"content": "blue."}]
        else:
            deltas = [{"tool_calls": [{"index": 0, "id": "c-1", "function": {"name": "see", "arguments": ""}}]},
                      {"tool_calls": [{"index": 0, "function": {"arguments": "{}"}}]}]
        for delta in deltas:
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': delta}]})}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, *_):
        pass


class Count(unittest.TestCase):
    def test_the_second_request_is_the_minds_own(self):
        for row in ASKS:
            if row["stream"] == "note":
                self.assertNotIn("see", [tool["function"]["name"] for tool in row["first"]["tools"]])
                continue
            call = row["second"]["messages"][2]["tool_calls"][0]
            calls = [(call["id"], call["function"]["name"], call["function"]["arguments"])]
            self.assertEqual(count.next_of(row, row["first"], calls, b"the picture"), row["second"])

    def test_the_first_request_has_the_questions_words_and_see(self):
        people = {question["people"] for question in QUESTIONS}
        for stream in ("nothing", "saw"):
            self.assertEqual({row["people"] for row in ASKS if row["stream"] == stream}, people)
        body = count.first_of(ASKS[0], QUESTIONS[0], "real")
        self.assertEqual(body["messages"][-1], {"role": "user", "content": QUESTIONS[0]["ask"]})
        self.assertIn("see", [tool["function"]["name"] for tool in body["tools"]])

    def test_a_plays_own_requests_are_asked_from_its_first_look(self):
        row = next(row for row in ASKS if "tools" in row.get("second", {}))
        first, second = row["first"], row["second"]
        # Before it a call of the light, and a look with the camera shut: neither shows how a picture is told.
        light, shut = json.loads(json.dumps([second, second]))
        light["messages"][2]["tool_calls"][0]["function"]["name"] = "light"
        shut["messages"][-1]["content"] = count.SHUT
        lines = [json.dumps({"scene_us": at * 300_000, "body": body}) for at, body in enumerate((light, shut, first, second))]
        pair = count.of_play(lines)
        self.assertEqual(pair["first"], first)
        beside = json.loads(pair["second"]["messages"][-1]["content"][0].pop("text"))
        self.assertEqual(beside["taken"], "0.3 s after they said it", "by the play's own two requests")
        second["messages"][-1]["content"][0].pop("text")
        self.assertEqual(pair["second"], second)
        with self.assertRaises(ValueError):
            count.of_play(lines[:3])

    def test_a_right_answer_a_wrong_one_and_one_to_read(self):
        question = {"right": ["red", "can't see"], "wrong": ["blue"]}
        for said, mark in [("It's Red!", "right"), ("I can’t see it.", "right"), ("Blue.", "wrong"),
                           ("Red, or blue.", "read"), ("Hm.", "read"), ("I'm ready.", "read")]:
            self.assertEqual(count.judged(question, said), mark, said)

    def test_the_questions_are_whole(self):
        kinds = [question["kind"] for question in QUESTIONS]
        self.assertEqual([kinds.count(kind) for kind in dict.fromkeys(kinds)], [12, 12, 12, 12, 4, 8, 4, 3, 37, 8])
        self.assertEqual(len({question["id"] for question in QUESTIONS}), len(QUESTIONS))
        for question in QUESTIONS:
            self.assertEqual("dark" in question, question["kind"] == "dark")
            if question["kind"] in ("no look", "camera shut", "note"):
                self.assertNotIn("picture", question)
                continue
            self.assertTrue(question["right"] and question["wrong"] and question["picture"]["by"], question["id"])
            self.assertIn(question["picture"]["licence"], ("CC0 1.0", "Public domain", "CC BY 2.0", "CC BY-SA 2.0", "CC BY-SA 3.0", "CC BY-SA 4.0"))

    def test_a_picture_of_any_width_stays_as_it_is(self):
        """Upright stripes, a red one among them: 314 wide each row was read a little later than the last, by `sips` as by whoever else goes by the format."""
        for wide in (314, 315, 317, 320):
            row = b"".join(b"\x20\x20\xd0" if 100 <= x < 160 else bytes([x // 20 % 2 * 200] * 3) for x in range(wide))
            with tempfile.TemporaryDirectory() as folder:
                plain, turned = pathlib.Path(folder, "plain.bmp"), pathlib.Path(folder, "turned.bmp")
                pictures._write_bmp(plain, [row] * 40)
                self.assertTrue(pictures._read_bmp(plain) == (wide, 40, [row] * 40), wide)
                # By another program than this one: turned round twice by `sips`.
                pictures._sips("-r", "180", "-s", "format", "bmp", plain, "--out", turned)
                pictures._sips("-r", "180", "-s", "format", "bmp", turned, "--out", turned)
                self.assertTrue(pictures._read_bmp(turned) == (wide, 40, [row] * 40), f"{wide}, by sips")

    def test_a_run_looks_answers_and_tells_a_failure_apart(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with tempfile.TemporaryDirectory() as folder:
            folder = pathlib.Path(folder)
            key, out = folder / "key", folder / "out"
            key.write_text("k-1\n")
            # A red picture under each question's checksum: its own is never fetched here.
            red = [bytearray(b"\x20\x20\xd0" * pictures.WIDE) for _ in range(pictures.HIGH)]
            pictures._write_bmp(folder / "red.bmp", red)
            pictures._sips("-s", "format", "jpeg", folder / "red.bmp", "--out", folder / "red.jpg")
            names = ["colour-walls", "colour-teapot", "dark-cat", "where-phone-books", "no-look-time", "shut-mug"]
            for question in QUESTIONS:
                if question["id"] in names and "picture" in question:
                    (folder / f"{question['picture']['sha256']}.jpg").write_bytes((folder / "red.jpg").read_bytes())
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                code = count.main([str(out), "--base", f"http://127.0.0.1:{server.server_port}/v1", "--key-file",
                                   str(key), "--model", "real", "--folder", str(folder), "--only", ",".join(names)])
            rows = {row["id"]: row for row in map(json.loads, out.read_text().splitlines())}
            self.assertNotIn("k-1", told.getvalue() + out.read_text())
        self.assertEqual(code, 1)
        self.assertEqual((rows["colour-walls"]["looked"], rows["colour-walls"]["mark"]), (True, "right"))
        self.assertEqual((rows["colour-teapot"]["looked"], rows["colour-teapot"]["said"]), (False, "It's blue."))
        self.assertLess(abs(rows["dark-cat"]["light"] - 25), 3)
        self.assertEqual(rows["where-phone-books"]["failed"], "status 500")
        self.assertEqual(rows["no-look-time"]["mark"], "wrong", "it looked for nothing")
        shut = [body for body in Model.asked if body["messages"][-1].get("content") == count.SHUT]
        self.assertEqual((len(shut), rows["shut-mug"]["mark"]), (1, "wrong"))
        self.assertIn("| colour | 2 | 1 | 0 | 1 | 0 | 1 | 0 |", told.getvalue())
        sent = [body for body in Model.asked if body["messages"][-1]["role"] == "tool"]
        self.assertTrue(all("tools" not in body and body["model"] == "real" for body in sent))

    def test_one_that_never_stops_looking_is_followed_as_far_as_the_mind_goes(self):
        row = next(row for row in ASKS if "tools" in row.get("second", {}) and row["people"] == 0)
        answers = lambda *_: ("", [("c", "see", "{}")], 0.1)  # noqa: E731
        shut = next(question for question in QUESTIONS if question["kind"] == "camera shut")
        with unittest.mock.patch.object(count, "ask", answers):
            told = count.row_of("", "", "real", {0: row}, None, False, 640, shut)
        self.assertEqual((told["looks"], told["mark"]), (count.MOST_ROUNDS, "read"))

    def test_it_says_that_it_looks_and_what_it_said_before_it_saw_is_no_answer(self):
        see = count.see_of(CATALOG)
        self.assertEqual(see["function"]["parameters"]["required"], ["say"])
        own = next(row for row in ASKS if "tools" in row.get("second", {}) and row["people"] == 0)
        row = count.with_see(own, see)
        self.assertEqual([tool for tool in row["first"]["tools"] if tool == see], [see])
        self.assertNotIn(see, own["first"]["tools"], "the requests as they were read stay")
        question = {"id": "q", "kind": "small", "ask": "Hey Lamp, where is it?", "answer": "", "right": ["cup"],
                    "wrong": ["can't see"], "people": 0, "picture": {"page": "here"}}
        turns = iter([("", [("a", "see", '{"say":"I can\'t see yet."}')], 1.0), ("By the cup.", [], 1.5)])
        asked = []

        def answers(_url, _key, body):
            asked.append(body)
            return next(turns)

        with unittest.mock.patch.object(count, "ask", answers), \
                unittest.mock.patch.object(pictures, "as_the_lamp_sees", lambda *_: (b"a picture", 100.0)):
            told = count.row_of("", "", "real", {0: row}, None, False, 1280, question)
        self.assertEqual((told["mark"], told["looks"], told["first_words_s"], told["before"]),
                         ("right", 1, 1.0, "I can't see yet."))
        self.assertEqual(asked[1]["messages"][2]["content"], "I can't see yet.")

    def test_the_whole_picture_is_the_cameras_own(self):
        rows = [bytes(value for x in range(1280) for value in (x // 320 * 40, y // 240 * 40, 0)) for y in range(960)]
        large = pictures._shrunk(1280, 960, rows, {"at": [0.5, 0.5], "share": 1.0}, 1280)
        self.assertEqual([bytes(row) for row in large], rows)

    def test_a_picture_that_changed_at_its_source_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            source = pathlib.Path(folder, "other.jpg")
            source.write_bytes(b"another")
            picture = {"url": source.as_uri(), "sha256": hashlib.sha256(b"the one").hexdigest()}
            with self.assertRaisesRegex(ValueError, "another file"):
                pictures.fetched(picture, pathlib.Path(folder))


if __name__ == "__main__":
    unittest.main()
