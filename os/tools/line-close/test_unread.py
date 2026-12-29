import base64, gzip, io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import unread


class Record(unittest.TestCase):
    LINES = [{"line": "a", "final": True, "person_sure": 90, "sound": {"for_ms": 900, "over_room_db": 14}}, {"line": "b", "final": True, "words": "good morning", "person_sure": 90, "sound": {"for_ms": 1_200, "over_room_db": 16}}]
    VERDICTS = [{"line": "a", "settled": True, "called": {"open": True, "why": "name"}}, {"line": "b", "settled": True, "called": {"open": False}}]

    def printed(self, files):
        with tempfile.TemporaryDirectory() as folder:
            for name, rows in files.items():
                with (gzip.open if name.endswith("gz") else open)(os.path.join(folder, name), "wt") as out:
                    out.write("\n".join(map(json.dumps, rows)) + "\n")
            told = io.StringIO()
            with redirect_stdout(told):
                unread.main([folder])
        return told.getvalue()

    def test_one_file_for_each_topic_says_what_one_file_says(self):
        lists = lambda topic, rows: [{"at": 1, "t": topic, "b": row} for row in rows]
        bus = lambda topic, rows: [{"header": {"topic": topic}, "payload_b64": base64.b64encode(json.dumps(row).encode()).decode()} for row in rows]
        one = self.printed({"bus.jsonl": lists("hearing/line", self.LINES) + lists("call/verdict", self.VERDICTS)})
        each = self.printed({"call_verdict.jsonl": bus("call/verdict", self.VERDICTS), "hearing_line.jsonl": bus("hearing/line", self.LINES)})
        self.assertEqual(one, each)
        packed = self.printed({"call_verdict.jsonl.gz": bus("call/verdict", self.VERDICTS), "hearing_line.jsonl.gz": bus("hearing/line", self.LINES)})
        self.assertEqual(one, packed)
        self.assertIn("2 lines were over; 1 of them have words.", each)
        self.assertRegex(each, r"no word \| a person \| 1 .*name")

    def test_without_the_verdicts_it_says_nothing(self):
        with self.assertRaises(SystemExit):
            self.printed({"hearing_line.jsonl": [{"t": "hearing/line", "b": row} for row in self.LINES]})


if __name__ == "__main__":
    unittest.main()
