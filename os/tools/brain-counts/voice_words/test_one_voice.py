"""Local fixtures only. No lamp, no sound output."""
import base64, io, json, sys, tempfile, unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lamp_pair
import one_voice
from lamp_list import cases

HERE = Path(__file__).resolve().parent
PLAN = cases("kinds")


def reads(change=None):
    """Each line read right, with no hole; `change` puts others in place."""
    out = {case["id"]: (lamp_pair.words(case["text"]), {"first_ms": 420.0, "largest_step_ms": 0.0}) for case in PLAN}
    out.update(change or {})
    return out


def report(change=None, heard=None, asks=None, played=None):
    asks = {case["id"]: "yes" for case in PLAN if case["kind"] == "question"} if asks is None else asks
    with redirect_stdout(io.StringIO()) as out:
        one_voice.report(reads(change), heard or {}, asks, {case["id"]: True for case in PLAN} if played is None else played)
    return out.getvalue().splitlines()[len(PLAN) if played is None else len(played):]


class OneVoice(unittest.TestCase):
    def test_the_list(self):
        self.assertEqual([case["kind"] for case in PLAN], ["plain"] * 10 + ["question"] * 10)
        self.assertEqual(len({case["text"] for part in ("core", "more", "kinds") for case in cases(part)}), 120)
        # Only the voice makes a question of these: none begins as one does.
        for case in PLAN[10:]:
            self.assertTrue(case["text"].endswith("?"))
            self.assertNotIn(case["text"].split()[0].lower(), "do does did is are was were can could will would who what which where when why how have has".split())
        laughs = json.loads((HERE.parent / "how_it_speaks" / "laugh10.json").read_text())
        self.assertEqual([case["id"] for case in laughs], one_voice.LAUGHS)

    def test_the_bars(self):
        plain, asks = [[case["id"] for case in PLAN if case["kind"] == kind] for kind in ("plain", "question")]
        text = {case["id"]: case["text"] for case in PLAN}
        times = {"first_ms": 150.0, "largest_step_ms": 0.0}
        less = lambda one: (lamp_pair.words(text[one])[1:], times)
        hole = lambda one, ms: (lamp_pair.words(text[one]), dict(times, largest_step_ms=ms))
        self.assertEqual(report()[0], "a plain line: 10 of 10, no 0, open 0: HELD")
        self.assertIn("the middle 420 ms, the last 420, of 20", report()[2])
        # Nine that were played are too few, though all of them are right (Rebrand).
        self.assertEqual(report(played=dict.fromkeys(plain[:9], True))[0], "a plain line: 9 of 9, no 0, open 0: too few")
        # A tenth that was asked for and never begun changes nothing (Rebrand). One that began and wasn't said to its end is a no.
        row = lambda one, line="spoken", acts=("began",): {"id": one, "line": line, "events": {"act/progress": list(acts)}}
        for line in ("muted", "refused", "dropped", None):
            with redirect_stdout(io.StringIO()) as out:
                lines = one_voice.begun([*map(row, plain[:9]), row(plain[9], line, ())])
            self.assertIn(f"never begun, so no case: {plain[9]} {line}", out.getvalue())
            self.assertEqual(report(played=lines)[0], "a plain line: 9 of 9, no 0, open 0: too few")
        lines = one_voice.begun([*map(row, plain[:8]), row(plain[8], "dropped"), row(plain[9], "dropped")])
        self.assertEqual(report(played=lines)[0], "a plain line: 8 of 10, no 2, open 0: MISSED")
        # An ear's no stands, also where the reader had each word.
        self.assertEqual(report(heard={plain[0]: "wrong"})[0], "a plain line: 9 of 10, no 1, open 0: HELD")
        # A word read otherwise is for an ear, and open until then.
        one, two = plain[:2]
        self.assertEqual(report({one: less(one)})[0], "a plain line: 9 of 10, no 0, open 1: HELD")
        both = {one: less(one), two: less(two)}
        self.assertEqual(report(both)[0], "a plain line: 8 of 10, no 0, open 2: open")
        self.assertEqual(report(both, {one: "said"})[0], "a plain line: 9 of 10, no 0, open 1: HELD")
        self.assertEqual(report(both, {one: "wrong", two: "wrong"})[0], "a plain line: 8 of 10, no 2, open 0: MISSED")
        # A hole is one, whatever an ear says of the words.
        self.assertEqual(report({one: hole(one, 100.0), two: hole(two, 400.0)}, {one: "said", two: "said"})[0], "a plain line: 8 of 10, no 2, open 0: MISSED")
        self.assertEqual(report({one: hole(one, 99.0)})[0], "a plain line: 10 of 10, no 0, open 0: HELD")
        # No sound of it, or nothing read: open, and no yes.
        self.assertEqual(report({one: ([], times), two: None})[0], "a plain line: 8 of 10, no 0, open 2: open")
        # A question nobody has heard is open, however well its words were read.
        self.assertEqual(report(asks={})[1], "a question: 0 of 10, no 0, open 10: open")
        self.assertEqual(report(asks={one: "no" if n < 2 else "yes" for n, one in enumerate(asks)})[1], "a question: 8 of 10, no 2, open 0: MISSED")
        self.assertEqual(one_voice.said("a laugh", ["yes"] * 9), "a laugh: 9 of 9, no 0, open 0: too few")

    def test_the_ear(self):
        with tempfile.TemporaryDirectory() as root:
            folder, heard = Path(root), []
            for one in ("laugh-01", "laugh-03"):
                (folder / f"{one}.wav").write_bytes(b"x")
            answers = iter(["", "what", "y", "n"])
            found = one_voice.ear(folder, "laugh", lambda _: next(answers), lambda clip: heard.append(clip.stem))
            self.assertEqual((found, heard), ({"laugh-01": "yes", "laugh-03": "no"}, ["laugh-01", "laugh-01", "laugh-03"]))
            with self.assertRaises(SystemExit):
                one_voice.ear(folder, "laugh", input, print)
            with redirect_stdout(io.StringIO()) as out:
                one_voice.laughs(folder)
            self.assertEqual(out.getvalue(), "a laugh: 1 of 2, no 1, open 0: too few\n")
            with self.assertRaises(SystemExit):
                one_voice.ear(folder, "asks", input, print)
            # Nine laughs that sounded aren't ten.
            (folder / "laugh.json").write_text(json.dumps({f"laugh-{n:02}": "yes" for n in range(1, 10)}))
            with redirect_stdout(io.StringIO()) as out:
                one_voice.laughs(folder)
            self.assertEqual(out.getvalue(), "a laugh: 9 of 9, no 0, open 0: too few\n")
            # A plain line the reader read otherwise: heard first, then shown.
            (folder / f"{PLAN[0]['id']}.wav").write_bytes(b"x")
            shown = []
            with redirect_stdout(io.StringIO()) as out:
                one_voice.ear(folder, "words", lambda question: shown.append(question) or "n", lambda clip: shown.append(clip.stem))
            self.assertEqual((shown[0], PLAN[0]["text"] in shown[1], out.getvalue()), (PLAN[0]["id"], True, f"--heard {PLAN[0]['id']}=wrong\n"))

    def test_marks(self):
        self.assertEqual(one_voice.marks(["105=said"], ("said", "wrong")), {"105": "said"})
        for given in (["105=yes"], ["105=said", "105=wrong"]):
            with self.assertRaises(SystemExit):
                one_voice.marks(given, ("said", "wrong"))

    def test_cut_out_of_a_record(self):
        """One question and one plain line out of the bus record: the question alone becomes a clip, as long as it sounded."""
        with tempfile.TemporaryDirectory() as root:
            run, bus = Path(root) / "run", Path(root) / "bus.jsonl"
            run.mkdir()
            (run / "run.json").write_text(json.dumps({"block": "kinds", "lamp": "test", "build": "x"}))
            rows, record = [], []
            put = lambda topic, raw: record.append({"header": {"topic": topic}, "payload_b64": base64.b64encode(raw).decode()})
            for n, case in enumerate((PLAN[0], PLAN[10])):
                ask, at = f"say-{n}", (n + 1) * 1_000_000
                start = {"id": ask, "at_us": at, "took_ms": 400}
                heard = {"of": ask, "from": 0, "to": 2400, "start_us": at, "end_us": at + 100_000, "level": 0.3, "ended": "whole"}
                rows.append({"id": case["id"], "line": "spoken", "events": {"act/progress": [start], "speaker/played": [heard]}})
                put("act/progress", json.dumps(dict(start, status="started", kind="speech", what="say")).encode())
                put("speaker/play", json.dumps({"of": ask, "from": 0}).encode() + b"\n" + (1_000).to_bytes(2, "little") * 2400)
                put("speaker/played", json.dumps(heard).encode())
            (run / "plays.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
            bus.write_text("".join(json.dumps(row) + "\n" for row in record))
            folder = Path(root) / "clips"
            with redirect_stdout(io.StringIO()):
                self.assertEqual(one_voice.cut(run, bus, folder), 1)
            clips = list(folder.iterdir())
            self.assertEqual([clip.stem for clip in clips], [PLAN[10]["id"]])
            self.assertAlmostEqual(clips[0].stat().st_size, 44 + 3200, delta=80)
            with redirect_stdout(io.StringIO()):
                self.assertEqual(one_voice.cut(run, bus, Path(root) / "plain", [PLAN[0]["id"]]), 1)
            with self.assertRaises(SystemExit):
                one_voice.cut(run, bus, Path(root) / "other", ["01"])


if __name__ == "__main__":
    unittest.main()
