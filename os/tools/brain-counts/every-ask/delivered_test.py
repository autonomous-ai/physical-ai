"""python3 delivered_test.py"""
import base64, contextlib, gzip, io, json, os, re, tempfile, unittest

import delivered
import every_ask

T0 = 1798513200.0  # 29 December 2026, 10:00 in the lamp's zone.
CLOCK = 5_000_000_000  # The lamp's own clock then, in microseconds.


def said(topic, source, seq, after_s, body, boot="b1"):
    # Each program has a boot of its own, as on a lamp.
    boot = f"{source}-{boot}"
    header = {"topic": topic, "source": source, "boot": boot, "seq": seq, "at_us": CLOCK + int(after_s * 1e6), "at_unix_ms": int((T0 + after_s) * 1000)}
    return {"header": header, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}


def ask(seq, after_s, ident, kind="act"):
    return said("act/request", "thought", seq, after_s, {"id": ident, "action": {"kind": kind, "what": "SECRET"}})


def turn(seq, after_s, ident):
    return said("act/turns", "act", seq, after_s, {"id": ident, "turn": "given"})


def world(seq, after_s, boot="b1"):
    return said("world/state", "lamp_world", seq, after_s, {"happened": "SECRET"}, boot)


def printed(rows, *args, drops=None):
    with tempfile.TemporaryDirectory() as folder:
        for topic in {row["header"]["topic"] for row in rows}:
            with open(os.path.join(folder, topic.replace("/", "_") + ".jsonl"), "w") as file:
                print(json.dumps({"topic": topic, "declaration": {}}), file=file)
                for row in rows:
                    if row["header"]["topic"] == topic:
                        print(json.dumps(row, separators=(",", ":")), file=file)
        extra = []
        if drops is not None:
            # Beside the folder: it is no recording.
            with open(folder + ".drops", "w") as file:
                file.write(drops)
            extra = ["--drops", folder + ".drops"]
        out, before = io.StringIO(), every_ask.wanted
        every_ask.wanted = lambda topic: topic in delivered.TOPICS + delivered.ANSWERS
        try:
            with contextlib.redirect_stdout(out):
                delivered.main([folder, *args, *extra])
        finally:
            every_ask.wanted = before
            if extra:
                os.remove(extra[1])
    return out.getvalue()


