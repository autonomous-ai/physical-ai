import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_matters as blind


def day():
    for n in range(67):
        at = 1_000 + n * 700_000
        name = "item-" + str(n)
        action = {"kind": "talk", "what": "private material"}
        yield dict(t="act/request", at=at, b={"from": "thought", "id": name, "action": action})
        yield dict(t="world/state", at=at + 500, b={"here": {"someone": True},
                   "people": [{"near": True, "facing": True}]})
        if n < 3:
            yield dict(t="act/progress", at=at + 900, b={"id": name, "kind": "speech",
                       "status": "done", "heard": 2})
        else:
            yield dict(t="mind/decision", at=at + 900,
                       b={"cause_id": name, "quiet": "others_are_talking"})


class Blind(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "input.jsonl.gz"
        with gzip.open(self.path, "wt") as out:
            for row in day():
                print(json.dumps(row), file=out)
        self.rows, self.facts = blind.read([self.path])

    def output(self, mode):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            blind.render(self.rows, self.facts, mode)
        return out.getvalue()

    def test_frozen_selection(self):
        a = blind.sample(self.rows)
        self.assertEqual(a, blind.sample(self.rows))
        self.assertEqual(len({m["first"] for m in a}), 20)
        self.assertTrue(all(m["first"] >= 3 * 700_000 for m in a))
        with self.assertRaises(ValueError):
            blind.sample(self.rows[:-3])

    def test_conversation_and_phone_block_a_pause(self):
        for change in ({"talking_to": "each_other"}, {"turn": {"line": 1}},
                       {"signals": {"waits_for": "answer"}}):
            rows = [(t, topic, dict(body, **change) if topic == "world/state" else body)
                    for t, topic, body in self.rows]
            self.assertFalse(any(m["room"] for m in blind.mirror.matters(rows)))
        rows = list(self.rows)
        rows.insert(1, (1200, "world/doing", {"kind": "on_a_call", "sure": 1}))
        self.assertIsNone(blind.mirror.matters(rows)[0]["room"])

    def test_a_refusal_cannot_select_itself_out(self):
        before = self.output("blind")
        for _, topic, b in self.rows:
            if topic == "mind/decision":
                b["quiet"] = "asked_before"
        self.assertEqual(before, self.output("blind"))
        self.assertEqual(self.output("key").count("asked_before"), 20)

    def test_only_the_wish_available_at_the_opening_is_shown(self):
        for m in blind.sample(self.rows):
            key, = m["asks"]
            self.rows.append((m["room"] + 25, "act/request", {
                "id": key + "-again-1", "from": "thought",
                "action": {"kind": "talk", "what": "later version"}}))
        self.rows.sort(key=lambda r: r[0])
        self.assertNotIn("later version", self.output("holder"))

    def test_only_the_visit_up_to_the_opening_counts(self):
        def state(at, visit, need=False):
            return at, "world/state", {"here": {"someone": visit is not None, "since_us": visit},
                                      "signals": {"in_need_us": 1 if need else None}}

        rows = [state(10, 1), state(15, None), state(20, 2), state(25, 2, True), state(30, 1)]
        wishes = [dict(first=start, room=room, visit=owner) for start, room, owner in
                  [(5, 10, None), (10, 20, 1), (15, 20, None), (21, 25, 2),
                   (10, 30, 1), (21, 20, 2), (10, 15, 1)]]
        with contextlib.redirect_stdout(io.StringIO()) as out:
            blind.check_openings(rows, wishes)
        self.assertEqual(out.getvalue().splitlines(), [
            "01  same visit", "02  set aside: next visit", "03  same visit",
            "04  set aside: in need", "05  set aside: next visit", "06  same visit",
            "07  visit unknown"])

    def test_visit_check_preserves_numbers_and_hides_content(self):
        self.assertEqual(self.output("visits").splitlines(),
                         [f"{n:02d}  visit unknown" for n in range(1, 21)])

    def test_hidden_until_grading(self):
        self.assertEqual(self.output("blind").count("0.5 s  in view 1, near 1, facing 1"), 20)
        self.assertNotIn("private", self.output("blind"))
        self.assertNotIn("others_are_talking", self.output("holder"))
        self.assertNotIn("others_are_talking", self.output("blind"))
        self.assertEqual(self.output("key").count("others_are_talking"), 20)
        self.assertNotIn("private", self.output("key"))

    def test_holder_protection(self):
        for _, topic, b in self.rows:
            if topic == "act/request":
                b["withheld"] = "protected"
        self.assertEqual(self.output("holder").count("[unknown]"), 20)
        with patch.object(sys, "argv", ["blind", "--holder", str(self.path)]), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                blind.main()


if __name__ == "__main__":
    unittest.main()
