"""Their own tests: python3 test_three.py. No virtual lamp and no model."""
import io, json, os, runpy, sys, threading, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import robot as r


class Lamp:
    """A pretend bus: every act is over at once, but for those in `ends` (another end) and `refuses`."""

    def __init__(self, ends=None, refuses=()):
        self.asked, self.ends, self.refuses, self.told = [], ends or {}, refuses, None

    def follow(self, topic, each):
        self.told = each if topic == "robot/outcome" else self.told
        if topic == "world/events":
            threading.Timer(0.01, each, [{"kind": "arrived"}]).start()
        return type("Tap", (), {"terminate": lambda self: None})()

    def call(self, service, kind, value):
        self.asked.append((service, value))
        if service != "act/ask":
            return {"said": True}
        action = value["action"]
        if action["what"] in self.refuses:
            return {"turn": "refused", "why": "busy"}
        # From a thread of its own, as the bus tells it: it may well come before the answer is read.
        threading.Thread(target=self.told, args=[{"ask": value["id"], "outcome": self.ends.get(action["what"], "did"), "why": None}]).start()
        return {"turn": "given"}

    def latest(self, topic):
        return {"people": [], "happened": {"entries": []}, "here": {"someone": False}}

    def say(self, text):
        return {"outcome": "spoken"}


ASKED = {
    "look": {"where": "left"}, "move": {"move": "nod"}, "dance": {"moves": ["nod", "bob"]}, "light": {"to": "warm"}, "say": {"text": "Hi."}, "volume": {"to": "up"},
    "height": {"to": "sit"}, "state": {}, "wait_for": {"event": "arrived", "at_most_s": 2}, "reminder": {"text": "tea", "in_seconds": 60}, "run_skill": {"skill": "dance"}, "stop": {},
}


class Three(unittest.TestCase):
    def test_a_dozen_tools_and_each_does_something(self):
        self.assertEqual([t["name"] for t in r.TOOLS], list(ASKED))
        for name, args in ASKED.items():
            lamp = Lamp()
            text, failed = r.called(r.Robot(lamp), name, args)
            self.assertFalse(failed, (name, text))

    def test_a_wrong_ask_says_what_is_right_and_asks_nothing_of_the_robot(self):
        lamp = Lamp()
        robot = r.Robot(lamp)
        for name, args, says in (("jump", {}, "no tool"), ("move", {"move": "jump"}, "one of nod"), ("move", {}, "move is missing"), ("light", {"to": "warm", "for_ms": 5}, "no for_ms"),
                                 ("dance", {"moves": ["nod", "jump"]}, "each one of"), ("dance", {"moves": "nod"}, "each one of")):
            text, failed = r.called(robot, name, args)
            self.assertTrue(failed and says in text, (name, args, text))
        self.assertEqual(lamp.asked, [])

    def test_an_act_that_was_not_done_is_told_so(self):
        for lamp, says in ((Lamp(ends={"nod": "cut"}), "cut"), (Lamp(refuses=("nod",)), "busy")):
            self.assertEqual(r.called(r.Robot(lamp), "move", {"move": "nod"}), (f"not done: {says}", True))

    def test_a_dance_that_is_cut_goes_no_further(self):
        lamp = Lamp(ends={"bob": "cut"})
        self.assertTrue(r.called(r.Robot(lamp), "dance", {"moves": ["nod", "bob", "tilt"]})[1])
        self.assertEqual([value["action"]["what"] for _, value in lamp.asked], ["nod", "bob"])

    def test_the_little_dance_is_six_moves_the_robot_has(self):
        lamp, made = Lamp(), r.Robot
        r.Robot = lambda: made(lamp)
        os.environ["ROBOT_PY"] = HERE
        try:
            moves = runpy.run_path(HERE + "/pages/little-dance/scripts/dance.py")["MOVES"]
        finally:
            r.Robot = made
        self.assertEqual([value["action"]["what"] for _, value in lamp.asked], moves)
        self.assertEqual(len(moves), 6)
        self.assertLessEqual(set(moves), set(next(t for t in r.TOOLS if t["name"] == "move")["inputSchema"]["properties"]["move"]["enum"]))

    def test_an_agent_lists_the_tools_and_calls_one(self):
        out = io.StringIO()
        ask = lambda n, method, **told: json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": told})
        lines = [ask(1, "initialize", protocolVersion="2025-06-18"), json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}), ask(2, "tools/list"),
                 ask(3, "tools/call", name="light", arguments={"to": "warm"}), ask(4, "tools/call", name="move", arguments={"move": "jump"}), ask(5, "no/such")]
        r.serve(r.Robot(Lamp()), lines, out)
        said = {m["id"]: m for m in map(json.loads, out.getvalue().splitlines())}
        self.assertEqual(sorted(said), [1, 2, 3, 4, 5])
        self.assertEqual(len(said[2]["result"]["tools"]), 12)
        self.assertEqual((said[3]["result"]["isError"], said[4]["result"]["isError"]), (False, True))
        self.assertIn("error", said[5])


if __name__ == "__main__":
    unittest.main()
