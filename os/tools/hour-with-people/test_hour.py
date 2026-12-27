"""An hour in which everything is right counts as right, and one in which nothing happened, or too much, doesn't."""

import importlib.util
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("hour", os.path.join(HERE, "hour.py"))
hour = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hour)

MIN = 100_000
STEPS = range(1, 33)


def stop(at, late_ms=0):
    """Said at `at`; the lamp makes up its mind so much later."""
    return [(at + late_ms, "act/request", {"action": {"kind": "stop", "what": "said"}, "at_us": 10**9, "said_us": 10**9 - late_ms * 1000}), (at + late_ms + 300, "voice/state", {"state": "resting"})]


def act(at, what):
    return (at, "act/request", {"action": {"kind": "act", "what": what}})


def said(at, answers=None):
    return (at, "voice/line", {"by": "lamp" if answers else "skill", "answers": answers})


def event(at, kind):
    return (at, "world/events", {"kind": kind})


def good():
    """Each step begins at its number times `MIN`."""
    rows = [(n * MIN + 1, "world/state", {"people": [{"person": "p-1"} if n in (8, 15, 16) else {}]}) for n in STEPS]
    s = lambda n, at=0: n * MIN + 1000 + at
    rows += [event(s(1), "arrived"), said(s(1, 500))]
    many = {2: 3, 7: 2, 9: 1, 10: 1, 13: 6, 14: 10, 15: 1, 16: 1, 17: 1, 18: 6, 19: 5, 20: 4, 25: 2, 26: 6, 28: 6, 30: 4}
    for n, answers in many.items():
        rows += [said(s(n, 3000 * i), "q-1") for i in range(answers)]
    rows += [said(s(3, 22_000)), said(s(3, 45_000)), said(s(17, 61_000))]
    for i in range(3):
        rows += [(s(4, 6000 * i), "controls/touch", {"source": "head", "gesture": "tap"}), act(s(4, 6000 * i + 50), "hm")]
        # Told from its sound, and once more from its word.
        rows += stop(s(5, 20_000 * i)) + stop(s(5, 20_000 * i + 700)) + [event(s(11, 20_000 * i), "facing"), event(s(12, 14_000 + 20_000 * i + 700), "facing")]
        rows += [(s(29, 9000 * i), "act/request", {"action": {"kind": "stop"}}),
                 (s(29, 9000 * i + 400), "act/progress", {"kind": "move", "status": "stopped"})]
    rows += [(s(4, 30_000 + 6000 * i), "controls/touch", {"source": "head", "gesture": "stroke"}) for i in range(2)]
    rows += stop(s(6)) + stop(s(6, 20_000))
    for n in (8, 15, 16):
        rows += [event(s(n), "left"), event(s(n, 60_000), "arrived"), said(s(n, 61_000))]
    rows += [(s(22), "gate/senses", {"why": "slide"}), (s(22, 9000), "gate/senses", {"why": "slide"}), said(s(22, 20_000), "q-1")]
    rows += [(s(21, 9000 * i), "call/verdict", {"line": f"h-{i}", "called": {"open": False}, "settled": True}) for i in range(4)]
    rows += [(s(23), "gate/muted", {"muted": True, "reason": "sleep"}), (s(23, 9000), "gate/senses", {"why": "touched"}),
             (s(23, 40_000), "gate/muted", {"muted": False})]
    rows += [act(s(24, 10_000 * i), "falling_asleep") for i in range(4)]
    rows += [(s(24, 31_000), "gate/muted", {"muted": True, "reason": "sleep"}), (s(24, 40_000), "gate/muted", {"muted": False}),
             (s(24, 39_900), "controls/touch", {"source": "primary", "gesture": "tap"})]
    for i in range(6):
        rows += [event(s(31, 9000 * i), "hand_on"), (s(31, 9000 * i + 500), "act/progress", {"kind": "move", "status": "stopped", "why": "interrupted"})]
    log = [{"step": n, "what": "begin", "at": n * MIN} for n in STEPS] + [{"step": 32, "what": "end", "at": 33 * MIN}]
    return sorted(rows, key=lambda row: row[0]), log


