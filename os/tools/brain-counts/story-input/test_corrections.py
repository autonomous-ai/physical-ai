"""python3 -IB test_corrections.py"""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from corrections import count, outcome
from story_input import first_users, select, tokens


class TestCorrections(unittest.TestCase):
    def setUp(self):
        self.script = tokens("Tell me about a boat.")
        self.live = tokens("tell me about a goat")
        self.versions = [(False, self.live), (True, self.script)]

    def test_writer(self):
        for text, want in [(self.script, "corrected"), (self.live, "earlier"),
                           (tokens("a goat"), "unmatched_input")]:
            self.assertEqual(outcome(self.script, self.versions, [text]), want)

    def test_no_correction_from_a_prefix_or_another_wrong_final(self):
        for early, final in [(self.script[:-1], self.script), (self.live, self.live),
                             (self.live, tokens("tell me about a coat"))]:
            self.assertEqual(outcome(self.script, [(False, early), (True, final)],
                                     [early]), "no_distinct_swap")

    def test_unique_request_and_contrast(self):
        for asks in [[], [None], [self.live, self.script]]:
            self.assertEqual(outcome(self.script, self.versions, asks), "missing_or_ambiguous_ask")
        for script in [self.script * 2, self.live + self.script, tokens("that boat sank")]:
            self.assertEqual(outcome(script, self.versions, [self.live]), "no_distinct_swap")

    def test_no_guess_from_shorter_draft(self):
        prefix = self.live[:2]
        versions = [(False, prefix)] + self.versions
        self.assertEqual(outcome(self.script, versions, [prefix]), "unresolved")
        self.assertEqual(outcome(self.script, versions + self.versions, [self.live]), "unclear_final")
        self.assertEqual(outcome(self.script, [(False, None)] + versions, [self.live]), "empty_or_withheld")

    def test_round_one_without_history_or_other_lines(self):
        row = dict(by="mind", what="asked", facts=dict(round=1, cause="line", cause_id="a"),
                   words=dict(messages=[dict(role="user", content="tell me about a boat"),
                                        dict(role="user", content="before: boat\n(now:) tell me about a goat")]))
        for facts in [dict(round=2), dict(cause_id="b"), dict(cause="moment")]:
            other = dict(row, facts=dict(row["facts"], **facts))
            asks = first_users({"a"}, [other, row], latest_line=True)
            self.assertEqual(asks["a"], [self.live])
            self.assertEqual(outcome(self.script, self.versions, asks["a"]), "earlier")
        row["words"]["messages"].append(dict(role="assistant", content="boat"))
        self.assertEqual(first_users({"a"}, [row], latest_line=True)["a"], [[]])
        self.assertEqual(first_users({"a"}, [dict(row, withheld=True)])["a"], [None])

    def test_one_to_one_time_link_and_no_reply_needed(self):
        def bus(line):
            return [dict(at=t, t="hearing/line", b=dict(line=line, start_us=50000,
                         words=" ".join(words), final=last, sound=dict(for_ms=800)))
                    for t, (last, words) in zip((300, 900), self.versions)]
        def statuses(events, said):
            heard, _, lag = select(events)
            result = count([dict(said=said)], heard, lag, {"a": [self.live]})
            return [status for _, status in result]
        part = {"words": " ".join(self.script), "from": 300, "to": 900}
        self.assertEqual(statuses(bus("a"), [part]), ["earlier"])
        self.assertEqual(statuses(bus("a") + bus("b"), [part]), ["ambiguous_overlap"])
        self.assertEqual(statuses(bus("a"), [part, part]), ["ambiguous_overlap"] * 2)
        self.assertEqual(statuses([], [part]), ["no_line"])


if __name__ == "__main__":
    unittest.main()
