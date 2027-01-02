#!/usr/bin/env python3
"""Ours, the draft: what the nights wrote down, searched in place of the lines. The exam's fourth sitting as an arm; nothing of it is in the lamp.

    our_nights.py FOLDER      BENCH_MODEL_URL the broker; EXAM_EMBED the program of `memory-exam/exam_embed.rs`, SEMANTIC the folder of its model; AT_ONCE how many calls at a time (4)
    our_nights.py --test

Only the form is turned here. **The pages, the pieces, the two readings, the time read out of a question, the search and its limits are `by_night.py`, `at_that_time.py` and
`all_that_was.py` as they stood in the sitting, called and not copied.** Fixed before its first run on any record but the exam's:
- A line is a thing that happened: `WHO said: TEXT`, `you said: TEXT` for the lamp's own, the bare text where `who` is `log`, and `camera: TEXT` for what test C's camera saw, as every arm is told it.
- **A day is written down once a line of a later day has come,** as at home; then its lines are out of the search. Until then they stand in it as they are. In the sitting the last, half day was written too.
- `settle` writes whatever days are over, `ask` is one short call for the time and then the search. 200 things at most, as in the sitting.
- A question's `ms` has the start of the meaning's program in it, and the reading of all files: as slow as the test is, not as a lamp would be.
- Which lines a night's line came from isn't known, so `ids` are those of today's lines alone. A forget isn't tried: "cannot".
NIGHTS_WHOLE=1, a second row and not a setting of the first: no search and no call for the time, **everything the nights wrote, and today's lines, lie before the model in order of time.** It tells what the search loses from what
the writing loses. Everything else is the same, and with NIGHTS_KEPT the nights are the very same too.
NIGHTS_KEPT names a file of pieces written before, for a run that broke off: a piece is known by its very words, so none is asked twice."""
import contextlib, json, os, pathlib, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "memory-exam"))
os.environ["URL"], os.environ["KEY"] = os.environ.get("BENCH_MODEL_URL", ""), "none"
os.environ.setdefault("MODEL", os.environ.get("BENCH_MODEL", "bench"))
import all_that_was as third
import answer
import at_that_time as time_of
import by_night

WHOLE = os.environ.get("NIGHTS_WHOLE") == "1"


class Nights:
    def __init__(self, folder, program, call=by_night.call, short=answer.call):
        self.at = lambda name: str(pathlib.Path(folder) / name)
        self.program, self.call, self.short = program, call, short
        self.lines, self.nights, self.over, self.meant, self.lost = [], [], None, set(), {"no time read": 0, "asked before anything was": 0}
        self.kept = os.environ.get("NIGHTS_KEPT") or self.at("pieces")

    def load(self, lines):
        for line in lines:
            who = line["who"]
            text = line["text"] if who == "log" else f"camera: {line['text']}" if who == "camera" else f"{'you' if who == 'lamp' else who} said: {line['text']}"
            self.lines.append({"at": line["at_ms"], "end": line["at_ms"], "times": 1, "sort": "line", "text": text, "rows": [line["id"]]})

    def day(self, thing):
        return by_night.of_day(thing["at"]).date()

    def settle(self):
        if not self.lines:
            return
        self.lines.sort(key=lambda thing: thing["at"])
        today = self.day(self.lines[-1])
        past = [thing for thing in self.lines if self.day(thing) < today]
        if past and today != self.over:
            time_of.write(self.at("table"), past)
            for _ in range(3):
                if by_night.write(self.at("table"), self.kept, self.at("nights"), ask=self.call) == 0:
                    break
            have = {row["piece"] for row in time_of.rows_of(self.kept)}
            missing = sum(by_night.name_of(piece) not in have for piece in by_night.pieces(past))
            if missing:
                raise SystemExit(f"our_nights: {missing} pieces of a night weren't written. Once more with NIGHTS_KEPT={self.kept}")
            self.nights = time_of.rows_of(self.at("nights"))
        self.over = today
        self.now = sorted(self.nights + [thing for thing in self.lines if self.day(thing) == today], key=lambda thing: thing["at"])
        time_of.write(self.at("now"), self.now)
        if WHOLE:
            return
        self.means([thing for thing in self.now if third.mark(thing["text"]) not in self.meant], [], "vectors")
        self.meant |= {third.mark(thing["text"]) for thing in self.now}

    def means(self, things, questions, to):
        """Puts their meanings behind those that are in `to` already."""
        if things or questions:
            time_of.write(self.at("new"), things)
            time_of.write(self.at("asked"), questions)
            third.vectors(self.at("new"), self.at("asked"), self.at("more"), self.program, 4 if len(things) > 100 else 1)
            with open(self.at(to), "a", encoding="utf-8") as file:
                file.write(pathlib.Path(self.at("more")).read_text(encoding="utf-8"))

    def ask(self, asked):
        if not self.lines:
            self.lost["asked before anything was"] += 1
            return {"found": "", "ids": []}
        if WHOLE:
            return {"found": third.block("from all these days, everything you have:", self.now), "ids": sorted({name for thing in self.now for name in thing["rows"]})}
        row = {"id": 1, "q": asked["text"], "now_ms": asked["at_ms"], "standing": "", "standing_rows": [], "thinking_back": [], "rows": [], "whose": {}, "ms": 0}
        time_of.write(self.at("found"), [row])
        time_of.write(self.at("began"), [{"at": self.lines[0]["at"]}])
        time_of.times(self.at("found"), self.at("began"), self.at("times"), self.short)
        self.lost["no time read"] += "failed" in time_of.rows_of(self.at("times"))[0]
        if third.mark(asked["text"]) not in self.meant:
            self.means([], [row], "vectors")
            self.meant.add(third.mark(asked["text"]))
        third.lay(self.at("now"), self.at("found"), self.at("times"), self.at("vectors"), self.at("out"))
        (got,) = time_of.rows_of(self.at("out"))
        return {"found": "\n".join(got["thinking_back"]), "ids": got["rows"]}


