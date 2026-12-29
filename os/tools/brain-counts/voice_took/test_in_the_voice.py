"""python3 -B -I test_in_the_voice.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, f"{name}.py"))
    found = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(found)
    return found


I, H = module("in_the_voice"), module("in_hand")
WALL, S = 1_798_000_000_000, 1_000_000


class InTheVoice(unittest.TestCase):
    def test_each_part_has_its_own_time(self):
        """Words given at 10.0 s, asked for at 10.1, connected 1 ms, answered 200, first sound 20, whole 400 ms on for 1 s of sound, heard at 10.561."""
        row = lambda at, topic, /, **body: json.dumps({"t": topic, "at": WALL + int(at * 1000), "b": body}) + "\n"
        rows = [row(9.9, "mind/decision", id="d-1", cause="line", cause_id="l-1"),
                row(10.561, "act/progress", id="d-1-s1", kind="speech", status="started", cause="d-1", at_us=int(10.561 * S), took_ms=561),
                row(11.6, "voice/saying", of="d-1-s1", words="secret words", to=24000, **{"from": 0, "at": 0})]
        journal = f"{WALL / 1000 + 10.8:.6f} lamp pai-speak[1]: pai-speak: 14 letters from elevenlabs, nearer: connected 1 ms, answered 200 ms, first sound 20 ms, whole 400 ms; 700 ms in all\n"
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            for name, text in (("bus.jsonl", "".join(rows)), ("journal.txt", journal)):
                with open(os.path.join(folder, name), "w") as file:
                    file.write(text)
            sys.argv = ["in_the_voice.py", "--journal", os.path.join(folder, "journal.txt"), folder]
            I.main()
        text = out.getvalue()
        self.assertIn("1 answers heard, 1 with their request in the journal", text)
        for part, ms in (("written", 100), ("connected", 1), ("answered", 200), ("first", 20), ("in hand", 140), ("heard", 100)):
            self.assertIn(f"| {part} | {ms} |", text)
        self.assertIn("comes 2.5 times as fast", text)
        self.assertNotIn("secret", text)

    def test_a_find_goes_by_the_decision_that_names_it(self):
        """The voice is asked at 20.0 s, the maker at 20.27: that is what stands before the maker."""
        row = lambda at, topic, /, **body: (WALL + int(at * 1000), topic, body)
        rows = [row(20.7, "act/progress", id="d-2-s1", kind="speech", status="started", at_us=int(20.7 * S), took_ms=700), row(21, "voice/saying", of="d-2-s1", words="x", to=24000, **{"from": 0, "at": 0}),
                row(22, "mind/decision", id="d-2", cause="moment", cause_id="found-1", says=["d-2-s1"])]
        asked = I.T.read([f"{WALL / 1000 + 20.97:.6f} lamp pai-speak[1]: pai-speak: 14 letters from elevenlabs: connected 0 ms, answered 400 ms, first sound 0 ms, whole 300 ms; 700 ms in all"])
        asked = [one for one in asked if one["to_first"] is not None]
        (find,) = I.answers(rows, asked, finds=True)
        self.assertEqual((round(find["written"]), find["answered"]), (270, 400))
        self.assertEqual(I.answers(rows, asked), [])

    def test_what_has_to_be_in_hand(self):
        at_once = [(200, 900)]
        quick = [(200, 100), (240, 200), (280, 300), (320, 400), (360, 900)]
        # 100 ms are here, and the next comes only after 250: played from the first on, there is a hole of 150.
        slow = [(200, 100), (450, 400), (500, 900)]
        self.assertEqual([H.waits(came) for came in (at_once, quick, slow)], [0, 120, 250])
        self.assertEqual([H.needs(came) for came in (at_once, quick, slow)], [0, 0, 400])
        self.assertEqual([H.breaks(slow, lead) for lead in (0, 100, 200, 350)], [True, True, False, False])
        self.assertFalse(H.breaks(quick, 0))
        self.assertEqual(len(H.WORDS), 90)
        with contextlib.redirect_stdout(io.StringIO()) as out:
            H.told([quick, slow, quick, at_once])
        self.assertIn("| 0 ms | 120 | 250 | 1 of 4 |", out.getvalue())


unittest.main()
