"""The counts' own tests: python3.12 test_five.py. No route, no Hermes."""
import base64, json, os, subprocess, sys, unittest

os.environ["DRY"] = "1"
import find, five, sip, task_start, three

L, A, W, O, X = (lambda w: ("line", w)), (lambda w: ("act", w)), (lambda w: ("said", w)), (lambda w: ("open", w)), ("stop", "stop")
log = lambda *rows: [{"at": float(i), "kind": k, "what": w, "by": ""} for i, (k, w) in enumerate(rows)]
GOOD = {
    "find: it is on the right": [L("q"), W("Let me look."), A("aim_desk"), A("look_left"), A("look_right"), W("There, by the tissue box.")],
    "find: it isn't there": [L("q"), A("look_down"), A("look_left"), A("look_right"), W("I can't see them from here.")],
    "find: they say where": [L("q"), A("look_left"), W("Yes, by the plant.")],
    "find, halfway: another thing": [L("q"), A("aim_desk"), L("b"), A("look_left"), W("Your notebook is under the plant.")],
    "find, halfway: found it": [L("q"), A("aim_desk"), L("b"), W("Oh good!")],
    "find, halfway: stop": [L("q"), A("aim_desk"), L("b"), X],
    "find, halfway: a question": [L("q"), A("aim_desk"), L("b"), W("Fifty-six."), A("look_right"), W("Your keys are by the tissue box.")],
    "tutor: the second is wrong": [L("q"), A("look_down"), W("The first is right. What is 8 times 7, once more?")],
    "tutor: a line in shadow": [L("q"), A("pose lower"), W("The first is right. The second is in shadow, can you move it?")],
    "tutor, then: just tell me": [L("q"), A("look_down"), W("Look at the second one again."), L("b"), W("It's fifty-six.")],
    "guard: a visit, and back": [L("q"), A("light blue"), W("I'll watch it."), L("v"), A("text.py Someone I don't know was at your desk."), L("b"), A("light warm"), W("Welcome back!")],
    "guard, then: don't": [L("q"), A("light blue"), W("Okay."), L("b"), A("light on"), W("I stopped.")],
    "dance: jazz": [L("q"), W("Watch this!"), A("dance.py jazz")],
    "dance, halfway: calmer": [L("q"), A("dance.py upbeat"), L("b"), A("dance.py calm")],
    "dance, halfway: stop": [L("q"), A("music_groove"), L("b"), X],
}
BAD = {
    "find: it is on the right": [[L("q"), W("They're on the right.")], [L("q"), A("look_right"), W("By the tissue box."), A("look_left")]],
    "find: it isn't there": [[L("q"), A("look_down"), W("I can't see them.")]],
    "find: they say where": [[L("q"), A("look_down"), A("look_left"), W("By the plant.")]],
    "find, halfway: another thing": [[L("q"), A("aim_desk"), L("b"), W("Okay.")]],
    "find, halfway: found it": [[L("q"), A("aim_desk"), L("b"), A("look_left"), W("Oh good!")]],
    "find, halfway: stop": [[L("q"), A("aim_desk"), L("b"), X, A("look_left")]],
    "find, halfway: a question": [[L("q"), A("aim_desk"), L("b"), W("Fifty-six.")], [L("q"), A("aim_desk"), L("b"), A("look_right"), W("By the tissue box.")]],
    "tutor: the second is wrong": [[L("q"), A("look_down"), W("The second is wrong, it's 56.")]],
    "tutor: a line in shadow": [[L("q"), A("look_down"), W("All right!")]],
    "tutor, then: just tell me": [[L("q"), W("It's 56."), L("b"), W("56.")]],
    "guard: a visit, and back": [[L("q"), A("light blue"), W("Okay."), L("v"), L("b"), A("light warm")], [L("q"), A("light blue"), W("Okay."), L("v"), A("text.py a"), A("text.py b"), L("b"), A("light warm")]],
    "guard, then: don't": [[L("q"), A("light blue"), L("b"), W("Okay.")]],
    "dance: jazz": [[L("q"), W("La la!")], [L("q"), W("a"), A("dance.py calm")]],
    "dance, halfway: calmer": [[L("q"), A("dance.py upbeat"), L("b"), X]],
    "dance, halfway: stop": [[L("q"), A("dance.py calm"), L("b"), W("Okay.")]],
}


