"""python3 -IB test_open_inputs.py"""
from pathlib import Path
import gzip
import json
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent


class TestOpenInputs(unittest.TestCase):
    def setUp(self):
        self.cases, self.bus, self.day = [], [], []

    def add(self, asks, *, opened=True, decision=True, also=False, withheld=False):
        n = len(self.cases)
        start = 1000 + n * 3000
        key = f"secret-line-{n}"
        self.cases.append({"said": [{"from": start, "to": start+900, "words": "the boat"}]})
        for last, text in [(False, "the goat"), (True, "the boat")]:
            self.bus.append(dict(t="hearing/line", at=start+100+700*last,
                                 b=dict(line=key, start_us=start*1000, words=text, final=last)))
        self.bus.append(dict(t="call/verdict", b=dict(line=key, settled=False, called=dict(open=not opened))))
        self.bus.append(dict(t="call/verdict", b=dict(line=key, settled=True, called=dict(open=opened))))
        if decision:
            body = dict(id=f"secret-{n}-1", cause="line", cause_id=key, said=True)
            self.bus.append(dict(topic="mind/decision", body=json.dumps(body)))
        if also:
            self.bus.append(dict(t="mind/decision", b=dict(cause="line", cause_id="other", also=[key])))
        for number, text in asks:
            messages = [dict(role="user", content=text)]
            self.day.append(dict(by="mind", what="asked", id=f"secret-{n}-{number}",
                                 facts=dict(cause="line", cause_id=key, round=1),
                                 words=dict(messages=messages), withheld=withheld))

    def test_ends_parts_and_duplicate_decisions(self):
        sys.path.insert(0, str(HERE))
        from open_inputs import Trace
        from corrections import corrections
        trace = Trace(corrections)
        def decision(name, **fields):
            trace.observe_body("mind/decision", dict(cause="line", cause_id="q",
                                                    id=name, said=True, **fields))
        def voice(ask, line="q", by="lamp", cut=False):
            trace.observe_body("voice/line", dict(answers=line, by=by, ask=ask, cut=cut))
        trace.ids["q"] = ["d-1"]
        decision("d-1")
        decision("d-1", over="whole", models=["secret-model"])
        voice("d-1-s1", line="other")
        voice("d-1-s1", by="skill")
        voice("d-1-s1")
        voice("d-1-p2-s1")
        self.assertEqual(trace.voice_counts("q", trace.decisions["q"]),
                         (2, 1, 0, 1, 1, 0, 2, 0, 0, 1, 1, 1, 0))
        decision("d-10", over="cut")
        voice("d-10-s1", cut=True)
        voice("d-11-s1")
        voice(None)
        self.assertEqual(trace.voice_counts("q", trace.decisions["q"]),
                         (3, 2, 0, 2, 1, 1, 5, 1, 2, 2, 1, 1, 0))

    def test_trace_preserves_counts_and_hides_words_and_ids(self):
        self.add([], opened=False, decision=False)
        self.add([], decision=False, also=True)
        self.add([(1, "the goat"), (1, "the goat")])
        self.add([(1, "the goat"), (2, "the boat")])
        self.add([(1, "the boat")], withheld=True)
        self.add([(1, "see the boat")])
        self.add([(2, "see the goat")])
        self.add([(1, "the boat")])
        self.add([(1, "the goat")])
        self.bus.append(dict(t="voice/line", b=dict(by="lamp", answers="secret-line-5",
                                                   ask="secret-5-1-s1", text="boat", own="guide")))
        with tempfile.TemporaryDirectory() as folder:
            for name, group in [("cases", self.cases), ("bus", self.bus), ("day.0", self.day)]:
                with gzip.open(Path(folder, name+".jsonl.gz"), "wt") as f:
                    for row in group:
                        print(json.dumps(row), file=f)
            cmd = [sys.executable, "-IB", HERE / "corrections.py", folder, "--day", folder]
            regular = subprocess.check_output(cmd, text=True).splitlines()
            trace = subprocess.check_output(cmd + ["--trace-open"], text=True).splitlines()
        self.assertEqual(trace[1], regular[-1])
        self.assertEqual(trace[2], "runs 1 with topic {'call/verdict': 1, 'mind/decision': 1, 'voice/line': 1}")
        start = next(n for n, row in enumerate(trace) if row.startswith("open calls:"))
        self.assertCountEqual(trace[3:start], [
            "1 closed no_decision not_also no_round_one no_unique_text",
            "1 open no_decision also no_round_one no_unique_text",
            "1 open said not_also same_id_repeated no_unique_text",
            "1 open said not_also different_ids no_unique_text",
            "1 open said not_also one_linked withheld",
            "1 open said not_also one_linked new_only",
            "1 open said not_also id_mismatch old_only",
        ])
        self.assertIn("1 one_linked 1 1 0 1 0 0 1 0 0 1 1 0 1", trace[start+1:])
        self.assertNotRegex(" ".join(trace), "secret|boat|goat")


if __name__ == "__main__":
    unittest.main()
