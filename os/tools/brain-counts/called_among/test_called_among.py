"""python3 -B -I test_called_among.py"""
import importlib.util, io, json, os, sys, tempfile, unittest
from contextlib import redirect_stdout

spec = importlib.util.spec_from_file_location("among", os.path.join(os.path.dirname(os.path.abspath(__file__)), "called_among.py"))
A = importlib.util.module_from_spec(spec)
spec.loader.exec_module(A)
WALL = 1_798_000_000_000


def day():
    """At 20 s "Hey Lamp" from near, 16 dB, and others talk on at 5 dB until 42 s; first taken for the caller's voice. At 60 s a call by itself, 15 dB all through."""
    us, out = lambda ms: ms * 1000, []
    level = lambda a, b, db: out.extend((ms, "ears/level", {"level_db": -50.0 + db, "floor_db": -50.0, "own_voice": False}) for ms in range(a, b, 100))
    level(10_000, 19_700, 5), level(19_700, 20_400, 16), level(20_400, 42_000, 5), level(42_000, 59_800, 0), level(59_800, 62_500, 15)
    name = lambda ms: out.append((ms + 50, "name/heard", {"hearing": us(ms), "score": 0.97}))
    name(20_000), name(60_000)
    ask = lambda ms, words, **found: out.append((ms, "hearing/line", {"line": "l-1", "start_us": us(12_000), "until_us": us(ms - 200), "words": words, "since_name": True, "name_in_line": {"word": 1, **found}}))
    ask(22_000, "a lamp b"), ask(24_000, "a lamp b c", after_other=False), ask(41_000, "a lamp b c d e", after_other=True)
    out += [(24_500, "call/pause", {"line": "l-1", "until_us": us(23_800), "finished": "no", "at_us": us(24_500)}), (41_600, "call/pause", {"line": "l-1", "until_us": us(40_800), "finished": "yes", "theirs": [1, 2], "at_us": us(41_600)}),
            (41_700, "hearing/turn", {"line": "l-1", "state": "ended", "since_us": us(41_700)}), (41_900, "hearing/line", {"line": "l-1", "start_us": us(12_000), "sound": {"for_ms": 29_000, "voice": 7}, "final": True, "words": "lamp"}),
            (42_000, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True, "why": "name"}, "at_us": us(42_000)}), (42_100, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}),
            (44_000, "act/progress", {"kind": "speech", "status": "started", "cause": "d-1", "at_us": us(44_000)}),
            (62_800, "hearing/turn", {"line": "l-2", "state": "ended", "since_us": us(62_800)}), (62_900, "hearing/line", {"line": "l-2", "start_us": us(59_700), "sound": {"for_ms": 2_700}, "final": True, "words": "lamp what time is it"})]
    return [(WALL + at, topic, body) for at, topic, body in out]


class Among(unittest.TestCase):
    def test_a_call_among_others_and_one_alone(self):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in sorted(day(), key=lambda one: one[0]))
            among, alone = A.lines(list(A.S.rows(folder)))
            out = io.StringIO()
            sys.argv = ["called_among.py", folder]
            with redirect_stdout(out):
                A.main()
        round_ = lambda one, *parts: [None if one[part] is None else round(one[part]) for part in parts]
        self.assertEqual(round_(among, "asked", "voice", "yes", "parted", "over", "answered", "theirs", "drop", "still", "most"), [2_000, 4_000, 21_000, 21_600, 21_700, 24_000, 1, 11, 900, 6])
        self.assertEqual((among["among"], among["is_other"], alone["among"], round(alone["drop"])), (True, False, False, 0))
        text = out.getvalue()
        self.assertIn("the caller's 1, another's 0, never 0", text)
        self.assertIn("the parted one drops more in | 100 |", text)
        self.assertIn("| parted among others | 1 | 0 | 0 | 0.9 s | 0.9 s |", text)
        self.assertIn("| parted among others | 1 of 1 | 1 | 0 | 7.2 s |", text)
        self.assertIn("| not | 0 of 1 | 0 | 0 | - |", text)
        self.assertNotIn("what time", text)


unittest.main()
