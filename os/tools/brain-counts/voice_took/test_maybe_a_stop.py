"""python3 -B -I test_maybe_a_stop.py"""
import contextlib, importlib.util, io, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("stop", os.path.join(HERE, "maybe_a_stop.py"))
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)

SAY = [(1000, "act/progress", {"id": "a-s1", "kind": "speech", "what": "say", "status": "started", "cause": "a"}), (9000, "act/progress", {"id": "a-s1", "kind": "speech", "what": "say", "status": "done", "cause": "a"})]
hold = lambda at, why="maybe_stop": (at, "gate/hold", {"scopes": ["move"], "why": why})
ended = lambda at, words=False, line="l-2": (at, "hearing/turn", {"line": line, "state": "ended", "words": words})
verdict = lambda at, kind=None, line="l-2": (at, "call/verdict", {"line": line, "kind": kind, "called": {"open": False}})


class Stop(unittest.TestCase):
    def waits(self, *rows):
        return [(one["ms"], one["stop"]) for one in M.read([*SAY, *rows])[1]]

    def test_until_when_it_waits(self):
        self.assertEqual(self.waits(hold(3000), ended(3400), verdict(4300)), [(900, False)])
        self.assertEqual(self.waits(hold(3000), ended(3400), hold(3900, None), verdict(4300)), [(500, False)])
        self.assertEqual(self.waits(hold(3000), ended(3400)), [(2600, False)], "a hold that nobody says again")
        self.assertEqual(self.waits(hold(3000), hold(4000), hold(5000), ended(3400)), [(4600, False)])
        self.assertEqual(self.waits(hold(3000), ended(3400), verdict(3405, "stop")), [(5, True)])
        self.assertEqual(self.waits(hold(3000), ended(3400), (3800, "hearing/turn", {"line": "l-2", "state": "ended", "words": True}), verdict(4300)), [(400, False)])

    def test_what_costs_nothing(self):
        self.assertEqual(self.waits(ended(3400), verdict(4300)), [], "no such sound")
        self.assertEqual(self.waits(hold(3000), ended(3400, True), verdict(4300)), [], "it has words")
        self.assertEqual(self.waits(hold(9500), ended(9600), verdict(9900)), [], "nothing is being said")

    def test_the_bar(self):
        says = {(0, str(n)) for n in range(40)}
        one = lambda n, ms, stop=False: {"cause": (0, str(n)), "ms": ms, "stop": stop}
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual([M.tell(says, [one(1, 900), one(1, 800), one(2, 700), one(3, 400), one(4, 900, True)]), M.tell(says, [one(n, 900) for n in range(3)]), M.tell({(0, "1")}, [])], ["HELD", "MISSED", "TOO FEW"])


if __name__ == "__main__":
    unittest.main()