class Delivered(unittest.TestCase):
    def test_what_is_whole(self):
        text = printed([ask(1, 1, "a"), ask(2, 2, "b"), turn(1, 1.01, "a"), turn(2, 2.05, "b"), world(7, 0), world(8, 1), world(9, 2), world(10, 10)])
        self.assertIn("| `act/request` | thought, 1 starts | 2 | 2 | 0 | 0 | - |", text)
        self.assertIn("| `world/state` | lamp_world, 1 starts | 4 | 4 | 0 | 0 | 8.0 s, 10:00:02 |", text)
        self.assertIn("| act | 2 | 2 | 0 | 0 | 0 | 100.0 | 50, 50, 50 |", text)
        self.assertIn("Taken in another order than the same program asked: 0 of 2", text)
        self.assertNotIn("SECRET", text)

    def test_one_missing_and_one_out_of_order(self):
        text = printed([world(1, 0), world(2, 1), world(4, 2), world(3, 3), world(7, 4)])
        self.assertIn("| 7 | 5 | 2 | 1 |", text)
        # A writer begun anew numbers from its own start.
        self.assertIn("2 starts | 4 | 4 | 0 | 0 |", printed([world(8, 0), world(9, 1), world(1, 2, "b2"), world(2, 3, "b2")]))

    def test_an_ask_nobody_took_one_taken_late_and_two_the_other_way_round(self):
        rows = [ask(1, 1, "a"), ask(2, 2, "b"), ask(3, 3, "c"), ask(4, 3.1, "d"), ask(5, 4, "e", "feel"), ask(6, 19.5, "f"), world(1, 20),
                turn(1, 1.5, "a"), turn(2, 3.2, "d"), turn(3, 3.25, "c"), said("act/progress", "light", 1, 5, {"id": "x", "status": "done"})]
        text = printed(rows)
        self.assertIn("| act | 4 | 3 | 0 | 0 | 1 | 33.3 |", text)
        self.assertIn("| feel | 1 | 0 | 0 | 1 | 0 | - |", text)
        self.assertIn("Taken in another order than the same program asked: 1 of 3", text)

    def test_whether_the_lamp_or_the_record_lost_what_became_of_an_ask(self):
        others = [turn(1, 1, "x"), turn(2, 5, "y"), turn(3, 5.1, "z"), turn(5, 9, "v"), turn(6, 9.1, "w"), world(1, 20)]
        # Behind it the numbers run on: nobody told of it. Then one whose number is missing, one from before the first, and one behind the last.
        self.assertIn("| feel | 1 | 0 | 0 | 0 | 1 |", printed([ask(1, 4.9, "a", "feel"), *others]))
        for after_s in (8.9, 0.5, 12):
            text = printed([ask(1, after_s, "a", "feel"), *others])
            self.assertIn("| feel | 1 | 0 | 0 | 1 | 0 |", text, after_s)
            self.assertIn("`act/turns` itself: 5 in the record, 1 missing by its writer's numbers", text)

    def test_a_stop_is_told_by_nobody_and_two_programs_have_no_order(self):
        self.assertIn("| stop | 1 | 0 | 0 | - | none is told, by contract |", printed([ask(1, 1, "s", "stop"), turn(1, 1.5, "x"), world(1, 20)]))
        other = said("act/request", "mind", 1, 2, {"id": "b", "action": {"kind": "act"}})
        self.assertIn("same program asked: 0 of 2", printed([ask(1, 1, "a"), other, turn(1, 2.1, "b"), turn(2, 2.2, "a"), world(1, 20)]))

    def test_the_same_in_two_records_counts_once(self):
        rows = [world(n, n) for n in range(1, 6)]
        with tempfile.TemporaryDirectory() as evening:
            for name in ("one", "two"):
                os.mkdir(os.path.join(evening, name))
                with open(os.path.join(evening, name, "world_state.jsonl"), "w") as file:
                    file.writelines(json.dumps(row, separators=(",", ":")) + "\n" for row in rows)
            out, before = io.StringIO(), every_ask.wanted
            every_ask.wanted = lambda topic: topic in delivered.TOPICS + delivered.ANSWERS
            try:
                with contextlib.redirect_stdout(out):
                    delivered.main([os.path.join(evening, "one"), os.path.join(evening, "two")])
            finally:
                every_ask.wanted = before
        self.assertIn("| `world/state` | lamp_world, 1 starts | 5 | 5 | 0 | 0 |", out.getvalue())

    def test_by_what_went_on(self):
        line = lambda seq, after_s, state: said("hearing/turn", "hear", seq, after_s, {"line": "l", "state": state})
        act = lambda seq, after_s, ident, status, kind, what: said("act/progress", "act", seq, after_s, {"id": ident, "status": status, "kind": kind, "what": what})
        due = lambda seq, after_s, boot="b1": said("schedule/due", "schedule", seq, after_s, {}, boot)
        # 20 s of quiet, 12 of a line, 12 of the lamp's words, 15 of a dance; one missing in the talk and two in the dance.
        rows = [due(n + 1, n + 0.05) for n in range(60) if n not in (25, 50, 51)]
        rows += [line(n, 20 + n / 10, "speaking") for n in range(120)] + [line(121, 32, "ended")]
        rows += [act(1, 32, "s", "started", "speech", "say"), act(2, 44, "s", "done", "speech", "say"), act(3, 45, "d", "started", "move", "act.dance_tango"), act(4, 60, "d", "done", "move", "act.dance_tango")]
        rows += [due(1, 70, "b2"), due(2, 71, "b2"), due(3, 80, "b3")]
        text = printed(rows)
        self.assertIn("| `schedule/due` | 24 of 24, 1 occasions, counts 0 | 23 of 24, 1 occasions, counts 0 | 13 of 15, 1 occasions, counts 0 | 1 of 2, 1 occasions, counts 0 | not in a record | 0 of 0 hours, the longest stretch 0.0 h, counts 0 | 0.00 |", text)
        self.assertIn("| `act/request` | - | - | - | - | - | - | not to be told from this record |", text)
        text = printed(rows, "--thinned", "schedule/due")
        self.assertIn("| `schedule/due` | schedule, 3 starts | thinned by the recorder |", text)
        self.assertIn("| `schedule/due` | - |", text)

    def test_ten_occasions_make_a_kind_and_not_ten_messages(self):
        line = lambda seq, after_s: said("hearing/turn", "hear", seq, after_s, {"line": "l", "state": "speaking"})
        due = lambda seq, after_s: said("schedule/due", "schedule", seq, after_s, {})
        # Twelve talks two minutes apart, three messages in each, one of them missing in the fourth; and as many talks half a minute apart are one.
        for apart, told in ((120, "35 of 36, 12 occasions, 0.9722"), (30, "35 of 36, 1 occasions, counts 0")):
            rows, seq = [], 0
            for talk in range(12):
                rows += [line(talk * 10 + n, talk * apart + n / 10) for n in range(10)]
                for n in range(3):
                    seq += 1
                    if seq != 11:
                        rows.append(due(seq, talk * apart + 0.2 + n / 10))
            self.assertIn(f"| `schedule/due` | 0 of 0, 0 occasions, counts 0 | {told} |", printed(rows))
        # In the quiet a stretch of ten minutes: 100 of them, and 90.
        self.assertIn("| `schedule/due` | 101 of 101, 11 occasions, 1.0000 |", printed([due(n + 1, n * 60) for n in range(101)]))
        self.assertIn("| `schedule/due` | 90 of 90, 9 occasions, counts 0 |", printed([due(n + 1, n * 60) for n in range(90)]))

    def test_an_ask_that_was_late_or_never_told_is_wrong_where_it_was_said(self):
        rows = [ask(n + 1, n, f"a{n}") for n in range(12)] + [turn(n + 1, n + (0.5 if n == 3 else 0.01), f"a{n}" if n != 5 else "other") for n in range(12)] + [world(1, 30)]
        self.assertIn("| `act/request` | 10 of 12, 1 occasions, counts 0 |", printed(rows))

    def test_pai_act_begun_anew(self):
        late = lambda seq, after_s, ident, boot: said("act/turns", "act", seq, after_s, {"id": ident, "turn": "given"}, boot)
        there = lambda begins, ends, boot: [said("act/now", "act", n + 1, begins + n, {}, boot) for n in range(int(ends - begins) + 1)]
        cell = lambda rows: re.search(r"^\| `act/request` (?:\| [^|]* ){4}\| ([^|]*) \|", printed(rows).split("## By what went on")[1], re.M)[1]
        # Down from 3.5 to 8: what was asked meanwhile is told once it is back.
        asks = [ask(n + 1, n, f"a{n}") for n in range(12)]
        signs = there(0.5, 3.5, "b1") + there(8, 13, "b2")
        rows = asks + signs + [late(n + 1, n + 0.01, f"a{n}", "b1") for n in range(4)] + [late(n - 3, 8.01 + n / 100, f"a{n}", "b2") for n in range(4, 12)] + [world(1, 30)]
        self.assertEqual(cell(rows), "1 of 1, 1 occasions, counts 0")
        self.assertIn("began anew 1 times, 1 of them with an ask to take up, 4 asks in all", printed(rows))
        # One of them never is.
        lost = [row for row in rows if not (row["header"]["topic"] == "act/turns" and row["header"]["boot"].endswith("b2") and row["header"]["seq"] == 2)]
        self.assertEqual(cell(lost), "0 of 1, 1 occasions, counts 0")
        # Nothing was asked meanwhile: a beginning, and no case.
        idle = [row for row in rows if not (row["header"]["topic"] == "act/request" and 3 < row["header"]["seq"] - 1 < 8)]
        self.assertEqual(cell(idle), "0 of 0, 0 occasions, counts 0")
        self.assertIn("began anew 1 times, 0 of them", printed(idle))
        # Without its signs nobody can say when it was away.
        self.assertEqual(cell([row for row in rows if row["header"]["topic"] != "act/now"]), "not in a record")

    def test_an_ask_lost_just_as_it_went(self):
        """Results, 31 December 2026 (#13331): by the wall clock's milliseconds one lost right behind its last word passed."""
        for after_us in (-100_000, 1, 500, 999, 1_000, 1_500, 999_999):
            rows = [world(1, 1_700)]
            for n in range(12):
                at, boot = 130 * n, f"b{n}"
                rows += [ask(3 * n + 1, at + 9, f"old{n}"), said("act/turns", "act", 1, at + 9.01, {"id": f"old{n}", "turn": "given"}, boot),
                         said("act/now", "act", 1, at, {}, boot), said("act/now", "act", 2, at + 10, {}, boot),
                         ask(3 * n + 2, at + 10 + after_us / 1e6, f"lost{n}"), ask(3 * n + 3, at + 131, f"new{n}")]
            out = printed(rows)
            self.assertRegex(out, r"\| 0 of 11, 11 occasions, 0\.0000 \|", after_us)

    def test_one_that_hung_before_it_was_begun_anew(self):
        """Reviewer 6, 31 December 2026 (#13331): it said on that it was there and read nothing any more."""
        there = {"b1": [(0, 0), (100e6, 100)], "b2": [(103e6, 103), (200e6, 200)]}
        for sent, right in (([(101e6, 103.2e6)], [1, 1, 1]), ([(101e6, None)], [0, 1, 1]), ([(99.5e6, None), (101e6, 103.2e6)], [0, 1, 1]),
                            ([(99.5e6, None)], [0, 1, 1]), ([(40e6, None)], [0, 1, 1]), ([(40e6, 40.1e6)], [0, 0, 0]), ([(150e6, None)], [0, 0, 0])):
            self.assertEqual(delivered.anew(there, sent)[0], right, sent)

    def test_a_hole_in_the_record_blames_nobody(self):
        turns = {("r", "b1"): [(10, 1), (20, 2), (30, 4)], ("r", "b2"): [(50, 2), (60, 3)]}
        for at, hole in ((15, False), (25, True), (40, True), (55, False), (70, False)):
            self.assertEqual(delivered.in_a_hole(turns, "r", at), hole, at)
        self.assertFalse(delivered.in_a_hole(turns, "another", 25))

    def test_a_hole_never_makes_a_beginning_right(self):
        """Results, 31 December 2026 (#13331): three asks a beginning, the third alone told of, and the numbers before it missing or not."""
        for number, cell in ((1, "0 of 11, 11 occasions, 0.0000"), (2, "0 of 0, 0 occasions, counts 0"), (3, "0 of 0, 0 occasions, counts 0")):
            rows = [world(1, 1_700)]
            for n in range(12):
                at, boot = 130 * n, f"b{n}"
                rows += [said("act/now", "act", 1, at, {}, boot), said("act/now", "act", 2, at + 126, {}, boot)]
                rows += [ask(3 * n + k + 1, at + after, f"{n}-{k}") for k, after in enumerate((126.5, 127, 128))]
                rows += [said("act/turns", "act", number, at + 130.02, {"id": f"{n}-2", "turn": "given"}, f"b{n + 1}")]
            out = printed(rows)
            self.assertIn(f"| {cell} |", out, number)
            self.assertIn(f"of {0 if number == 1 else 11} more nothing can be said", out, number)

    def test_one_the_bus_refused_shows_by_its_writers_own_count_alone(self):
        due = lambda seq, own, after_s: said("schedule/due", "schedule", seq, after_s, {"stamp": {"sequence": own}})
        text = printed([due(1, 1, 0), due(2, 2, 1), due(3, 4, 3), due(4, 5, 4)])
        self.assertIn("| `schedule/due` | schedule, 1 starts | 4 | 4 | 0 | 0 |", text)
        self.assertIn("`schedule/due` by its writer's own count in the message: 4 have one, 1 missing\n- 1 between 10:00:01 and 10:00:03\n", text)
        # One the recorder missed shows by both.
        text = printed([due(1, 1, 0), due(3, 3, 2)])
        self.assertIn("| 3 | 2 | 1 | 0 |", text)
        self.assertIn("2 have one, 1 missing", text)

    def test_one_long_talk_is_one_occasion_however_seldom_a_topic_says_something(self):
        # Half an hour of talk without a pause; a message every two minutes in it, and one every second.
        talk = [said("hearing/turn", "hear", n + 1, n / 5, {"line": "l", "state": "speaking"}) for n in range(9000)]
        for every_s in (120, 1):
            count = 1800 // every_s
            rows = talk + [said("schedule/due", "schedule", n + 1, n * every_s + 0.05, {}) for n in range(count)]
            self.assertIn(f"| {count} of {count}, 1 occasions, counts 0 |", printed(rows))

    def test_ten_full_hours_in_one_run_make_the_kind(self):
        every_s, hour = 10, 360
        rows = lambda count, without=(), starts=(0,): [
            due for part, since in enumerate(starts) for due in (
                said("schedule/due", "schedule", n - since + 1, n * every_s, {}, f"b{part}")
                for n in range(since, (*starts, count)[part + 1]) if n not in without)]
        for made, told in ((rows(10 * hour + 1), "10 of 10 hours, the longest stretch 10.0 h, 1.0000"),
                           (rows(10 * hour + 1, (5 * hour + 9,)), "9 of 10 hours, the longest stretch 10.0 h, 0.9000"),
                           # Missing over the full hour: both are broken.
                           (rows(10 * hour + 1, range(5 * hour - 2, 5 * hour + 2)), "8 of 10 hours, the longest stretch 10.0 h, 0.8000"),
                           (rows(9 * hour + 1), "9 of 9 hours, the longest stretch 9.0 h, counts 0"),
                           (rows(7 * hour + 1), "0 of 0 hours, the longest stretch 7.0 h, counts 0"),
                           # Begun anew in the fifth hour: a run of four and one of five, and neither is eight.
                           (rows(10 * hour + 1, (), (0, 4 * hour + 9)), "0 of 0 hours, the longest stretch 10.0 h, counts 0")):
            self.assertIn(f"| {told} |", printed(made))

    def test_one_switch_is_one_occasion_however_many_programs_begin_anew(self):
        asked = lambda source, seq, after_s, boot: said("act/request", source, seq, after_s, {"id": f"{source}{boot}{seq}", "action": {"kind": "act"}}, boot)
        # Five writers begin anew at each switch, a second apart; ten switches two minutes apart, and nine.
        for switches, told in ((9, "45 of 45, 9 occasions, counts 0"), (10, "50 of 50, 10 occasions, 1.0000")):
            rows = [asked(f"w{w}", 1, 120 * n + w, f"b{n}") for n in range(switches + 1) for w in range(5)]
            self.assertIn(f"| {told} |", printed(rows))

    def test_both_ways_the_bus_writes_a_record(self):
        rows = [ask(1, 1, "a"), turn(1, 1.01, "a"), world(7, 0), world(8, 1), world(9, 9)]
        plain, numbered = printed(rows), printed([{"n": n, "recv_us": 37_226_555 + n, **row} for n, row in enumerate(rows)])
        self.assertIn("| `world/state` | lamp_world, 1 starts | 3 | 3 | 0 | 0 |", numbered)
        self.assertEqual(plain, numbered)

    def test_touches(self):
        touch = lambda seq, after_s, on=True: said("controls/touch", "controls", seq, after_s, {"enabled": on, "gesture": "tap"})
        felt = lambda seq, after_s, kind="touch": said("world/events", "lamp_world", seq, after_s, {"kind": kind})
        text = printed([touch(1, 1), touch(2, 5), touch(3, 7, False), felt(1, 1.02), felt(2, 2, "near"), felt(3, 9)])
        self.assertIn("2 with touch switched on (tap 2), 1 told on `world/events`, within 0.2 s 100.0 of 100, the longest 20 ms; a `touch` with nothing before it: 1", text)

    def test_a_switch_and_the_bus_own_count(self):
        rows = [world(1, 0), world(2, 1), world(3, 70), world(60, 130, "b2"), world(61, 130.5, "b2")]
        self.assertIn("69.0 s, 10:00:01", printed(rows))
        text = printed(rows, "--without", "10:01-10:01", drops="world/state mind.420.0 dropped=3\nlight/show x.1.0 dropped=9\n")
        self.assertIn("| 5 | 5 | 0 | 0 | 1.0 s, 10:00:00 |", text)
        self.assertIn("| `world/state` | mind | 3 |", text)
        self.assertNotIn("light/show", text)

    def test_two_lists_of_one_evening(self):
        with tempfile.TemporaryDirectory() as evening:
            for name, rows in (("one", [world(1, 0), world(2, 1), ask(1, 0.5, "a"), turn(1, 0.6, "a"), ask(2, 1, "b")]), ("two", [world(90, 60), world(91, 61), ask(9, 60, "c"), turn(9, 60.1, "c")])):
                os.mkdir(os.path.join(evening, name))
                for topic in {row["header"]["topic"] for row in rows}:
                    with open(os.path.join(evening, name, topic.replace("/", "_") + ".jsonl"), "w") as file:
                        file.writelines(json.dumps(row, separators=(",", ":")) + "\n" for row in rows if row["header"]["topic"] == topic)
            out, before = io.StringIO(), every_ask.wanted
            every_ask.wanted = lambda topic: topic in delivered.TOPICS + delivered.ANSWERS
            try:
                with contextlib.redirect_stdout(out):
                    delivered.main([os.path.join(evening, "one"), os.path.join(evening, "two")])
            finally:
                every_ask.wanted = before
        self.assertIn("| `world/state` | lamp_world, 1 starts | 4 | 4 | 0 | 0 | 1.0 s", out.getvalue())

    def test_a_record_that_is_still_being_packed(self):
        with tempfile.TemporaryDirectory() as folder:
            rows = "".join(json.dumps(world(n + 1, n), separators=(",", ":")) + "\n" for n in range(5000))
            path = os.path.join(folder, "world_state.jsonl.gz")
            with open(path, "wb") as file:
                file.write(gzip.compress(rows.encode())[:-20_000])
            out = io.StringIO()
            before, every_ask.wanted = every_ask.wanted, lambda topic: topic in delivered.TOPICS
            try:
                with contextlib.redirect_stdout(out):
                    delivered.main([folder])
            finally:
                every_ask.wanted = before
        self.assertIn("world_state.jsonl.gz ends in the middle of its packing", out.getvalue())
        self.assertRegex(out.getvalue(), r"\| `world/state` \| lamp_world, 1 starts \| (\d+) \| \1 \| 0 \| 0 \|")

    def test_a_record_without_numbers_says_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                print(json.dumps({"t": "world/state", "at": int(T0 * 1000), "b": {}}), file=file)
            with self.assertRaises(SystemExit) as end:
                delivered.main([folder])
            self.assertIn("no number can be told", str(end.exception))

    def test_two_lamps_are_refused(self):
        lamp = lambda boot: [world(n + 1, n, boot) for n in range(200)] + [said("act/request", "thought", n + 1, n * 20, {"id": f"{boot}-{n}", "action": {"kind": "act", "what": "x"}}, boot)
                                                                         for n in range(10)]
        with self.assertRaises(SystemExit) as refused:
            printed(lamp("b1") + lamp("b2"))
        self.assertIn("two lamps in one count: lamp_world, thought", str(refused.exception))
        self.assertIn("| `world/state` | lamp_world, 1 starts | 200 |", printed(lamp("b1")))


if __name__ == "__main__":
    unittest.main()