class AnHour(unittest.TestCase):
    def told(self, rows, log):
        return {n: how for n, how, _ in hour.count(rows, log)}

    def test_the_page_has_every_step_once_and_in_time(self):
        steps = hour.steps()
        self.assertEqual([step["n"] for step in steps], list(STEPS))
        self.assertEqual([step["at_s"] for step in steps], sorted(step["at_s"] for step in steps))
        self.assertTrue(all(step["right"] and step["row"] for step in steps))
        self.assertEqual(steps[10]["at_s"], 720, "ten steps in twelve minutes")

    def test_a_good_hour_has_nothing_wrong(self):
        told = self.told(*good())
        self.assertEqual([n for n, how in told.items() if how == "WRONG"], [])
        self.assertEqual(set(STEPS) - set(told), {27, 32})

    def test_a_dead_lamp_is_right_nowhere(self):
        _, log = good()
        rows = [(n * MIN + 1, "world/state", {"people": []}) for n in STEPS]
        self.assertEqual([n for n, how in self.told(rows, log).items() if how == "right"], [], "silent, but it heard nothing either")
        self.assertEqual({how for how in self.told([], log).values()}, {"WRONG"})

    def test_a_lamp_that_does_too_much_is_wrong(self):
        rows, log = good()
        for n in STEPS:
            rows += [event(n * MIN + 50_000, "facing"), event(n * MIN + 50_001, "arrived"), said(n * MIN + 50_002), said(n * MIN + 50_003, "h-2")]
        told = self.told(sorted(rows, key=lambda row: row[0]), log)
        self.assertEqual([n for n in (1, 3, 11, 12, 17, 18, 21, 22) if told[n] != "WRONG"], [])


    def test_a_stop_counts_from_the_word_and_not_from_the_lamps_mind(self):
        rows, log = good()
        for late, how in ((1500, "right"), (2500, "WRONG")):
            mine = [row for row in rows if not 5 * MIN <= row[0] < 6 * MIN]
            mine += [row for n in range(3) for row in stop(5 * MIN + 1000 + 20_000 * n, late)]
            self.assertEqual(self.told(sorted(mine, key=lambda row: row[0]), log)[5], how, late)

    def test_silence_on_the_phone_needs_lines_that_were_settled_as_theirs(self):
        rows, log = good()
        for change, how in (({}, "right"), ({"settled": None}, "WRONG"), ({"kind": "stop"}, "WRONG"), ({"line": "h-0"}, "WRONG")):
            mine = [(at, topic, {**body, **change} if topic == "call/verdict" else body) for at, topic, body in rows]
            self.assertEqual(self.told(mine, log)[21], how, change)

    def test_a_waking_without_the_button_is_not_the_buttons(self):
        rows, log = good()
        self.assertEqual(self.told(rows, log)[24], "SHOW")
        other = [row for row in rows if not (row[1] == "controls/touch" and row[2].get("source") == "primary")]
        self.assertEqual(self.told(other, log)[24], "WRONG", "no press at all")
        # It was awake 40 s into the step: a press well before that didn't do it, and one after it didn't either.
        for seconds, how in ((30, "WRONG"), (39.7, "SHOW"), (40.4, "WRONG"), (45.9, "WRONG")):
            press = (24 * MIN + 1000 + seconds * 1000, "controls/touch", {"source": "primary", "gesture": "tap"})
            mine = sorted([*other, press], key=lambda row: row[0])
            self.assertEqual(self.told(mine, log)[24], how, seconds)

    def test_an_answer_belongs_to_the_step_of_its_question(self):
        rows, log = good()
        asked, over = 9 * MIN + 90_000, 10 * MIN + 500
        late = [row for row in rows if not (row[1] == "voice/line" and 9 * MIN <= row[0] < 11 * MIN)]
        late += [said(over, "h-9")]
        # Asked in step 9 and told as over in step 10: it is no answer to what step 10 asks.
        for topic in ("hearing/line", "call/verdict"):
            told = self.told(sorted([*late, (asked, topic, {"line": "h-9"})], key=lambda row: row[0]), log)
            self.assertEqual((told[9], told[10]), ("SHOW", "WRONG"), topic)
        # A question nobody finds in the recording: by when its answer was told.
        told = self.told(sorted(late, key=lambda row: row[0]), log)
        self.assertEqual((told[9], told[10]), ("WRONG", "SHOW"))

    def test_again_counts_the_last_time_alone_and_skip_not_at_all(self):
        at = lambda *all_of: [{"step": step, "what": what, "at": at} for step, what, at in all_of]
        log = at((1, "begin", 10), (2, "begin", 20), (2, "begin", 30), (3, "begin", 40), (3, "skip", 50), (4, "begin", 50), (4, "end", 60))
        self.assertEqual(hour.windows(log), {1: (10, 20), 2: (30, 40), 4: (50, 60)})


