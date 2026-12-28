"""Check the baseline and its audit on artificial timestamps only."""
import gzip
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from check_calls import audit, run
from test_awake_misses import event


def sentence(start, words="Hey Lamp, private"):
    return {"from": start, "to": start+500, "words": words, "voice": "private"}


def trial(n, positive=False):
    line = f"private-{n}"
    start = n * 10000
    events = [event("hearing/line", start+600, line=line, words="private")]
    if positive:
        events.append(event("mind/decision", start+1500, cause_id=line, said=True))
    return dict(id=line, said=[sentence(start)], events=events)


def reply(n):
    return event("voice/line", n*10000+2000, by="lamp", answers=f"private-{n}")


class TestCheckCalls(unittest.TestCase):
    def examine(self, cases, events=None):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            for name, items in [("cases", cases), ("bus", events)]:
                if items is not None:
                    with gzip.open(path / (name+".jsonl.gz"), "wt") as stream:
                        for row in items:
                            print(json.dumps(row), file=stream)
            out = io.StringIO()
            with redirect_stdout(out):
                result = audit(path, 1)
                run([path])
            self.assertNotIn("private", out.getvalue())
            return result, out.getvalue()

    def test_matching_denominator(self):
        rows = [trial(i, i <= 298) for i in range(1, 312)]
        rows[0]["said"][0]["words"] = "[[voice 1]] HEY, Lamp!"
        rows[1]["events"][-1].update(b=dict(cause_id=rows[1]["id"], acts=[{}]))
        result, log = self.examine(rows, [reply(300), event("mind/decision", 3104000,
                                                            cause_id="another", also=["private-310"])])
        self.assertNotIn("Different sample", log)
        self.assertEqual((result["baseline"], result["later"], result["shared"],
                          result["no-direct-record"]), (298, 1, 1, 11))

    def test_overlap(self):
        c = trial(1, True)
        c["said"].append(sentence(10600))
        result, _ = self.examine([c], [reply(1)])
        self.assertEqual((result["baseline"], result["overlap-positive"]), (2, 2))
        c["events"].pop()
        c["said"][1]["words"] = "other"
        result, _ = self.examine([c], [reply(1)])
        self.assertEqual((result["calls"], result["overlap-answer"], result["later"]), (1, 1, 0))

    def test_old_or_split(self):
        c = trial(1)
        c["events"].append(event("hearing/line", 9700, line=c["id"], words="private"))
        split = trial(2)
        split["events"].append(event("hearing/line", 20700, line="two", words="two"))
        result, log = self.examine([c, split], [reply(1), reply(2)])
        self.assertIn("Different sample", log)
        self.assertEqual((result["no-line"], result["check-split"]), (1, 1))

    def test_no_bus_and_duplicate(self):
        result, _ = self.examine([trial(1)])
        self.assertEqual(result["no-bus"], 1)
        with self.assertRaises(ValueError):
            run([Path("."), Path(".")])
