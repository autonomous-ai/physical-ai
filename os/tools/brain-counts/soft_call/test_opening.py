"""Synthetic events on two clocks. No audio, lamp or model."""
import unittest

from opening import observed_pair, opening


def event(at, topic="hearing/turn", line="a", **fields):
    return {"at": at, "t": topic, "b": dict(fields, line=line)}


def case(*events):
    return {"said": [{"from": 10000, "to": 12000}], "events": list(events)}


TURN = event(10500, state="speaking")
READ = event(12500, "hearing/line", final=True, start_us=3000000)
VOTE = event(13000, "call/verdict", at_us=5800000)


class TestOpening(unittest.TestCase):
    def test_start_by_same_line_with_a_later_verdict(self):
        other = event(13000, "call/verdict", line="b", at_us=9000000)
        self.assertEqual(opening(case(VOTE, READ, TURN, other)), ("began", "+200.0..+200.0ms"))

    def test_prior_turn_outweighs_renewal_or_resume(self):
        for t in ("hearing/turn", "hearing/line"):
            old = event(9400, t)
            self.assertEqual(opening(case(old, event(10100, state="resumed"), READ, VOTE))[0],
                             "already-open")

    def test_first_observation_can_be_late(self):
        earlier = event(13500, "call/verdict", at_us=6600000)
        self.assertEqual(opening(case(TURN, READ, earlier))[0], "already-open")

    def test_unknown_is_not_a_fresh_start(self):
        self.assertEqual(opening(case(READ, VOTE))[0], "unobserved")
        self.assertEqual(opening(case(READ, VOTE, event(10400, state="ended")))[0], "unobserved")
        self.assertEqual(opening(case(TURN, VOTE))[0], "unknown-start")
        self.assertEqual(opening(case(TURN, READ))[0], "unknown-clock")
        self.assertEqual(opening(case(TURN, READ, VOTE, event(11800, line="b")))[0], "multiple")

    def test_heartbeat_and_boundary_disagreement(self):
        beat = event(10700, "voice/now", at_us=3700000)
        self.assertEqual(opening(case(TURN, READ, beat))[0], "began")
        before = event(11000, "voice/now", at_us=4000001)
        self.assertEqual(opening(case(TURN, READ, VOTE, before))[0], "uncertain")

    def test_opening_receipt_is_independent_of_sound_estimate(self):
        turn = event(10100, state="speaking", since_us=3000000)
        initial = event(10101, "hearing/line", start_us=3000000, final=False)
        earlier = event(11000, "voice/now", at_us=4000001)
        c = case(READ, initial, earlier, VOTE, turn)
        self.assertEqual(opening(c)[0], "uncertain")
        self.assertEqual(observed_pair(c), "pair+100,+101ms")
        self.assertEqual(observed_pair(case(turn, initial, event(9700))), "earlier")

    def test_later_updates_cannot_stand_in_for_an_opening(self):
        turn = event(10100, state="speaking", since_us=3000000)
        for changes in (dict(until_us=3300000), dict(words="partial"),
                        dict(start_us=3100000), dict(final=True), dict(opened="computer")):
            values = dict(start_us=3000000, final=False)
            values.update(changes)
            with self.subTest(changes=changes):
                self.assertEqual(observed_pair(case(turn, event(10101, "hearing/line", **values))),
                                 "unconfirmed")
        self.assertEqual(observed_pair(case(turn, READ)), "late")
        self.assertEqual(observed_pair(case(turn)), "missing")
        self.assertEqual(observed_pair(case(turn, event(10100, line="b"))), "ambiguous")