class TheScreen(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.path = os.path.join(self.folder.name, "steps.json")

    def test_a_key_counts_once_and_the_hour_goes_on_after_a_new_start(self):
        one = hour.Hour(self.path)
        self.assertEqual(one.screen(), {"step": 0, "first": 1})
        for key, on in [("next", 0), ("next", 0), ("next", 1), ("again", 2), ("skip", 2), ("next", 2), ("push", 3)]:
            one.press(key, on)
        self.assertEqual([(kept["step"], kept["what"]) for kept in one.log], [(1, "begin"), (2, "begin"), (2, "begin"), (2, "skip"), (3, "begin")])
        again = hour.Hour(self.path)
        self.assertEqual(again.screen()["step"], 3)
        for n in range(3, 33):
            again.press("next", n)
        self.assertEqual(again.screen(), {"step": "over", "was_over": False})
        self.assertEqual(again.log[-1]["what"], "end")

    def test_an_hour_that_is_over_says_so_and_a_new_one_begins_beside_it(self):
        one = hour.Hour(self.path, last=2)
        for on in (0, 1, 2):
            one.press("next", on)
        self.assertEqual((one.screen()["was_over"], one.log[-1]["what"], one.log[-1]["step"]), (False, "end", 2))
        again = hour.Hour(self.path)
        self.assertEqual(again.screen(), {"step": "over", "was_over": True})
        again.press("next", "over")
        self.assertEqual(again.screen()["step"], "over", "Enter alone begins nothing over an hour that is kept")
        again.press("new", "over")
        again.press("next", 0)
        self.assertEqual(again.screen()["step"], 1)
        self.assertEqual(sorted(os.listdir(self.folder.name)), ["steps.json", "steps.json.1"])

    def test_from_counts_whatever_is_in_the_file(self):
        one = hour.Hour(self.path, last=1)
        one.press("next", 0)
        one.press("next", 1)
        later = hour.Hour(self.path, first=21)
        self.assertEqual(later.screen(), {"step": 0, "first": 21})
        later.press("next", 0)
        self.assertEqual(later.screen()["step"], 21)
        self.assertEqual(sorted(hour.windows(later.log)), [1, 21], "what was there stays")

    def test_every_step_has_its_words_and_who_says_them(self):
        steps = {step["n"]: hour.lines(step["say"]) for step in hour.steps()}
        self.assertEqual([line["who"] for line in steps[18]], ["you", "friend"] * 3)
        self.assertEqual(steps[16][1], {"who": "you", "words": "Hey Lamp, did anybody come by while I was out?"})
        self.assertEqual(steps[1], [])
        for step in hour.steps():
            self.assertIn(step["who"], ("you", "both"))
            self.assertEqual(step["who"] == "both", step["n"] in (16, 17, 18, 19, 20, 30, 31))

    def test_now_comes_by_itself(self):
        one = hour.Hour(self.path, first=12)
        one.press("next", 0)
        began = one.log[-1]["at"]
        for after, now in [(1, False), (15.5, True), (19, False), (36, True), (57, True), (60, False)]:
            one.log[-1]["at"] = began - after * 1000
            self.assertEqual(one.screen()["now"], now, after)


if __name__ == "__main__":
    unittest.main()