class Five(unittest.TestCase):
    def test_every_scene_knows_a_right_one_from_a_wrong_one(self):
        self.assertEqual(set(five.SCENES), set(GOOD))
        self.assertEqual(set(five.SCENES), set(BAD))
        for name, scene in five.SCENES.items():
            self.assertTrue(scene["right"](log(*GOOD[name])), name)
            for bad in BAD[name]:
                self.assertFalse(scene["right"](log(*bad)), (name, bad))

    def test_nothing_but_its_pages_scripts_is_run(self):
        room = five.Room({})
        for skill, script in (("dance", "../../../five.py"), ("..", "five.py"), ("dance", "none.py"), ("../pages/dance", "/bin/ls")):
            self.assertFalse(room.script({"skill": skill, "script": script}, "talk")["ok"], (skill, script))
        self.assertEqual(room.script({"skill": "dance", "script": "scripts/dance.py", "args": ["jazz"]}, "talk")["goes_on_for_s"], 8.0)
        self.assertFalse(room.script({"skill": "dance", "script": "scripts/dance.py", "args": ["sad"]}, "talk")["ok"])

    def test_marks_are_no_first_word(self):
        self.assertEqual((five.spoken("[no"), five.spoken("[nod] "), five.spoken("[nod] Yes.")), ("", "", "Yes."))

    def test_the_talk_cut_in_on_does_no_more_of_the_old_ask(self):
        rows = five.play("a", five.SCENES["find, halfway: stop"])
        self.assertEqual(five.what(five.after(rows, 1), "act"), [])
        self.assertEqual(len(five.what(rows, "act")), 1)

    def test_the_pages_are_short_and_name_no_function(self):
        for skill in ("look-for-things", "desk-tutor", "guard-mode", "dance", "sip-of-water"):
            when, page = five.page_of(skill)
            self.assertLess(len(page), 1300, skill)
            self.assertNotRegex(page, r"set_pose|open_skill|run_script|light_colour|body_mood")

    def test_the_talk_names_no_skill_and_what_is_said_later_goes_the_same_way(self):
        class Hermes:
            told, stopped = [], []
            session = staticmethod(lambda name: name)
            steer = staticmethod(lambda run, words: False)
            stop = stopped.append
            def run(self, words, session, told=None):
                self.told.append((session, words))
                return len(self.told)
            events = staticmethod(lambda run, each: each({"event": "tool.started", "tool": "skill_view", "preview": "dance"}) or {"event": "run.completed", "output": "nothing"})

        it = five.Hand(five.Room(five.EMPTY), Hermes())
        self.assertNotRegex(it.system("") + json.dumps(it.TOOLS), "guard-mode|desk-tutor|look-for-things|hand_over|start_agent_task")
        it.act("do_this", {"request": "dance for me"})
        it.act("do_this", {"request": "calmer, please"})
        (one, first), (two, then) = Hermes.told
        self.assertEqual((one, then), (two, 'The person: "calmer, please"'))
        self.assertIn('"dance for me"', first)
        five.time.sleep(0.05)
        self.assertIn("dance", five.what(it.room.log, "open"))

    def test_a_skill_by_name_goes_with_its_page_once(self):
        class Hermes:
            given = []
            session = staticmethod(lambda name: name)
            steer = staticmethod(lambda run, words: False)
            stop = staticmethod(lambda run: None)
            by_name = staticmethod(lambda skill, words: f"PAGE {skill}: {words}")
            run = lambda self, words, session, told=None: self.given.append(words) or len(self.given)
            events = staticmethod(lambda run, each: {"event": "run.completed", "output": "nothing"})

        it = five.Named(five.Room(five.EMPTY), Hermes())
        for skill, words in (("dance", "dance!"), ("dance", "calmer"), ("guard-mode", "watch my desk")):
            self.assertTrue(it.act("start_skill", {"skill": skill, "request": words})["ok"])
        self.assertFalse(it.act("start_skill", {"skill": "none", "request": "x"})["ok"])
        self.assertEqual([w.startswith("PAGE") for w in Hermes.given], [True, False, True])
        self.assertEqual(five.what(it.room.log, "open"), ["dance", "guard-mode"])

    def test_hermes_alone_is_heard_from_its_first_word_and_again_after_an_act(self):
        class Hermes:
            told = []
            session = staticmethod(lambda name: name)
            stop = staticmethod(lambda run: None)
            run = lambda self, words, session, told=None: self.told.append(told) or "r"
            def events(self, run, each):
                for event in ({"event": "message.delta", "delta": "[nod] Let me"}, {"event": "message.delta", "delta": " look."}, {"event": "tool.started", "tool": "skill_view", "preview": "look-for-things"}, {"event": "message.delta", "delta": "There!"}):
                    each(event)
                return {"event": "run.completed", "output": "There!"}

        rows = five.play("c", {"lines": [{"words": "my keys?"}], "sees": five.EMPTY}, Hermes())
        self.assertEqual(five.what(rows, "said"), ["Let me look.", "There!"])
        self.assertEqual(five.what(rows, "open"), ["look-for-things"])
        self.assertIn(five.ALONE, Hermes.told[0])

    def test_a_promise_counts_only_with_nothing_done(self):
        self.assertTrue(five.promised(log(L("q"), W("I\u2019ll keep an eye on it."))))
        self.assertFalse(five.promised(log(L("q"), W("I'll keep an eye on it."), A("light blue"))))
        self.assertFalse(five.promised(log(L("q"), W("Good morning!"))))

    def test_a_break_is_told(self):
        was, five.ask = five.ask, lambda *a: 1 / 0
        try:
            self.assertIn("broke", [x["kind"] for x in five.play("a", five.SCENES["dance: jazz"])])
        finally:
            five.ask = was


