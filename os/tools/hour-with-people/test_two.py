"""Ten minutes in which everything is right count as right, and each way of being wrong is told as one."""

import base64
import contextlib
import io
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pieces  # noqa: E402
import two  # noqa: E402

MIN = 100_000
LOG = [{"step": n, "what": "begin", "at": n * MIN} for n in range(1, 12)] + [{"step": 11, "what": "end", "at": 12 * MIN}]
SAID = {step["n"]: len(two.hour.lines(step["say"])) for step in two.hour.steps()}
YOU, FRIEND = 4, 7


def ten(whose=None, facing=None, answers=None, seen=None):
    """`whose` {step: face number, None (nobody in view) or "?"}, `facing` {step: True, False or None}, `answers` {step: which of its lines
    are answered}, `seen` {step: the number your face has in it}."""
    whose = {**{n: YOU for n in two.SAYS}, 3: FRIEND, 5: None, 6: None, **(whose or {})}
    facing = {8: False, 10: None, **(facing or {})}
    answers = {7: (0, 1), 9: (0, 1), **(answers or {})}
    rows, entries = [], []
    for n in range(1, 12):
        turned = facing.get(n, True)
        you = {"face": {"n": (seen or {}).get(n, YOU)}, "facing": turned is True, **({} if turned is None else {"turned": "to" if turned else "away"})}
        people = [you] + ([{"face": {"n": FRIEND}, "facing": False, "turned": "away"}] if n not in (1, 5, 6) else [])
        for k in range(SAID.get(n, 0)):
            who = whose[n]
            entry = {"n": len(entries) + 1, "ref": f"l-{n}-{k}", "heard": {"words": "SECRET", "unseen": who is None}}
            # Who said it is known a little after the line itself.
            at = n * MIN + 5000 * (k + 1)
            rows.append((at, "world/state", {"people": people, "happened": {"entries": entries + [{**entry, "heard": {}}]}}))
            entries = entries + [{**entry, **({"face": {"n": who}} if isinstance(who, int) else {})}]
            rows.append((at + 1000, "world/state", {"people": people, "happened": {"entries": entries}}))
        rows.append((n * MIN + 40_000, "world/state", {"people": people, "happened": {"entries": entries}}))
        rows += [(n * MIN + 41_000 + k, "voice/line", {"by": "lamp", "answers": f"l-{n}-{line}"}) for k, line in enumerate(answers.get(n, ()))]
    return sorted(rows, key=lambda row: row[0])


def how(rows):
    return {n: word for n, word, _ in two.count(rows, LOG)}


