"""chain.py's own tests, on made-up messages: a right chain is right, and each single break is found at its own step."""
import copy
import json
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
    (10, "gate/hold", "gate", {"scopes": ["move"], "why": "maybe_stop"}),
    (10.2, "hearing/heard", "hear", {"until_us": 10 * S}),
    (10.4, "stop/settled", "mind", {"until_us": 10 * S}),
    (10.5, "act/request", "gate", {"id": "stop-1", "from": "gate", "action": {"kind": "stop", "what": "said"}}),
    (10.5, "gate/hold", "gate", {"scopes": ["all"], "why": "stop"}),
    end(10.55, "speak", "d2-s1", "stopped", by="person", cause="d2"),
    (10.55, "voice/state", "speak", {"state": "resting"}),
    world(10.7, "d2-s1"),
    world(30, "d2-s1"),
]
# A hand on the head while it speaks: the same as a "stop" but for how it came.
TAP = [m for m in STOP if m[1] not in ("stop/heard", "act/request", "gate/hold", "hearing/heard", "stop/settled")] + [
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
    end(11.2, "speak", "d3-s1", "started"),
    (11.2, "voice/state", "speak", {"state": "speaking"}),
    (12.9, "voice/line", "speak", {"by": "lamp", "text": "Your tea is ready.", "ask": "d3-s1"}),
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
        # Another voice begins and goes on for 5 s: the lamp waits for it, and asks again where it found no gap.
        other = lambda for_ms, closed: (closed, "hearing/line", "hear", {"line": "l9", "final": True, "start_us": int(11.3 * S), "sound": {"for_ms": for_ms}})
        speaks = "it begins within 4 s"
        wrong = lambda steps: [chain.FLOWS[4][1][n][0] for n, (how, _) in enumerate(steps) if how == chain.WRONG]
        self.assertNotIn(speaks, wrong(called(late + [other(5000, 16.3)])))
        self.assertIn(speaks, wrong(called(late + [other(300, 16.3)])), "their line stayed open for 5 s after their last word")
        again = CALL + [(11.4, "act/turns", "act", {"id": "d1-s0", "cause": "d1", "from": "talk", "kind": "talk", "turn": "given"}),
                        end(11.9, "act", "d1-s0", "stopped", cause="d1", why="expired", began=False)]
        self.assertNotIn("it speaks to its end", wrong(called(again)))
        self.breaks(4, called(but(CALL, "act/progress", so=lambda b: b["kind"] == "speech", status="stopped", why="expired", began=False)), "it speaks to its end")
        # They went on speaking 2.5 s after it, or 5 s.
        begins = [step for step, _ in chain.FLOWS[4][1]].index("it begins within 4 s")
        silent = without(CALL, "voice/state")
        def went_on(at):
            more = {"line": "l2", "final": True, "words": "and tomorrow", "start_us": int(at * S)}
            case = {"from": 10 * S, "to": 11 * S, "until": int((at + 2) * S), "words": "Hey Lamp, what day is it?", "spoken": [], "id": ""}
            return chain.follow(4, bus(silent + [(1, "voice/state", "voice", {"state": "resting"}), (at + 2, "hearing/line", "hear", more), world(40)]), case)[begins]
        self.assertEqual((went_on(13.5), went_on(16)), ((chain.NOTHING, "they spoke again first"), (chain.WRONG, "never")))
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
        # Hours later, with no line in between: a hello, and no second answer.
        later = lambda m, at: (at, *m[1:])
        case = {"from": 10 * S, "to": 11 * S, "until": 9100 * S, "words": "Hey Lamp, what day is it?", "spoken": [10 * S], "id": ""}
        self.assertEqual(chain.follow(4, bus(CALL + [later(ask, 9000), later(turn, 9000), end(9003, "act", "t9-0"), world(9010)]), case)[6][0], chain.RIGHT)
        self.assertEqual(chain.follow(4, bus(CALL + [later(ask, 20), later(turn, 20), end(23, "act", "t9-0"), world(9010)]), case)[6][0], chain.WRONG)
        # What the shared action passed over was never a second answer.
        self.breaks(4, called(CALL + [ask, (12, "act/turns", "act", {**turn[3], "turn": "passed"})]))
        self.breaks(4, called(CALL + [(14, "mind/decision", "mind", {"id": "d9", "cause": "line", "cause_id": "l1", "said": False})]), "the talk takes it, once")
        # Given up unsaid, as they went on after a pause: they got one answer.
        self.breaks(4, called(CALL + [(11, "mind/decision", "mind", {"id": "d9", "cause": "line", "cause_id": "l1", "said": False, "quiet": "unsaid"})]))

    def test_words_a_person_cut_are_no_fault_and_words_it_cut_itself_are(self):
        cut = but(CALL, "act/progress", so=lambda b: b["kind"] == "speech", status="stopped", by="person")
        self.assertEqual(called(cut)[10][0], chain.WRONG)
        case = {"from": 10 * S, "to": 11 * S, "until": 30 * S, "words": "Hey Lamp, what day is it?", "spoken": [10 * S, int(12.5 * S)], "id": ""}
        self.assertEqual(chain.follow(4, bus(cut), case)[10][0], chain.RIGHT)
        # Theirs, and told as the action layer's own.
        other = but(cut, "act/progress", so=lambda b: b["kind"] == "speech", by="pai-act")
        self.assertEqual(chain.follow(4, bus(other), case)[10], (chain.WRONG, "a person cut it, and its end names another"))

    def test_a_stop_breaks_where_it_breaks(self):
        self.breaks(1, stopped(without(STOP, "gate/hold") + [(1, "gate/hold", "gate", {"scopes": []})]), "the gate holds the lamp still")
        nobody = [(at, topic, by, {key: value for key, value in body.items() if key != "by"}) for at, topic, by, body in STOP]
        self.breaks(1, stopped(nobody), "the cut words have one end, by a person")
        self.breaks(1, stopped(without(STOP, "act/request") + [(1, "act/request", "thought", {})]), "the gate asks one stop for it")
        self.breaks(1, stopped(STOP + [(11, "act/request", "gate", {"id": "stop-2", "from": "gate", "action": {"kind": "stop", "what": "said"}})]), "the gate asks one stop for it")
        # "Wait": nothing is held, and the gate keeps that somebody said it until somebody speaks to the lamp.
        wait = lambda *kept: chain.follow(1, bus([m for m in but(STOP, "act/request", action={"kind": "stop", "what": "wait"}) if not (m[1] == "gate/hold" and m[3]["why"] == "stop")] + [
            (t, "gate/hold", "gate", {"scopes": [], "told_to_wait": told}) for t, told in kept]), {"from": 10 * S, "until": 30 * S, "word": "pause", "id": "a wait"})
        self.breaks(1, wait((10.5, {"line": "l1"}), (20, {"line": "l1"})))
        self.breaks(1, wait((10.5, {"line": "l1"}), (20, None)), "the gate holds the lamp still")
        self.breaks(1, wait((12, {"line": "l1"})), "the gate holds the lamp still", "what the word was is settled, and its hold ends by that alone")
        # How its hold ends: by what is known, never by a clock.
        settled = "what the word was is settled, and its hold ends by that alone"
        self.breaks(1, stopped(but(STOP, "hearing/heard", until_us=9 * S)), "the ears tell that they are past the word")
        self.breaks(1, stopped(but(STOP, "stop/settled", until_us=9 * S)), settled)
        self.breaks(1, stopped(STOP + [(10.3, "gate/hold", "gate", {"scopes": []})]), settled)
        # That it held nothing, told in the very moment before it held, lets nothing go.
        self.breaks(1, stopped([(10, "gate/hold", "gate", {"scopes": []})] + STOP))
        self.breaks(1, stopped([(12, *m[1:]) if m[1] == "gate/hold" and m[3]["why"] == "stop" else m for m in STOP]), settled)
        self.breaks(1, stopped(STOP + [end(12, "body", "m1", "started", "move", cause="t1")]), "no move goes on or begins")
        self.breaks(1, stopped(STOP + [(13, "voice/state", "speak", {"state": "speaking"})]), "nothing is said again until somebody speaks")
        due = (12.9, "act/turns", "act", {"id": "due-1-7-1-0", "cause": "due", "from": "schedule", "kind": "talk", "turn": "given"})
        told = [due, (13, "voice/state", "speak", {"state": "speaking"}),
                (13, "mind/decision", "mind", {"id": "d7", "cause": "moment", "cause_id": "due-1-7-1-0", "said": True, "says": ["d7-s1"]}), end(14, "speak", "d7-s1", cause="d7")]
        self.breaks(1, stopped(STOP + told))
        # Its own words alone: what it says after them is said again.
        self.breaks(1, stopped(STOP + told + [(14.5, "voice/state", "speak", {"state": "speaking"})]), "nothing is said again until somebody speaks")
        self.breaks(1, stopped(STOP + [(13.5, *due[1:]), (13, "voice/state", "speak", {"state": "speaking"})]), "nothing is said again until somebody speaks")

    def test_a_stop_in_words_is_a_stop_and_no_question(self):
        rows = [(9, "voice/state", "speak", {"state": "speaking"}), (10, "hearing/line", "hear", {"line": "l1", "final": True, "words": "Hey Lamp, stop."}),
                (10, "call/verdict", "call", {"line": "l1", "kind": "stop", "settled": True, "called": {"open": False}}),
                (10, "gate/hold", "gate", {"scopes": ["speak", "move"]}), (10.2, "voice/state", "speak", {"state": "resting"}), world(30)]
        cases = chain.cases_of(bus(rows), [chain.Said(10 * S, 10 * S, "Hey Lamp, stop.", sounded=True)], 0)
        self.assertEqual((len(cases[1]), len(cases[4]), len(cases[5])), (1, 0, 0))
        # Nobody heard its sound: on a lamp that is the fault itself, and a scene had no sound to hear.
        self.assertEqual(chain.follow(1, bus(rows + [(1, "stop/heard", "stop", {})]), cases[1][0])[0], (chain.WRONG, "only by its words"))
        scene = bus(rows + [(1, "stop/heard", "stop", {})])
        scene.scene = True
        self.assertEqual(chain.follow(1, scene, chain.cases_of(scene, [chain.Said(10 * S, 10 * S, "Hey Lamp, stop.", sounded=False)], 0)[1][0])[0][0], chain.UNSEEN)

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
        # Nor does one on its last word, which the gate asks no stop for. One it should have asked for is missed.
        no_stop = lambda over: [m for m in without(TAP, "act/request", lambda b: (b.get("action") or {}).get("kind") == "stop")
                                if m[1] != "voice/state"] + [(9, "voice/state", "voice", {"state": "speaking"}), (over, "voice/state", "voice", {"state": "resting"})]
        self.assertEqual(cases(sorted(no_stop(10.1), key=lambda m: m[0]), None)[11], [])
        # Told late, it came while the lamp still spoke, however short a time was left when it was told (Rebrand, 27 Dec).
        def told_at(told, over):
            rows = [(told, *m[1:]) if m[1] == "controls/touch" and m[3]["gesture"] == "touch" else m for m in no_stop(over)
                    if m[1] != "controls/touch" or m[3]["gesture"] == "touch"]
            rows += [(1, "act/request", "gate", {"id": "x"})] + [(9 + k / 10, "voice/state", "voice", {"state": "speaking"}) for k in range(1, int((over - 9) * 10))]
            rows = sorted(rows, key=lambda m: m[0])
            return [tapped(rows) for case in cases(rows, None)[11]]
        self.assertEqual(told_at(10.05, 10.1), [])
        self.assertEqual([steps[0] for steps in told_at(10.45, 10.5)], [(chain.WRONG, "told late")])
        self.assertEqual([steps[0][0] for steps in told_at(11.25, 11.3)], [chain.WRONG])
        self.assertEqual([steps[0][0] for steps in told_at(11.25, 11.0)], [chain.WRONG])
        self.assertEqual([steps[1][0] for steps in told_at(10.05, 11.4)], [chain.WRONG])
        self.assertEqual([case["from"] for case in cases(sorted(no_stop(11), key=lambda m: m[0]), None)[11]], [10 * S])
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
        AIR = {"pm2_5_ug_m3": 28.2, "inside_warm_lamp_base_humidity_percent": 28, "inside_warm_lamp_base_celsius": 37.6}
        def told(at, faces=("f1",), stand="standing", co2=640, **more):
            return at, "world/state", "lamp_world", {"signals": {"faces": face(*faces)}, "self": {"posture": {"stand": stand}}, "air": {"co2_ppm": co2, **AIR}, **more}
        rows = [(n * .1, "camera/image", "eyes", {}) for n in range(620)]
        rows += [(n * .2, "humans/faces/tracked", "eyes", face("f1") if n < 150 else face()) for n in range(310)]
        rows += [(n, "body/posture", "posture", {"stand": "standing"}) for n in range(62)] + [(n * 5, "air/state", "air", {"co2_ppm": 640, "pm2_5": 28.2, "humidity": 28.01, "temperature": 37.585}) for n in range(13)]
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
        # It folds for 1.4 s, and the world tells both at once and nothing in between: it was told, and over before the next word.
        fold = [(20, "folding"), (21, "folding"), (21.4, "standing")]
        folds = [m for m in rows if m[1] != "body/posture" and not (m[1] == "world/state" and 20 <= m[0] < 22)] + [(n, "body/posture", "posture", {"stand": "standing"}) for n in range(62) if not 20 <= n < 22]
        folds += [(at, "body/posture", "posture", {"stand": stand}) for at, stand in fold]
        both = [told(at + .01, stand=stand) for at, stand in fold[::2]]
        self.breaks(13, follow(sorted(folds + both, key=lambda m: m[0])))
        self.breaks(13, follow(sorted(folds + both[1:], key=lambda m: m[0])), "how it stands is in the world")
        # Told, and taken back while it is still so: within its second as it folds for 1.4 s, or as it stays folded.
        back = told(20.5, stand="standing")
        self.breaks(13, follow(sorted(folds + both + [back], key=lambda m: m[0])), "how it stands is in the world")
        stays = [m for m in rows if m[1] != "body/posture" and not (m[1] == "world/state" and 20 <= m[0] < 21)] + [(n, "body/posture", "posture", {"stand": "standing" if n < 20 else "folded"}) for n in range(62)]
        self.breaks(13, follow(sorted(stays + [told(20.01, stand="folded")], key=lambda m: m[0])), "how it stands is in the world")
        self.breaks(13, follow(world(lambda m: put(m, heard={}))), "a laugh is in the world")
        whole = "all of the air a person could ask for: dust, damp, warmth"
        self.breaks(13, follow(world(lambda m: put(m, air={}))), "the air is in the world", whole)
        self.breaks(13, follow(world(lambda m: put(m, air={"co2_ppm": 640, "feel": "fresh"}))), whole)
        # The dust is as high as the damp: one of the two lost, or the two taken for each other, is lost all the same.
        for gone in AIR:
            self.breaks(13, follow(world(lambda m: put(m, air={"co2_ppm": 640, **{k: v for k, v in AIR.items() if k != gone}}))), whole)
        self.breaks(13, follow(world(lambda m: put(m, air={"co2_ppm": 640, **AIR, "inside_warm_lamp_base_celsius": 28}))), whole)
        self.breaks(13, follow(world(lambda m: put(m, self={"posture": {"stand": "folded"}}))), "how it stands is in the world")
        # The air is told every 5 s, and each reading may be another one.
        turns = lambda n: 640 + int(n // 5)
        airs = [(*m[:3], {"co2_ppm": turns(m[0])}) if m[1] == "air/state" else m for m in rows]
        self.breaks(13, follow([put(m, air={"co2_ppm": turns(m[0])}) if m[1] == "world/state" else m for m in airs]))
        self.breaks(13, follow(airs), "the air is in the world")
        # The senses were shut: what they don't give shows nothing.
        self.assertEqual(follow(world(lambda m: put(m, privacy="closed")))[0][0], chain.UNSEEN)

    def test_a_lines_sound_breaks_where_it_breaks(self):
        rows = [(n * .02, topic, "sound", {}) for n in range(1000) for topic in ("mic2/over_voice", "mic2/audio")]
        rows += [(12, "hearing/line", "hear", {"line": "l1", "final": True, "words": "what day is it", "start_us": 10 * S}), world(30)]
        def follow(these):
            messages = bus(these)
            return chain.follow(15, messages, chain.cases_of(messages, None, 0)[15][0])
        self.assertEqual([how for how, _ in follow(rows)], [chain.RIGHT, chain.RIGHT])
        hole = lambda topic, a, z: [m for m in rows if m[1] != topic or not a < m[0] < z]
        words = "the sound for the words is whole, from half a second before the line to its last word"
        timing = "the signal used to tell who spoke and when is whole too"
        self.breaks(15, follow(hole("mic2/over_voice", 9.6, 9.8)), words)
        self.breaks(15, follow(hole("mic2/audio", 11, 11.2)), timing)
        self.breaks(15, follow(hole("mic2/audio", 13, 15)))
        # A diagnostic recording of the base cannot stand in for the head.
        base = [(n * .02, "mic1/audio", "ears", {}) for n in range(1000)]
        self.assertEqual([how for how, _ in follow(without(rows, "mic2/over_voice") + base)], [chain.UNSEEN, chain.RIGHT])
        self.assertEqual([how for how, _ in follow(without(rows, "mic2/audio") + base)], [chain.RIGHT, chain.UNSEEN])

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
        # Other work than a skill is asked for by a line, and names none. The thinking has only skills.
        self.breaks(17, follow([m for m in rows if m is not ask] + [(*ask[:3], {k: v for k, v in ask[3].items() if k != "skill"})]))
        self.breaks(17, follow([m for m in rows if m is not ask] + [(*ask[:3], {k: v for k, v in {**ask[3], "from": "thought"}.items() if k not in ("skill", "cause")})]), "with who asked and what for")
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
        self.breaks(4, name(score=0.5, rising=True), first)
        self.breaks(4, name(score=0.93, rising=True))
        self.breaks(4, name(score=0.95, is_the_name=False), first)
        self.breaks(4, name(score=0.85, is_the_name=True))
        # Nearly its name is its name when the words say so too, and the verdict tells that it was taken so.
        named = but(CALL, "call/verdict", called={"open": True, "why": "name"})
        for messages, right in ((but(named, "name/heard", score=0.85), True), (but(but(named, "call/verdict", called={"open": True, "why": "for_me"}), "name/heard", score=0.85), False)):
            self.assertEqual(called(messages)[0][0] == chain.RIGHT, right)

    def test_a_lamp_muted_meanwhile_shows_nothing_of_its_words(self):
        silent = [m for m in CALL if m[1] not in ("voice/line", "voice/state", "act/progress")]
        self.assertIn((chain.WRONG, "nothing said"), called(silent, topics={m[1] for m in CALL}))
        # Told by the gate, or by the old voice.
        by_gate = called(silent + [(11.5, "gate/muted", "gate", {"muted": True})], topics={m[1] for m in CALL})
        muted = called(silent + [(11.5, "voice/mute", "speak", {"muted": True})], topics={m[1] for m in CALL})
        self.assertEqual(by_gate, muted)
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

    # Reviewer 5's nine rows (8085396792) and what goes with them: each through `cases_of`, by what was really said.
    def judged(self, messages, *said, start=0):
        its = bus(messages + [world(60)])
        cases = chain.cases_of(its, [chain.Said(int(a * S), int(e * S), words, ours) for a, e, words, ours in said], start)
        return {flow: [(case, chain.follow(flow, its, case)) for case in rows] for flow, rows in cases.items()}

    def broken(self, judged, flow):
        return [chain.FLOWS[flow][1][n][0] for _, steps in judged[flow] for n, (how, _) in enumerate(steps) if how == chain.WRONG]

    ASKED = (9.5, 11, "Hey Lamp, what day is it?", True)

    def test_a_call_as_it_was_said(self):
        fine = self.judged(CALL, self.ASKED)
        self.assertEqual((self.broken(fine, 4), len(fine[4]), len(fine[5])), ([], 1, 0))
        # Other words than were said: compared with what was heard, it would be right.
        self.assertEqual(self.broken(self.judged(but(CALL, "hearing/line", words="Hey Lamp, what may is hid?"), self.ASKED), 4), ["the line is heard once, with the right words"])
        # Only a weak first sign of its name.
        self.assertEqual(self.broken(self.judged(but(CALL, "name/heard", score=0.5), self.ASKED), 4), ["its name is heard, by the sound"])
        # The words were over at 9.2 s, and the answer came at 14.9 s.
        slow = [(m[0] + 2.9 if m[0] >= 11.5 and m[1] != "world/state" else m[0], *m[1:]) for m in CALL]
        self.assertEqual(self.broken(self.judged([m for m in slow if m[1] != "world/state"] + [world(17, "d1-s1")], (7, 9.2, "Hey Lamp, what day is it?", True)), 4), ["it begins within 4 s"])

    def test_each_line_has_one_end_and_one_speaker(self):
        turn = lambda *states: [(t, "hearing/turn", "hear", {"line": "l1", "state": state, "since_us": int(t * S), **more}) for t, state, more in states]
        rest = without(CALL, "hearing/turn")
        whole = turn((9, "speaking", {}), (11, "pausing", {}), (11.2, "ended", {}), (11.3, "ended", {"words": True}))
        self.assertEqual(self.broken(self.judged(rest + whole, self.ASKED), 20), [])
        self.assertEqual(self.broken(self.judged(rest + whole + turn((12, "resumed", {})), self.ASKED), 20), ["it begins once, and nothing comes of it after its end"])
        self.assertEqual(self.broken(self.judged(rest + whole[:2], self.ASKED), 20), ["it ends"])
        # A radio that never stops: two questions in one line.
        self.assertEqual(self.broken(self.judged(rest + turn((9, "speaking", {}), (17, "ended", {"words": True})), self.ASKED, (14, 16, "hey lamp and tomorrow", True)), 20),
                         ["not only after somebody has said the next thing"])
        self.assertEqual(self.broken(self.judged(rest + turn((9, "speaking", {}), (9.8, "ended", {"words": True})), self.ASKED), 20), ["not in the middle of what somebody says"])
        self.assertEqual(self.broken(self.judged(rest + turn((9, "speaking", {}), (11.2, "ended", {"words": False})), self.ASKED), 20), ["its words come if it had any, and only then"])

    def test_each_of_its_lines_is_told_once_what_became_of_it(self):
        verdict = lambda line="l1", **more: (11, "call/verdict", "call", {"line": line, "called": {"open": False}, "settled": True, **more})
        decided = lambda i, line="l1", **more: (12, "mind/decision", "mind", {"id": i, "cause": "line", "cause_id": line, **more})
        its = lambda *rows: chain.what_became(bus(list(rows) + [world(60)]), "l1")[0]
        stop, open_ = verdict(kind="stop"), verdict(called={"open": True, "why": "name"})
        self.assertEqual((its(stop), its(stop, decided("d1", quiet="stop"))), (chain.WRONG, chain.RIGHT))
        self.assertEqual((its(open_), its(open_, decided("d1", said=True), decided("d1", said=True))), (chain.WRONG, chain.RIGHT))
        # Overtaken by a newer line, whose answer takes it along; one that nobody heard has both.
        self.assertEqual((its(open_, decided("d2", "l2", also=["l1"])), its(open_, decided("d1", quiet="unsaid"), decided("d2", "l2", also=["l1"]))), (chain.RIGHT, chain.RIGHT))
        self.assertEqual(its(open_, decided("d1"), decided("d2")), chain.WRONG)
        self.assertEqual(its(verdict()), chain.NOTHING)

    def test_two_people_and_the_silence_between_them(self):
        turn = lambda line, *states: [(t, "hearing/turn", "hear", {"line": line, "state": state, "since_us": int(t * S), **({"words": True} if state == "ended" else {})}) for t, state in states]
        words = lambda t, line, text: [(t, "hearing/line", "hear", {"line": line, "final": True, "words": text}), (t + 0.1, "call/verdict", "call", {"line": line, "called": {"open": False}, "settled": True})]
        # The list has the second voice begin at 12.5 s, and it sounds from 14.3 s: the first line ends in the silence between.
        two = ((9, 12, "did you eat the soup", False), (12.5, 17, "no I had some bread", False))
        apart = turn("l1", (10.4, "speaking"), (11.9, "pausing"), (13.2, "ended")) + words(13.3, "l1", two[0][2]) + turn("l2", (14.3, "speaking"), (16.8, "pausing"), (18.1, "ended")) + words(18.2, "l2", two[1][2])
        fine = self.judged(apart, *two)
        self.assertEqual((self.broken(fine, 20), self.broken(fine, 5)), ([], []))
        self.assertEqual([case["line"] for case, _ in fine[5]], ["l1", "l2"])
        one = turn("l1", (10.4, "speaking"), (11.9, "pausing"), (14.3, "resumed"), (18.1, "ended")) + words(18.2, "l1", two[0][2] + " " + two[1][2])
        mixed = self.judged(one, *two)
        self.assertEqual(self.broken(mixed, 20), ["not only after somebody has said the next thing"])
        self.assertEqual([steps[0] for _, steps in mixed[5]], [(chain.WRONG, "with somebody else's words")] * 2)

    def test_the_slide_is_a_sleep(self):
        senses = lambda t, why=None: (t, "gate/senses", "gate", {"open": why is None, "why": why})
        muted = lambda t, asleep=False, chosen=False: (t, "gate/muted", "gate", {"muted": asleep or chosen, "reason": "sleep" if asleep else None})
        rows = [senses(1), muted(1), muted(9), senses(10, "slide"), muted(10.1, True), muted(15, True), senses(20), muted(20.1), muted(21),
                (2, "hearing/turn", "hear", {"line": "l1", "state": "speaking"}), (2, "mind/decision", "mind", {"id": "d1", "cause": "line", "said": True})]
        judged = lambda rows: self.broken(self.judged(rows, self.ASKED), 21)
        self.assertEqual(judged(rows), [])
        self.assertEqual(judged([r for r in rows if r[0] not in (10.1, 15)]), ["closed: it is asleep within a second"])
        self.assertEqual(judged(rows + [(13, "hearing/turn", "hear", {"line": "l2", "state": "speaking"})]), ["closed: nothing new is heard"])
        self.assertEqual(judged(rows + [(13, "mind/decision", "mind", {"id": "d2", "cause": "line", "said": True})]), ["closed: no line is answered"])
        begun, back = [(at, "mind/decision", "mind", {"id": "d2", "cause": "line", "said": said, "quiet": quiet}) for at, said, quiet in ((13, True, None), (13.01, False, "cut"))]
        self.assertEqual(judged(rows + [begun, back]), [])
        self.assertEqual(judged(rows + [(12.9, *back[1:]), begun]), ["closed: no line is answered"])
        self.assertEqual(judged([r for r in rows if r[0] < 20] + [senses(20), muted(20.1, True), muted(21, True)]), ["opened: awake within a second, but for a person's own mute"])
        self.assertEqual(judged(rows + [muted(12), muted(12.1, True)]), ["asleep and awake once each, not to and fro"])
        # Shaken, it is open for less than a second: awake in it or not yet, and never still awake in the next one.
        shaken = [senses(20.4, "slide"), muted(20.5, True), senses(25), muted(25.1)]
        self.assertEqual(judged([r for r in rows if r[0] != 21] + shaken), [])
        self.assertEqual(judged([r for r in rows if r[0] not in (20.1, 21)] + shaken), [])
        self.assertEqual(judged([r for r in rows if r[0] != 21] + [r for r in shaken if r[0] != 25.1]), ["opened: awake within a second, but for a person's own mute"])
        # For a moment nobody can tell where it stands: no opening.
        self.assertEqual(judged(rows + [senses(14, "unknown"), senses(14.02, "slide")]), [])
        own = [muted(1, chosen=True), muted(9, chosen=True)]
        self.assertEqual(judged(own + [r for r in rows if r[1] != "gate/muted" or 9 < r[0] < 20] + [muted(20.1, chosen=True)]), [])
        self.assertEqual(judged(own + [r for r in rows if r[1] != "gate/muted" or r[0] > 9]), ["opened: awake within a second, but for a person's own mute"])

    def test_a_wish_stands_on_the_page_once(self):
        asked = lambda *texts: [(3, "memory/today", "memory", {"asked": [{"id": n, "text": t} for n, t in enumerate(texts)]})]
        case = {"from": 5 * S, "id": "an answer"}
        last = lambda rows: chain.follow(18, bus(rows), case)[-1]
        self.assertEqual(last(asked("Speak softly after nine.", "Call me Bo."))[0], chain.RIGHT)
        self.assertEqual(last(asked("Speak softly after nine.", "speak softly after nine"))[1], "the same wish twice")

    def test_after_the_minds_no_no_talk_is_open(self):
        world = lambda t, is_open: (t, "world/state", "lamp_world", {"conversation_open": is_open})
        rows = [world(7, False), (9, "hearing/turn", "hear", {"line": "l3", "state": "speaking"}), (9.4, "name/heard", "name", {"score": 0.95}), world(9.6, True),
                (10, "hearing/line", "hear", {"line": "l3", "final": True, "words": "you just say hey lamp"}),
                (10.2, "call/verdict", "call", {"line": "l3", "called": {"open": False}, "settled": True})]
        case = {"line": "l3", "from": 10 * S, "until": 30 * S, "id": "a line"}
        last = lambda rows: chain.follow(5, bus(rows), case)[-1]
        self.assertEqual(last(rows + [world(11, True)])[-1], "a talk is open after the no")
        self.assertEqual(last(rows + [world(11, False)])[-1], "")
        self.assertEqual(last(but(rows, "world/state", conversation_open=True) + [world(11, True)])[-1], "a talk was open before it")

    def test_a_decision_with_no_list_says_what_was_asked_for_under_its_id(self):
        rows = [(1, "act/turns", "act", {"id": "x-1", "cause": "d1", "kind": "talk", "turn": "given"}), (1, "act/turns", "act", {"id": "x-2", "cause": "d1", "kind": "light", "turn": "given"})]
        told = lambda **body: bus(rows + [(1, "mind/decision", "mind", {"id": "d1", "said": True, **body})]).of["mind/decision"][0].body.get("says")
        self.assertEqual((told(), told(says=["d1-s1"])), (["x-1"], ["d1-s1"]))

    def test_a_line_read_again_is_one_line(self):
        first = but(CALL, "hearing/line", words="Hey Lamp, what may is hid?", again="coming")
        again = lambda how, **more: [(11.4, "hearing/line", "hear", {"line": "l1", "final": True, "again": how, **more})]
        better = again("better", words="Hey Lamp, what day is it?")
        self.assertEqual(self.broken(self.judged(first + better + better, self.ASKED), 4), [])
        self.assertEqual(self.broken(self.judged(first + again("not_read", words="Hey Lamp, what may is hid?"), self.ASKED), 4), ["the line is heard once, with the right words"])
        # Read whole, a sound had no words: nobody's line.
        noise = [(20, "hearing/line", "hear", {"line": "l9", "final": True, "words": "you", "again": "coming"}), (20.4, "hearing/line", "hear", {"line": "l9", "final": True, "again": "none"})]
        self.assertEqual(self.broken(self.judged(CALL + noise, self.ASKED), 4), [])

    def test_a_call_it_missed_is_in_the_table_and_breaks_once(self):
        unheard = [m for m in CALL if m[1] in ("name/heard", "act/request", "act/progress") and "d1" not in str(m[3])] + [m for m in CALL if m[1] == "world/state"]
        others = [(1, topic, by, {"id": "x"}) for _, topic, by, _ in CALL]
        self.assertEqual(self.broken(self.judged(others + unheard, self.ASKED), 4)[:1], ["the line is heard once, with the right words"])
        self.assertEqual(len(self.broken(self.judged(others + unheard, self.ASKED), 4)), 1)
        # Heard, and taken as not for the lamp.
        shut = [m for m in but(CALL, "call/verdict", called={"open": False, "why": None}) if m[1] not in ("act/turns", "mind/decision", "voice/line", "voice/state") and "d1" not in str(m[3])]
        table = self.judged(others + shut, self.ASKED)
        self.assertEqual((len(table[4]), self.broken(table, 4)), (1, ["it is judged once: for the lamp"]))

    def test_a_line_nobody_said(self):
        noise = [(20, "hearing/line", "hear", {"line": "l9", "final": True, "words": "you"})]
        table = self.judged(CALL + noise, self.ASKED)
        self.assertEqual(self.broken(table, 4), ["nothing is heard that nobody said"])
        self.assertEqual(table[5][0][1][0], (chain.WRONG, "nobody said it"))
        answered = self.judged(CALL + noise + [(21, "mind/decision", "mind", {"id": "d9", "cause": "line", "cause_id": "l9", "said": True})], self.ASKED)
        self.assertEqual(answered[5][0][1][0][1], "nobody said it, and it answered")
        # Flow 23 asks what the lamp did with them.
        judged = lambda is_open: [(20.5, "call/verdict", "call", {"line": "l9", "called": {"open": is_open}, "settled": True})]
        its = lambda more: self.broken(self.judged(CALL + noise + more, self.ASKED), 23)
        self.assertEqual(its(judged(False)), [])
        self.assertEqual(its(judged(True)), ["they aren't taken as for the lamp"])
        self.assertEqual(its(judged(False) + [(21, "mind/decision", "mind", {"id": "d9", "cause": "line", "cause_id": "l9", "said": True})]), ["no word is said to them"])
        lift = (20.2, "act/request", "expression", {"id": "called-1", "cause": "called", "from": "expression", "action": {"kind": "light", "args": {"line": "l9"}}})
        shut = (19, "world/state", "world", {"conversation_open": False})
        self.assertEqual(its(judged(False) + [lift, shut]), ["its light lifts for no more than it can know"])
        self.assertEqual(its(judged(False) + [lift, (*shut[:3], {"conversation_open": True})]), [])
        silent = [(*noise[0][:3], {**noise[0][3], "words": ""})]
        self.assertEqual(self.judged(CALL + silent + judged(False), self.ASKED)[23], [])

    def test_a_stop_as_it_was_said(self):
        said = (9.7, 10, "Stop.", True)
        self.assertEqual(self.broken(self.judged(STOP, said), 1), [])
        # A scene plays the sound, and the word 1.4 s later: one stop, asked for by its word.
        late = [(m[0] + 1.4, *m[1:]) if 10.45 < m[0] < 11 else m for m in STOP] + [(10.45, "gate/hold", "gate", {"scopes": []})]
        table = self.judged(late, (10, 10, "stop", True), (11.4, 11.4, "stop", False))
        self.assertEqual((len(table[1]), self.broken(table, 1)), (1, []))
        # Nobody said it, and it cut its words.
        table = self.judged(STOP, (2, 3, "Nice weather today.", False))
        self.assertEqual((table[1], self.broken(table, 22)), ([], ["no stop is asked for it", "the lamp is let go again", "its words go on, to their end"]))
        # Nobody said it, it was held for a moment, and its words went on.
        none = [m for m in STOP if m[0] < 10.45 and m[1] != "act/progress" and m[1] != "voice/state"] + [
            end(8, "speak", "d2-s1", "started", cause="d2"), (10.45, "gate/hold", "gate", {"scopes": []}), end(14, "speak", "d2-s1", "done", cause="d2"), (1, "act/request", "gate", {})]
        weather = (2, 3, "Nice weather today.", False)
        self.assertEqual(self.broken(self.judged(none, weather), 22), [])
        self.assertEqual(self.broken(self.judged(but(none, "gate/hold", so=lambda b: not b["scopes"], scopes=["speak"]), weather), 22), ["the lamp is let go again"])
        self.assertEqual(self.broken(self.judged(without(none, "stop/settled") + [(1, "stop/settled", "mind", {"until_us": S})], weather), 22), ["it is settled, as none"])
        held = [m for m in none if m[0] != 14] + [end(12, "speak", "d2-s1", "stopped", why="held", cause="d2")]
        self.assertEqual(self.broken(self.judged(held, weather), 22), ["its words go on, to their end"])
        # Said and never heard.
        deaf = self.judged([m for m in STOP if m[1] not in ("stop/heard", "gate/hold") and m[0] != 10.1] + [(1, "stop/heard", "stop", {}), (1, "gate/hold", "gate", {})],
                           (1, 1.2, "Stop.", True), said)
        self.assertEqual([steps[0] for _, steps in deaf[1]][-1], (chain.WRONG, "not heard"))
        self.assertEqual({how for how, _ in deaf[1][-1][1][1:]}, {chain.NOTHING})
        # It stopped by its words alone, a second later (Reviewer 1, 8085222951).
        late = [(m[0] + 1, *m[1:]) if 10 <= m[0] < 11 else m for m in STOP if m[1] != "stop/heard"]
        late += [(1, "stop/heard", "stop", {}), (11, "hearing/line", "hear", {"line": "l5", "final": True, "words": "stop"}), (11, "call/verdict", "call", {"line": "l5", "kind": "stop", "settled": True, "called": {"open": False}})]
        self.assertEqual(self.judged(late, (0.8, 1.1, "Stop.", True), said)[1][-1][1][0], (chain.WRONG, "only by its words"))
        self.assertEqual(self.judged(late, (0.8, 1.1, "Stop.", True), said)[1][-1][1][2][0], chain.RIGHT)

    def test_over_somebodys_words(self):
        # They speak from 9 to 12 s, and the lamp begins at 11.2 s.
        over = self.judged(OWN, (9, 12, "so I said to her that it was fine", False))
        self.assertEqual((self.broken(over, 3), self.broken(over, 19)), (["not over anybody's words"], ["not over anybody's words"]))
        # Nobody speaks as it begins, and they cut in at 12.5 s.
        cuts_in = self.judged(OWN + [(12.5, "hearing/turn", "hear", {"line": "l7", "state": "speaking"})], (12.5, 14, "oh that was quick", False))
        self.assertEqual((self.broken(cuts_in, 3), self.broken(cuts_in, 19)), ([], []))

    def test_nothing_to_look_at_is_never_right(self):
        passed = [m for m in OWN if m[1] not in ("mind/decision", "voice/line", "voice/state") and m[2] != "speak"]
        passed = but(passed, "act/turns", turn="passed")
        steps = chain.follow(3, bus(passed), {"ask": next(m for m in bus(passed).of["act/request"]), "id": ""})
        self.assertEqual([how for how, _ in steps][4:7], [chain.NOTHING] * 3)

    def test_the_same_words_again(self):
        long = "Here is the news: three things happened today."
        say = lambda at, text: [(at, "voice/state", "speak", {"state": "speaking"}), (at + 3, "voice/line", "speak", {"by": "lamp", "text": text}), (at + 3, "voice/state", "speak", {"state": "resting"})]
        turn = [(1, "hearing/turn", "hear", {"line": "l0", "state": "ended"})]
        self.assertEqual(self.broken(self.judged(turn + say(5, long) + say(12, long)), 19), ["not the same words again within a minute"])
        self.assertEqual(self.broken(self.judged(turn + say(5, long) + say(12, "Your tea is ready, and it is hot by now.")), 19), [])
        self.assertEqual(self.broken(self.judged(turn + say(5, "Yes?") + say(12, "Yes?")), 19), [])

    def test_a_timer_that_never_rang(self):
        row = {"id": 4, "set_unix_ms": 1_000_000, "due_unix_ms": 1_020_000}
        # Told each second from the moment it was set, at 10 s: due at 30 s.
        planned = lambda until: [(1, "schedule/due", "schedule", {}), (1, "schedule/next", "schedule", {"items": []})] + [(at, "schedule/next", "schedule", {"items": [row]}) for at in range(10, until)]
        table = self.judged(planned(30))
        self.assertEqual((len(table[9]), self.broken(table, 9)), (1, ["the schedule tells that it is due, at its time"]))
        # Called off at 20 s it is owed no more.
        self.assertEqual(self.judged(planned(20))[9], [])

    def test_a_run_on_a_lamp_is_read_on_the_lamps_clock(self):
        import tempfile
        ahead = 5000  # The Mac's clock is 5 s ahead, in milliseconds.
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                for at, topic, by, body in CALL + [world(60)]:
                    out.write(json.dumps({"t": topic, "at": int(at * 1000) + ahead, "by": by, "b": {**body, "at_us": int(at * S)}}) + "\n")
            with open(os.path.join(folder, "cases.jsonl"), "w") as out:
                out.write(json.dumps({"id": "c1", "row": "You ask", "want": "Saturday", "said": [{"words": self.ASKED[2], "from": 9500 + ahead, "to": 11000 + ahead}]}) + "\n")
            its, said = chain.lamp_run(folder)
            cases = chain.cases_of(its, said, 0)
            self.assertEqual((said[0].a, said[0].e), (int(9.5 * S), 11 * S))
            self.assertEqual({how for how, _ in chain.follow(4, its, cases[4][0])}, {chain.RIGHT})

    def test_what_was_said_is_unknown_without_a_list(self):
        its = bus(CALL + [world(60)])
        steps = chain.follow(4, its, chain.cases_of(its, None, 0)[4][0])
        self.assertEqual([n for n, (how, _) in enumerate(steps) if how == chain.UNSEEN], [1, 2, 11])

    def test_a_line_with_no_name(self):
        line = [(10, "hearing/line", "hear", {"line": "l3", "final": True, "words": "nice weather"}),
                (10, "act/request", "expression", {"id": "called-2", "cause": "called", "from": "expression", "action": {"kind": "light", "args": {"line": "l3"}}}),
                (10, "call/verdict", "call", {"line": "l3", "called": {"open": False}, "settled": True}),
                (1, "act/turns", "act", {"id": "x"}), (1, "act/progress", "act", {"id": "x"}),
                (11, "mind/decision", "mind", {"id": "d5", "cause": "line", "cause_id": "l3", "said": False})]
        case = {"line": "l3", "from": 10 * S, "until": 30 * S, "id": "a line"}
        follow = lambda rows: chain.follow(5, bus(rows), case)
        its_light = "not for the lamp: its light lifts for no more than it can know"
        light = lambda at, id, talk, **args: without(line, "act/request") + [
            (9, "world/state", "world", {"conversation_open": talk}), (10, "hearing/turn", "hear", {"line": "l3", "state": "speaking"}),
            (at, "act/request", "expression", {"id": id, "cause": "called", "from": "expression", "action": {"kind": "light", "args": {"line": "l3", **args}}})]
        why = lambda rows: dict(zip([name for name, _ in chain.FLOWS[5][1]], follow(rows)))[its_light]
        shut = (chain.WRONG, "it lifts, with no talk open and no name")
        self.assertEqual(why(light(10, "called-2", False)), shut)
        self.assertEqual(why(light(10, "called-2", True)), (chain.RIGHT, ""))
        self.assertEqual(why(light(10, "called-2", False, named_us=9 * S)), (chain.RIGHT, ""))
        self.assertEqual(why(light(10, "called-2", False) + [(10, "name/heard", "wake", {"p": 0.9})]), (chain.RIGHT, ""))
        self.assertEqual(why(light(12, "called-2", True)), (chain.WRONG, "it goes on after the no"))
        self.assertEqual(why(light(9.9, "thinks-2", True)), (chain.WRONG, "it thinks about it before the verdict"))
        self.assertEqual(why(light(10.5, "thinks-2", True)), (chain.WRONG, "it thinks about it after the no"))
        # Older builds don't tell whether a talk is open.
        self.assertEqual(follow(line)[4][0], chain.UNSEEN)
        self.breaks(5, follow(without(line, "act/request") + [(1, "act/request", "gate", {})]))
        self.breaks(5, follow(but(line, "mind/decision", said=True)), "not for the lamp: no word. For the lamp: the talk, once")
        ours = but(line, "call/verdict", called={"open": True})
        self.breaks(5, follow(ours))
        self.breaks(5, follow(but(ours, "mind/decision", cause_id="another")), "not for the lamp: no word. For the lamp: the talk, once")

    def test_a_scenes_line_that_has_no_length(self):
        """The virtual lamp's `say` begins and ends in one moment, and so does its line on `hearing/turn`: it was heard."""
        its = bus([(10, "hearing/turn", "voice", {"line": "l3", "state": "speaking", "since_us": 10 * S}),
                   (10, "hearing/turn", "voice", {"line": "l3", "state": "ended", "since_us": 10 * S}),
                   (10, "hearing/line", "voice", {"line": "l3", "final": True, "words": "nice weather"}), world(60)])
        said = lambda *at: [chain.Said(int(a * S), int(a * S), "nice weather", sounded=False) for a in at]
        self.assertEqual([case["line"] for case in chain.talked(its, said(10), 0)[2]], ["l3"])
        # Another one that nobody heard is still missed.
        self.assertEqual([case["line"] for case in chain.talked(its, said(10, 20), 0)[2]], ["l3", None])

    def test_what_is_said_while_a_person_has_shut_its_ears_is_no_case(self):
        """A call behind the closed slide isn't missed: it mustn't hear it. One it misses with its ears shut for another reason is."""
        def missed(*senses, to=20):
            its = bus([(t, "gate/senses", "gate", {"open": why == "open", "why": why}) for t, why in senses] + [world(60)])
            return len(chain.talked(its, [chain.Said(20 * S, int(to * S), "Hey Lamp, what time is it?", sounded=False)], 0)[0])
        self.assertEqual(missed((1, "open"), (15, "slide")), 0)
        self.assertEqual(missed((1, "open"), (15, "slide"), (18, "unknown")), 0)
        self.assertEqual(missed((1, "open"), (15, "muted"), (30, "open")), 0)
        self.assertEqual(missed((1, "open"), (15, "slide"), (19, "open")), 1)
        self.assertEqual(missed((1, "open"), (15, "slide"), (21, "open"), to=22), 1)
        self.assertEqual(missed((1, "open"), (21, "slide"), to=22), 1)
        self.assertEqual(missed((1, "open"), (15, "controls_gone")), 1)
        self.assertEqual(missed(), 1)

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
        self.breaks(9, follow([(at + 11 if topic == "voice/state" else at, topic, by, body) for at, topic, by, body in rows]), "it begins within 10 s of its time, or once nobody speaks")
        # Somebody was in the middle of their words: it waits for them.
        late = [(at + 11 if at > 10 else at, topic, by, body) for at, topic, by, body in rows]
        turn = lambda at, state: (at, "hearing/turn", "hear", {"line": "l5", "state": state, "since_us": 8 * S})
        self.breaks(9, follow(late), "it begins within 10 s of its time, or once nobody speaks")
        self.breaks(9, follow(late + [turn(8, "speaking"), turn(20, "ended")]))
        self.breaks(9, follow(without(rows, "schedule/due", lambda b: not b["pending"])), "the schedule knows it was told")
        # The thinking says it as well; another item, due soon after, is told on its own.
        line = lambda at, ask, text, **more: (at, "voice/line", "speak", {"ask": ask, "by": "lamp", "text": text, **more})
        said = rows + [line(10.6, "d7-s1", "Time to stretch a little")]
        self.breaks(9, follow(said + [line(20, "d8-s1", "It smells like coffee in here")]))
        self.breaks(9, follow(said + [line(20, "d8-s1", "Hey, time to stretch those legs")]), "nobody else tells it within the minute after")
        tea = rows + [line(10.6, "d7-s1", "Your tea timer is done.")]
        self.breaks(9, follow(tea + [line(20, "d8-s1", "Shall I set another timer?")]))
        self.breaks(9, follow(tea + [line(20, "d8-s1", "Your tea is done, shall I set another one?")]), "nobody else tells it within the minute after")
        self.breaks(9, follow(tea + [line(20, "d8-s1", "There's a timer for the oven too.")]))
        self.breaks(9, follow(tea + [line(20, "d8-s1", "Tea's done, your timer rang.")]), "nobody else tells it within the minute after")
        other = (20, "mind/decision", "mind", {"id": "d8", "cause": "moment", "cause_id": "due-x-2-1-5", "said": True, "says": ["d8-s1"]})
        self.breaks(9, follow(said + [other, line(20, "d8-s1", "Time to stretch again")]))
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
        # A second pat right after the one that stopped it: it keeps still, as it was told to. Held for less, it still answers.
        held = lambda *scopes: follow([(9.4, "gate/hold", "gate", {"scopes": list(scopes), "why": "stop"})] + rows[:2] + [(at + 9, *more) for at, *more in rows[2:]])
        self.assertEqual({how for how, _ in held("all")[2:]}, {chain.NOTHING})
        self.assertEqual({how for how, _ in held()[2:]}, {chain.WRONG})
        # A pat with no tap: the head looks up in its own small moves, asked of nobody. That is an answer, past the shared action.
        looks = lambda at, *names: follow([(1, "act/request", "gate", {"id": "x"})] + rows[:2] + [(at, "expression/state", "expression", {"behaviours": [*names, "breathing"]})])
        self.assertEqual([how for how, _ in looks(10.2, "looking up at a tap")[2:]], [chain.OLD] + [chain.NOTHING] * 3)
        self.assertEqual(looks(10.2)[2], (chain.WRONG, "nothing asked for"))
        self.assertEqual(looks(12, "looking up at a tap")[2], (chain.WRONG, "nothing asked for"))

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
        # They speak on and still count it as owed: wrong. A recording that ends before they do shows nothing of it.
        still = [told(at, "done", untold=2) for at in (43.5, 44.5)]
        self.breaks(7, follow([m for m in rows if m[0] != 43.5] + still), "the tasks know it was told")
        for so_far in ([], still[:1]):
            self.assertIn((chain.UNSEEN, "it ends before the tasks speak again"), follow([m for m in rows if m[0] != 43.5] + so_far))
        self.breaks(7, follow([m for m in rows if m[0] != 10.5 or m[1] != "act/progress"]), "the ask has one end, once the work is over")
        # Asked of the tasks themselves it needs no turn, and one that still goes on has no end yet.
        asked = (10, "tasks/request", "mind", {"id": "d1-a1", "from": "talk", "words": "g", "cause": "l1"})
        self.breaks(7, follow([m for m in rows if m[1] != "act/turns"] + [asked]))
        self.breaks(7, follow(rows + [asked, (10.1, *asked[1:])]), "the talk or the thinking asks the tasks for it, once")
        self.breaks(7, follow([m for m in rows if m[1] != "act/turns"] + [(*asked[:3], {**asked[3], "id": "other"})]), "the talk or the thinking asks the tasks for it, once")
        self.assertEqual(follow([m for m in rows if m[1] != "act/turns"])[0][0], chain.UNSEEN)
        self.assertEqual(follow([m for m in rows[:3] if m[1] != "act/progress"] + [asked, told(10.5, "started"), goes(11, 1), world(60)])[2], (chain.NOTHING, "it isn't over"))
        self.breaks(7, follow(without(rows, "world/state", lambda b: b.get("tasks_running") == 0) + [goes(40.5, 1)]), "the world tells that it goes on, and that it is over")
        self.breaks(7, follow(rows + [(50, "mind/decision", "mind", {"id": "d3", "cause": "moment", "cause_id": "work-0a1b2c3d-1-2-9", "said": True, "says": ["d3-s1"]}),
                                      end(52, "speak", "d3-s1")]), "the talk words what came of it, once")
        # Cut after its first piece, it goes on where it was: that is one telling, and each piece was said once.
        cut = [m for m in rows if m[0] not in (41, 43)] + [
            (41, "mind/decision", "mind", {"id": "d2", "cause": "moment", "cause_id": "work-0a1b2c3d-1-2-9", "said": True, "says": ["d2-s1", "d2-s2"]}),
            end(42, "speak", "d2-s1"), end(42.5, "speak", "d2-s2", status="stopped", by="person"),
            (42.8, "mind/decision", "mind", {"id": "d3", "cause": "moment", "cause_id": "work-0a1b2c3d-1-2-9", "said": True, "says": ["d3-s1"]}), end(43, "speak", "d3-s1")]
        self.breaks(7, follow(cut))
        # What came of it, longer than the contract lets it be; and told by the thinking as well, or spoken of before it is there.
        note = "Seventeen balls, three clubs and a juggling handbook for beginners"
        came = lambda text: [(40, *told(40, "done", untold=2, note=text)[1:]) if m[0] == 40 else m for m in rows]
        self.breaks(7, follow(came(note)))
        self.breaks(7, follow(came(note + "…")), "what came of it is there whole, for whoever tells it")
        says = lambda at, words: [(at, "mind/decision", "mind", {"id": "d9", "cause": "moment", "cause_id": "think-4", "said": True, "says": ["d9-s1"]}),
                                  (at, "voice/line", "speak", {"ask": "d9-s1", "by": "lamp", "text": words}), end(at + 2, "speak", "d9-s1")]
        self.breaks(7, follow(came(note) + says(50, "Your seventeen balls and the juggling handbook are ready")), "told by the talk alone, and only once it is there")
        self.breaks(7, follow(came(note) + says(50, "It smells like coffee in here")))
        # Whether it's true, a person has to read.
        self.assertEqual(follow(came(note) + says(20, "Your file is ready"))[-1][0], chain.UNSEEN)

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
        # The answer before this one, kept only as this line comes, is no wish of this line's.
        asked = [(30 if m[1] == "memory/today" else m[0], *m[1:]) for m in rows]
        self.breaks(8, follow(asked), "a wish or a forget: memory tells the talk and the thinking what it holds now")
        earlier = [(2, "hearing/line", "hear", {"line": "l0", "final": True, "words": "hello"}), done(2.1, "recall"),
                   (3, "mind/decision", "mind", {"id": "d0", "cause": "line", "cause_id": "l0", "said": True, "says": ["d0-s1"]}), end(8.9, "speak", "d0-s1")]
        messages = bus(earlier + asked)
        self.assertEqual(chain.follow(8, messages, chain.cases_of(messages, None, 0)[8][1])[2][0], chain.NOTHING)
        # Nor is this one's own keeping, cut in the instant it was told.
        self.assertEqual(follow([done(10, "remember") if m[0] == 9.5 else m for m in asked])[2][0], chain.NOTHING)
        # A long story is kept as its last word is out.
        story = [(*m[:3], {**m[3], "says": ["d1-s1"]}) if m[1] == "mind/decision" else (55, *m[1:]) if m[0] == 14 else m for m in rows if m[1] != "world/state"]
        self.breaks(8, follow(story + [end(54, "speak", "d1-s1"), world(80)]))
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

    def test_a_lamps_message_on_a_clock_of_its_own(self):
        import base64
        import tempfile
        def row(n, topic, recv, at, **header):
            return json.dumps({"n": n, "recv_us": recv * S, "header": {"topic": topic, "at_us": at * S, "source": "x", "boot": "b1", **header},
                               "payload_b64": base64.b64encode(b"{}").decode()}) + "\n"
        sound = {"n": 4, "recv_us": 9003 * S, "header": {"topic": "mic1/audio", "at_us": 7 * S, "source": "ears", "boot": "b1"}, "payload_skipped": True}
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as out:
            out.write(row(1, "world/state", 9000, 8999, clock="6a1c") + row(2, "air/state", 9001, 40) + row(3, "voice/state", 9002, 9001) + json.dumps(sound) + "\n")
        try:
            told = {m.topic: m.at_us / S for m in chain.recording(out.name)[0].told}
        finally:
            os.unlink(out.name)
        self.assertEqual(told, {"world/state": 8999, "air/state": 9000, "voice/state": 9001, "mic1/audio": 9002})

    def test_a_scene_tells_what_was_said(self):
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".scene", delete=False) as out:
            out.write("# a day\n0:10 say Hey Lamp, what day is it?\n1:12.5 stop sound stop\n80 say nice weather\n85 say nine times nine  # for the lamp\n86 say pass the salt # not for the lamp\n1:30 speak 1:35.5 and warm\n")
        try:
            self.assertEqual([(s.a / S, s.e / S, s.words, s.sounded, s.ours) for s in chain.scene_said(out.name)],
                             [(10, 10, "Hey Lamp, what day is it?", False, None), (72.5, 72.5, "stop", True, None), (80, 80, "nice weather", False, None),
                              (85, 85, "nine times nine", False, True), (86, 86, "pass the salt", False, False), (90, 95.5, "and warm", False, None)])
        finally:
            os.unlink(out.name)

    def test_a_sound_in_a_scene_that_nobody_made(self):
        import tempfile
        def said(text):
            with tempfile.NamedTemporaryFile("w", suffix=".scene", delete=False) as out:
                out.write(text)
            try:
                return [(s.a / S, s.words) for s in chain.scene_said(out.name)]
            finally:
                os.unlink(out.name)
        self.assertEqual(said("0:10 stop sound\n0:20 say nice weather\n"), [(20, "nice weather")])
        self.assertEqual(said("0:10 stop sound\n0:11 say Hey Lamp, stop.\n"), [(10, "stop"), (11, "Hey Lamp, stop.")])
        self.assertEqual(said("0:10 speak 0:14 stop\n0:10.6 stop sound\n"), [(10, "stop"), (10.6, "stop")])
        self.assertEqual(said("0:10 speak 0:14 the bus stop is gone\n0:10.6 stop sound\n"), [(10, "the bus stop is gone")])
        # One whose word the sound itself tells is a person's.
        self.assertEqual(said("0:10 stop sound pause\n"), [(10, "wait")])


if __name__ == "__main__":
    unittest.main()
