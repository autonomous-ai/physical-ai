"""python3 -B -I test_slow.py"""
import importlib.util, os, tempfile, unittest

spec = importlib.util.spec_from_file_location("slow", os.path.join(os.path.dirname(os.path.abspath(__file__)), "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
WALL = 1_798_000_000_000      # the programs' clock began then


def answer(n, at, settled=500, reread=0, whom=300, thinks=700, says=900):
    """One line said up to `at` ms, and its answer. Whatever is told comes when it is so."""
    name, marks = f"l-{n}", [at]
    for part in (settled, reread, whom, thinks, says):
        marks.append(marks[-1] + part)
    line = {"line": name, "final": True, "start_us": (at - 1_500) * 1000, "sound": {"for_ms": 1_500}}
    out = [(marks[1], "hearing/line", {**line, "again": "coming"} if reread else line)]
    out += [(marks[2], "hearing/line", {**line, "again": "better"})] if reread else []
    out += [(marks[3], "call/verdict", {"line": name, "settled": True, "called": {"open": True}, "at_us": marks[3] * 1000}),
            (marks[5] + 40, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": name}),
            (marks[5], "act/progress", {"id": f"d-{n}-s1", "status": "started", "kind": "speech", "cause": f"d-{n}", "at_us": marks[5] * 1000, "took_ms": says})]
    return [(WALL + when, topic, body) for when, topic, body in out]


class Slow(unittest.TestCase):
    def test_each_part_and_what_made_it_slow(self):
        told = [row for n in range(8) for row in answer(n, 10_000 * (n + 1))]
        told += answer(20, 200_000, whom=3_600) + answer(21, 210_000, reread=2_900) + answer(22, 220_000, thinks=4_000) + answer(23, 230_000, says=3_900)
        told += [(WALL + 232_000, "hearing/turn", {"line": "o-1", "state": "speaking"})]
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            for n, first in ((22, 3_900), (0, 650)):
                file.write(f"{(WALL + 1) / 1000:.3f} lamp pai-mind[1]: pai-mind: line l-{n}: whole; first words {first} ms, the end {first + 900} ms after it came; 0 acts; model 1: asked at 100 ms, begun at {first} ms, done at 5000 ms\n")
            ask = WALL + 230_000 + 500 + 300 + 700
            file.write(f"{(ask + 20 + 3_300) / 1000:.3f} lamp pai-speak[1]: pai-speak: 12 letters from elevenlabs: connected 0 ms, answered 3000 ms, first sound 5 ms, whole 3200 ms; 3300 ms in all\n")
            file.flush()
            found = {one["line"]: one for one in S.answers(told, *S.journal([file.name]))}
        self.assertEqual(len(found), 12)
        self.assertEqual({part: round(found["l-1"][part]) for part in S.PARTS}, {"settled": 500, "reread": 0, "whom": 300, "memory": 0, "model": 0, "acts": 700, "waits": 900, "maker": 0})
        self.assertEqual(round(found["l-1"]["all"]), 2_400)
        self.assertEqual([round(found["l-22"][part]) for part in ("memory", "model", "acts")], [100, 3_800, 100])
        self.assertEqual([round(found["l-23"][part]) for part in ("waits", "maker")], [895, 3_005])
        self.assertTrue(found["l-23"]["others"] and not found["l-22"]["others"])
        text = "\n".join(S.tell("all", list(found.values())))
        self.assertIn("over 4 s: 4", text)
        self.assertIn("the voice's service a second late: 1 of 1, 1 of them slow answers", text)
        for part in ("reread", "whom", "model", "maker"):
            self.assertIn(f"{part} 1", text.split("what made the slow ones slow: ")[1].split("\n")[0])

    def test_a_line_settled_before_the_record_has_it_counts(self):
        told = [(at - 700 if topic == "call/verdict" else at, topic, body) for at, topic, body in answer(1, 10_000)]
        one, = S.answers(told, {}, [])
        self.assertEqual(round(one["all"]), 2_400)
        self.assertEqual(round(one["whom"]), 0)


unittest.main()
