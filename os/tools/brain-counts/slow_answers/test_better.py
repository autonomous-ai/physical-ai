"""python3 -B -I test_better.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("better", os.path.join(HERE, "better.py"))
B = importlib.util.module_from_spec(spec)
spec.loader.exec_module(B)
WALL = 1_798_000_000_000


def line(n, at, first, better, wait, open_=True, answered=True, how="better", why="name"):
    said = {"line": f"l-{n}", "final": True, "start_us": (at - 1_000) * 1000, "sound": {"for_ms": 1_000}}
    done = at + 500 + wait
    out = [(at + 500, "hearing/line", {**said, "words": first, "again": "coming"}), (done, "hearing/line", {**said, "words": better, "again": how}),
           (done + 300, "call/verdict", {"line": f"l-{n}", "settled": True, "called": {"open": open_, "why": why if open_ else None}, "at_us": (done + 300) * 1000})]
    if answered:
        out += [(done + 1_800, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": f"l-{n}"}),
                (done + 1_800, "act/progress", {"id": f"d-{n}-s1", "status": "started", "kind": "speech", "cause": f"d-{n}", "at_us": (done + 1_800) * 1000, "took_ms": 700})]
    return [{"t": topic, "at": WALL + when, "b": body} for when, topic, body in out]


class Better(unittest.TestCase):
    def test_what_it_wins_and_costs(self):
        told = line(1, 10_000, "Hey Lamp, what time is it?", "Hey, lamp. What time is it?", 1_000)
        told += line(2, 20_000, "Amen. Look left.", "Hey Lamp, look left.", 2_600)
        told += line(3, 30_000, "The brave one", "The grape one", 2_400, why="for_me")
        told += line(4, 40_000, "Yeah", None, 900, open_=False, answered=False, how="none")
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, contextlib.redirect_stdout(io.StringIO()) as out:
            file.writelines(json.dumps(one) + "\n" for one in told)
            file.flush()
            sys.argv = ["better.py", file.name]
            B.main()
        text = out.getvalue()
        self.assertIn("4 lines, read twice 4, answered aloud 3, of these read twice 3", text)
        self.assertIn("| word for word the same | 1 | 0 | 0 | 0 |", text)
        self.assertIn("| the name, only in the better one | 1 | 0 | 0 | 0 |", text)
        self.assertIn("| one word | 1 | 0 | 0 | 0 |", text)
        self.assertIn("| no words at all: a sound | 0 | 0 | 1 | 0 |", text)
        self.assertIn("| as they were | 4.7 | 4.9 | 2 |", text)
        self.assertIn("| the better words 270 ms after the first | 2.6 | 2.6 | 0 |", text)
        self.assertIn("name in the words, settled by name 1", text)
        for word in ("grape", "Amen", "left"):
            self.assertNotIn(word, text)


unittest.main()