def joined(rows):
    """The same, written down as the lamp's recorder does it and read again."""
    with tempfile.TemporaryDirectory() as at:
        piece, steps, out = (os.path.join(at, name) for name in ("piece", "steps.json", "out.jsonl"))
        os.mkdir(piece)
        for seq, (when, topic, body) in enumerate(rows):
            head = {"boot": "a", "seq": seq, "topic": topic, "at_us": when * 1000, "at_unix_ms": when}
            with open(os.path.join(piece, topic.replace("/", "_") + ".jsonl"), "a", encoding="utf-8") as to:
                to.write(json.dumps({"header": head, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n")
        with open(steps, "w", encoding="utf-8") as to:
            json.dump({"log": LOG}, to)
        with contextlib.redirect_stdout(io.StringIO()):
            pieces.main(steps, out, piece)
        return two.hour.read(out)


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
        told = how(ten(answers={8: (0,), 9: (0,)}))
        self.assertEqual([m for m, word in told.items() if word == "WRONG"], [8, 9])

    def test_two_answers_to_one_question_leave_the_other_open(self):
        told = how(ten(answers={7: (0, 0)}))
        self.assertEqual([m for m, word in told.items() if word == "WRONG"], [7])

    def test_a_line_belongs_to_the_step_it_was_said_in_whenever_it_is_told(self):
        """The second question of step 7 is heard right before step 8 begins, and the picture tells it a moment before that or behind it.
        Counted from the rows, and from a recording of one file a topic that `pieces.py` has joined."""
        rows, begins = ten(), next(one["at"] for one in LOG if one["step"] == 8 and one["what"] == "begin")
        told = next(entry["n"] for _, topic, body in reversed(rows) if topic == "world/state"
                    for entry in (body.get("happened") or {}).get("entries") or [] if entry.get("ref") == "l-7-1")
        whole = [body for at, topic, body in rows if topic == "world/state" and at < begins][-1]
        for late in (-1, 1):
            mine = []
            for at, topic, body in rows:
                body = json.loads(json.dumps(body))
                entries = (body.get("happened") or {}).get("entries") or []
                if at < begins + late:
                    entries[:] = [entry for entry in entries if entry["n"] != told]
                mine.append((at, topic, body))
            mine = [row for row in mine if not (row[1] == "voice/line" and row[2].get("answers") == "l-7-1")]
            mine += [(begins - 80, "hearing/line", {"line": "l-7-1"}), (begins + 110, "call/verdict", {"line": "l-7-1"}), (begins + late, "world/state", whole),
                     (begins + 20_000, "voice/line", {"by": "lamp", "answers": "l-7-1"})]
            mine.sort(key=lambda row: row[0])
            for way, counted in (("rows", mine), ("pieces", joined(mine))):
                told_of = how(counted)
                self.assertEqual((told_of[7], told_of[8]), ("right", "right"), (late, way))

    def test_an_answer_to_a_third_voice_is_none_to_you(self):
        """Both of your lines are there, and one more that nobody of you said, with no face, a new one or your friend's, known at once or late."""
        for n, begin in ((n, n * MIN) for n in two.ASKED):
            for face in (None, 9, FRIEND):
                for known in (0, 30_000):
                    for answered in ((0, 1), (0, "extra"), (0, 1, "extra"), ("extra",), ()):
                        rows, extra = [], {"n": 99, "ref": "extra", "heard": {"words": "SECRET", "unseen": False}}
                        for at, topic, body in ten(answers={n: ()}):
                            if topic == "world/state" and at >= begin + 20_000:
                                who = {"face": {"n": face}} if face and at >= begin + 20_000 + known else {}
                                body = {**body, "happened": {"entries": body["happened"]["entries"] + [{**extra, **who}]}}
                            rows.append((at, topic, body))
                        rows.append((begin + 20_000, "world/state", {"people": rows[-1][2]["people"], "happened": {"entries": [extra]}}))
                        rows += [(begin + 35_000 + k, "voice/line", {"by": "lamp", "answers": one if one == "extra" else f"l-{n}-{one}"})
                                 for k, one in enumerate(answered)]
                        rows.sort(key=lambda row: row[0])
                        yours = [one for one in answered if one != "extra"]
                        word = "SHOW" if (len(yours) == 2 if two.ASKED[n] else not yours) else "WRONG"
                        for way, counted in (("rows", rows), ("pieces", joined(rows))):
                            self.assertEqual(how(counted)[n], word, (n, face, known, answered, way))

    def test_an_answer_to_a_line_the_picture_never_told_is_looked_up(self):
        for n in (7, 9):
            for answered, word in (((0, 1), "SHOW"), ((0,), "WRONG")):
                begin = n * MIN
                rows = sorted(ten(answers={n: answered}) + [(begin + 20_000, "hearing/line", {"line": "extra"}),
                              (begin + 20_500, "call/verdict", {"line": "extra", "settled": True, "called": {"open": True}}),
                              (begin + 45_000, "voice/line", {"by": "lamp", "answers": "extra"})], key=lambda row: row[0])
                for way, counted in (("rows", rows), ("pieces", joined(rows))):
                    self.assertEqual(how(counted)[n], word, (n, answered, way))

    def test_an_answer_to_a_line_not_known_as_yours_is_looked_up(self):
        for answers, word in (((0, 1), "SHOW"), ((0,), "WRONG")):
            self.assertEqual(how(ten(whose={7: "?"}, answers={7: answers}))[7], word)
        self.assertEqual(how(ten(whose={8: "?"}, answers={8: (0,)}))[8], "WRONG")

    def test_your_face_under_a_new_number_is_not_your_friend(self):
        rows = ten(whose={4: 9}, seen={4: 9})
        self.assertEqual(how(rows)[4], "SHOW")
        last = {n: what for n, _, what in two.count(rows, LOG)}[11]
        self.assertIn("1 your friend, 1 came later: not one each", last)

    def test_how_it_saw_you_is_told_apart(self):
        for n, facing in ((7, False), (8, True), (9, False), (10, True)):
            rows = ten(facing={n: facing})
            self.assertEqual([m for m, word in how(rows).items() if word != "right"], [n, 11])
            self.assertIn("NOT SEEN AS YOU SAT", {m: what for m, _, what in two.count(rows, LOG)}[n])

    def test_nothing_recorded(self):
        self.assertEqual({word for n, word in how([]).items() if n != 11}, {"WRONG"})

    def test_no_word_is_printed(self):
        told = " ".join(what for _, _, what in two.count(ten(), LOG))
        self.assertIn("away 0, can't tell", told)
        self.assertNotIn("SECRET", told)


if __name__ == "__main__":
    unittest.main()
