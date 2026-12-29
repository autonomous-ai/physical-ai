import datetime, io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import live_or_whole as w

NOON = int(datetime.datetime.fromisoformat("2026-12-29T12:00:00+07:00").timestamp() * 1000)


def row(at, topic, **body):
    return {"header": {"topic": topic, "at_unix_ms": NOON + at}, "payload": body}


def line(name, at, by, first, better=None, why="name", spoke_on=True):
    """One line: a pause they go on from, then the last, with its words `first` ms and the better ones `better` ms behind it."""
    turn = lambda ms, state, since: row(at + ms, "hearing/turn", line=name, state=state, since_us=since)
    said = lambda ms, **more: row(at + ms, "hearing/line", line=name, sound={"heard_by": by}, called={"open": False}, words="w", **more)
    verdict = [row(at + 1_050, "call/verdict", line=name, settled=True, called={"open": True, "why": why})] if better else []
    earlier = [turn(0, "pausing", 1), said(50, until_us=1), turn(300, "speaking", 2)] if spoke_on else []
    rest = [turn(1_000, "pausing", 3), turn(1_100, "pausing", 3), said(1_000 + first, until_us=3), said(1_000 + first + 5, final=True, again="coming" if better else None)]
    return earlier + rest + verdict + ([said(1_000 + better, final=True, again="better"), said(1_100 + better, final=True, again="better")] if better else [])


class LiveOrWhole(unittest.TestCase):
    def told(self, rows, *more):
        with tempfile.TemporaryDirectory() as folder:
            for topic in ("hearing/turn", "hearing/line", "call/verdict"):
                with open(os.path.join(folder, topic.replace("/", "_") + ".jsonl"), "w") as out:
                    out.writelines(json.dumps(one) + "\n" for one in rows if one["header"]["topic"] == topic)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder, *more])
            return told.getvalue()

    def test_from_the_last_pause_to_the_first_of_its_words(self):
        rows = [one for n in range(20) for one in line(f"t{n}", 10_000 * n, "nova", 400) + line(f"r{n}", 300_000 + 10_000 * n, "parakeet", 200, 1_150)]
        text = self.told(rows + line("j", 900_000, "parakeet", 200, 1_500, why="for_me"))
        for part in ("| live | 20 | 0.40 | 0.40 | 0 |", "| quick | 21 | 0.20 | 0.20 | 0 |", "| whole, name | 20 | 1.15 | 1.15 | 20 |", "| whole, for_me | 1 | 1.50 | 1.50 | 1 |", "0.75 s sooner", "THERE IS A WAY"):
            self.assertIn(part, text)

    def test_too_few_and_another_day(self):
        rows = line("t", 0, "nova", 400) + line("r", 9_000, "parakeet", 200, 1_150)
        self.assertIn("it says nothing", self.told(rows, "--day", "2026-12-29", "--from", "11:59", "--to", "12:30"))
        with self.assertRaises(SystemExit):
            self.told(rows, "--day", "2026-12-28")


if __name__ == "__main__":
    unittest.main()
