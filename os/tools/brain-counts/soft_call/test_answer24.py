"""Synthetic cases with a separate bus recording. No lamp or model."""
import gzip
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from answer24 import cases, evidence, link, show
from test_awake_misses import LINE, event, play


class TestAnswer24(unittest.TestCase):
    def test_links(self):
        self.assertEqual(list(link("mind/decision", dict(cause_id="a", also=["b"], said=True))),
                         [("a", "said"), ("b", "shared")])
        self.assertEqual(list(link("mind/decision", dict(cause="moment", cause_id="a", said=True))), [])
        self.assertEqual(list(link("voice/line", dict(by="computer", answers="a"))), [])
        self.assertEqual(list(link("call/verdict", dict(line="a", settled=False))), [])

    def test_turn_opened_before_play_but_first_words_during_it(self):
        turn = event("hearing/turn", 100, line="a")
        empty = event("hearing/line", 300, line="a", words="")
        for prefix in ((turn,), (empty,), (turn, empty)):
            with self.subTest(prefix=prefix):
                name, result = evidence(play(*prefix, LINE), {"a": [(3500, "played")]}, set())
                self.assertEqual(name, "Y>Y")
                self.assertEqual(result["full"], [(3500, "played")])

    def test_earlier_speech_cannot_supply_an_answer(self):
        early = event("hearing/line", 300, line="a", words="already speaking")
        self.assertEqual(evidence(play(early, LINE), {"a": [(3500, "played")]}, set()),
                         ("no-text", {}))

    def test_ambiguity(self):
        other = event("hearing/line", line="b", words="another voice")
        self.assertEqual(evidence(play(LINE, other), {}, set()), ("split", {}))
        self.assertEqual(evidence(play(), {}, set()), ("no-text", {}))
        with self.assertRaises(ValueError):
            evidence(play(LINE), {}, {"a"})

    def test_new_list_is_anonymous_and_complete(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / "cases.jsonl"
            path.write_text("\n".join(json.dumps(play(key=f"private-{i}")) for i in range(24)))
            self.assertEqual(next(cases(root))[0], "case-01")
            path.write_text(json.dumps(play()))
            with self.assertRaises(ValueError):
                list(cases(root))

    def test_full_recording(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            with gzip.open(root / "cases.jsonl.gz", "wt") as f:
                for v in ("sam", "dan", "kar"):
                    for i in range(1, 9):
                        key = f"st-{v}-{i}"
                        line = event("hearing/line", line=key, words="private", final=True)
                        yes = event("call/verdict", 3500, line=key, settled=True, called={"open": True})
                        events = [line, yes]
                        if key == "st-kar-4":
                            events.append(event("mind/decision", 3400, cause_id=key, said=True))
                        print(json.dumps(play(*events, key=key)), file=f)
                print(json.dumps(play(key="lo-dan-1")), file=f)
            with gzip.open(root / "bus.jsonl.gz", "wt") as f:
                for e in [event("voice/line", 3900, by="lamp", answers="st-kar-2", text="private"),
                          event("voice/line", 4400, by="lamp", answers="st-kar-4"),
                          event("voice/line", 4600, by="lamp", answers="other"),
                          event("mind/decision", 4500, cause_id="st-dan-1", also=["st-kar-6"], said=True),
                          event("mind/decision", 3400, cause_id="st-sam-1", said=True),
                          event("mind/decision", 4100, cause_id="st-sam-1", said=True, over="whole")]:
                    print(json.dumps(e), file=f)
            out = io.StringIO()
            with redirect_stdout(out):
                show(root)
            result = out.getvalue()
            self.assertNotIn("private", result)
            self.assertIn("st-kar-2 N>N | Y | played | played", result)
            for key, n in dict(played=24, case_said=1, bus_said=2, voice_line=2,
                               shared=1, direct_either=4, only_later=2).items():
                self.assertIn(f"'{key}': {n}", result)
