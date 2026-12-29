"""python3 -B -I test_by_kind.py"""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


K, D = load("kinds", "by_kind.py"), load("day", "test_voice_among_people.py")


class ByKind(unittest.TestCase):
    def one(self, build, late=100, seconds=3):
        """One answer from 10 s on, after a line that asked for it; `build` adds what happens."""
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        more = build(day) or {}
        day.lamp("a", 10, 10 + seconds, "some words", line="ask", **more)
        day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=late, status="started")
        (found,) = K.cases([(row["at"], row["t"], row["b"]) for row in day.rows])
        return found["kind"], found["wrong"]

    @staticmethod
    def midnight(day, at):
        # Translate only the wall clock. All sample times stay on the lamp clock.
        midnight_ms = 17 * 3600 * 1000  # midnight in V.ZONE
        return [(midnight_ms + r["at"] - D.WALL - at * 1000, r["t"], r["b"]) for r in day.rows]

    def test_window_keeps_the_whole_story_that_crossed_midnight(self):
        day = D.Day()
        day.lamp("a", 10, 26, "some words", line="ask")
        day.tell(10, "act/progress", id="d-a-s1", kind="speech", cause="d-a",
                 at_us=10 * D.S, took_ms=1050, status="started")
        for boundary in (19, 10):
            told = self.midnight(day, boundary)
            before, _ = K.window(told, "21:00", "24:00")
            after, _ = K.window(told, "00:00", "01:00")
            self.assertEqual((len(before), len(after)), (1, 0) if boundary == 19 else (0, 1))
            (answer,) = before + after
            self.assertEqual((answer["kind"], answer["wrong"]), ("a long story", ["late"]))

    def test_missing_parts_and_unheard_answers_stay_with_their_own_case(self):
        day = D.Day()
        day.lamp("a", 10, 12, "some words", line="ask")
        day.tell(12, "mind/decision", id="d-b", cause="line", cause_id="other")
        for name in ("d-a", "d-b"):
            day.tell(14, "act/progress", id=name+"-s2", cause=name, kind="speech",
                     status="failed", why="unavailable", at_us=14 * D.S)
        told = self.midnight(day, 11)
        (answer,), partial = K.window(told, "21:00", "24:00")
        self.assertIn("a part of it was never heard", answer["wrong"])
        none, silent = K.window(told, "00:00", "01:00")
        self.assertEqual(none, [])
        self.assertEqual([some for _, some in partial + silent], [True, False])
        self.assertEqual((len(partial), len(silent)), (1, 1))

    def test_each_kind_and_what_is_wrong_with_it(self):
        nothing = lambda day: None
        self.assertEqual(self.one(nothing), ("a short answer", []))
        self.assertEqual(self.one(nothing, late=1_400), ("a short answer", ["late"]))
        self.assertEqual(self.one(nothing, seconds=12), ("a long story", []))
        self.assertEqual(self.one(lambda day: {"hole": 0.4}), ("a short answer", ["silent, nobody there, and where isn't told"]))
        self.assertEqual(self.one(lambda day: {"stopped": "user_interrupted"}), ("a short answer", ["not said to its end"]))
        scrap = lambda day: day.somebody("scrap", 10.1, 10.2, words=False) or {"hole": 0.4}
        self.assertEqual(self.one(scrap), ("a short answer", ["stood still for a sound without a word"]))
        other = lambda day: day.somebody("other", 11, 12, lamp=False)
        self.assertEqual(self.one(other), ("you talk over it", []))
        self.assertEqual(self.one(lambda day: other(day) or {"stopped": "user_interrupted"}), ("you talk over it", ["ended by somebody else's words"]))
        # They speak to it 0.1 s before it falls silent, and 2 s before.
        self.assertEqual(self.one(lambda day: day.somebody("you", 12.9, 14, lamp=True) or {"stopped": "user_interrupted"}), ("you talk over it", []))
        self.assertEqual(self.one(lambda day: day.somebody("you", 11, 14, lamp=True) or {"stopped": "user_interrupted"}), ("you talk over it", ["talked on over whoever spoke to it"]))

    def test_what_a_listener_hears(self):
        self.assertEqual(self.one(lambda day: {"hole": 0.02}), ("a short answer", ["silent, nobody there, and where isn't told"]))
        self.assertEqual(self.one(lambda day: {"hole": 0.004}), ("a short answer", []))
        def second(day, at):
            day.tell(at + 0.5, "act/progress", id="d-a-s2", kind="speech", what="say", cause="d-a", at_us=int((at + 0.5) * D.S), took_ms=1, status="done")
            for n in range(5):
                day.tell(at + n / 10, "speaker/played", of="d-a-s2", to=(n + 1) * 2400, start_us=int((at + n / 10) * D.S), end_us=int((at + (n + 1) / 10) * D.S), level=0.3, **{"from": n * 2400})
        self.assertEqual(self.one(lambda day: second(day, 16)), ("a short answer", ["a silence between two parts"]))
        self.assertEqual(self.one(lambda day: second(day, 13.4)), ("a short answer", []))

    def test_a_message_the_record_lost_is_no_silence(self):
        """The samples say that its sound went on (43 of 473 answers in the lists of 29 December). Where it also stood still, that is left."""
        part = lambda start, end, begins, to: {"start_us": start, "end_us": end, "from": begins, "to": to}
        self.assertEqual(K.silence(part(0, 100_000, 0, 2400), part(200_000, 300_000, 4800, 7200)), 0)
        self.assertEqual(K.silence(part(0, 100_000, 0, 2400), part(600_000, 700_000, 4800, 7200)), 400_000)
        self.assertEqual(K.silence(part(0, 100_000, 0, 2400), part(500_000, 600_000, 2400, 4800)), 400_000)

        def lost(day):
            tell = day.tell
            def but_one(when, topic, /, **body):
                if not (topic == "speaker/played" and body["from"] == 24_000):
                    tell(when, topic, **body)
            day.tell = but_one
        self.assertEqual(self.one(lost), ("a short answer", []))

    def test_why_it_was_silent_goes_by_what_was_there_as_it_began(self):
        """It is silent from 10.1 to 10.5 s; `Day.lamp` lays the silence behind the first 2,400 samples."""
        piece = lambda words, to: lambda day: day.tell(9.9, "voice/saying", of="d-a-s1", at=0, words=words, to=to, **{"from": 0}) or {"hole": 0.4}
        self.assertEqual(self.one(piece("Let me look. ", 2400))[1], [K.WHERE[True]])
        self.assertEqual(self.one(piece("It is warm and ", 2400))[1], [K.WHERE[False]])
        self.assertEqual(self.one(piece("It is warm and sunny.", 9600))[1], [K.WHERE[False]])
        # Rebrand's: a noise 0.7 s behind that silence has nothing to do with it.
        self.assertEqual(self.one(lambda day: day.somebody("noise", 11.2, 11.3, words=False) or piece("Let me look. ", 2400)(day))[1], [K.WHERE[True]])
        # One from before, over and judged as it began, neither; not judged yet, it is.
        def before(judged):
            def build(day):
                day.somebody("noise", 9.0, 9.5, words=False)
                day.tell(judged, "call/verdict", line="noise", settled=True, called={"open": False}, at_us=int(judged * D.S))
                return piece("Let me look. ", 2400)(day)
            return build
        self.assertEqual(self.one(before(9.8))[1], [K.WHERE[True]])
        self.assertEqual(self.one(before(10.4))[1], [K.NOISE])
        # Its last word was never told: not called a noise.
        self.assertEqual(self.one(lambda day: day.tell(10.1, "hearing/turn", line="open", state="speaking", since_us=int(10.1 * D.S)) or {"hole": 0.4})[1], [K.OTHER])

    def test_a_reason_needs_both_ends_of_the_silence(self):
        """Rebrand's two: the last message before it is lost, and a noise that begins once it sounds again."""
        part = lambda start, end, begins, to: {"of": "a", "start_us": start, "end_us": end, "from": begins, "to": to}
        pieces = {"a": [(33_600, "Let me look."), (60_000, "It is there.")], ("a", "spans"): [(0, 33_600), (33_600, 60_000)]}
        why = lambda part, after, began={}: K.reason(part, after, set(), began, {}, {"n": False}, pieces)
        after = part(1_800_000, 1_820_000, 33_600, 34_080)
        self.assertEqual(why(part(1_380_000, 1_400_000, 33_120, 33_600), after), K.WHERE[True])
        self.assertEqual(why(part(1_360_000, 1_380_000, 32_640, 33_120), after), K.WHERE[None])
        self.assertEqual(why(part(1_000_000, 1_020_000, 24_000, 24_480), part(1_100_000, 1_120_000, 24_960, 25_440)), K.WHERE[False])
        soon = part(1_420_000, 1_440_000, 33_600, 34_080)
        self.assertEqual(why(part(1_380_000, 1_400_000, 33_120, 33_600), soon, {"n": 1_500_000}), K.WHERE[True])
        self.assertEqual(why(part(1_380_000, 1_400_000, 33_120, 33_600), soon, {"n": 1_410_000}), K.NOISE)

    def test_it_stands_back_for_a_reminder_of_its_own(self):
        """Behind "Let me look." 3 s without this answer, and in them something else of the lamp's own is said."""
        def case(words, *own):
            def build(day):
                day.tell(9.9, "voice/saying", of="d-a-s1", at=0, words=words, to=2400, **{"from": 0})
                for n, (since, to) in enumerate(own):
                    day.lamp(f"timer{n}", since, to, "secret reminder.")
                return {"hole": 3.0}
            return build
        self.assertEqual(self.one(case("Let me look. "))[1], [K.WHERE[True]])
        self.assertEqual(self.one(case("Let me look. ", (10.5, 12.7)))[1], [])
        self.assertEqual(self.one(case("Let me look. ", (10.5, 11.3), (11.8, 12.7)))[1], [])
        # A second of nothing before it, or behind it, was heard as one.
        self.assertEqual(self.one(case("Let me look. ", (11.4, 12.7)))[1], [K.WHERE[True]])
        self.assertEqual(self.one(case("Let me look. ", (10.5, 11.9)))[1], [K.WHERE[True]])
        # It never breaks into a sentence.
        self.assertEqual(self.one(case("Let me check the ", (10.5, 12.7)))[1], [K.WHERE[False]])

    def test_it_stands_back_between_two_parts_too_and_only_for_what_sounds(self):
        """Echo on #13165, 30 December. An answer in two parts, 2.6 s apart; and something played in which nothing sounds."""
        def parts(*own, level=0.3):
            day = D.Day()
            day.somebody("ask", 5, 8, lamp=True)
            day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=100, status="started")
            day.tell(9.5, "mind/decision", id="d-a", cause="line", cause_id="ask")
            for of, since in (("d-a-s1", 10), ("d-a-s2", 14.6)):
                for tenth in range(20):
                    start = int((since + tenth / 10) * D.S)
                    day.tell(since + tenth / 10, "speaker/played", of=of, to=2400 * (tenth + 1), start_us=start, end_us=start + D.S // 10, level=0.3, **{"from": 2400 * tenth})
                day.tell(since + 2, "act/progress", id=of, kind="speech", what="say", cause="d-a", at_us=int((since + 2) * D.S), took_ms=1, status="done")
            if own:
                day.lamp("timer", *own, "secret reminder.")
            for row in day.rows:
                if row["t"] == "speaker/played" and row["b"]["of"].startswith("d-timer"):
                    row["b"]["level"] = level
            (found,) = (one for one in K.cases([(row["at"], row["t"], row["b"]) for row in day.rows]))
            return found["wrong"], found["gave_way"]
        self.assertEqual(parts(), (["a silence between two parts"], 0))
        self.assertEqual(parts(12.3, 14.3), ([], 1))
        self.assertEqual(parts(13.2, 14.3), (["a silence between two parts"], 0))
        self.assertEqual(parts(12.3, 14.3, level=0.0), (["a silence between two parts"], 0))

    def test_what_somebody_stopped_is_no_case(self):
        def stop(day):
            day.somebody("stop", 11, 11.5, lamp=False)
            day.tell(11.8, "call/verdict", line="stop", settled=True, called={"open": False}, kind="stop")
            return {"stopped": "stopped"}
        self.assertEqual(self.one(stop)[0], "somebody stopped it")
        self.assertEqual(self.one(lambda day: {"stopped": "touched"})[0], "somebody stopped it")
        # Told so, and it talked on: the stop's own judge has that.
        self.assertEqual(self.one(lambda day: stop(day) and None)[0], "somebody stopped it")

    def test_silent_once_is_not_silent(self):
        """A gap of 0.2 s as they begin, and then it plays on over them (Rebrand's first case)."""
        you = lambda day: day.somebody("you", 10.15, 13, lamp=True) or {"hole": 0.2}
        self.assertEqual(self.one(you), ("you talk over it", ["talked on over whoever spoke to it"]))

    def test_a_voice_that_went_on_can_begin_to_speak_to_it(self):
        def radio(day, then):
            day.tell(9, "hearing/turn", line="you", state="goes_on", since_us=9 * D.S)
            if then:
                day.somebody("you", 11, 14, lamp=True)
        self.assertEqual(self.one(lambda day: radio(day, True)), ("you talk over it", ["talked on over whoever spoke to it"]))
        self.assertEqual(self.one(lambda day: radio(day, False)), ("a short answer", []))

    def test_what_has_no_end_and_what_never_sounded_stand_apart(self):
        day = D.Day()
        for name, at in (("whole", 10), ("open", 20), ("failed", 30), ("cut", 40)):
            day.somebody(f"ask-{name}", at - 5, at - 2, lamp=True)
            day.lamp(name, at, at + 2, "some words", line=f"ask-{name}")
        rows = [(row["at"], row["t"], row["b"]) for row in day.rows]
        def keeps(row):
            _, topic, body = row
            name = (body.get("of") or body.get("id") or "").removeprefix("d-").removesuffix("-s1")
            if name in ("failed", "cut") and topic in ("speaker/played", "act/progress"):
                return False
            return not (name == "open" and (topic == "act/progress" or body.get("ended")))
        rows = [row for row in rows if keeps(row)]
        rows.append((D.WALL + 20_000, "act/progress", {"id": "d-open-s1", "kind": "speech", "what": "say", "cause": "d-open", "status": "started", "at_us": 20 * D.S, "took_ms": 1}))
        for name, status, why in (("failed", "failed", "unavailable"), ("cut", "dropped", "user_interrupted")):
            rows.append((D.WALL + 45_000, "act/progress", {"id": f"d-{name}-s1", "kind": "speech", "what": "say", "cause": f"d-{name}", "status": status, "why": why, "at_us": 45 * D.S, "took_ms": 1}))
        kinds = [found["kind"] for found in K.cases(rows)]
        self.assertEqual(kinds, ["a short answer", "its end isn't in the record"])
        self.assertEqual(sorted(how for hows, some in K.unheard(rows).values() for how in hows if not some), [("dropped", "user_interrupted"), ("failed", "unavailable")])

    def test_a_second_part_that_never_came(self):
        def second(day, status, why, again=False):
            tell = lambda at, name, **more: day.tell(at, "act/progress", id=name, kind="speech", what="say", cause="d-a", at_us=int(at * D.S), took_ms=1, **more)
            tell(13.5, "d-a-s2", status=status, why=why)
            if again:
                day.tell(13.8, "speaker/played", of="d-a-s3", to=2400, start_us=int(13.8 * D.S), end_us=int(13.9 * D.S), level=0.3, **{"from": 0})
                tell(13.9, "d-a-s3", status="done")
        never = ["a part of it was never heard"]
        self.assertEqual(self.one(lambda day: second(day, "failed", "unavailable")), ("a short answer", never))
        self.assertEqual(self.one(lambda day: second(day, "dropped", "expired")), ("a short answer", never))
        self.assertEqual(self.one(lambda day: second(day, "failed", "unavailable", again=True)), ("a short answer", []))
        # A person ended it.
        self.assertEqual(self.one(lambda day: second(day, "dropped", "user_interrupted")), ("a short answer", []))

    def test_asked_for_again_it_has_waited_since_the_first_time(self):
        """The voice found no moment for 8 s, and the answer is asked for anew under another id (Reviewer 1's `loud12-many-07`, 29 December)."""
        def again(day):
            day.tell(9.9, "act/progress", id="d-a-p0-s1", kind="speech", what="say", cause="d-a", at_us=int(9.9 * D.S), took_ms=8_000, status="dropped", why="expired")
        self.assertEqual(self.one(again), ("a short answer", ["late"]))


if __name__ == "__main__":
    unittest.main()