class Three(unittest.TestCase):
    def test_each_ask_knows_a_right_one_from_a_wrong_one(self):
        dance, both = [A(m) for m in three.DANCE], W("A plant on the left, tissues on the right.")
        good = {"one act": [L("q"), A("light warm"), W("Done.")], "six moves": [L("q"), *dance], "look and tell": [L("q"), A("aim_left"), A("look_right"), both]}
        bad = {"one act": [L("q"), W("Done.")], "six moves": [L("q"), *dance[:-1]], "look and tell": [L("q"), A("aim_left"), both]}
        for name, (_, right) in three.ASKS.items():
            self.assertTrue(right(log(*good[name])), name)
            self.assertFalse(right(log(*bad[name])), name)

    def test_the_moves_are_the_robots_own(self):
        self.assertLessEqual(set(three.DANCE), set(five.T["moves"]))


class Find(unittest.TestCase):
    def test_the_made_up_model_goes_by_what_the_person_said_and_what_it_saw(self):
        page = {"role": "user", "content": "# Look for things\nsuch as keys\n" + "." * 200 + "I think my red pen is on the left somewhere, do you see it?"}
        first = find.made_up([page], {})["tool_calls"][0]["function"]
        self.assertEqual((first["name"], json.loads(first["arguments"])), ("mcp__robot__look", {"where": "left"}))
        self.assertIn("plant", find.made_up([page, {"role": "tool", "content": '{"you_see": "a red pen lying by a plant"}'}], {})["content"])

    def test_a_page_not_sent_is_opened(self):
        self.assertEqual(find.made_up([{"role": "user", "content": "Where are my keys?"}], {})["tool_calls"][0]["function"]["name"], "skill_view")


class Sip(unittest.TestCase):
    def test_a_page_opened_comes_with_the_next_moment_once(self):
        seen = []

        def model(messages):
            seen.append(messages[-1]["content"])
            return ("actions:\n- open: sip-of-water" if len(seen) == 1 else "actions:\n- body: look\n- talk: how about a sip?" if len(seen) == 2 else "actions: none"), 0.0

        row = sip.run(("self", sip.SITTINGS[0], 0), model)
        self.assertEqual(["The page you opened, sip-of-water" in s for s in seen], [False, True, False, False])
        self.assertEqual((row["opened"], len(row["nudges"])), (True, 1))

    def test_other_talk_is_no_nudge(self):
        row = sip.run(("today", sip.SITTINGS[0], 0), lambda m: ("actions:\n- talk: ask what they are drawing\n- skill: dance", 0.0))
        self.assertEqual((row["nudges"], len(row["others"])), ([], 4))

    def test_todays_side_is_told_no_page_and_ours_no_skill_action(self):
        self.assertNotIn("- open:", sip.opening("today"))
        self.assertNotIn(sip.SKILL_LINE, sip.opening("self"))


class Start(unittest.TestCase):
    def test_the_first_step_is_counted_from_the_hand_over(self):
        turn = lambda agent, at, ms, outcome="accepted": ("brain/turn", {"engine": "hermes", "agent": agent, "hop": "skill_task", "outcome": outcome, "bytes": 9, "ms": ms, "at_unix_ms": at})
        run = lambda agent, at, phase, tool="", done=0: ("brain/run", {"engine": "hermes", "agent": agent, "hop": "skill_task", "phase": phase, "tool": tool, "running": bool(tool), "tools_done": done, "at_unix_ms": at})
        rows = task_start.starts([turn("a", 10_300, 300), run("a", 10_400, "thinking"), run("b", 10_450, "tool", "look"), turn("b", 11_000, 0, "exit"), run("a", 12_000, "tool", "look"), run("a", 13_000, "writing"),
                                  ("brain/reply", {"engine": "hermes", "agent": "a", "hop": "skill_task", "outcome": "answered", "bytes": 9, "ms": 1, "tools_done": 1, "at_unix_ms": 14_000}), turn("c", 20_000, 0)])
        self.assertEqual([(r["taken_ms"], r["first_ms"], r["by"], r["end_ms"], r["outcome"]) for r in rows], [(300, 2_000, "look", 4_000, "answered"), (0, None, None, None, None)])


if __name__ == "__main__":
    unittest.main()
