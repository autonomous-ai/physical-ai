"""python3 -B -I test_voice_among_people.py"""
import contextlib, gzip, importlib.util, io, json, lzma, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
WALL, S = 1_798_000_000_000, 1_000_000


class Day:
    """What each program tells, on the lamp's clock in seconds."""

    def __init__(self):
        self.rows = []

    def tell(self, at, topic, /, **body):
        self.rows.append({"t": topic, "at": WALL + int(at * 1000), "b": body})

    def somebody(self, line, since, to, words=True, lamp=None, goes_on=False):
        self.tell(since, "hearing/turn", line=line, state="goes_on" if goes_on else "speaking", since_us=int(since * S))
        self.tell(to, "hearing/turn", line=line, state="ended", since_us=int(to * S))
        self.tell(to + 0.1, "hearing/line", line=line, final=True, **({"words": "secret words"} if words else {}))
        if lamp is not None:
            self.tell(to + 0.2, "call/verdict", line=line, settled=True, called={"open": lamp})

    def lamp(self, name, since, to, words, line=None, stopped=None, hole=None, level=-20.0, room=-40.0, asks=1):
        self.tell(since - 0.5, "mind/decision", id=f"d-{name}", cause="line" if line else "moment", cause_id=line or f"m-{name}")
        long = (to - since) / asks
        for n in range(asks):
            of, at, sample = f"d-{name}-s{n + 1}", since + n * long, 0
            self.tell(at, "voice/saying", of=of, at=0, words=words, **{"from": 0})
            while at < since + (n + 1) * long - 1e-6:
                start = at + (hole or 0) * (sample > 0)
                self.tell(start, "speaker/played", of=of, to=sample + 2400, start_us=int(start * S), end_us=int((start + 0.1) * S), level=0.3, **{"from": sample})
                at, sample, hole = start + 0.1, sample + 2400, None if sample else hole
            end = dict(status="stopped", why=stopped, by="person", began=True) if stopped else dict(status="done")
            self.tell(at, "act/progress", id=of, kind="speech", what="say", cause=f"d-{name}", at_us=int(at * S), took_ms=1, **end)
            self.tell(at, "speaker/played", of=of, to=sample, start_us=int(at * S), end_us=int(at * S), level=0.0, ended="dropped" if stopped else "whole", **{"from": sample})
        for tenth in range(-19, 0):
            self.tell(since + tenth / 10, "ears/level", level_db=room, own_voice=False)
        for tenth in range(1, int((to - since) * 10)):
            self.tell(since + tenth / 10, "ears/level", level_db=level, own_voice=True)


class Voice(unittest.TestCase):
    def test_each_complaint_is_found_and_nothing_said(self):
        day = Day()
        day.somebody("l-1", 5, 8, lamp=True)
        day.lamp("fine", 10, 12, "that is the first answer", line="l-1", asks=2)                 # nothing wrong with it
        day.somebody("l-2", 48, 53, lamp=False)
        day.lamp("into", 50, 52, "somebody talks on over this")                                  # into others' talk, 3 s more
        day.somebody("l-3", 81, 82, words=False, lamp=None)
        day.lamp("broken", 80, 81.5, "a sound with no words ends it", stopped="user_interrupted")
        day.somebody("l-4", 101, 102, lamp=True)
        day.lamp("meant", 100, 101.5, "here they had meant the lamp", stopped="user_interrupted")
        day.lamp("again", 60, 62, "Somebody talks on, over this!")                               # the second time
        day.lamp("soft", 200, 202, "nobody can hear me in here", level=-38.0)
        day.lamp("hole", 300, 302, "there is a hole in it", hole=0.4)
        for name, at in (("one", 400), ("other", 410)):                                          # asked twice, told twice
            day.somebody(f"l-{name}", at - 2, at - 1, lamp=True)
            day.lamp(name, at, at + 2, "it is ten past twelve", line=f"l-{name}")
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["voice_among_people.py", folder]
            V.main()
        text = out.getvalue()
        self.assertIn("it spoke 9 times: an answer 3, by itself 6", text)
        self.assertIn("| by itself | 1 of 6 | 1 | MISSED |", text)
        self.assertIn("| an answer | 0 of 3 | 0 | held |", text)
        self.assertIn("whose words, where they went on: not for the lamp 1", text)
        self.assertIn("| user_interrupted | 2 |", text)
        self.assertIn("nobody meant it: 1 of 9", text)
        self.assertIn("after 1.5 s: no words in it", text)
        self.assertIn("the first said whole: 1, bar none: MISSED", text)
        self.assertIn("so no fault: 1.", text)
        self.assertIn("by 6 dB and more: 8 of 9", text)
        self.assertIn("a tenth of a second and more: 1, 0 of them as somebody spoke", text)
        self.assertRegex(text, r"0\.40 s  by itself  d-hole-s1")
        for word in ("secret", "talks on over", "hear me", "first answer"):
            self.assertNotIn(word, text)

    def test_a_packed_record_is_read_and_a_broken_one_is_no_empty_hour(self):
        rows = b"".join(json.dumps({"t": "hearing/line", "at": 10_000 * n, "b": {"line": str(n)}}).encode() + b"\n" for n in range(1, 501))
        broken = bytearray(lzma.compress(rows))
        broken[len(broken) // 2] ^= 255
        count = lambda path: sum(1 for _ in V.messages(path))
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            # By what is in it, whatever it's called.
            for packed in (rows, gzip.compress(rows), lzma.compress(rows)):
                with open(path, "wb") as file:
                    file.write(packed)
                self.assertEqual(count(folder), 500)
            for packed, why in ((lzma.compress(rows)[:-40], EOFError), (bytes(broken), lzma.LZMAError), (b"\x28\xb5\x2f\xfd" + bytes(50), SystemExit)):
                with open(path, "wb") as file:
                    file.write(packed)
                with self.assertRaises(why):
                    count(folder)


if __name__ == "__main__":
    unittest.main()
