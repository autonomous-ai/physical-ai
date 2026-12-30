"""Use fictional line IDs and arbitrary words."""
import io
import unittest
import gzip
import json
import tempfile
from pathlib import Path
import runpy
from contextlib import redirect_stdout

module = runpy.run_path(str(Path(__file__).with_name("before_nine.py")))
trace = module["trace"]


def said(at, **fields):
    return {"n": at, "at_us": at*1000000, "said": dict(text="private?", **fields)}


def line(key, at):
    return "hearing/line", dict(line=key, start_us=at*1000000, words="private")


def room(*items):
    return "world/state", dict(happened={"entries": list(items)})


def verdict(key, to):
    return "call/verdict", dict(line=key, settled=True, said_to=to)


class Before(unittest.TestCase):
    def test_intervening(self):
        events = [room(said(2), said(4, answers="l0"), said(10)), line("l1", 4), line("l2", 5),
                  line("l3", 7), line("l4", 8), verdict("l1", "own"), verdict("l2", "person"),
                  verdict("l4", "person"), line("target", 8)]
        self.assertEqual(list(trace(events, ["target"])), [("target", "reply-question", "4.000", 1, 1, 0, 1)])

    def test_distinct_voice(self):
        a, b = line("a", 2), line("b", 4)
        a[1]["sound"], b[1]["sound"] = {"voice": 3}, {"voice": 4}
        first, = trace([room(said(1)), a, b, verdict("a", "person")], ["b"])
        self.assertEqual(first[3:], (1, 0, 1, 0))

    def test_ambiguous(self):
        events = [line("l1", 4), line("l1", 5), line("l2", 8)]
        self.assertEqual(list(trace(events, ["l1", "l2"])), [("l1", "unknown-onset"), ("l2", "unknown-prior")])

    def test_withheld(self):
        for state, label in (({"cut":True}, "cut"), ({"withheld":True}, "unknown")):
            first, = trace([room(said(1, **state)), line("l", 2)], ["l"])
            self.assertEqual(first[1], label)

    def test_gzip_without_suffix(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp, "bus.jsonl")
            with gzip.open(path, "wt") as out:
                for t, b in [room(said(1)), line("l1", 2)]:
                    print(json.dumps(dict(t=t, b=b)), file=out)
            result = io.StringIO()
            with redirect_stdout(result):
                for row in trace(module["messages"]([path]), ["l1"]):
                    print(*row)
            self.assertEqual(result.getvalue(), "l1 own-question 1.000 0 0 0 0\n")


if __name__ == "__main__":
    unittest.main()
