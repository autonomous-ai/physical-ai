"""lifts.py's own tests, on made-up messages: each way a light lifts is told apart."""
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("lifts", os.path.join(HERE, "lifts.py"))
lifts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lifts)
chain, S = lifts.chain, lifts.S


def light(at, id="called-1", cause="called", **args):
    return at, "act/request", "expression", {"id": id, "cause": cause, "from": "expression", "action": {"kind": "light", "args": args}}


def verdict(at, line, is_open):
    return at, "call/verdict", "call", {"line": line, "called": {"open": is_open}, "settled": True}


def said(a, ours, id="one"):
    return chain.Said(int(a * S), int((a + 2) * S), "nice weather", ours, id)


def ways(rows, *lines, **more):
    told = [chain.Told(int(at * S), topic, by, body) for at, topic, by, body in rows]
    return [(way, last) for _, way, last in lifts.count(chain.Bus(told), list(lines), **more)]


class Lifts(unittest.TestCase):
    def test_each_way(self):
        before, no = verdict(5, "l1", True), verdict(13, "l2", False)
        for rows, way in (([], None), ([light(10, line="l2")], "a guess"), ([light(10, "notice-1", "notice", line="l2")], "a guess"),
                          ([light(10.2, line="l2", named_us=1)], "its name"), ([light(12.1, "thinks-1")], "its thinking"),
                          ([verdict(12.4, "l2", True), light(12.5, "thinks-1", line="l2")], "the judge"),
                          # A look at the lamp lifts it too, for no line.
                          ([light(10, "notice-1", "notice")], None)):
            self.assertEqual(ways([before, no, *rows], said(10, False)), [(way, True)], way)

    def test_the_line_before_keeps_its_own(self):
        rows = [light(5, line="l1"), light(10.1, line="l1"), verdict(9, "l0", False)]
        self.assertEqual(ways(rows, said(4, True), said(10, False)), [(None, False)])

    def test_only_those_not_for_it(self):
        self.assertEqual(ways([light(10, line="l2")], said(10, True)), [])
        self.assertEqual(ways([light(10, line="l2")], said(10, None)), [])
        self.assertEqual(ways([light(10, line="l2")], said(10, None), unnamed=True), [("a guess", False)])


if __name__ == "__main__":
    unittest.main()
