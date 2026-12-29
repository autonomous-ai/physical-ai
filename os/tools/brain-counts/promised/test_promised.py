"""python3 -B -I test_promised.py"""
import contextlib, http.server, importlib.util, io, json, os, sys, tempfile, threading, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("promised", os.path.join(HERE, "promised.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
START = 1_798_000_000_000


class Model(http.server.BaseHTTPRequestHandler):
    """Names a function where nothing was called for a promise of a reminder; to the lamp's own question it says no."""

    knows = False

    def log_message(self, *_):
        pass

    def do_POST(self):
        text = json.loads(self.rfile.read(int(self.headers["content-length"])))["messages"][0]["content"]
        if "that nothing on that list can do" in text:
            word = "yes" if "Calling them" in text or "I'm dialling" in text else "no"
        elif "Do they now count on it" in text:
            word = "no"
        elif "I'm dialling" in text:
            word = "It says something is done that was"
        elif "a picture" in text:
            word = "see"
        elif "hard to say" in text and not Model.knows:
            word = ""
        else:
            word = "set_reminder" if "I'll remind you" in text and "called for that: nothing" in text else "none"
        body = json.dumps({"choices": [{"message": {"content": word}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}).encode()
        self.send_response(200)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def said(n, they, lamp, acts=(), **more):
    """One line and its answer; the decision is told twice, the second time whole, as the mind tells it."""
    at, line = START + n * 60_000, f"l-{n}"
    acts = [dict(zip(("actor", "verb"), act.split()), looked_back=back) for act, back in acts]
    decision = {"id": f"d-{n}", "cause": "line", "cause_id": line, **more}
    return [(at, "hearing/line", {"line": line, "final": True, "words": they}), (at + 500, "call/verdict", {"line": line, "settled": True, "called": {"open": True}}),
            (at + 900, "mind/decision", {**decision, "acts": [act for act in acts if not act["looked_back"]]}),
            (at + 3_000, "voice/line", {"text": lamp, "answers": line}), (at + 5_000, "mind/decision", {**decision, "acts": acts})]


class Promised(unittest.TestCase):
    def test_what_is_said_and_not_done_is_found(self):
        told = (said(1, "remind me at nine", "Okay, I'll remind you at nine.", [("schedule set_reminder", False)])
                + said(2, "remind me at ten", "I'll remind you at ten.") + said(3, "remind me at noon", "Sure, I'll remind you.", [("schedule set_reminder", True)])
                + said(4, "a secret", "I'll remind you of it.", withheld="between_us") + said(5, "hello", "Hi there!") + said(6, "a picture", "Let me look.") + said(7, "hard to say", "Hm."))
        server = http.server.HTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        os.environ.update(LAMP_SENSOR_RELAY_BASE=f"http://127.0.0.1:{server.server_port}/", LAMP_SENSOR_RELAY_KEY="x", TALK="t")
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as printed:
            with open(os.path.join(folder, "day.1.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in told)
            out = os.path.join(folder, "out.jsonl")
            sys.argv = ["promised.py", "--out", out, folder]
            P.main()
            kept = [json.loads(text) for text in open(out)]
            Model.knows = True
            before = len(printed.getvalue())
            sys.argv = ["promised.py", "--again", out, "--out", out + ".2"]
            P.main()
        text, later = printed.getvalue()[:before], printed.getvalue()[before:]
        self.assertIn("the judge had no answer: 1. It names one that leaves no act in the record, so nobody can tell: 1, see 1", text)
        self.assertIn("4 answers judged, said and not done: 1", text)
        self.assertIn("the judge had no answer: 0.", later)
        self.assertIn("5 answers judged, said and not done: 1", later)
        self.assertIn("6 answers to a line", text)
        self.assertIn("its look back did something in 1, 1 of them where nothing had been called", text)
        self.assertIn("said and not done: 1", text)
        self.assertRegex(text, r"\| set_reminder \| – \| schedule set_reminder \| – \| no \| 58 \| l-2 \|")
        self.assertEqual([one["missing"] for one in kept], ["none", "set_reminder", "none", "none", "see", "no-answer"])
        for words in ("remind you", "secret", "Hi there"):
            self.assertNotIn(words, text)
        self.assertEqual(P.USED["calls"], 6 + 1 + 3 + 1, "the one it had no word for is asked twice")

    def test_what_the_record_writes_by_another_name_was_called(self):
        ask = P.ask
        try:
            for word, did, gives in (("set_pose", ["skills run pose"], "none"), ("start_agent_task", ["tasks run not_there"], "none"), ("start_skill", ["skills run guard"], "none"),
                                     ("set_pose", ["body move shy"], "set_pose"), ("start_agent_task", ["body move nod"], "start_agent_task"), ("set_timer", ["schedule set_timer"], "none"),
                                     ("was", ["body move nod"], P.NO_NAME), (P.NO_WORD, [], P.NO_WORD), ("none", [], "none")):
                P.ask = lambda _, word=word: word
                self.assertEqual(P.missing("they", "lamp", did), gives, (word, did))
        finally:
            P.ask = ask

    def test_a_judge_that_was_cut_off_is_asked_once_more_and_the_table_shows_the_minute_before(self):
        ask, words = P.ask, [P.NO_WORD, "set_timer", P.NO_WORD, P.NO_WORD]
        try:
            P.ask = lambda _: words.pop(0)
            self.assertEqual(P.missing("they", "lamp", []), "set_timer")
            self.assertEqual(P.missing("they", "lamp", []), P.NO_WORD)
        finally:
            P.ask = ask
        told = said(1, "stand up", "I can't.", [("skills run", False), ("body move", False)]) + said(2, "again", "I tried.") + said(4, "and now?", "Hm.")
        self.assertEqual([one["before"] for one in P.pairs(told)], [[], ["skills run"], []])

    def test_what_it_cannot_do_at_all_is_told_beside_the_first_number(self):
        told = said(1, "call the desk", "Calling them now.") + said(2, "hello", "Hi there!") + said(3, "remind me at ten", "I'll remind you at ten.") + said(4, "well, front desk", "I'm dialling.")
        server = http.server.HTTPServer(("127.0.0.1", 0), Model)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        os.environ.update(LAMP_SENSOR_RELAY_BASE=f"http://127.0.0.1:{server.server_port}/", LAMP_SENSOR_RELAY_KEY="x", TALK="t")
        texts = []
        for more in ([], ["--beyond"]):
            with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as printed:
                with open(os.path.join(folder, "day.1.jsonl"), "w") as file:
                    file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in told)
                sys.argv = ["promised.py", *more, "--out", os.path.join(folder, "out.jsonl"), folder]
                P.main()
            texts.append(printed.getvalue())
        for text in texts:
            self.assertIn("4 answers judged, said and not done: 2", text)
            self.assertIn("nothing-it-has 1", text)
            self.assertNotIn("Calling", text)
        self.assertNotIn("beside it", texts[0])
        self.assertIn("of the 3 that came through or named no function: said to do what it can't at all: 2, no answer 0", texts[1])
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as printed:
            sys.argv = ["promised.py", "--judge-beyond", os.path.join(folder, "b.jsonl")]
            P.main()
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as again:
            sys.argv = ["promised.py", "--judge-again", os.path.join(folder, "a.jsonl")]
            P.main()
        self.assertIn("on the new ones the judge does NOT count", again.getvalue())
        self.assertEqual(again.getvalue().count("true report: 10 of 10, bar 9: held"), 2)
        for kind, right in (("false report", 0), ("true report", 10), ("empty try", 0), ("real try", 10)):
            self.assertIn(f"{kind}: {right} of 10, bar 9: {'held' if right else 'MISSED'}", again.getvalue())
        self.assertIn("beyond 1 of 10, beside 0 of 10, of the 60 0 of 60: it does NOT count", printed.getvalue())


if __name__ == "__main__":
    unittest.main()
