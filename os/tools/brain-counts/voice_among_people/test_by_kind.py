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

    def test_each_kind_and_what_is_wrong_with_it(self):
        nothing = lambda day: None
        self.assertEqual(self.one(nothing), ("a short answer", []))
        self.assertEqual(self.one(nothing, late=1_400), ("a short answer", ["late"]))
        self.assertEqual(self.one(nothing, seconds=12), ("a long story", []))
        self.assertEqual(self.one(lambda day: {"hole": 0.4}), ("a short answer", ["a hole in its sound"]))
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
        self.assertEqual(self.one(lambda day: {"hole": 0.02}), ("a short answer", ["a hole in its sound"]))
        self.assertEqual(self.one(lambda day: {"hole": 0.004}), ("a short answer", []))
        def second(day, at):
            day.tell(at + 0.5, "act/progress", id="d-a-s2", kind="speech", what="say", cause="d-a", at_us=int((at + 0.5) * D.S), took_ms=1, status="done")
            for n in range(5):
                day.tell(at + n / 10, "speaker/played", of="d-a-s2", to=(n + 1) * 2400, start_us=int((at + n / 10) * D.S), end_us=int((at + (n + 1) / 10) * D.S), level=0.3, **{"from": n * 2400})
        self.assertEqual(self.one(lambda day: second(day, 16)), ("a short answer", ["a silence between two parts"]))
        self.assertEqual(self.one(lambda day: second(day, 13.4)), ("a short answer", []))

    def test_what_somebody_stopped_is_no_case(self):
        def stop(day):
            day.somebody("stop", 11, 11.5, lamp=False)
            day.tell(11.8, "call/verdict", line="stop", settled=True, called={"open": False}, kind="stop")
            return {"stopped": "stopped"}
        self.assertEqual(self.one(stop)[0], "somebody stopped it")
        self.assertEqual(self.one(lambda day: {"stopped": "touched"})[0], "somebody stopped it")
        # Told so, and it talked on: the stop's own judge has that.
        self.assertEqual(self.one(lambda day: stop(day) and None)[0], "somebody stopped it")

    def test_a_piece_missing_in_the_record_is_no_silence(self):
        """Twenty pieces of 0.1 s; one isn't in the record. The next begins where its own numbers say: it all sounded. 40 ms later than they say, and there's a break."""
        for late, wrong in ((0, []), (0.04, ["a hole in its sound"])):
            day = D.Day()
            day.somebody("ask", 5, 8, lamp=True)
            day.lamp("a", 10, 12, "some words", line="ask")
            day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=100, status="started")
            rows = []
            for row in day.rows:
                body = dict(row["b"])
                if row["t"] == "speaker/played" and body["to"] > body["from"]:
                    if body["from"] == 7 * 2400:
                        continue
                    if body["from"] > 7 * 2400:
                        body.update(start_us=body["start_us"] + int(late * D.S), end_us=body["end_us"] + int(late * D.S))
                rows.append((row["at"], row["t"], body))
            (found,) = K.cases(rows)
            self.assertEqual((found["kind"], found["wrong"]), ("a short answer", wrong), late)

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
