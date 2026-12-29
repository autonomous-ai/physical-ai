"""python3 -B -I test_known_so_far.py"""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("so_far", os.path.join(HERE, "known_so_far.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
WALL, S = 1_798_000_000_000, 1_000_000


def day(to_it, why=None):
    """An answer asked for at 10 s, its sound there at 10.3; somebody speaks from 10.2 to 12.8 and is judged at 13."""
    us = lambda at: int(at * S)
    rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (10.3, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
            (10.2, "hearing/turn", {"line": "l-2", "state": "speaking", "since_us": us(10.2)}), (12.8, "hearing/turn", {"line": "l-2", "state": "ended", "since_us": us(12.8)}),
            (13.0, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": to_it, "why": why}, "at_us": us(13)}),
            (13.1, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(13.1), "took_ms": 3100})]
    return [(WALL + round(at * 1000), topic, body) for at, topic, body in rows]


def journal(*rows):
    return [f"{WALL / 1000 + at:.6f} lamp pai-mind[7]: pai-call: line l-2, 5 words so far, seems for the lamp: {yes} (asked, 400 ms)\n" for at, yes in rows]


class SoFar(unittest.TestCase):
    def test_the_time_in_both_forms(self):
        said, timeless = K.said_so_far(journal((10.9, "false")) + ["2026-12-29T09:38:57+0700 lamp pai-mind[7]: pai-call: line l-3, 2 words so far, seems for the lamp: true (asked, 1 ms)",
                                                                  "Dec 29 09:38:57 lamp pai-mind[7]: pai-call: line l-4, 2 words so far, seems for the lamp: true (asked, 1 ms)"])
        self.assertEqual(said["l-2"], [(WALL + 10_900.0, False, 5)])
        self.assertEqual((said["l-3"][0][0], timeless), (1_798_511_937_000.0, 1))

    def test_what_it_saves_and_the_harm(self):
        out = []
        self.assertEqual(K.tell(day(False), K.said_so_far(journal((10.9, "false")))[0], out.append), (1, 1, 0, 0))
        self.assertIn("  3100 -> 900 ms", "".join(out))
        self.assertEqual(K.tell(day(False), K.said_so_far(journal((10.9, "true")))[0], out.append), (1, 0, 0, 0))
        self.assertEqual(K.tell(day(True, "for_me"), K.said_so_far(journal((10.9, "false"), (11.5, "true")))[0], out.append), (1, 1, 1, 1))
        # Called by its name it is waited for whatever is said of its words, and stands apart in the harm.
        self.assertEqual(K.tell(day(True, "name"), K.said_so_far(journal((10.9, "false")))[0], out.append), (1, 0, 0, 0))


if __name__ == "__main__":
    unittest.main()
