"""chain.py's own tests, on made-up messages: a right chain is right, and each single break is found at its own step."""
import copy
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("chain", os.path.join(HERE, "chain.py"))
chain = importlib.util.module_from_spec(spec)
spec.loader.exec_module(chain)
S = 1_000_000


def world(at, *asks):
    return (at, "world/state", "lamp_world", {"self": {"last": [{"ask": ask, "outcome": "did"} for ask in asks], "passed": []}})


def end(at, who, ask, status="done", kind="speech", **more):
    return (at, "act/progress", who, {"id": ask, "status": status, "kind": kind, **more})


CALL = [
    (9.9, "name/heard", "name", {"score": .95}),
    (10, "act/request", "expression", {"id": "called-1", "cause": "called", "from": "expression", "action": {"kind": "light", "what": "warm", "args": {}}}),
    (10, "act/request", "attention", {"id": "look-1", "cause": "attention", "from": "attention", "action": {"kind": "body", "what": "look", "args": {"line": "l1"}}}),
    end(10.2, "light", "called-1", "started", "light"),
    end(10.2, "body", "look-1", "done", "move"),
    (11, "hearing/line", "hear", {"line": "l1", "final": True, "words": "Hey Lamp, what day is it?"}),
    (11, "call/verdict", "call", {"line": "l1", "called": {"open": True, "why": "name"}, "settled": True}),
    (11.5, "act/turns", "act", {"id": "d1-s1", "cause": "d1", "from": "talk", "kind": "talk", "turn": "given"}),
    (11.6, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True, "says": ["d1-s1"]}),
    (12, "voice/state", "speak", {"state": "speaking"}),
    (13, "voice/line", "speak", {"by": "lamp", "text": "It's Saturday.", "ask": "d1-s1", "answers": "l1"}),
    end(13, "speak", "d1-s1", cause="d1"),
    (13, "voice/state", "speak", {"state": "resting"}),
    world(13.2, "d1-s1"),
    world(30, "d1-s1"),
]
STOP = [
    end(8, "speak", "d2-s1", "started", cause="d2"),
    (8, "act/turns", "act", {"id": "d2-s1", "cause": "d2", "from": "talk", "kind": "talk", "turn": "given"}),
    (8, "voice/state", "speak", {"state": "speaking"}),
    (10, "stop/heard", "stop", {"score": .95}),
    (10, "gate/hold", "gate", {"scopes": ["move", "speak"], "why": "maybe_stop"}),
    end(10.1, "speak", "d2-s1", "stopped", by="person", cause="d2"),
    (10.1, "voice/state", "speak", {"state": "resting"}),
    world(10.3, "d2-s1"),
    world(30, "d2-s1"),
]
# A hand on the head while it speaks: the same as a "stop" but for how it came.
TAP = [m for m in STOP if m[1] not in ("stop/heard", "gate/hold")] + [
    (10.05, "controls/touch", "controls", {"source": "head", "gesture": "touch", "contact_id": 7, "began_us": 10 * S}),
    (10.3, "controls/touch", "controls", {"source": "head", "gesture": "tap", "contact_id": 7, "began_us": 10 * S}),
    (10.06, "act/request", "gate", {"id": "touch-1", "from": "gate", "action": {"kind": "stop", "what": "touch"}}),
]


def hand(at, pushed):
    return (at, "body/hand", "body", {"pushed": pushed, "since_us": int(pushed)})


def felt_by_the_world(at, *asks, pushed=True):
    message = world(at, *asks)
    return (*message[:3], {"self": {**message[3]["self"], "hand": {"pushed": pushed, "since_us": 1}}})


# A hand in the way of a dance.
PUSH = [
    hand(9, False), end(9, "body", "m1", "started", "move", what="move.nod", cause="a1"),
    end(9, "body", "a1", "started", "move", what="act.dance"),
    hand(10.2, True), hand(10.28, True), hand(10.9, False),
    end(10.25, "body", "m1", "stopped", "move", what="move.nod", why="hand", by="person", cause="a1"),
    end(10.26, "act", "a1", "stopped", "move", what="act.dance", why="hand", by="person"),
    end(10.3, "body", "y1", "started", "move", what="move.yield"),
    felt_by_the_world(10.5), felt_by_the_world(11, "m1", "a1", pushed=False), world(30, "m1", "a1"),
]
OWN = [
    world(9.8),
    (10, "act/request", "thought", {"id": "t1-0", "cause": "t1", "from": "thought", "action": {"kind": "talk", "what": "the tea"}}),
    (10, "thought/step", "thought", {"id": "t1"}),
    (10, "act/turns", "act", {"id": "t1-0", "cause": "t1", "from": "thought", "kind": "talk", "turn": "given"}),
    (8, "hearing/turn", "hear", {"line": "l0", "state": "speaking"}),
    (9, "hearing/turn", "hear", {"line": "l0", "state": "ended"}),
    (11, "mind/decision", "mind", {"id": "d3", "cause": "moment", "cause_id": "t1-0", "said": True, "says": ["d3-s1"]}),
    (11, "voice/line", "speak", {"by": "lamp", "text": "Your tea is ready.", "ask": "d3-s1"}),
    end(13, "act", "t1-0", cause="t1"),
    world(13.2, "t1-0"),
    world(30, "t1-0"),
]


