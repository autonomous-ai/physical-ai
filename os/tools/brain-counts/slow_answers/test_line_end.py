import contextlib
import io
import unittest

from line_end import evidence, inspect, report


def row(ms, topic, **data):
    return ms, topic, dict(data, line="example")


def events():
    return [
        row(1000, "hearing/line", start_us=1000000, final=False),
        row(1600, "hearing/line", start_us=1000000, final=False,
            until_us=1300000, words="unfinished"),
        row(1700, "call/pause", at_us=1700000, until_us=1300000, finished="no"),
        row(1800, "hearing/turn", state="resumed", since_us=1800000),
        row(2200, "hearing/turn", state="pausing", since_us=2000000),
        row(2300, "hearing/turn", state="pausing", since_us=2000000),
        row(2500, "hearing/line", start_us=1000000, final=False,
            until_us=2000000, words="test phrase"),
        row(2510, "call/pause", at_us=2510000, until_us=2000000, finished="asked"),
        row(2850, "call/pause", at_us=2850000, until_us=2000000, finished="yes"),
        row(2860, "hearing/turn", state="ended", since_us=2860000),
        row(3100, "hearing/line", final=True, start_us=1000000, words="test phrase",
            sound={"for_ms": 1000}, again="coming"),
        row(3110, "call/verdict", at_us=3110000, called={"open": True}, settled=True),
        row(3800, "hearing/line", final=True, start_us=1000000, words="correction",
            sound={"for_ms": 1000}, again="better"),
        row(6200, "act/progress", id="speech", status="started", kind="speech",
            cause="example", what="say", at_us=6200000, took_ms=200),
    ]


class Wait(unittest.TestCase):
    def test_two_clocks_and_two_readings(self):
        r = inspect(events())
        self.assertEqual([r[k] for k in ("open", "to pause", "pause to words",
                                         "words before close", "after decision", "read")],
                         [860, 200, 300, 360, 10, 240])
        self.assertEqual(r["more speech"], 1)
        self.assertEqual(r["finished"], "yes")
        self.assertTrue(r["same first"])
        self.assertFalse(r["same settled"])

    def test_absent_and_tied_events(self):
        seq = events()
        self.assertIsNone(inspect(seq[:9] + seq[10:]))
        self.assertIsNone(inspect(seq[:11])["same settled"])
        seq[6] = (2860, *seq[6][1:])
        self.assertNotIn("words before close", inspect(seq))
        self.assertEqual(inspect(seq[:7] + seq[9:])["finished"], "unobserved")

    def test_last_partial_does_not_replace_the_first(self):
        seq = events()
        seq.insert(7, row(2600, "hearing/line", final=False, until_us=2000000,
                          words="correction", another_voice=True))
        r = inspect(seq)
        self.assertTrue(r["same first"])
        self.assertFalse(r["same last"])
        self.assertTrue(r["other"])

    def test_failed_or_absent_reread_cannot_confirm_early_words(self):
        for state in ("none", "not_read", None):
            seq = events()
            seq[12][2].update(again=state, words="test phrase")
            self.assertIsNone(inspect(seq)["same settled"])

    def test_name_fragment_is_not_pause_text(self):
        seq = events()
        seq[6][2].update(since_name=True)
        self.assertNotIn("words before close", inspect(seq))

    def test_yes_is_measurable_without_an_end_and_does_not_replace_it(self):
        seq = events()
        del seq[9]
        self.assertIsNone(inspect(seq))
        self.assertEqual(evidence(seq), {"match": "turns without ended",
                                         "last to yes": 850, "text to yes": 350,
                                         "yes to final": 250})
        self.assertEqual(evidence([e for e in seq if e[1] != "hearing/turn"])["match"],
                         "no turns")

    def test_unrelated_or_late_decisions_are_not_a_match(self):
        seq = events()
        seq[8][2]["until_us"] -= 1
        seq.append(row(3210, "call/pause", at_us=3210000, until_us=2000000, finished="yes"))
        self.assertEqual(evidence(seq), {"match": "both"})

    def test_same_cohort_counts_no_words(self):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            report(events())
        out = buf.getvalue()
        self.assertIn("answers 1 unmatched 0", out)
        self.assertIn("median 1100.0", out)
        self.assertIn("same settled 0 of 1", out)
        for s in ("example", "test phrase", "unfinished", "correction"):
            self.assertNotIn(s, out)


if __name__ == "__main__":
    unittest.main()
