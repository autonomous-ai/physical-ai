"""python3 -B fills_the_day_test.py: made-up rows with one of each fault, and that no word of theirs is printed."""
import contextlib, datetime, io, json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fills_the_day as t

DAY = "2026-12-28"


def at(hhmmss):
    return int(datetime.datetime.fromisoformat(f"{DAY}T{hhmmss}+07:00").timestamp() * 1000)


def printed(rows):
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            for when, topic, body in rows:
                file.write(json.dumps({"t": topic, "at": at(when), "b": body}) + "\n")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            t.main([folder, "--day", DAY])
        return out.getvalue()


def page(when, *lines):
    return when, "memory/today", {"day": DAY, "text": f"# {DAY}\n\n" + "".join(f"- {line}\n" for line in lines), "forgot": ""}


def step(when, n, cause, *notes):
    return when, "thought/step", {"id": f"s-{n}", "cause": cause, "actions": [{"kind": "note", "what": note} for note in notes]}


def job(when, untold, status="done"):
    one = {"id": 7, "status": status, "goal": "SECRET goal", "note": "SECRET note"}
    return when, "tasks/progress", {"store_id": "abcdef0123456789", "tasks": [one | ({"untold": untold} if untold else {})]}


class Three(unittest.TestCase):
    def test_the_page(self):
        text = printed([page("09:00:00", "08:00 SECRET a"), page("14:00:00", *["08:00 SECRET a"], *["14:00 SECRET b"] * 12), page("14:01:00", *["14:00 SECRET b"] * 12, "14:01 SECRET a")])
        self.assertIn("| lines | 1 | 13 |", text)
        self.assertIn("| of other words than the line before | 1 | 2 |", text)
        self.assertIn("| the same words, most in one minute | 1 | 12 |", text)
        self.assertIn("told as one, from when to when and how often: 3 lines", text)
        self.assertNotIn("SECRET", text)

    def test_a_page_that_tells_the_same_in_one_line(self):
        text = printed([page("14:01:00", "14:00, 2 times: SECRET a", "14:00 SECRET b"), page("14:09:00", "14:00 to 14:08, 90 times: SECRET a", "14:09 SECRET b")])
        self.assertIn("| lines | 0 | 3 |", text)
        self.assertIn("| noted again, told in one of them | 0 | 89 |", text)
        self.assertNotIn("SECRET", text)

    def test_a_note_again_with_and_without_something_between(self):
        text = printed([step("14:00:00", 1, "clock", "SECRET"), step("14:00:02", 2, "clock", "SECRET"), step("14:00:02", 2, "clock", "SECRET"), step("14:00:04", 3, "change"),
                        step("14:00:06", 4, "clock", "SECRET"),
                        ("14:00:07", "act/progress", {"id": "s-4-0", "kind": "note", "what": "SECRET", "status": "failed", "why": "full"}),
                        ("14:00:08", "act/progress", {"id": "s-5-0", "kind": "note", "what": "SECRET", "status": "failed", "why": "SECRET words here"})])
        self.assertIn("| the same, nothing happened since the note before | 0 | 1 |", text)
        self.assertIn("| the same, something happened since the note before | 0 | 1 |", text)
        self.assertIn("| its end: failed full | 0 | 1 |", text)
        self.assertNotIn("SECRET", text)

    def test_a_job_that_stays_owed_and_one_that_doesnt(self):
        end = lambda when, word: (when, "act/progress", {"id": f"work-abcdef01-7-{word}-123", "kind": "talk", "what": "SECRET", "status": "done"})
        text = printed([job("14:00:00", 3), end("14:00:10", 3), job("14:00:11", None), job("14:01:00", 4), end("14:01:10", 4), job("14:05:10", 4)])
        self.assertIn("| 7 | 3 | done | 14:00:00 | done 1×, first done 14:00:10 | 14:00:11 | 1 s |", text)
        self.assertIn("| 7 | 4 | done | 14:01:00 | done 1×, first done 14:01:10 | **still, at 14:05:10** | 240 s, **still** |", text)
        self.assertNotIn("SECRET", text)


if __name__ == "__main__":
    unittest.main()
