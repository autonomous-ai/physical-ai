"""python3 -B every_ask_test.py: a made-up day in which each kind of ask has its end once and lacks it once, and no word of anybody's is printed."""
import base64, contextlib, datetime, io, json, os, re, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import every_ask as e

DAY = "2026-12-28"
LATE = ("11:58:00", "act/progress", {"id": "late", "status": "done", "kind": "light"})


def at(hhmmss):
    return int(datetime.datetime.fromisoformat(f"{DAY}T{hhmmss}+07:00").timestamp() * 1000)


def printed(*rows, args=(), until="12:00:00", twice=False):
    rows = [*rows, (until, "act/request", {"id": "last", "action": {"kind": "note", "what": "SECRET"}})]
    with tempfile.TemporaryDirectory() as folder:
        names = [os.path.join(folder, f"{n}.jsonl") for n in range(2 if twice else 1)]
        for name in names:
            with open(name, "w") as file:
                for when, topic, body in sorted(rows, key=lambda row: row[0]):
                    file.write(json.dumps({"t": topic, "at": at(when), "b": body}) + "\n")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            e.main([*names, *args])
        return out.getvalue()


def ask(when, name, kind="body", what="nod", source="thought", **more):
    return when, "act/request", {"id": name, "from": source, "action": {"kind": kind, "what": what}, **more}


def told(when, name, status, kind="move", **more):
    return when, "act/progress", {"id": name, "status": status, "kind": kind, "what": "SECRET talk" if kind == "speech" else "nod", **more}


