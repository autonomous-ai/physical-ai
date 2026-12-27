"""python3 -B -I test_threetopics.py: an invented run in which all is right, then each wire broken once."""
import contextlib, copy, gzip, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("threetopics", os.path.join(HERE, "threetopics.py"))
T = importlib.util.module_from_spec(spec)
spec.loader.exec_module(T)
ANA, BO = "p-00000000000000aa", "p-00000000000000bb"
topic = lambda who: "memory/people/" + who.replace("-", "_")
page = lambda *last, about="", asked=(): {"about": about, "last": [{"at_unix_ms": 1, "heard": h, "said": "Okay."} for h in last], "asked": [{"id": n, "text": a} for n, a in enumerate(asked)]}
ASK = {"id": "a-1", "at_us": 1, "from": "talk", "words": "find three books on bees", "cause": "l-1", "line_us": 1000000, "person": ANA}


def whole():
    """Ana asks for books, then says something more, and is answered from her own page. The thinking writes a note."""
    job = {"id": 1, "status": "started", "ask": "a-1", "goal": ASK["words"], "cause": "l-1", "line_us": 1000000, "person": ANA}
    first, second = "Please find three books on bees.", "What do I drink in the morning?"
    return {
        "today": (100, "memory/today", {"day": "2026-12-27", "text": "", "asked": []}),
        "ana": (110, topic(ANA), page(about="- drinks green tea every morning")),
        "bo": (120, topic(BO), page(about="- his sister lives in Hue now")),
        "seen": (200, "world/state", {"people": [{"track": "f1", "ids": ["f1"], "person": ANA}, {"track": "f2", "ids": ["f2"], "person": BO}]}),
        "line1": (1000, "hearing/line", {"line": "l-1", "final": True, "face": "f1", "words": first}),
        "verdict1": (1010, "call/verdict", {"line": "l-1", "settled": True, "ended_us": 1000000}),
        "ask": (1400, "tasks/request", dict(ASK)),
        "job": (1450, "tasks/progress", {"tasks": [job]}),
        "decision1": (1500, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", "acts": []}),
        "reply1": (3000, "voice/line", {"text": "I'm looking for them.", "source": "reply", "answers": "l-1"}),
        "kept1": (3040, topic(ANA), page(first, about="- drinks green tea every morning")),
        "note": (4000, "thought/step", {"id": "s-1", "actions": [{"kind": "note", "what": "The books came up again"}]}),
        "noted": (4100, "memory/today", {"day": "2026-12-27", "text": "- 10:00 The books came up again", "asked": []}),
        "line2": (9000, "hearing/line", {"line": "l-2", "final": True, "face": "f1", "words": second}),
        "decision2": (9500, "mind/decision", {"id": "d-2", "cause": "line", "cause_id": "l-2", "acts": []}),
        "reply2": (11000, "voice/line", {"text": "Green tea every morning.", "source": "reply", "answers": "l-2"}),
        "kept2": (11040, topic(ANA), page(first, second, about="- drinks green tea every morning")),
    }


def judged(rows):
    found = T.follow(T.Run("invented", list(rows.values())))
    return found, {name: T.bar(name, *found["people" if name.startswith("memory") else "jobs" if name.startswith("tasks") else "today"][:2]) for name in T.BARS}


class Three(unittest.TestCase):
    def broken(self, bar, change, right, of):
        """With `change` made to the run, that one bar has `right` of `of`, and the others stay whole."""
        rows = copy.deepcopy(whole())
        change(rows)
        _, bars = judged(rows)
        name = next(n for n in T.BARS if n.startswith(bar[0]) and bar[1] in n)
        self.assertEqual(bars[name], (right, of), bars)
        return bars

    def body(self, key, **fields):
        def change(rows):
            for field, value in fields.items():
                rows[key][2].pop(field, None) if value is None else rows[key][2].__setitem__(field, value)
        return change

    def test_a_run_in_which_all_is_right(self):
        found, bars = judged(whole())
        self.assertEqual([(right, of) for right, of in bars.values()], [(2, 2), (2, 2), (1, 1), (1, 1), (3, 3), (2, 2)], bars)
        self.assertEqual([bad for _, bad, _ in found.values()], [[], [], []])

    def test_whose_page(self):
        there = ("memory", "and there")

        def late(rows):
            rows["ana"] = (2000, *rows["ana"][1:])
        self.broken(there, late, 1, 2)
        self.broken(there, lambda rows: [rows.pop(k) for k in ("ana", "kept1", "kept2")], 0, 2)
        # Nobody knows whose voice it was: no page can be asked for, and none is counted as missing.
        self.broken(there, self.body("line2", face=None), 1, 1)
        # Somebody met just now has no page before their first line.
        def new(rows):
            rows.pop("ana")
            for key, last in (("kept1", 1), ("kept2", 2)):
                rows[key][2]["about"] = ""
        self.broken(there, new, 1, 1)

    def test_somebody_who_becomes_known_by_their_line(self):
        def known_after(rows):
            rows["seen"] = (1200, *rows["seen"][1:])
        bars = self.broken(("memory", "and there"), known_after, 1, 1)
        self.assertEqual(list(bars.values())[2:4], [(1, 1), (1, 1)])

    def test_somebody_elses_page_in_the_answer(self):
        other = ("memory", "somebody else")
        self.broken(other, self.body("reply2", text="Your sister lives in Hue now."), 1, 2)
        # Fewer than three of its words in a row: this reader doesn't see it.
        self.broken(other, self.body("reply2", text="Is she still in Hue?"), 2, 2)
        self.broken(other, self.body("reply2", text="His sister lives in Hue now."), 1, 2)

        def said_aloud(rows):   # and heard in the room before: then it knows it from there
            rows["line1"][2]["words"] = "Please find three books on bees. His sister lives in Hue now."
            rows["kept1"][2]["last"][0]["heard"] = rows["kept2"][2]["last"][0]["heard"] = rows["line1"][2]["words"]
            rows["reply2"][2]["text"] = "His sister lives in Hue now."
        self.broken(other, said_aloud, 2, 2)

    def test_an_ask_for_a_job(self):
        asked = ("tasks", "whole as asked")
        for change in ({"words": " "}, {"person": BO}, {"person": None}, {"line_us": 5}, {"line_us": None}, {"said": "something else"}):
            self.broken(asked, self.body("ask", **change), 0, 1)
        # In other words, the line stays at home: right as it is.
        reworded = lambda rows: (self.body("ask", words="search the shop")(rows), rows["job"][2]["tasks"][0].update(goal="search the shop"))
        self.broken(asked, reworded, 1, 1)
        both = lambda rows: (self.body("ask", words="search the shop", said="Please find three books on bees.")(rows), rows["job"][2]["tasks"][0].update(goal="search the shop"))
        self.assertEqual(self.broken(asked, both, 1, 1)[next(n for n in T.BARS if "other end" in n)], (1, 1))

    def test_the_job_at_the_other_end(self):
        end = ("tasks", "other end")
        for field, value in (("goal", "find books"), ("cause", "l-9"), ("line_us", 7), ("person", BO), ("then", "silent"), ("tell", True)):
            self.broken(end, lambda rows: rows["job"][2]["tasks"][0].update({field: value}), 0, 1)
        self.broken(end, lambda rows: rows.pop("job"), 0, 1)
        long = "a " * 400

        def cut(rows):
            rows["ask"][2]["words"] = long
            rows["job"][2]["tasks"][0]["goal"] = long.strip()[:299] + "…"
        self.broken(end, cut, 1, 1)

        def refused(rows):
            rows["job"] = (1450, "act/progress", {"id": "a-1", "status": "stopped", "why": "conflict"})
        self.broken(end, refused, 0, 0)

    def test_what_was_just_said(self):
        soon, next_ = ("what", "second"), ("what", "next")

        def later(rows):
            rows["kept1"] = (5000, *rows["kept1"][1:])
        self.assertEqual(self.broken(soon, later, 2, 3)[next(n for n in T.BARS if "next answer" in n)], (2, 2))

        def too_late(rows):
            rows["kept1"] = (9600, *rows["kept1"][1:])
        self.broken(next_, too_late, 1, 2)
        self.broken(soon, lambda rows: rows.pop("noted"), 2, 3)
        # Words of care are kept nowhere on purpose, and what was forgotten since isn't missing.
        self.broken(soon, lambda rows: (self.body("line2", care=True)(rows), rows.pop("kept2")), 2, 2)
        self.broken(soon, lambda rows: (rows.pop("kept2"), rows.update(forgot=(11020, "memory/forgot", {}))), 2, 2)

    def test_a_wish(self):
        soon = ("what", "second")

        def wish(kept):
            def change(rows):
                rows["decision2"][2]["acts"] = [{"actor": "memory", "verb": "from_now_on"}]
                rows["kept2"][2]["asked"] = [{"id": 1, "text": "be brief"}] if kept else []
            return change
        self.broken(soon, wish(True), 3, 4)   # its page came 1,540 ms after it was decided
        def sooner(rows):
            wish(True)(rows)
            rows["asked"] = (9900, topic(ANA), page("Please find three books on bees.", about="- drinks green tea every morning", asked=("be brief",)))
        self.broken(soon, sooner, 4, 4)
        self.broken(soon, wish(False), 3, 4)

    def test_no_word_comes_out_and_a_packed_run_is_read(self):
        rows = whole()
        rows["reply2"][2]["text"] = "His sister lives in Hue now."
        rows["ask"][2]["words"] = "search the shop"
        with tempfile.TemporaryDirectory() as folder:
            with gzip.open(os.path.join(folder, "bus.jsonl.gz"), "wt") as out:
                for at, name, body in rows.values():
                    out.write(json.dumps({"t": name, "at": at, "by": "x", "b": body}) + "\n")
                out.write('{"t": "voice/line", "at": 1, "b": {"te\n')
            printed = io.StringIO()
            with contextlib.redirect_stdout(printed):
                T.main([folder, "--each"])
        for word in ("sister", "Hue", "bees", "shop", "tea", "books", "Okay"):
            self.assertNotIn(word, printed.getvalue())
        self.assertIn("MISS", printed.getvalue())
        self.assertIn("l-2", printed.getvalue())


if __name__ == "__main__":
    unittest.main()
