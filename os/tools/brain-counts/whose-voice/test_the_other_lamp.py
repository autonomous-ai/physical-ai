"""python3 -B -I test_the_other_lamp.py: made-up lines alone."""
import base64, contextlib, importlib.util, io, json, tempfile, unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("other", HERE / "the_other_lamp.py")
O = importlib.util.module_from_spec(spec)
spec.loader.exec_module(O)
AT = 1_798_590_000_000
ITS = "Sorry, my thoughts are slow just now. Ask me again in a moment."


def day(parted=0, shared=0, header=False, ms=2_500):
    """Thirty lines of the other lamp and forty of somebody's. `parted` of its have another number, `shared` of theirs have its."""
    out = []
    def put(name, words, voice, **more):
        body = dict(line=name, final=True, words=words, start_us=1, sound=dict(for_ms=ms, voice=voice), **more)
        at = AT + 60_000 * len(out)
        out.append(dict(header=dict(topic="hearing/line", at_unix_ms=at), payload_b64=base64.b64encode(json.dumps(body).encode()).decode()) if header else dict(t="hearing/line", at=at, b=body))
    for n in range(30):
        put(f"i{n}", ITS, 50 + n if n < parted else 7)
    for n in range(40):
        put(f"o{n}", "The secret meeting is on Thursday then", 7 if n < shared else n % 5)
    put("half", "thoughts are slow today everybody knows", 7)
    # The last of them was told as its own by mistake, and put right.
    put("late", "The secret meeting was put off", 7)
    put("fix", "The secret meeting was put on", 3, voices=[dict(of="late", voice=4)])
    return out


class Other(unittest.TestCase):
    def says(self, rows):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, contextlib.redirect_stdout(io.StringIO()) as out:
            file.write("".join(json.dumps(row) + "\n" for row in rows))
            file.flush()
            marks = O.show(O.lines([file.name]))
        self.assertNotIn("secret", out.getvalue())
        self.assertNotIn("slow", out.getvalue())
        return marks, out.getvalue()

    def test_the_bars(self):
        for header in (False, True):
            marks, out = self.says(day(header=header))
            self.assertEqual(marks, ("HELD", "HELD"))
            self.assertIn("in 30 of 30", out)
            self.assertIn("that number in 0 of 42", out)
            self.assertIn("in no count: 1", out)
        self.assertEqual(self.says(day(parted=3))[0], ("HELD", "HELD"))
        self.assertEqual(self.says(day(parted=4))[0], ("MISSED", "HELD"))
        self.assertEqual(self.says(day(shared=5))[0], ("HELD", "MISSED"))

    def test_short_lines_decide_nothing(self):
        marks, out = self.says(day(ms=1_100))
        self.assertEqual(marks, ("TOO FEW", "TOO FEW"))
        self.assertIn("| 1 to 1.2 s | 30 | 30 | 42 | 42 |", out)


if __name__ == "__main__":
    unittest.main()