class EveryAsk(unittest.TestCase):
    def row(self, text, what, share, asked, without, apart):
        found = re.search(r"^\| " + re.escape(what) + r"[^|]*\| ([^|]*) \| [^|]* \| (\d+) \| \**(\d+)\** \| (\d+) \|", text, re.M)
        self.assertIsNotNone(found, text)
        self.assertEqual(found.groups(), (share, str(asked), str(without), str(apart)), text)
        self.assertNotIn("SECRET", text)

    def test_an_act_that_began_and_never_ended(self):
        text = printed(ask("10:00:00", "a-1"), told("10:00:01", "a-1", "started"), told("10:00:03", "a-1", "done"),
                       ask("10:01:00", "a-2", "light", "blue", "skill"), told("10:01:01", "a-2", "started", "light"),
                       # Asked again under its own id: one ask.
                       ask("10:01:10", "a-2", "light", "blue", "skill"))
        self.row(text, "an act that began", "50.0", 2, 1, 0)
        self.assertIn("whose: skill: light 1", text)
        self.assertIn("10:01:00  skill: light · light blue · a-2 · last: started at 10:01:01", text)

    def test_one_that_waits_and_one_that_nobody_heard_of(self):
        text = printed(ask("10:00:00", "a-1", "talk", "SECRET"), told("10:00:01", "a-1", "waits", "speech"), ask("10:02:00", "a-2", "timer", "SECRET", "talk"),
                       ask("10:03:00", "a-3"), told("10:03:00", "a-3", "stopped", why="held"))
        self.row(text, "an act that waited", "0.0", 1, 1, 0)
        self.row(text, "an act with no start told", "50.0", 2, 1, 0)
        self.assertIn("talk: timer · timer · a-2 · last: nothing told of it", text)

    def test_a_skill_that_waits_for_its_owner_has_an_hour(self):
        waits = ask("10:00:00", "a-1", "skill", "tomorrows-plan")
        beside = told("10:00:01", "x", "done")
        # The record ends before the hour is over: nobody can say. Behind it, it's a fault, as any other skill's is at once.
        self.row(printed(waits, beside, until="10:50:00"), "an act with no start told", "–", 1, 0, 1)
        text = printed(waits, beside, until="12:00:00")
        self.row(text, "an act with no start told", "0.0", 1, 1, 0)
        self.assertIn("tomorrows-plan · a-1", text)
        self.row(printed(ask("10:00:00", "a-2", "skill", "posture"), beside, until="10:50:00"), "an act with no start told", "0.0", 1, 1, 0)
        self.row(printed(waits, told("10:40:00", "a-1", "stopped", "run", why="not_owner"), until="12:00:00"), "an act with no start told", "100.0", 1, 0, 0)

    def test_what_has_no_end_by_contract(self):
        text = printed(*(ask("10:00:00", f"a-{kind}", kind, "SECRET") for kind in ("note", "feel", "withdraw", "stop")), ask("10:00:00", "f-1", "light", "warm", "expression", cause="feeling"))
        self.row(text, "an act with no start told", "–", 0, 0, 0)
        self.assertIn("a feeling's light 1", text)

    def test_the_records_end_and_a_switch_are_no_fault(self):
        rows = (ask("10:29:30", "a-1"), told("10:29:31", "a-1", "started"), ask("11:59:30", "a-2"), told("11:59:31", "a-2", "started"), ask("11:00:00", "a-3"), told("11:00:01", "a-3", "started"))
        self.row(printed(*rows), "an act that began", "0.0", 3, 2, 1)
        self.row(printed(*rows, args=("--switched", "10:30-10:32")), "an act that began", "0.0", 3, 1, 2)
        self.row(printed(*rows, args=("--from", "10:50", "--to", "11:30")), "an act that began", "–", 1, 0, 1)

    def test_one_asked_for_so_long_isnt_over_before(self):
        light = lambda when, name, ms: (when, "act/request", {"id": name, "from": "skill", "action": {"kind": "light", "what": "blue", "args": {"lasts_ms": ms}}})
        text = printed(light("10:00:00", "a-1", 3 * 3_600_000), told("10:00:01", "a-1", "started", "light"), light("10:00:00", "a-2", 3_600_000), told("10:00:01", "a-2", "started", "light"))
        self.row(text, "an act that began", "0.0", 2, 1, 1)
        self.assertIn("light blue · a-2", text)

    def test_a_speaker_that_tells_no_end_at_all_has_no_row(self):
        text = printed(("10:00:00", "speaker/played", {"of": "s-1"}))
        self.assertIn("The speaker: 1 asks, and no end of any is told", text)
        self.assertNotIn("| a talk at the speaker", text)

    def test_a_talk_let_go_before_its_first_sample_is_no_ask_of_the_speakers(self):
        text = printed(("10:00:00", "voice/saying", {"of": "let-go"}), ("10:59:00", "speaker/played", {"of": "s-1"}), ("11:00:00", "speaker/played", {"of": "s-2", "ended": "whole"}), ("11:10:00", "speaker/played", {"of": "s-3", "ended": "whole"}), ("11:30:00", "speaker/played", {"of": "s-4", "ended": "whole"}))
        self.row(text, "a talk at the speaker", "75.0", 4, 1, 0)

    def test_whether_the_lamp_or_the_recording_lost_an_end(self):
        now = lambda when, name: (when, "body/now", {"ask": name})
        text = printed(ask("10:00:00", "a-1"), told("10:00:01", "a-1", "started"), now("10:00:01", "a-1"), now("10:00:04", None),
                       ask("10:01:00", "a-2"), told("10:01:01", "a-2", "started"), now("10:01:01", "a-2"),
                       ask("10:02:00", "a-3"), told("10:02:03", "a-3", "done", took_ms=3000), told("10:03:00", "body-1", "done", took_ms=900, **{"from": "reflex"}), LATE)
        self.assertIn("Moves begun with no end: 2 of 2, of these the body was on to something else in 1. Moves done with no start: 1 of 1.", text)
        self.assertIn("a-1 · last: started at 10:00:01, the body was on to something else at 10:00:04", text)
        self.assertIn("Can't be told: this record has left the numbers out", text)

    def test_the_numbers_of_an_original_recording(self):
        def line(n, name, status, when):
            head = {"topic": "act/progress", "source": "body", "boot": "b", "seq": n, "at_unix_ms": at(when)}
            return json.dumps({"header": head, "payload_b64": base64.b64encode(json.dumps({"id": name, "status": status, "kind": "move", "what": "nod"}).encode()).decode()})
        with tempfile.TemporaryDirectory() as folder:
            name = os.path.join(folder, "bus.jsonl")
            with open(name, "w") as file:
                file.write("\n".join([line(1, "a-1", "started", "10:00:00"), line(3, "a-2", "started", "10:00:05"), line(4, "a-2", "done", "10:05:00")]))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                e.main([name])
        self.assertIn("- `act/progress`: 1 of 4", out.getvalue())
        self.row(out.getvalue(), "what a part began by itself", "50.0", 2, 1, 0)

    def test_a_folder_with_one_file_a_topic_is_one_recording(self):
        seqs = {}

        def line(topic, body, when):
            seqs[topic] = seqs.get(topic, 0) + 1
            head = {"topic": topic, "source": "act", "boot": "b", "seq": seqs[topic], "at_unix_ms": at(when)}
            return json.dumps({"header": head, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})

        files = {
            "act_request": [line("act/request", ask("", name)[2], when) for name, when in (("a-1", "10:00:00"), ("a-2", "10:01:00"))],
            # Its last word comes ten minutes before the others': the record goes on, so what lacks its end is a fault.
            "act_progress": [line("act/progress", told("", "a-1", "done")[2], "10:00:02")],
            "hearing_turn": [line("hearing/turn", {"line": "l-1", "state": state}, when) for state, when in (("speaking", "10:09:00"), ("ended", "10:12:00"))],
            "memory_recall_done": [line("memory/recall/done", {"id": "r-1", "ok": True}, "10:02:00")],
            "body_joint_states": [line("body/joint_states", {"SECRET": 1}, "09:00:00")],
        }
        with tempfile.TemporaryDirectory() as folder:
            for name, lines in files.items():
                with open(os.path.join(folder, name + ".jsonl"), "w") as file:
                    file.write("\n".join([json.dumps({"topic": name.replace("_", "/"), "type": "SECRET"}), *lines]))
            self.assertEqual([os.path.basename(path) for path in e.files_of(folder)], ["act_progress.jsonl", "act_request.jsonl", "hearing_turn.jsonl", "memory_recall_done.jsonl"])
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                e.main([folder])
        text = out.getvalue()
        self.assertIn("recorded: 10:00:00 to 10:12:00\n", text)
        self.assertIn("act/request 2, act/progress 1, hearing/turn 2", text)
        self.row(text, "an act with no start told", "50.0", 2, 1, 0)

    def test_an_end_that_fell_between_two_pieces_and_one_that_never_came(self):
        seqs, pieces, start = {}, ([], []), at("10:00:00")

        def send(second, topic, source, body):
            """Numbered as it is sent, whether or not anybody records it: from 600 to 602 nobody does."""
            seqs[topic, source] = seqs.get((topic, source), 0) + 1
            if not 600 <= second < 602:
                head = {"topic": topic, "source": source, "boot": "b", "seq": seqs[topic, source], "at_unix_ms": start + int(second * 1000)}
                pieces[second >= 602].append(json.dumps({"header": head, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}))

        def moves(name, begins, ends):
            return [(begins, "act/progress", "body", {"id": name, "status": "started", "kind": "move", "what": "nod"})] + (
                [(ends, "act/progress", "body", {"id": name, "status": "done", "kind": "move", "what": "nod", "took_ms": 900})] if ends else [])

        rows = moves("a-lost", 598, 601) + moves("a-never", 900, None)
        rows += [row for n in range(0, 1800, 3) if n not in (600, 900) for row in moves(f"b-{n}", n + 0.5, n + 1.5 if n != 600 else None)]
        rows += [(n + 0.2, topic, topic, {}) for n in range(1800) for topic in ("schedule/due", "body/now", "voice/saying")]
        for row in sorted(rows, key=lambda row: row[0]):
            send(*row)
        with tempfile.TemporaryDirectory() as folder:
            names = [os.path.join(folder, f"{n}.jsonl") for n in (1, 2)]
            for name, lines in zip(names, pieces):
                with open(name, "w") as file:
                    file.write("\n".join(lines))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                e.main(names)
        text = out.getvalue()
        self.assertIn("| `act/progress` | 2 | 1 | 0 | 0 |", text)
        self.assertIn("- `act/progress`: 1 of", text)
        self.assertIn("In no hole, so the lamp's own: `act/progress` 10:15:00", text)
        self.assertIn("Moments at which three topics or more lost something: 1, with 7 of the 7 lost messages.", text)
        self.assertIn("Pieces of the recording: 2, with a break between two of them: 1", text)
        self.assertIn("Of those moments at such a break: 1 of 1.", text)

    def test_two_days_and_a_night_between(self):
        day = lambda date, hhmmss: int(datetime.datetime.fromisoformat(f"2026-12-{date}T{hhmmss}+07:00").timestamp() * 1000)
        rows = [(day(28, "23:50:00"), "act/request", {"id": "a-1", "from": "thought", "action": {"kind": "body", "what": "nod"}}),
                (day(28, "23:50:01"), "act/progress", {"id": "a-1", "status": "started", "kind": "move", "what": "nod"}),
                (day(29, "09:00:00"), "act/request", {"id": "a-2", "from": "thought", "action": {"kind": "body", "what": "nod"}}),
                (day(29, "09:00:01"), "act/progress", {"id": "a-2", "status": "started", "kind": "move", "what": "nod"}),
                (day(29, "12:00:00"), "schedule/due", {})]
        with tempfile.TemporaryDirectory() as folder:
            name = os.path.join(folder, "bus.jsonl")
            with open(name, "w") as file:
                file.write("\n".join(json.dumps({"t": topic, "at": at_ms, "b": body}) for at_ms, topic, body in rows))

            def out(*args):
                said = io.StringIO()
                with contextlib.redirect_stdout(said):
                    e.main([name, *args])
                return said.getvalue()

            self.row(out(), "an act that began", "0.0", 2, 2, 0)
            self.assertIn("  29T09:00:00  thought: body", out())
            self.row(out("--switched", "29T09:00-29T09:02"), "an act that began", "0.0", 2, 1, 1)
            self.row(out("--from", "29T08:55", "--to", "29T13:00"), "an act that began", "0.0", 1, 1, 0)
            self.row(out("--to", "23:59"), "an act that began", "–", 1, 0, 1)

    def test_an_end_that_says_it_failed_is_counted_by_its_reason(self):
        text = printed(ask("10:00:00", "a-1", source="talk"), told("10:00:01", "a-1", "failed", why="not_ready"), ask("10:01:00", "a-2"), told("10:01:01", "a-2", "done"),
                       ask("10:02:00", "a-3", "talk", "SECRET"), told("10:02:01", "a-3", "failed", "speech", why="SECRET words"), ask("10:03:00", "a-4"), told("10:03:01", "a-4", "stopped", why="outranked"))
        self.assertIn("**2 of 4 failed**", text)
        self.assertIn("**0 stopped with nobody there to do it**", text)
        self.assertIn("| talk: body | 0 | 0 | 0 | 1 |", text)
        self.assertIn("| thought: body | 1 | 1 | 0 | 0 |", text)
        self.assertIn("| body: `not_ready` | 1 | body nod 1 | 10:00:01, 10:00:01 | 1, 10:00:00 |", text)
        self.assertIn("| body: `outranked` | 1 |", text)
        self.assertIn("| talk: `(words)` | 1 | talk 1 |", text)
        self.assertNotIn("SECRET", text)

    def test_a_stop_with_nobody_there_isnt_one_where_something_had_the_turn(self):
        text = printed(*(row for n in range(3) for row in (ask(f"12:46:1{n}", f"a-{n}", "talk", "SECRET"), told(f"12:46:2{n}", f"a-{n}", "stopped", "speech", why="no_answer"))),
                       ask("10:00:00", "b-1", "talk", "SECRET"), told("10:00:01", "b-1", "stopped", "speech", why="user_interrupted"), until="13:00:00")
        self.assertIn("**0 of 4 failed**", text)
        self.assertIn("**3 stopped with nobody there to do it**", text)
        self.assertIn("| thought: talk | 0 | 1 | 3 | 0 |", text)
        self.assertIn("| talk: `no_answer` | 3 | talk 3 | 12:46:20, 12:46:22 | 3, 12:46:00 |", text)
        self.assertNotIn("SECRET", text)

    def test_a_wish_that_found_no_words_isnt_one_where_something_had_the_turn(self):
        whys = ("no_verdict", "model_failed", "model_empty", "usage_limit", "late", "voice", "others_are_talking")
        text = printed(*(row for n, why in enumerate(whys) for row in (ask(f"10:00:1{n}", f"a-{n}", "talk", "SECRET"), told(f"10:00:2{n}", f"a-{n}", "stopped", "speech", why=why))), until="10:10:00")
        self.assertIn("**6 stopped with nobody there to do it**", text)
        self.assertIn("| thought: talk | 0 | 1 | 6 | 0 |", text)

    def test_two_recordings_of_the_same_are_one(self):
        self.row(printed(ask("10:00:00", "a-1"), told("10:00:01", "a-1", "started"), told("10:00:02", "a-1", "done"), twice=True), "an act that began", "100.0", 1, 0, 0)

    def test_two_ends_that_differ(self):
        text = printed(ask("10:00:00", "a-1"), told("10:00:01", "a-1", "done"), told("10:00:05", "a-1", "stopped", why="SECRET words"), ask("10:00:00", "a-2"), told("10:00:01", "a-2", "done"), told("10:00:05", "a-2", "done"))
        self.assertIn("Two ends that differ: **1**", text)
        self.assertIn("a-1 · done then stopped (words), 4.0 s apart", text)

    def test_the_lines(self):
        turn = lambda when, line, state: (when, "hearing/turn", {"line": line, "state": state})
        verdict = lambda when, line, open_, kind=None: (when, "call/verdict", {"line": line, "settled": True, "called": {"open": open_}, "kind": kind})
        text = printed(turn("10:00:00", "l-1", "speaking"), turn("10:00:02", "l-1", "ended"), verdict("10:00:03", "l-1", True),
                       ("10:00:04", "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", "said": True}), ("10:00:09", "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", "said": True, "over": "whole"}),
                       turn("10:01:00", "l-2", "speaking"),
                       turn("10:02:00", "l-3", "speaking"), turn("10:02:01", "l-3", "ended"),
                       turn("10:03:00", "l-4", "speaking"), turn("10:03:01", "l-4", "ended"), verdict("10:03:02", "l-4", True),
                       turn("10:04:00", "l-5", "speaking"), turn("10:04:01", "l-5", "ended"), verdict("10:04:02", "l-5", True, "stop"),
                       turn("10:05:00", "l-6", "speaking"), turn("10:05:01", "l-6", "ended"), verdict("10:05:02", "l-6", True),
                       ("10:05:04", "mind/decision", {"id": "d-6", "cause": "line", "cause_id": "l-6", "said": True}))
        self.row(text, "a line that began", "83.3", 6, 1, 0)
        self.row(text, "a line that is over", "80.0", 5, 1, 0)
        self.row(text, "a line that calls", "66.7", 3, 1, 0)
        self.row(text, "an answer that was said", "50.0", 2, 1, 0)

    def test_the_last_verdict_told_again_as_a_recording_begins_is_no_line_of_it(self):
        verdict = lambda when, line: (when, "call/verdict", {"line": line, "settled": True, "called": {"open": True}})
        # The second was typed: it has no sound, so nothing on `hearing/turn`, and it still wants its decision.
        text = printed(verdict("10:00:00", "before"), verdict("10:05:00", "typed-1"), ("10:00:00", "mind/decision", {"id": "d-1", "cause": "thought"}))
        self.row(text, "a line that calls", "0.0", 2, 1, 1)
        self.assertNotIn("line before", text)
        self.assertIn("line typed-1", text)
        # A line that was heard here is counted, though its verdict is the first of the record.
        heard = [("10:00:00", "hearing/turn", {"line": "l-1", "state": state}) for state in ("speaking", "ended")]
        self.row(printed(*heard, verdict("10:00:01", "l-1"), ("10:00:00", "mind/decision", {"id": "d-1", "cause": "thought"})), "a line that calls", "0.0", 1, 1, 0)

    def test_an_answer_that_nobody_heard_has_its_end(self):
        said = lambda when, name, **more: (when, "mind/decision", {"id": name, "cause": "line", "cause_id": "l", **more})
        text = printed(said("10:00:00", "d-1", said=True), said("10:00:20", "d-1", said=False, quiet="unsaid"), said("10:01:00", "d-2", said=True), said("10:02:00", "d-3", said=False, quiet="acted"))
        self.row(text, "an answer that was said", "50.0", 2, 1, 0)
        self.assertIn("then that nobody heard them: 1, 10:00:20", text)

    def test_the_speaker_a_service_and_what_is_owed(self):
        job = lambda when, untold: (when, "tasks/progress", {"tasks": [{"id": 7, "goal": "SECRET", **({"untold": untold} if untold else {})}]})
        due = lambda when, some: (when, "schedule/due", {"oldest": {"id": 3, "delivery": 1, "words": {"text": "SECRET"}} if some else None})
        done = lambda when, status, took: (when, "memory/recall/done", {"service": "memory/recall", "unit": "pai-mind.service", "status": status, "elapsed_us": took})
        text = printed(("10:00:00", "speaker/played", {"of": "s-1"}), ("10:00:03", "speaker/played", {"of": "s-1", "ended": "whole"}), ("10:01:00", "speaker/played", {"of": "s-2"}),
                       job("10:00:00", 4), job("10:10:00", 4), job("10:11:00", None), due("11:00:00", True), due("11:02:00", False),
                       done("10:00:00", "ok", 20_000), done("10:00:01", "dropped", 2_500_000))
        self.row(text, "a talk at the speaker", "50.0", 2, 1, 0)
        self.assertIn("| `memory/recall` | pai-mind | 2 | 1 | 0 | 0 | 1 | 2.50 s, 10:00:01 | 10:00:01, 10:00:01 |", text)
        self.assertIn("\n1:\n  10:00:00  job 7, word 4: 10 minutes, until then", text)

    def test_it_says_which_topics_are_missing(self):
        self.assertIn("**Not in this record, so its row says nothing:** act/progress, hearing/turn", printed())


if __name__ == "__main__":
    unittest.main()
