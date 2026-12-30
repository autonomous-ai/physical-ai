"""python3 -B -I test_held.py"""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("held", os.path.join(os.path.dirname(os.path.abspath(__file__)), "held.py"))
H = importlib.util.module_from_spec(spec)
spec.loader.exec_module(H)
WALL = 1_798_000_000_000


def line(n, end, first=None, words=300, judged=200, held=100, read=50, says="yes", at_first="no"):
    """A line whose last speech is at `end` ms, with a pause at `first` in it, and its answer."""
    name, us = f"l-{n}", lambda ms: ms * 1000
    start = (first or end) - 1_500
    out = []
    if first:
        out += [(first + 200, "hearing/turn", {"line": name, "state": "pausing", "since_us": us(first)}),
                (first + 300, "hearing/line", {"line": name, "until_us": us(first), "words": "a"})]
        if at_first:
            out.append((first + 500, "call/pause", {"line": name, "until_us": us(first), "finished": at_first, "at_us": us(first + 500)}))
        out.append((first + 600, "hearing/turn", {"line": name, "state": "resumed", "since_us": us(first + 600)}))
    out += [(end + 200, "hearing/turn", {"line": name, "state": "pausing", "since_us": us(end)}),
            (end + words, "hearing/line", {"line": name, "until_us": us(end), "words": "a b"}),
            (end + words, "call/pause", {"line": name, "until_us": us(end), "finished": "asked", "at_us": us(end + words)})]
    at = end + words + judged
    if says:
        out.append((at, "call/pause", {"line": name, "until_us": us(end), "finished": says, "at_us": us(at)}))
    at += held
    out.append((at, "hearing/turn", {"line": name, "state": "ended", "since_us": us(at)}))
    at += read
    out += [(at, "hearing/line", {"line": name, "final": True, "words": "a b", "start_us": us(start), "sound": {"for_ms": end - start}}),
            (at + 100, "call/verdict", {"line": name, "settled": True, "called": {"open": True}, "at_us": us(at + 100)}),
            (at + 200, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": name}),
            (at + 900, "act/progress", {"id": f"d-{n}-s", "status": "started", "kind": "speech", "cause": f"d-{n}", "at_us": us(at + 900), "took_ms": 500})]
    return [(WALL + when, topic, body) for when, topic, body in out]


class Held(unittest.TestCase):
    def test_what_held_each_line(self):
        told = line(1, 10_000) + line(2, 30_000, first=24_000) + line(3, 50_000, says="no", held=3_500) + line(4, 70_000, says=None, held=900)
        how = H.lines(told)
        self.assertEqual({part: how["l-1"][part] for part in H.PARTS}, {"went_on": 0, "words": 300, "judged": 200, "held": 100, "read": 50})
        self.assertEqual((how["l-2"]["went_on"], how["l-2"]["pauses"], how["l-2"]["at_first"], how["l-2"]["why"]), (6_000, 2, "no", "yes"))
        self.assertEqual((how["l-3"]["held"], how["l-3"]["why"]), (3_500, "no"))
        self.assertEqual((how["l-4"]["judged"], how["l-4"]["held"], how["l-4"]["why"]), (0, 1_100, "sound"))
        some = [{**one, **how[one["line"]]} for one in H.S.answers(told, {}, [])]
        self.assertEqual(len(some), 4)
        text = "\n".join(H.tell("all", some))
        self.assertIn("over 4 s: 1; over 4 s from the line's first pause: 2", text)
        self.assertIn("somebody spoke on after the first pause in 1 of 4, 0 of them slow ones; of that first pause the mind had said: no 1", text)
        self.assertNotIn("a b", text)


unittest.main()
