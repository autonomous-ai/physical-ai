"""python3 -B -I test_when_paused.py"""
import base64
import contextlib
import gzip
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("w", Path(__file__).with_name("when_paused.py"))
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)


def sample(n=0, parts=2):
    ms = n * 10000
    def event(t, topic, **b):
        return dict(at=ms+t, t=topic, b=b)
    def played(j):
        t = ms+1100+1000*j
        return event(t-ms, "speaker/played", **{"of": f"private-{n}", "from": 100*j, "to": 100*j+100,
                     "start_us": (t-100)*1000, "end_us": t*1000, "level": .05})
    ev = [event(900, "call/verdict", line=f"ask-{n}", settled=True, called=dict(open=True), at_us=(ms+900)*1000)]
    ev += [played(i) for i in range(parts)]
    return dict(said=[{"words": "Lamp private", "from": ms, "to": ms+800}], events=ev)


def row(t, topic="hearing/turn", line="new", **b):
    return t*1000, topic, dict(line=line, **b)


def now(t, silent=False, caller="ask-0"):
    return t*1000, "voice/now", dict(answers=caller, silent=silent)


class Trace(unittest.TestCase):
    def gap(self, *extra, voice=True):
        rows = list(extra)
        if voice:
            rows.extend([now(980), now(1050, True), now(1700, True), now(1900)])
        rows.sort(key=lambda r: r[0])
        _, gaps = W.report(sample(), rows, [], W.holds(rows))
        return gaps[0]

    def test_previous_not_current(self):
        key, text = self.gap(row(980, "call/verdict", "before", settled=True, said_to="person"),
                             row(990, "call/pause", "before", to_others=True),
                             row(1040, state="speaking"), row(1090, "call/pause", to_others=True),
                             row(2300, "call/verdict", settled=True, said_to="person"))
        self.assertEqual(key, "edge/open/-")
        self.assertIn("edge(-50ms)", text)
        self.assertIn("preceding=person", text)
        self.assertIn("to-others+40ms/during,person+1250ms/after", text)

    def test_current_and_revocation(self):
        voice = row(1000, state="speaking")
        other = row(1020, "call/pause", to_others=True)
        self.assertEqual(self.gap(voice, other)[0], "edge/to-others/-")
        self.assertEqual(self.gap(voice, other, row(1030, "call/pause", to_others=False))[0], "edge/open/-")
        self.assertEqual(self.gap(row(1000, state="goes_on"))[0], "edge/goes-on/-")
        self.assertEqual(self.gap(voice, other, row(1040, "call/verdict", called=dict(open=True)))[0],
                         "edge/call-pending/-")

    def test_missing_is_not_no(self):
        self.assertEqual(self.gap()[0], "edge/no-turn/-")
        self.assertEqual(self.gap(row(990, state="speaking"), voice=False)[0], "play-only/open/-")
        self.assertEqual(self.gap(now(1050, True, "wrong"), voice=False)[0], "play-only/no-turn/-")
        self.assertEqual(self.gap(now(1050, True), voice=False)[0], "silent-seen/no-turn/-")
        self.assertEqual(self.gap(row(1050, state="speaking"))[0], "edge/order-unclear/-")

    def test_known_at_break_not_at_hold(self):
        key, text = self.gap(row(1040, state="speaking"), row(1070, "call/verdict", settled=True, said_to="person"))
        self.assertEqual(key, "edge/open/-")
        self.assertIn("at-play=settled/person", text)
        self.assertIn("person+20ms/during", text)
        self.assertEqual(self.gap(row(1010, state="speaking"), row(1020, "call/verdict",
                                  settled=True, said_to="private"))[0], "edge/settled/no-unspecified")

    def test_answer_change_and_many_holds(self):
        key, text = self.gap(now(1200, True), now(1260), now(1400, True), now(1510, True, "wrong"), voice=False)
        self.assertEqual(key, "multiple")
        self.assertEqual(text.count(" | "), 2)
        self.assertEqual(self.gap(row(1000, state="speaking"), row(1020, state="ended"),
                         row(1040, "call/pause", leaves="ask-0"))[0], "edge/leaves-answer/-")

    def test_sample_coverage(self):
        a, b = [e["b"] for e in sample()["events"][1:]]
        b["from"] = 150
        self.assertEqual(W.playback(a, b, [])[2], "missing-samples")
        quiet = {**a, "from": 100, "to": 150, "level": .0001, "start_us": 1100000, "end_us": 2000000}
        self.assertEqual(W.playback(a, b, [quiet]), (1100000, 1100000, "quiet-blocks"))

    def test_stripped_play_times(self):
        case = sample()
        blocks = []
        for e in case["events"][1:]:
            blocks.append(dict(e["b"], _report_us=e["at"]*1000))
            del e["b"]["start_us"]
        with contextlib.redirect_stdout(io.StringIO()):
            size, gaps = W.report(case, [], blocks, [])
            self.assertEqual(size, 2)
            self.assertIn("break=900ms", gaps[0][1])
            _, gaps = W.report(case, [], blocks[:1], [])
            self.assertEqual(gaps[0][0], "unresolved")

    def test_recorder_and_privacy(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            with gzip.open(folder/"cases.jsonl.gz", "wt") as cases:
                for i, parts in enumerate([2]*7+[1]*9+[3]*13+[0]):
                    print(json.dumps(sample(i, parts)), file=cases)
            (folder/"lamp").mkdir()
            for at, topic, b in [now(950), row(1010, state="speaking", since_us=970000), now(1050, True)]:
                with (folder/"lamp"/(topic.replace("/", "_")+".jsonl")).open("a") as bus:
                    payload = base64.b64encode(json.dumps(b).encode()).decode()
                    print(json.dumps(dict(header=dict(topic=topic, at_us=at, at_unix_ms=at//1000),
                                          payload_b64=payload)), file=bus)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                W.run(folder)
            for expected in ["answers 29 in 1/2/3+ 9 7 13", "first gap per answer 20", "all gaps 33",
                             "edge/open/-=1"]:
                self.assertIn(expected, out.getvalue())
            self.assertNotIn("private", out.getvalue())
            self.assertNotIn("ask-", out.getvalue())


if __name__ == "__main__":
    unittest.main()
