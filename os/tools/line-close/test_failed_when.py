import datetime, io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import failed_when as f


class Failed(unittest.TestCase):
    def test_before_and_after_the_moment(self):
        at = lambda clock: int(datetime.datetime.fromisoformat(f"2026-12-29T{clock}+07:00").timestamp() * 1000)
        line = lambda name, clock, **body: {"header": {"topic": "hearing/line", "at_unix_ms": at(clock)}, "payload": {"line": name, "final": True, **body}}
        rows = [line("a", "10:00:00", words="yes", person_sure=90), line("b", "14:53:32", words_unknown=True, person_sure=90), line("c", "14:53:33", words_unknown=True, person_sure=2), line("d", "14:54:00", words_unknown=True), line("e", "14:55:00", person_sure=99)]
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("\n".join(map(json.dumps, rows)) + "\n")
            told = io.StringIO()
            with redirect_stdout(told):
                f.main("14:53:33", [folder])
        for part in ("| before | 2 | 1 | 0 | 0 |", "| after | 3 | 0 | 1 | 1 |", "29 Dec 14:53 2, 29 Dec 14:54 1"):
            self.assertIn(part, told.getvalue())


if __name__ == "__main__":
    unittest.main()
