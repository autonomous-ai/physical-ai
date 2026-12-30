"""python3 -B -I test_the_other_lamp_left_out.py: made-up records alone."""
import json, os, subprocess, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import test_voice_among_people as D

ITS = "Sorry, my thoughts are slow just now. Ask me again in a moment."


class LeftOut(unittest.TestCase):
    def day(self, *words, also=False):
        """An answer to each of these lines, and it isn't late."""
        day = D.Day()
        for n, said in enumerate(words):
            t = 20 * n
            day.somebody(f"l{n}", t + 5, t + 8, lamp=True)
            day.lamp(f"a{n}", t + 9, t + 11, "some secret words", line=f"l{n}")
            day.tell(t + 9, "act/progress", id=f"d-a{n}-s1", kind="speech", what="say", cause=f"d-a{n}", at_us=(t + 9) * D.S, took_ms=100, status="started")
            for row in day.rows:
                if row["t"] == "hearing/line" and row["b"]["line"] == f"l{n}":
                    row["b"]["words"] = said
                if row["t"] == "mind/decision" and row["b"]["cause_id"] == f"l{n}":
                    row["b"] |= {"said": True, **({"also": ["l0"]} if also else {})}
        day.rows += [{**row, "at": row["at"] + 9_000, "b": {**row["b"], "over": "whole"}} for row in day.rows if row["t"] == "mind/decision"]
        return sorted(day.rows, key=lambda row: row["at"])

    def out(self, script, rows, *more):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in rows)
            run = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, script), *more, folder], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertNotIn("secret", run.stdout)
        self.assertNotIn("thoughts", run.stdout)
        return run.stdout

    def test_only_with_the_word_and_only_its_answers(self):
        rows = self.day("The secret plan", ITS, "thoughts are slow today everybody knows", ITS)
        self.assertIn("all: 4 of 4", self.out("by_kind.py", rows))
        out = self.out("by_kind.py", rows, "--without-the-other-lamp")
        self.assertIn("left out: 2 times it answered the other lamp, 1 times what may have been a scrap of it", out)
        self.assertIn("all: 1 of 1", out)

    def test_an_answer_to_both_stays(self):
        self.assertIn("all: 2 of 2", self.out("by_kind.py", self.day("The secret plan", ITS, also=True), "--without-the-other-lamp"))

    def test_each_script_of_the_day_takes_the_word(self):
        rows = self.day("The secret plan", ITS)
        for script in ("by_kind.py", "talked_on.py", "until_a_word.py", os.path.join("..", "voice_took", "ready_and_waits.py")):
            self.assertIn("left out: 1 times", self.out(script, rows, "--without-the-other-lamp", "--from", "00:00", "--to", "24:00"), script)


if __name__ == "__main__":
    unittest.main()