def bus(messages, topics=None):
    return chain.Bus([chain.Told(int(at * S), topic, by, body) for at, topic, by, body in messages], topics)


def called(messages, topics=None, words="Hey Lamp, what day is it?"):
    case = {"from": 10 * S, "to": 11 * S, "until": 30 * S, "words": words, "spoken": [10 * S], "id": "a call"}
    return chain.follow(4, bus(messages, topics), case)


def stopped(messages):
    return chain.follow(1, bus(messages), {"from": 10 * S, "until": 30 * S, "id": "a stop"})


def tapped(messages):
    return chain.follow(11, bus(messages), {"from": 10 * S, "until": 30 * S, "id": "a hand"})


def pushed(messages, there=True):
    return chain.follow(12, bus(messages), {"from": 10 * S, "there": there, "id": "a hand"})


def thought(messages):
    all_of = bus(messages)
    ask = next(m for m in all_of.of["act/request"] if m.body["from"] == "thought")
    return chain.follow(3, all_of, {"ask": ask, "id": "talk"})


def without(messages, topic, so=lambda body: True):
    return [m for m in messages if m[1] != topic or not so(m[3])]


def but(messages, topic, signed=None, so=lambda body: True, **changes):
    out = copy.deepcopy(messages)
    return [(at, name, signed or who, {**body, **changes}) if name == topic and so(body) else (at, name, who, body) for at, name, who, body in out]


