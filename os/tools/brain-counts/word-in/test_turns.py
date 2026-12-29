import base64
from contextlib import redirect_stdout
import gzip
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import turns


def request(key, at=10, **extra):
    return at, "act/request", {"from": "thought", "id": key,
                               "action": {"kind": "talk", "what": "private"}, **extra}


def finish(key, status="done", **extra):
    return 30, "act/progress", {"id": key, "kind": "speech", "status": status, **extra}


def decision(key, **extra):
    return 20, "mind/decision", {"cause_id": key, **extra}


class Turns(unittest.TestCase):
    def test_parent_child_overlap_and_delivery_order(self):
        rows = [request("a"), decision("a", says=["line"]), finish("a"),
                finish("line", "stopped", heard=3)]
        for events in (rows, reversed(rows), rows + rows):
            attempts, paths, _ = turns.count(events)
            self.assertEqual(attempts, {"heard": 1})
            self.assertEqual(paths, {("heard", "no retry observed"): 1})

    def test_retries_outside_window_keep_their_first_cause(self):
        rows = [request("a"), decision("a", quiet="others_are_talking"),
                request("a-again-1", 40), finish("line", cause="a-again-1", heard=3)]
        first, paths, _ = turns.count(rows, 10, 40)
        self.assertEqual(first, {"others_are_talking": 1})
        self.assertEqual(paths, {("others_are_talking", "heard on retry"): 1})
        later, paths, extra = turns.count(rows, 40)
        self.assertEqual(later, {"heard": 1})
        self.assertFalse(paths)
        self.assertEqual(extra["original outside window"], 1)

    def test_orphans_and_missing_ends_stay_visible(self):
        attempts, paths, extra = turns.count([request("a-again-1"), request("b"),
                                              finish("b", "started"), request("c"), finish("c")])
        self.assertEqual(attempts, {"no end observed": 2, "done, amount unknown": 1})
        self.assertEqual(sum(paths.values()), 2)
        self.assertEqual(extra["original missing from input"], 1)

    def test_unheard_and_exclusions(self):
        rows = [request("a", asked_by="touch"), request("b", **{"from": "skill"}),
                request("c", action={"kind": "talk", "answers": "l"}),
                request("d", action={"kind": "move"}), request("e"), finish("e", heard=0),
                request("f"), finish("f", "stopped", began=False),
                request("g"), finish("g", "failed")]
        self.assertEqual(turns.count(rows)[0], {"zero heard": 1, "never began": 1, "failed": 1})

    def test_conflicting_ownership_withholds_counts(self):
        with self.assertRaises(ValueError):
            turns.count([request("a"), request("b"), decision("a", says=["b"]), finish("b")])

    def test_same_words_are_separate_choices(self):
        rows = [request("a"), request("b"), request("a-again-1"), finish("a", heard=1),
                finish("a-again-1", heard=2), finish("b", "stopped", why="asked_before")]
        attempts, paths, extra = turns.count(rows)
        self.assertEqual(attempts, {"heard": 2, "asked_before": 1})
        self.assertEqual(sum(paths.values()), 2)
        self.assertEqual(extra["multiple attempts heard"], 1)

    def test_totals_only_in_both_formats(self):
        with tempfile.TemporaryDirectory() as directory:
            plain, packed = (Path(directory) / n for n in ("one", "two"))
            with plain.open("w") as f, gzip.open(packed, "wt") as z:
                for at, topic, b in [request("private"), decision("private", quiet="private")]:
                    print(json.dumps(dict(t=topic, at=at, b=b)), file=f)
                    payload = base64.b64encode(json.dumps(b).encode()).decode()
                    print(json.dumps(dict(header=dict(topic=topic, at_unix_ms=at),
                                          payload_b64=payload)), file=z)
            out = io.StringIO()
            with patch.object(sys, "argv", ["turns", str(plain), str(packed)]), redirect_stdout(out):
                turns.main()
            self.assertIn("Attempts 1", out.getvalue())
            self.assertIn("1 other reason", out.getvalue())
            self.assertNotIn("private", out.getvalue())
            plain.write_bytes(b'{"t":')
            with self.assertRaises(ValueError):
                list(turns.rows(plain))


if __name__ == "__main__":
    unittest.main()
