"""python3 -B -I test_over_it.py"""
import importlib.util, io, json, os, sys, tempfile, unittest
from contextlib import redirect_stdout

spec = importlib.util.spec_from_file_location("over", os.path.join(os.path.dirname(os.path.abspath(__file__)), "over_it.py"))
O = importlib.util.module_from_spec(spec)
spec.loader.exec_module(O)
WALL = 1_798_000_000_000


def night():
    """The lamp talks from 10 to 20 s and from 40 to 45 s. Said over it: 12 s, a line begins 0.3 s later; 15 s, none; 42 s, into a line that was open. Said into silence: 30 s."""
    us, out = lambda ms: ms * 1000, [(0, "call/verdict", {"line": "x", "at_us": 0 + 1_000})]
    out[0] = (1, "call/verdict", {"line": "x", "at_us": 1_000})
    for a, b in ((10_000, 20_000), (40_000, 45_000)):
        out += [(ms + 20, "speaker/played", {"start_us": us(ms), "end_us": us(ms + 20), "level": 0.4}) for ms in range(a, b, 20)]
    for n, (start, ms) in enumerate(((12_300, 900), (30_100, 1_900), (38_000, 2_500))):
        out.append((start + ms + 500, "hearing/line", {"line": f"l-{n}", "start_us": us(start), "sound": {"for_ms": ms}, "final": True}))
    out.append((15_600, "name/heard", {"hearing": us(15_500), "score": 0.95}))
    # Called at 41 s; the line begins 2.2 s later and isn't taken for a call.
    out += [(41_100, "name/heard", {"hearing": us(41_000), "score": 0.95}), (45_500, "hearing/line", {"line": "l-9", "start_us": us(43_200), "sound": {"for_ms": 900}, "final": True}),
            (45_900, "call/verdict", {"line": "l-9", "settled": True, "called": {"open": False}, "at_us": us(45_900)})]
    said = [(12_000, 13_100), (15_000, 15_800), (40_200, 41_900), (30_000, 32_000)]
    return [(WALL + at, topic, body) for at, topic, body in out], [(WALL + a, WALL + b) for a, b in said]


class Over(unittest.TestCase):
    def test_who_talks_over_it(self):
        told, said = night()
        heard = O.read(told)
        self.assertEqual([(round(a - WALL), round(b - WALL)) for a, b in heard["sound"]], [(10_000, 20_000), (40_000, 45_000)])
        self.assertEqual([(one["into"], one["late"] and round(one["late"]), one["open"]) for one in O.played(heard, said)],
                         [(True, 300, False), (True, None, False), (True, None, True), (False, 100, False)])
        total = O.about(heard)
        self.assertEqual((total["lines"], total["open"], total["sure"], total["sure, no line"], total["times"], total["ms"]), (2, 1, 2, 2, 2, 15_000))
        self.assertEqual({name: many for name, many in total.items() if str(name).startswith("later")}, {"later: none within 4 s": 1, "later: not called": 1})

    def test_through_the_door(self):
        told, said = night()
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in told)
            with open(os.path.join(folder, "cases.jsonl"), "w") as file:
                file.write(json.dumps({"said": [{"from": a, "to": b, "words": "secret"} for a, b in said]}) + "\n")
            out = io.StringIO()
            sys.argv = ["over_it.py", folder]
            with redirect_stdout(out):
                O.main()
        text = out.getvalue()
        self.assertIn("| under 1 s | its voice | 1 | 0 | 0 | 1 | - |", text)
        self.assertIn("| 1 to 2 s | its voice | 2 | 1 | 1 | 0 | 300 / 300 ms |", text)
        self.assertIn("| 2 s and more | silence | 1 | 1 | 0 | 0 | 100 / 100 ms |", text)
        self.assertNotIn("secret", text)


unittest.main()