def serve(arm, asks, out):
    for asked in map(json.loads, asks):
        op, said = asked["op"], {"ok": True}
        if op == "load":
            arm.load(asked["lines"])
        elif op == "settle":
            arm.settle()
        elif op == "ask":
            said = arm.ask(asked)
        elif op == "about":
            said = {"name": "our_nights", "version": "the exam's fourth sitting", "settings": {"told": "everything" if WHOLE else third.MOST, "of the time asked about": None if WHOLE else third.WITHIN, "letters a piece": by_night.MOST,
                    "embeddings": "the memory's own", "model": os.environ["MODEL"]}}
        elif op == "look":
            said = {"cannot": "no look", "lost": arm.lost}
            print("our_nights: lines", len(arm.lines), "| of the nights", len(arm.nights), "| lost", arm.lost, file=sys.stderr, flush=True)
        else:
            said = {"cannot": f"no op {op}"}
        print(json.dumps(said, ensure_ascii=False), file=out, flush=True)


def test():
    global WHOLE
    monday = 1798423200000  # 28 December 2026, 9:00
    line = lambda n, hours, who, text: {"id": f"m{n}", "at_ms": monday + round(hours * 3_600_000), "who": who, "text": text}  # noqa: E731
    asked = []

    def call(messages):
        asked.append(messages[1]["content"])
        return "09:00 Ana put the green bottle by the door\n10:00 you said it would rain", True
    short = lambda messages: '{"from": "2026-12-28 08:00", "until": "2026-12-28 09:30"}' if "Monday" in messages[1]["content"].rsplit("question:", 1)[1] else '{"from": null, "until": null}'  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        stand_in = pathlib.Path(folder) / "embed"
        stand_in.write_text("#!/usr/bin/env python3\nimport json,sys\nfor one in sys.stdin:\n    t=json.loads(one).lower()\n    print([1.0*('bottle' in t), 1.0*('rain' in t), 0.1])\n")
        stand_in.chmod(0o700)
        for name in ("model.onnx", "tokenizer.json"):
            (pathlib.Path(folder) / name).write_text("m")
        os.environ["SEMANTIC"] = folder
        (pathlib.Path(folder) / "arm").mkdir()
        arm, out = Nights(pathlib.Path(folder) / "arm", str(stand_in), call, short), tempfile.TemporaryFile("w+")
        first = [line(1, 0, "Ana / lead", "I'll put the bottle by the door."), line(2, 1, "lamp", "It will rain.")]
        later = [line(3, 24, "log", "someone arrived"), line(4, 24.1, "camera", "Jake takes the scissors")]
        ask = {"op": "ask", "text": "Where was the bottle on Monday?", "at_ms": monday + 25 * 3_600_000, "who": "Ben"}
        with contextlib.redirect_stdout(sys.stderr):
            serve(arm, map(json.dumps, [{"op": "about"}, {**ask}, {"op": "load", "lines": first}, {"op": "settle"}, ask, {"op": "load", "lines": later}, {"op": "settle"}, ask, {"op": "settle"}, {**ask, "text": "Who came?"}, {"op": "forget", "ids": ["m1"]}, {"op": "look"}]), out)
        out.seek(0)
        got = [json.loads(row) for row in out]
        assert len(got) == 12 and got[1] == {"found": "", "ids": []} and "cannot" in got[10]
        assert "Ana / lead said: I'll put the bottle" in got[4]["found"] and got[4]["ids"] == ["m1", "m2"], "a day that isn't over stands as it is"
        assert "Ana put the green bottle by the door" in got[7]["found"] and "I'll put" not in got[7]["found"] and "someone arrived" in got[7]["found"] and got[7]["ids"] == ["m3", "m4"], got[7]
        assert " camera: Jake takes the scissors" in got[7]["found"]
        assert "from Monday, 28 December, 08:00 to Monday, 28 December, 09:30" in got[7]["found"] and "the time they ask about" not in got[9]["found"]
        assert len(asked) == 2 and "09:00:00 Ana / lead said: I'll put" in asked[0] and "you said: It will rain." in asked[0] and "someone arrived" not in asked[0], "written once, and today not yet"
        WHOLE, out = True, tempfile.TemporaryFile("w+")
        (pathlib.Path(folder) / "whole").mkdir()
        os.environ["NIGHTS_KEPT"] = str(pathlib.Path(folder) / "arm/pieces")
        arm = Nights(pathlib.Path(folder) / "whole", "no program", call, lambda _: 1 / 0)
        with contextlib.redirect_stdout(sys.stderr):
            serve(arm, map(json.dumps, [{"op": "load", "lines": first}, {"op": "load", "lines": later}, {"op": "settle"}, ask]), out)
        out.seek(0)
        (*_, got) = [json.loads(row) for row in out]
        assert len(asked) == 2, "the nights that are there aren't written again"
        assert [line.strip()[11:] for line in got["found"].splitlines() if line.startswith("  - ")] == ["Ana put the green bottle by the door", "you said it would rain", "someone arrived", "camera: Jake takes the scissors"], got
    print("test ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2:
        os.umask(0o077)
        out, sys.stdout = sys.stdout, sys.stderr  # the sitting's scripts print their counts
        serve(Nights(sys.argv[1], os.environ.get("EXAM_EMBED") if WHOLE else os.environ["EXAM_EMBED"]), sys.stdin, out)
    else:
        sys.exit(__doc__)
