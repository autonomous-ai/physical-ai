import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import fell_silent as f


class Silent(unittest.TestCase):
    def test_each_cause_is_seen_and_only_there(self):
        rows = []
        put = lambda at, topic, **body: rows.append(json.dumps({"header": {"topic": topic, "at_unix_ms": 1_000_000 + at}, "payload": body}))
        ask = lambda at, line, until, words, name: put(at, "hearing/line", line=line, since_name=True, until_us=until, words="w " * words, name_in_line={"word": name})
        # Answered, and its words fell from 5 to 3 from the name on; silent for 9 s.
        ask(1_000, "a", 1, 8, 3), put(1_200, "call/pause", line="a", until_us=1), ask(2_000, "a", 2, 7, 4), put(2_100, "call/pause", line="a", until_us=2), put(11_000, "hearing/turn", line="a", state="ended")
        # Never answered, and named twice; silent for 4 s.
        put(20_000, "hearing/turn", line="b", state="speaking"), put(20_500, "name/heard", score=0.95, hearing=1, ago_ms=100), put(20_700, "name/heard", score=0.97, hearing=1, ago_ms=300), put(22_000, "name/heard", score=0.95, hearing=2)
        put(22_500, "name/heard", score=0.5, hearing=3), ask(23_000, "b", 3, 4, 1), put(27_000, "hearing/line", line="b", final=True)
        # Asked until its end.
        ask(30_000, "c", 4, 4, 1), put(30_100, "call/pause", line="c", until_us=4), put(30_500, "hearing/turn", line="c", state="ended"), put(40_000, "hearing/turn", line="d", state="ended")
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("\n".join(rows))
            told = io.StringIO()
            with redirect_stdout(told):
                f.main([folder])
        told = told.getvalue()
        for part in ("3 calls among others, 4 questions; 3 sure hearings", "| not answered | 1 of 2 | 0 of 1 |", "| words fell | 1 of 2 | 0 of 1 |", "| named again | 1 of 2 | 0 of 1 |", "| none of these | 0 of 2 | 1 of 1 |", "silent for 6.5 s in the middle, 9.0 at the most"):
            self.assertIn(part, told)


if __name__ == "__main__":
    unittest.main()