class Chain(unittest.TestCase):
    def breaks(self, flow, steps, *names):
        told = [chain.FLOWS[flow][1][n][0] for n, (how, _) in enumerate(steps) if how == chain.WRONG]
        self.assertEqual(told, list(names), steps)

    def test_a_right_chain_is_right_at_every_step(self):
        for steps in (called(CALL), stopped(STOP), tapped(TAP), pushed(PUSH), thought(OWN)):
            self.assertEqual({how for how, _ in steps}, {chain.RIGHT}, steps)

    def test_a_call_breaks_where_it_breaks(self):
        self.breaks(4, called(without(CALL, "name/heard") + [(1, "name/heard", "name", {})]), "its name is heard, by the sound")
        self.breaks(4, called(CALL, words="Hey Lamp, turn the light off please"), "the line is heard once, with the right words")
        self.breaks(4, called(but(CALL, "call/verdict", called={"open": False})), "it is judged once: for the lamp")
        self.breaks(4, called(without(CALL, "act/progress", lambda b: b["kind"] == "light")), "its light lifts")
        self.breaks(4, called(without(CALL, "act/request", lambda b: b["from"] == "attention")), "it turns to whoever spoke")
        self.breaks(4, called(but(CALL, "voice/line", ask="another")), "its words go through the shared action")
        late = [(at + 5 if topic == "voice/state" else at, topic, by, body) for at, topic, by, body in CALL]
        self.breaks(4, called(late), "it begins within 4 s")
        self.breaks(4, called(but(CALL, "act/progress", so=lambda b: b["kind"] == "speech", status="stopped")), "it speaks to its end")
        self.breaks(4, called(CALL + [(20, "hearing/line", "hear", {"line": "l2", "final": True, "words": "you"})]), "nothing is heard that nobody said")
        self.breaks(4, called(CALL + [end(13.1, "world_outcomes", "voice-1", cause="d1")]), "one end for every ask")
        self.breaks(4, called(without(CALL, "world/state") + [world(30, "another")]), "the world knows how it went")

    def test_the_words_are_compared_without_the_name_and_with_numbers_as_they_come(self):
        self.assertEqual(chain.like("Hey Lam, set a timer for 10 minutes", "Hey Lamp, set a timer for ten minutes"), 1)
        self.assertEqual(chain.like("Hey Lamp, hôm nay là thứ mấy", "Hey Lamp, hôm nay là thứ mấy?"), 1)
        self.assertLess(chain.like("Hey Lamp", "Hey Lamp, what day is it?"), .8)

    def test_two_minds_on_one_question(self):
        ask = (12, "act/request", "thought", {"id": "t9-0", "cause": "t9", "from": "thought", "action": {"kind": "talk"}})
        turn = (12, "act/turns", "act", {"id": "t9-0", "cause": "t9", "from": "thought", "kind": "talk", "turn": "given"})
        self.breaks(4, called(CALL + [ask, turn]), "the thinking leaves it to the talk")
        self.assertEqual(called(CALL + [ask, turn])[6][1], "it asks to speak too, and isn't heard")
        self.assertEqual(called(CALL + [ask, turn, end(15, "act", "t9-0")])[6][1], "it speaks too")
        # What the shared action passed over was never a second answer.
        self.breaks(4, called(CALL + [ask, (12, "act/turns", "act", {**turn[3], "turn": "passed"})]))
        self.breaks(4, called(CALL + [(14, "mind/decision", "mind", {"id": "d9", "cause": "line", "cause_id": "l1", "said": False})]), "the talk takes it, once")

    def test_words_a_person_cut_are_no_fault_and_words_it_cut_itself_are(self):
        cut = but(CALL, "act/progress", so=lambda b: b["kind"] == "speech", status="stopped", by="person")
        self.assertEqual(called(cut)[10][0], chain.WRONG)
        case = {"from": 10 * S, "to": 11 * S, "until": 30 * S, "words": "Hey Lamp, what day is it?", "spoken": [10 * S, int(12.5 * S)], "id": ""}
        self.assertEqual(chain.follow(4, bus(cut), case)[10][0], chain.RIGHT)

    def test_a_stop_breaks_where_it_breaks(self):
        self.breaks(1, stopped(without(STOP, "gate/hold") + [(1, "gate/hold", "gate", {"scopes": []})]), "the gate holds the lamp still")
        nobody = [(at, topic, by, {key: value for key, value in body.items() if key != "by"}) for at, topic, by, body in STOP]
        self.breaks(1, stopped(nobody), "the cut words have one end, by a person")
        self.breaks(1, stopped(STOP + [end(12, "body", "m1", "started", "move", cause="t1")]), "no move goes on or begins")
        self.breaks(1, stopped(STOP + [(13, "voice/state", "speak", {"state": "speaking"})]), "nothing is said again until somebody speaks")

    def test_a_stop_in_words_is_a_stop_and_no_question(self):
        rows = [(9, "voice/state", "speak", {"state": "speaking"}), (10, "hearing/line", "hear", {"line": "l1", "final": True, "words": "Hey Lamp, stop."}),
                (10, "call/verdict", "call", {"line": "l1", "kind": "stop", "settled": True, "called": {"open": False}}),
                (10, "gate/hold", "gate", {"scopes": ["speak", "move"]}), (10.2, "voice/state", "speak", {"state": "resting"}), world(30)]
        cases = chain.cases_of(bus(rows), [(10.0, "call", "Hey Lamp, stop.")], 0)
        self.assertEqual((len(cases[1]), len(cases[4]), len(cases[5])), (1, 0, 0))
        # Nobody heard its sound: on a lamp that is the fault itself, and a scene had no sound to hear.
        self.assertEqual(chain.follow(1, bus(rows + [(1, "stop/heard", "stop", {})]), cases[1][0])[0], (chain.WRONG, "not heard"))
        scene = bus(rows + [(1, "stop/heard", "stop", {})])
        scene.scene = True
        self.assertEqual(chain.follow(1, scene, chain.cases_of(scene, [(10.0, "call", "Hey Lamp, stop.")], 0)[1][0])[0][0], chain.UNSEEN)

    def test_a_hand_on_the_head_breaks_where_it_breaks(self):
        tap, stop = (lambda b: b.get("gesture") == "touch"), (lambda b: (b.get("action") or {}).get("kind") == "stop")
        self.breaks(11, tapped(without(TAP, "controls/touch") + [(1, "controls/touch", "controls", {"source": "head"})]), "the hand is told as it comes")
        self.breaks(11, tapped(TAP + [(10.1, *next(m for m in TAP if m[1] == "controls/touch" and tap(m[3]))[1:])]), "the hand is told as it comes")
        self.breaks(11, tapped(without(TAP, "act/request", stop) + [(1, "act/request", "gate", {"id": "x"})]), "the gate asks one stop for it")
        self.assertEqual(tapped(but(TAP, "act/request", signed="voice"))[1], (chain.OLD, "by voice"))
        self.breaks(11, tapped(TAP + [end(12, "body", "m1", "started", "move", cause="t1")]), "no move goes on or begins")
        self.breaks(11, tapped(TAP + [(13, "voice/state", "speak", {"state": "speaking"})]), "nothing is said again until somebody speaks")

    def test_a_hand_in_its_way_breaks_where_it_breaks(self):
        self.breaks(12, pushed(PUSH, there=False), "somebody was there")
        self.assertEqual(pushed(PUSH, there=None)[0][0], chain.UNSEEN)
        deaf = [hand(m[0], False) if m[1] == "body/hand" else m for m in PUSH]
        self.assertEqual(pushed(deaf)[1], (chain.WRONG, "not felt"))
        late = [hand(10.8, True) if m[1] == "body/hand" and m[3]["pushed"] else m for m in PUSH]
        self.assertEqual(pushed(late)[1], (chain.WRONG, "felt late"))
        self.breaks(12, pushed(PUSH + [hand(11.5, True), hand(11.6, False)]), "the hand is felt once, within half a second")
        its = lambda b: b["id"] == "a1"
        third = "the move ends there, once, by a hand"
        self.breaks(12, pushed([(at + 3 if t == "act/progress" and its(b) and b["status"] == "stopped" else at, t, w, b) for at, t, w, b in PUSH]), third)
        self.breaks(12, pushed(but(PUSH, "act/progress", so=lambda b: its(b) and b["status"] == "stopped", why="outranked")), third)
        self.breaks(12, pushed(PUSH + [end(10.4, "act", "a1", "stopped", "move", why="hand", by="person")]), third)
        self.breaks(12, pushed(PUSH + [end(10.6, "body", "m2", "started", "move", what="move.look")]), "it does not push on")
        self.breaks(12, pushed([(*m[:3], {"self": {k: v for k, v in m[3]["self"].items() if k != "hand"}}) if m[1] == "world/state" else m for m in PUSH]), "the world knows of the hand")
        self.breaks(12, pushed([world(m[0]) if m[0] == 30 else felt_by_the_world(m[0]) if m[1] == "world/state" else m for m in PUSH]), "the world knows how the move went")

    def test_the_hands_of_a_recording_are_found(self):
        cases = lambda messages, hands: chain.cases_of(bus(messages), [], 0, hands)
        self.assertEqual([case["from"] for case in cases(TAP, None)[11]], [10 * S])
        # A hand that comes while it is silent stops no words.
        self.assertEqual(cases(without(TAP, "voice/state"), None)[11], [])
        self.assertEqual([(case["from"], case["there"]) for case in cases(PUSH, None)[12]], [(int(10.2 * S), None)])
        self.assertEqual([case["there"] for case in cases(PUSH, [])[12]], [False])
        self.assertEqual([(case["from"], case["there"]) for case in cases(PUSH, [10])[12]], [(10 * S, True)])
        # One that came and wasn't felt, and one felt that never came.
        self.assertEqual([case["there"] for case in cases(PUSH, [4])[12]], [True, False])

    def test_a_line_begins_when_it_was_said_on_whatever_clock(self):
        line = lambda **body: chain.began(chain.Told(100 * S, "hearing/line", "hear", body))
        self.assertEqual(line(start_us=97 * S), 97 * S)
        self.assertEqual(line(start_us=4 * S, sound={"for_ms": 2000}), 97 * S)
        self.assertEqual(line(start_us=900 * S), 100 * S)

    def test_what_it_senses_breaks_where_it_breaks(self):
        face = lambda *ids: {"faces": [{"id": i} for i in ids]}
        def told(at, faces=("f1",), stand="standing", co2=640, **more):
            return at, "world/state", "lamp_world", {"signals": {"faces": face(*faces)}, "self": {"posture": {"stand": stand}}, "air": {"co2_ppm": co2}, **more}
        rows = [(n * .1, "camera/image", "eyes", {}) for n in range(620)]
        rows += [(n * .2, "humans/faces/tracked", "eyes", face("f1") if n < 150 else face()) for n in range(310)]
        rows += [(n, "body/posture", "posture", {"stand": "standing"}) for n in range(62)] + [(n * 5, "air/state", "air", {"co2_ppm": 640}) for n in range(13)]
        rows += [(n, "ears/classes", "ears", {"scores": {"laughter": 0.95 if n == 40 else 0.0}, "own_voice": "clear"}) for n in range(62)]
        heard = lambda n: {"heard": {"laughed_ms_ago": (n - 40) * 1000}} if n >= 40 else {}
        rows += [told(n + .5, ("f1",) if n < 30 else (), **heard(n)) for n in range(62)]
        def follow(these):
            messages = bus(these)
            cases = chain.cases_of(messages, [], 0)[13]
            self.assertEqual(len(cases), 1)
            return chain.follow(13, messages, cases[0])
        self.breaks(13, follow(rows))
        hole = lambda topic, a, z: [m for m in rows if m[1] != topic or not a < m[0] < z]
        self.breaks(13, follow(hole("camera/image", 20, 23)), "the pictures come without a gap")
        world = lambda change: [change(m) if m[1] == "world/state" else m for m in rows]
        put = lambda m, **new: (*m[:3], {**m[3], **new})
        self.breaks(13, follow(world(lambda m: put(m, signals={"faces": face("f1")}))), "the faces in them are in the world, and those gone aren't")
        self.breaks(13, follow(world(lambda m: put(m, heard={}))), "a laugh is in the world")
        self.breaks(13, follow(world(lambda m: put(m, air={}))), "the air is in the world")
        self.breaks(13, follow(world(lambda m: put(m, self={"posture": {"stand": "folded"}}))), "how it stands is in the world")
        # The senses were shut: what they don't give shows nothing.
        self.assertEqual(follow(world(lambda m: put(m, privacy="closed")))[0][0], chain.UNSEEN)

    def test_a_lines_sound_breaks_where_it_breaks(self):
        rows = [(n * .02, f"{mic}/audio", "voice", {}) for n in range(1000) for mic in ("mic1", "mic2")]
        rows += [(12, "hearing/line", "hear", {"line": "l1", "final": True, "words": "what day is it", "start_us": 10 * S}), world(30)]
        def follow(these):
            messages = bus(these)
            return chain.follow(15, messages, chain.cases_of(messages, None, 0)[15][0])
        self.breaks(15, follow(rows))
        hole = lambda topic, a, z: [m for m in rows if m[1] != topic or not a < m[0] < z]
        self.breaks(15, follow(hole("mic1/audio", 9.6, 9.8)), "the first microphone's sound is whole, from half a second before it to its last word")
        self.breaks(15, follow(hole("mic2/audio", 11, 11.2)), "the second's too")
        self.breaks(15, follow(hole("mic2/audio", 13, 15)))

    def test_a_look_breaks_where_it_breaks(self):
        rows = [(9, "hearing/line", "hear", {"line": "l1", "final": True, "words": "what is this"}), (9.5, "camera/image", "eyes", {}),
                (10, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True, "says": ["d1-s1"]}),
                (10.1, "camera/glimpse/done", "eyes", {"unit": "pai-mind.service", "status": "ok"}), end(14, "speak", "d1-s1"), world(40)]
        def follow(these):
            messages = bus(these)
            return chain.follow(16, messages, chain.cases_of(messages, None, 0)[16][0])
        self.breaks(16, follow(rows))
        self.breaks(16, follow([(8, *m[1:]) if m[1] == "camera/image" else m for m in rows]), "the picture is younger than a second")
        self.breaks(16, follow([m for m in rows if m[0] != 14] + [end(14, "speak", "d1-s1", "stopped")]), "what it sees is said, to its end")

    def test_a_skill_asked_of_the_tasks_breaks_where_it_breaks(self):
        ask = (10, "tasks/request", "mind", {"id": "d1-a1", "from": "talk", "skill": "tea", "words": "make the tea game", "cause": "l1"})
        rows = [(9.9, "act/turns", "act", {"id": "d1-a1", "cause": "l1", "from": "talk", "kind": "skill", "turn": "given"}), ask,
                (10.2, "tasks/progress", "tasks", {"tasks": [{"id": 1, "status": "started", "ask": "d1-a1"}]}), world(40)]
        def follow(these):
            messages = bus(these)
            return chain.follow(17, messages, next(case for case in chain.cases_of(messages, None, 0)[17] if case["id_of"] == "d1-a1"))
        self.breaks(17, follow(rows))
        self.breaks(17, follow(rows + [(10.1, *ask[1:])]), "one request for one ask")
        self.breaks(17, follow([m for m in rows if m is not ask] + [(*ask[:3], {**ask[3], "id": "other"})]),
                    "one request for one ask", "with who asked and what for")
        self.breaks(17, follow([m for m in rows if m is not ask] + [(*ask[:3], {k: v for k, v in ask[3].items() if k != "cause"})]), "with who asked and what for")
        self.breaks(17, follow([(*m[:3], {"tasks": [{"id": 1, "status": "started"}]}) if m[1] == "tasks/progress" else m for m in rows]), "the tasks take it, under that ask")

    def test_memorys_pages_break_where_they_break(self):
        rows = [(1, "memory/week", "memory", {"days": []}), (2, "memory/people/p_0123", "memory", {"about": []}),
                (9, "hearing/line", "hear", {"line": "l1", "final": True, "words": "how was my week"}),
                (10, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True}), world(40)]
        def follow(these):
            messages = bus(these)
            return chain.follow(18, messages, chain.cases_of(messages, None, 0)[18][0])
        self.breaks(18, follow(rows))
        self.breaks(18, follow([(20, *m[1:]) if m[1] == "memory/week" else m for m in rows]), "the days before are told")
        self.assertEqual(follow([(*m[:2], "mind", m[3]) if m[1].startswith("memory/people") else m for m in rows])[1][0], chain.OLD)

    def test_its_name_is_heard_as_the_lamp_takes_it(self):
        first = "its name is heard, by the sound"
        name = lambda **said: called(but(CALL, "name/heard", **said))
        self.assertEqual([name(score=score)[0][0] for score in (0.95, 0.5)], [chain.RIGHT, chain.WRONG])
        self.breaks(4, name(rising=True), first)
        # Nearly its name is its name when the words say so too, and the verdict tells that it was taken so.
        named = but(CALL, "call/verdict", called={"open": True, "why": "name"})
        for messages, right in ((but(named, "name/heard", score=0.85), True), (but(but(named, "call/verdict", called={"open": True, "why": "for_me"}), "name/heard", score=0.85), False)):
            self.assertEqual(called(messages)[0][0] == chain.RIGHT, right)

    def test_a_lamp_muted_meanwhile_shows_nothing_of_its_words(self):
        silent = [m for m in CALL if m[1] not in ("voice/line", "voice/state", "act/progress")]
        self.assertIn((chain.WRONG, "nothing said"), called(silent, topics={m[1] for m in CALL}))
        muted = called(silent + [(11.5, "voice/mute", "speak", {"muted": True})], topics={m[1] for m in CALL})
        self.assertFalse([why for how, why in muted if how == chain.WRONG and why in ("nothing said", "never", "no end told")])

    def test_a_look_up_breaks_where_it_breaks(self):
        rows = [(9, "hearing/line", "hear", {"line": "l1", "final": True, "words": "who won"}),
                (10, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": False}),
                (14, "search/ask/done", "search", {"unit": "pai-mind.service", "status": "ok"}),
                (16, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True, "says": ["d1-s1", "d1-s2"]}),
                end(15, "speak", "d1-s1"), end(20, "speak", "d1-s2"), world(40)]
        def follow(these):
            messages = bus(these)
            return chain.follow(14, messages, chain.cases_of(messages, None, 0)[14][0])
        self.breaks(14, follow(rows))
        self.breaks(14, follow([(*m[:3], {**m[3], "status": "failed"}) if m[1] == "search/ask/done" else m for m in rows]), "the search answers")
        self.breaks(14, follow([m for m in rows if m[0] != 20] + [end(13, "speak", "d1-s2")]), "what it found is said, to its end")
        self.assertEqual(follow([m for m in rows if m[1] != "hearing/line"])[0][0], chain.UNSEEN)
        # The answer may have a turn of its own; when the thinking says it, it isn't the talk's.
        asked = [m for m in rows if m[1] in ("hearing/line", "search/ask/done", "world/state") or m[0] == 10] + [end(1, "speak", "before")]
        own = lambda cause, status="done": asked + [(18, "mind/decision", "mind", {"id": "d2", "cause": "moment", "cause_id": cause, "said": True, "says": ["d2-s1"]}),
                                                    end(22, "speak", "d2-s1", status)]
        self.breaks(14, follow(own("found-1-0-9")))
        for messages, why in ((own("85cf-1"), "the thinking says it, not the talk"), (own("found-1-0-9", "stopped"), "cut, with nobody speaking"), (asked, "nothing said after it")):
            self.assertEqual(follow(messages)[2], (chain.WRONG, why))
        after = [(22.5, "hearing/line", "hear", {"line": "l2", "final": True, "words": "thanks", "start_us": 22 * S})]
        self.breaks(14, follow(own("found-1-0-9", "stopped") + after))

    def test_its_own_words_break_where_they_break(self):
        self.breaks(3, thought(without(OWN, "thought/step") + [(1, "thought/step", "thought", {"id": "t0"})]), "one step chooses it")
        self.breaks(3, thought(without(OWN, "hearing/turn", lambda b: b["state"] == "ended")), "not over anybody's words")
        self.breaks(3, thought(OWN + [end(13.5, "speak", "t1-0")]), "one end for the ask")
        self.breaks(3, thought([(a - 5 if t == "world/state" and a < 10 else a, t, w, b) for a, t, w, b in OWN]), "it knows the world as it is")

    def test_a_line_with_no_name(self):
        line = [(10, "hearing/line", "hear", {"line": "l3", "final": True, "words": "nice weather"}),
                (10, "act/request", "expression", {"id": "called-2", "cause": "called", "from": "expression", "action": {"kind": "light", "args": {"line": "l3"}}}),
                (10, "call/verdict", "call", {"line": "l3", "called": {"open": False}, "settled": True}),
                (1, "act/turns", "act", {"id": "x"}), (1, "act/progress", "act", {"id": "x"}),
                (11, "mind/decision", "mind", {"id": "d5", "cause": "line", "cause_id": "l3", "said": False})]
        case = {"line": "l3", "from": 10 * S, "until": 30 * S, "id": "a line"}
        follow = lambda rows: chain.follow(5, bus(rows), case)
        self.breaks(5, follow(line), "not for the lamp: no light lifts for it")
        self.breaks(5, follow(without(line, "act/request") + [(1, "act/request", "gate", {})]))
        self.breaks(5, follow(but(line, "mind/decision", said=True)), "not for the lamp: no word. For the lamp: the talk, once",
                    "not for the lamp: no light lifts for it")
        ours = but(line, "call/verdict", called={"open": True})
        self.breaks(5, follow(ours))
        self.breaks(5, follow(but(ours, "mind/decision", cause_id="another")), "not for the lamp: no word. For the lamp: the talk, once")

    def test_a_tool(self):
        rows = [(9, "hearing/line", "hear", {"line": "l1", "final": True, "words": "set a timer"}),
                (10, "act/turns", "act", {"id": "d1-a1", "cause": "l1", "from": "talk", "kind": "call", "turn": "given"}),
                end(10.1, "schedule", "d1-a1", kind="timer"),
                (10.2, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True}),
                (10.2, "act/turns", "act", {"id": "d1-s1", "cause": "d1", "from": "talk", "kind": "talk", "turn": "given"}),
                (10.3, "voice/state", "speak", {"state": "speaking"}),
                (12, "voice/line", "speak", {"ask": "d1-s1", "text": "Done."}), world(12, "d1-a1")]
        follow = lambda these: chain.follow(6, bus(these), {"id_of": "d1-a1", "from": 10 * S, "id": "a tool"})
        self.breaks(6, follow(rows))
        self.breaks(6, follow(without(rows, "mind/decision") + [(1, "mind/decision", "mind", {"id": "d0"})]), "the talk asks for it, for somebody's line")
        self.breaks(6, follow(but(rows, "act/progress", status="failed")), "the program that keeps it does it")
        self.breaks(6, follow([(11 if t == "act/progress" else at, t, by, b) for at, t, by, b in rows]), "\"done\" is said once it is done")

    def test_a_timer_that_is_due(self):
        told = lambda at, n: (at, "schedule/due", "schedule", {"pending": n, **({"oldest": {"id": 1, "delivery": 1, "late_by_ms": 0}} if n else {})})
        rows = [told(10, 1), (10.1, "act/turns", "act", {"id": "due-x-1-1-5", "from": "talk", "kind": "talk", "turn": "given"}),
                (10.5, "mind/decision", "mind", {"id": "d7", "cause": "moment", "cause_id": "due-x-1-1-5", "said": True, "says": ["d7-s1"]}),
                (10.6, "voice/state", "speak", {"state": "speaking"}), end(13, "speak", "d7-s1", cause="d7"),
                end(13, "act", "due-x-1-1-5"), told(13.5, 0), world(13.6, "due-x-1-1-5")]
        def follow(these):
            messages = bus(these)
            dues = [m for m in messages.of["schedule/due"] if m.body.get("oldest")]
            return chain.follow(9, messages, {"item": (1, 1), "told": dues, "from": 10 * S, "id": "due"})
        self.breaks(9, follow(rows))
        self.breaks(9, follow([(at + 11 if topic == "voice/state" else at, topic, by, body) for at, topic, by, body in rows]), "it begins within 10 s of its time")
        self.breaks(9, follow(without(rows, "schedule/due", lambda b: not b["pending"])), "the schedule knows it was told")
        # Let go by the talk and no longer due: told with something else, and no topic says with what.
        let_go = but(rows, "mind/decision", said=False, says=[])
        self.assertEqual([how for how, _ in follow(let_go)][2:5], [chain.UNSEEN] * 3)

    def test_a_hand_on_it(self):
        rows = [(10, "controls/touch", "controls", {"session_id": "s", "contact_id": 1, "name": "head", "enabled": True, "gesture": "touch"}),
                (10.1, "world/state", "lamp_world", {"touch": {"kind": "touch", "ms_ago": 90}}),
                (10.1, "act/request", "expression", {"id": "e1", "from": "expression", "action": {"kind": "light", "what": "warm"}}),
                (10.1, "act/turns", "act", {"id": "e1", "kind": "light", "turn": "given"}),
                end(10.2, "light", "e1", "started", "light"), end(12, "light", "e1", kind="light")]
        follow = lambda these: chain.follow(2, bus(these), {"touch": bus(these).of["controls/touch"][0], "from": 10 * S, "id": "touch"})
        self.breaks(2, follow(rows))
        self.breaks(2, follow([(at + 3 if topic == "act/request" else at, topic, by, body) for at, topic, by, body in rows])[:3],
                    "its mood answers through the shared action, within a second")
        self.breaks(2, follow(rows[:-1]), "one end for every ask")
        self.assertEqual(len(chain.cases_of(bus(rows + [world(30)]), None, 0)[2]), 1)

    def test_work_for_the_agent(self):
        def told(at, status, **more):
            return (at, "tasks/progress", "tasks", {"store_id": "s", "tasks": [{"id": 1, "status": status, "ask": "d1-a1", "cause": "l1", "goal": "g", **more}]})
        goes = lambda at, many: (at, "world/state", "lamp_world", {"tasks_running": many})
        rows = [(1, "tasks/progress", "tasks", {"store_id": "s", "tasks": []}), (10, "act/turns", "act", {"id": "d1-a1", "kind": "call", "turn": "given"}),
                end(10.5, "tasks", "d1-a1", kind="work"), told(10.5, "started"), goes(11, 1), told(40, "done", untold=2), goes(40.5, 0),
                (41, "mind/decision", "mind", {"id": "d2", "cause": "moment", "cause_id": "work-0a1b2c3d-1-2-9", "said": True, "says": ["d2-s1"]}),
                end(43, "speak", "d2-s1"), told(43.5, "done"), world(60)]
        def follow(these):
            messages = bus(these)
            return chain.follow(7, messages, chain.cases_of(messages, None, 0)[7][0])
        self.breaks(7, follow(rows))
        self.breaks(7, follow([m for m in rows if m[0] != 43.5]), "the tasks know it was told")
        self.breaks(7, follow([m for m in rows if m[0] != 10.5 or m[1] != "act/progress"]), "the ask has one end: handed over")
        self.breaks(7, follow(without(rows, "world/state", lambda b: b.get("tasks_running") == 0) + [goes(40.5, 1)]), "the world tells that it goes on, and that it is over")
        self.breaks(7, follow(rows + [(50, "mind/decision", "mind", {"id": "d3", "cause": "moment", "cause_id": "work-0a1b2c3d-1-2-9", "said": True, "says": ["d3-s1"]}),
                                      end(52, "speak", "d3-s1")]), "the talk words what came of it, once")

    def test_memory_around_an_answered_line(self):
        done = lambda at, what: (at, f"memory/{what}/done", "memory", {"unit": "pai-mind.service", "status": "ok"})
        rows = [(9, "hearing/line", "hear", {"line": "l1", "final": True, "words": "call me Captain"}), done(9.1, "recall"), done(9.5, "remember"),
                (9.6, "memory/today", "memory", {"asked": [1]}), (10, "mind/decision", "mind", {"id": "d1", "cause": "line", "cause_id": "l1", "said": True}),
                done(14, "remember"), world(40)]
        def follow(these):
            messages = bus(these)
            return chain.follow(8, messages, chain.cases_of(messages, None, 0)[8][0])
        self.breaks(8, follow(rows))
        self.breaks(8, follow([m for m in rows if m[0] != 14]), "what was said is kept, and a forget isn't")
        forgets = [(at, topic.replace("remember", "forget") if at == 9.5 else topic, by, body) for at, topic, by, body in rows]
        self.breaks(8, follow([m for m in forgets if m[0] != 14]))
        self.breaks(8, follow(forgets))
        self.breaks(8, follow(forgets + [(9.5, "memory/forgot_one", "memory", {"forgot": "x"})]), "what was said is kept, and a forget isn't")
        self.breaks(8, follow([(20 if m[1] == "memory/today" else m[0], *m[1:]) for m in rows]), "a wish or a forget: memory tells the talk and the thinking what it holds now")
        late = [(12 if m[0] == 9.1 else m[0], *m[1:]) for m in rows]
        self.breaks(8, follow(late), "the talk has memory before it answers")

    def test_another_program_or_none_told_is_never_right(self):
        self.assertEqual(called(but(CALL, "voice/line", signed="voice"))[8], (chain.OLD, "by voice"))
        nameless = [(at, topic, None, body) for at, topic, _, body in CALL]
        self.assertEqual(called(nameless)[8][0], chain.UNNAMED)
        # A topic the recording never took is unseen, not missing.
        self.assertEqual(called(without(CALL, "mind/decision"))[5], (chain.UNSEEN, "no mind/decision in here"))

    def test_a_scene_tells_what_was_said(self):
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".scene", delete=False) as out:
            out.write("# a day\n0:10 say Hey Lamp, what day is it?\n1:12.5 stop sound\n80 say nice weather\n")
        try:
            self.assertEqual([(at, kind) for at, kind, _ in chain.scene_lines(out.name)], [(10, "call"), (72.5, "cut"), (80, "said")])
        finally:
            os.unlink(out.name)


if __name__ == "__main__":
    unittest.main()
