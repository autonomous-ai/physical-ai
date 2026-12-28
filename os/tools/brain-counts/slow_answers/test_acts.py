"""python3 -B -I test_acts.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("acts", os.path.join(HERE, "acts.py"))
A = importlib.util.module_from_spec(spec)
spec.loader.exec_module(A)
WALL = 1_798_000_000_000


def answer(n, at, acts, first, rounds, reads):
    """One line and its answer `first` ms after the verdict: on the bus, and in the mind's journal."""
    came, sound = at + 500, at + 500 + first + 700
    said = {"line": f"l-{n}", "final": True, "start_us": (at - 1_000) * 1000, "sound": {"for_ms": 1_000}}
    bus = [(at + 400, "hearing/line", said), (came, "call/verdict", {"line": f"l-{n}", "settled": True, "called": {"open": True}, "at_us": came * 1000}),
           (sound, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": f"l-{n}", "acts": [dict(zip(("actor", "verb"), act.split())) for act in acts]}),
           (sound, "act/progress", {"id": f"d-{n}-s1", "status": "started", "kind": "speech", "cause": f"d-{n}", "at_us": sound * 1000, "took_ms": 700})]
    models = "".join(f"; model {k + 1}: asked at {a} ms, begun at {b} ms, done at {d} ms" for k, (a, b, d) in enumerate(rounds))
    journal = [f"1.0 lamp pai-mind[1]: pai-mind: line l-{n}: whole; first words {first} ms, the end {first + 900} ms after it came; {len(acts)} acts{models}\n",
               f"1.0 lamp pai-mind[1]: pai-mind: reads for l-{n}: " + ", ".join(f"{name} {ms} ms" for name, ms in reads.items()) + "\n"]
    return [{"t": topic, "at": WALL + when, "b": body} for when, topic, body in bus], journal


class Acts(unittest.TestCase):
    def test_what_acting_first_costs(self):
        quick = {"world": 2, "memory": 90, "own lines": 3}
        made = [answer(1, 10_000, [], 700, [(100, 700, 1_500)], quick),
                answer(2, 20_000, ["light glow"], 600, [(100, 600, 1_100), (1_200, 1_700, 1_900)], quick),          # words with the call
                answer(3, 30_000, ["light glow"], 3_000, [(100, 600, 1_000), (1_300, 3_000, 3_200)], quick),        # acted first
                answer(4, 40_000, ["tasks run"], 4_100, [(1_300, 1_900, 2_100), (3_000, 4_100, 4_300)], {"world": 3, "memory": 1_250, "own lines": 4})]
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            for name, part in (("bus.jsonl", 0), ("journal.txt", 1)):
                with open(os.path.join(folder, name), "w") as file:
                    file.writelines(json.dumps(one) + "\n" if part == 0 else one for each in made for one in each[part])
            sys.argv = ["acts.py", "--journal", os.path.join(folder, "journal.txt"), folder]
            A.main()
        text = out.getvalue()
        self.assertIn("4 answers said aloud with their journal", text)
        self.assertIn("acted before its first word: 2, of them over 4 s 2; words with its first calls, or no call: 2, over 4 s 0", text)
        self.assertIn("over 4 s 2 -> 0", text)
        self.assertIn("| light glow | 1 | 1 | 300 | 300 | 1 |", text)
        self.assertIn("| tasks run | 1 | 1 | 900 | 900 | 0 |", text)
        self.assertIn("half a second and more: 1", text)
        # Of the two that acted first: 1,700 and 1,100 ms to the first piece, and words right with it.
        self.assertIn("| thinks again, ms (2) |", text)
        # Said after the calls and before the next question: words with its first calls (tonight's lists, 28 Dec).
        self.assertIsNone(A.parts(1_100, [(100, 600, 1_000), (1_300, 1_900, 2_000)]))
        self.assertIsNotNone(A.parts(1_950, [(100, 600, 1_000), (1_300, 1_900, 2_000)]))
        self.assertEqual(A.again(3_400, [(100, 600, 1_000), (1_300, 1_900, 2_000), (2_100, 2_900, 3_600)]), (800, 800, 500))
        self.assertIn("| memory | 90 | 1250 | 1 |", text)
        self.assertIn("| own lines | 3 | 4 | 0 |", text)

    def test_what_it_waited_for(self):
        bus, journal = answer(1, 10_000, [], 4_900, [(4_022, 4_800, 5_000)], {"world": 2, "memory": 20})
        ended = 1_798_000_016.3
        journal = [f"{ended:.3f} lamp pai-mind[1]: " + one.split("pai-mind[1]: ", 1)[1] for one in journal]
        between = [f"{ended - 5.8:.3f} lamp pai-mind[1]: pai-mind: line l-1: its talk was begun beside the question, 1029 ms ago\n",
                   f"{ended - 5.7:.3f} lamp pai-mind[1]: pai-mind: line l-1: the talk begun beside the question is thrown away: other_words\n",
                   f"{ended - 1.8:.3f} lamp pai-mind[1]: pai-mind: of 1 rests kept from before they want: none\n"]
        for waits in (None, "the talk begun 0 ms, the same request 0 ms, their answer 0 ms, the rest 4000 ms, not to be heard 1 ms"):
            with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
                more = [f"{ended:.3f} lamp pai-mind[1]: pai-mind: waits for l-1: {waits}\n"] if waits else []
                for name, rows in (("bus.jsonl", [json.dumps(one) + "\n" for one in bus]), ("journal.txt", between + journal + more)):
                    with open(os.path.join(folder, name), "w") as file:
                        file.writelines(rows)
                sys.argv = ["acts.py", "--journal", os.path.join(folder, "journal.txt"), folder]
                A.main()
            if waits:
                self.assertIn("| the rest | 1 of 1 | 4000 | 4000 |", out.getvalue())
            else:
                self.assertRegex(out.getvalue(), r"4022 ms  l-1: \+0 begun beside the question 1029; \+100 thrown away other_words; \+4000 of the rests kept from before 1 none")


unittest.main()
