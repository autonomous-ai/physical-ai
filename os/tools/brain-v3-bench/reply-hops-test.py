#!/usr/bin/env python3
"""reply_hops.py's tests: python3 -I os/tools/brain-v3-bench/reply-hops-test.py"""
import datetime
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("reply_hops", os.path.join(HERE, "reply_hops.py"))
hops = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hops)


def turn(at, request=7, last=250, came=20, asked=90, begun=900, first=None, piece=1000, audio=1400, fixed=""):
    """One answered line's journal lines, its words back at `at` s."""
    stamp = lambda ms: "%.6f lamp pai[1]: " % (at + ms / 1000)
    voice = "pai-voice second: request %d " % request
    first = first or begun
    end = first + 300
    return [
        stamp(0) + voice + "heard 6 words, the last %d ms after the line ended" % last,
        stamp(piece) + voice + "first piece to the voice %d ms after the words were heard, 5 words" % piece,
        stamp(came + end) + "pai-mind: line l-%d: whole; first words %d ms, the end %d ms after it came; 0 acts; "
        "model 1: asked at %d ms, begun at %d ms, done at %d ms" % (request, first, end, asked, begun, end),
        stamp(audio) + voice + "first answer audio %d ms after the words were heard%s" % (audio, fixed),
    ]


class Hops(unittest.TestCase):
    def test_the_hops_add_up_to_the_whole(self):
        (got,), left = hops.turns(turn(1000.0))
        self.assertEqual([round(got[h]) for h in hops.HOPS], [250, 20, 90, 810, 0, 80, 400])
        self.assertEqual(round(sum(got[h] for h in hops.HOPS)), got["all"])
        self.assertEqual((got["all"], left), (1650, 0))

    def test_an_act_before_the_words_is_its_own_hop(self):
        (got,), _ = hops.turns(turn(1000.0, first=2100, piece=2200, audio=2600))
        self.assertEqual([round(got[h]) for h in hops.HOPS], [250, 20, 90, 810, 1200, 80, 400])

    def test_the_minds_answer_is_timed_by_when_its_first_piece_was_sent(self):
        said = "first piece to the voice 1000 ms after the words were heard, 5 words"
        sent = ("ElevenLabs piece %d: 21 chars, sent %d ms after the words were heard on a reused connection; "
                "its first audio byte 390 ms after it went")
        lines = turn(1000.0)
        self.assertIn(said, lines[1])
        second = lines[1].replace(said, sent % (2, 1300))
        lines[1] = lines[1].replace(said, sent % (1, 1000))
        (got,), left = hops.turns([second] + lines)
        self.assertEqual([round(got[h]) for h in hops.HOPS], [250, 20, 90, 810, 0, 80, 400])
        self.assertEqual(left, 0)

    def test_a_copy_reads_the_same_in_each_form(self):
        now = datetime.datetime(2026, 12, 23, 7, 0)
        at = datetime.datetime(2026, 12, 23, 6, 45).timestamp()
        for form in ("%b %d %H:%M:%S.%f", "%Y-%m-%dT%H:%M:%S.%f+07:00"):
            lines = []
            for line in turn(at):
                stamp, _, rest = line.partition(" ")
                lines.append(datetime.datetime.fromtimestamp(float(stamp)).strftime(form) + " " + rest)
            got, left = hops.turns(hops.copied(lines, now))
            self.assertEqual(([t["all"] for t in got], left), ([1650], 0))
            self.assertAlmostEqual(got[0]["at"], at * 1000, delta=1)
        self.assertEqual(list(hops.copied(turn(at), now)), turn(at))

    def test_a_request_number_used_again_after_a_restart_is_its_own_turn(self):
        got, _ = hops.turns(turn(1000.0) + turn(5000.0, audio=3400))
        self.assertEqual([t["all"] for t in got], [1650, 3650])

    def test_a_fixed_line_or_one_the_mind_never_had_is_left_out_and_told(self):
        fixed = turn(1000.0, fixed=": its fixed line, said now")
        elsewhere = [line for line in turn(2000.0, 8) if "pai-mind" not in line]
        self.assertEqual(hops.turns(fixed + elsewhere), ([], 2))

    def test_a_line_heard_and_not_answered_is_no_turn(self):
        self.assertEqual(hops.turns(turn(1000.0)[:1] + ["-- Boot 1 --", ""]), ([], 0))

    def test_the_table_tells_the_slow_ones_apart(self):
        found, _ = hops.turns(turn(1000.0) + turn(2000.0, 8, begun=2900, piece=3000, audio=3400))
        text = "\n".join(hops.table("All", found))
        self.assertIn("2 answers, 1 past 3 s", text)
        self.assertRegex(text, r"\| model \| 810 \| 2810 \| 2810 \| 2810 \|")
        self.assertIn("no answer", hops.table("After", [])[0])

    def test_the_split_is_the_last_time_the_clock_said_it(self):
        now = datetime.datetime(2026, 12, 23, 3, 40)
        day = lambda text: datetime.datetime.fromtimestamp(hops.split_ms(text, now) / 1000)
        self.assertEqual(day("03:30"), datetime.datetime(2026, 12, 23, 3, 30))
        self.assertEqual(day("04:30"), datetime.datetime(2026, 12, 22, 4, 30))

    def test_the_programs_still_write_these_lines(self):
        """The formats are read from the programs' source, so a changed line fails here and not on a lamp."""
        crates = os.path.join(HERE, "..", "..", "crates")
        with open(os.path.join(crates, "voice", "src", "second_provider.rs")) as f:
            voice = f.read()
        with open(os.path.join(crates, "mind", "src", "lib.rs")) as f:
            mind = f.read()
        with open(os.path.join(crates, "voice", "src", "second_provider", "net", "tts.rs")) as f:
            self.assertIn("request {} {} piece {}: {} chars, sent {} ms after the words were heard on", f.read())
        for said in ("heard {} words, the last {} ms after the line ended",
                     "first piece to the voice {} ms after the words were heard",
                     "first answer audio {first_ms} ms after the words were heard",
                     "first answer audio {} ms after the words were heard: its fixed line"):
            self.assertIn(said, voice)
        for said in ("pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}",
                     '"; model {}: {}, {}, {}"', '"{name} at {} ms"'):
            self.assertIn(said, mind)


if __name__ == "__main__":
    unittest.main()
