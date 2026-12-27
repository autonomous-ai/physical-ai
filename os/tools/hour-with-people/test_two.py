"""Ten minutes in which everything is right count as right, and each way of being wrong is told as one."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import two  # noqa: E402

MIN = 100_000
LOG = [{"step": n, "what": "begin", "at": n * MIN} for n in range(1, 12)] + [{"step": 11, "what": "end", "at": 12 * MIN}]
SAID = {step["n"]: len(two.hour.lines(step["say"])) for step in two.hour.steps()}
YOU, FRIEND = 4, 7


def ten(whose=None, facing=None, answers=None):
    """`whose` {step: face number, None (nobody in view) or "?"}, `facing` {step: True, False or None}, `answers` {step: how many}."""
    whose = {**{n: YOU for n in two.SAYS}, 3: FRIEND, 5: None, 6: None, **(whose or {})}
    facing = {8: False, 10: None, **(facing or {})}
    answers = {7: 2, 9: 2, **(answers or {})}
    rows, entries = [], []
    for n in range(1, 12):
        turned = facing.get(n, True)
        you = {"face": {"n": YOU}, "facing": turned is True, **({"facing_unknown": True} if turned is None else {})}
        people = [you] + ([{"face": {"n": FRIEND}, "facing": False}] if n not in (1, 5, 6) else [])
        for k in range(SAID.get(n, 0)):
            who = whose[n]
            entry = {"n": len(entries) + 1, "heard": {"words": "SECRET", "unseen": who is None}}
            # Who said it is known a little after the line itself.
            at = n * MIN + 5000 * (k + 1)
            rows.append((at, "world/state", {"people": people, "happened": {"entries": entries + [{**entry, "heard": {}}]}}))
            entries = entries + [{**entry, **({"face": {"n": who}} if isinstance(who, int) else {})}]
            rows.append((at + 1000, "world/state", {"people": people, "happened": {"entries": entries}}))
        rows.append((n * MIN + 40_000, "world/state", {"people": people, "happened": {"entries": entries}}))
        rows += [(n * MIN + 41_000 + k, "voice/line", {"by": "lamp", "answers": "l-1"}) for k in range(answers.get(n, 0))]
    return sorted(rows, key=lambda row: row[0])


def how(rows):
    return {n: word for n, word, _ in two.count(rows, LOG)}


class Two(unittest.TestCase):
    def test_the_page_and_the_counter_speak_of_the_same_steps(self):
        self.assertEqual([step["n"] for step in two.hour.steps()], list(range(1, 12)))
        for step in two.hour.steps():
            who = {line["who"] for line in two.hour.lines(step["say"])}
            says = two.SAYS.get(step["n"])
            self.assertEqual(who, set() if says is None else {"friend" if says == "nobody" else says})
            self.assertNotIn("lamp", step["say"].lower())

    def test_ten_right_minutes(self):
        told = how(ten())
        self.assertEqual({word for n, word in told.items() if n != 11}, {"right"})
        self.assertEqual(told[11], "SHOW")

    def test_a_line_given_to_somebody_else_is_wrong(self):
        for n, who in {3: YOU, 4: FRIEND, 5: YOU, 6: YOU, 8: FRIEND}.items():
            told = how(ten(whose={n: who}))
            self.assertEqual([m for m, word in told.items() if word == "WRONG"], [n])

    def test_not_known_is_no_mistake_and_not_right(self):
        self.assertEqual(how(ten(whose={2: "?"}))[2], "SHOW")

    def test_a_new_number_for_a_face_is_looked_up(self):
        self.assertEqual(how(ten(whose={4: 9}))[4], "SHOW")
        self.assertEqual(how(ten(whose={5: 9}))[5], "WRONG")

    def test_an_answer_that_was_not_its_own_and_one_that_was_missing(self):
        told = how(ten(answers={8: 1, 9: 1}))
        self.assertEqual([m for m, word in told.items() if word == "WRONG"], [8, 9])

    def test_nothing_recorded(self):
        self.assertEqual({word for n, word in how([]).items() if n != 11}, {"WRONG"})

    def test_no_word_is_printed(self):
        told = " ".join(what for _, _, what in two.count(ten(), LOG))
        self.assertIn("away 0, can't tell", told)
        self.assertNotIn("SECRET", told)


if __name__ == "__main__":
    unittest.main()
