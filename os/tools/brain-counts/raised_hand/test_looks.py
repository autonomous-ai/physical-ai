import base64
from collections import Counter
import gzip
import json
from pathlib import Path
import tempfile
import unittest

import looks


class Opportunities(unittest.TestCase):
    def test_cadence(self):
        for step, expected in ((250, 1), (300, 1), (301, 0), (500, 0)):
            c = Counter()
            looks.measure(((i * step, True) for i in range(10)), c)
            self.assertGreater(c["continuous starts"], 0)
            self.assertEqual(c["fit six"], c["continuous starts"] * expected)

    def test_breaks(self):
        for middle in ([(750, False)], [(1500, True)], [(0, True)]):
            c = Counter()
            looks.measure([(0, True), (250, True), (500, True), *middle,
                           (1750, True), (2000, True), (2250, True)], c)
            self.assertEqual(c["continuous starts"], 0)

    def test_recorders(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp, "bus.jsonl")
            body = {"faces": [{"ymin": 0.2, "ymax": 0.3}]}
            messages = [{"t": looks.FACES, "at": 0, "b": body},
                        {"header": {"topic": looks.FACES, "at_unix_ms": 250},
                         "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()},
                        {"t": looks.GESTURES, "at": 300, "b": {"kind": "raised_hand"}},
                        {"t": looks.FACES, "at": 500, "b": {"faces": []}}]
            with gzip.open(p, "wt") as out:
                for item in messages:
                    print(json.dumps(item), file=out)
            c = Counter()
            self.assertEqual(list(looks.rows(p, c)), [(0, True), (250, True), (500, False)])
            self.assertEqual(c, Counter(raised=1))


if __name__ == "__main__":
    unittest.main()
