import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import faced_what as f


class Faced(unittest.TestCase):
    def test_a_person_a_chair_and_the_lamp_itself(self):
        rows = []
        put = lambda at, topic, **body: rows.append({"header": {"topic": topic, "at_unix_ms": 1_000_000 + at}, "payload": body})
        def line(name, at, said_to=None, open_=False, faced=True, **body):
            put(at, "hearing/turn", line=name, state="speaking")
            put(at + 1_000, "hearing/line", line=name, final=True, **body)
            put(at + 1_100, "call/verdict", line=name, settled=True, called={"open": open_}, said_to=said_to)
            if faced:
                put(at + 1_050, "world/events", kind="faced_line", ref=name)
        line("a", 0, "person", words="Did you call?", person_sure=90)
        line("b", 5_000, None, True, words="Hey Lamp", person_sure=90)
        line("c", 10_000, "not_known", person_sure=95), line("d", 15_000, "not_known", person_sure=3), line("e", 20_000, "not_known")
        line("f", 25_000, "not_known", person_sure=2, faced=False)
        put(29_900, "voice/state", state="speaking"), line("g", 30_000, "not_known", person_sure=99), put(32_000, "voice/state", state="listening")
        put(40_000, "world/events", kind="faced_line", ref="gone")
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("\n".join(map(json.dumps, rows)) + "\n")
            told = io.StringIO()
            with redirect_stdout(told):
                f.main([folder])
        for part in ("7 lines with a face turned to the lamp, 1 of them not over", "| words | 1 | 1 | 0 |", "| a person | 0 | 0 | 1 |", "| the lamp | 0 | 0 | 1 |", "| a noise | 0 | 0 | 2 |", "a noise: 2 of 4: under 10"):
            self.assertIn(part, told.getvalue())


if __name__ == "__main__":
    unittest.main()
