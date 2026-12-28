"""python3 -B -I test_ready_and_waits.py"""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ready", os.path.join(HERE, "ready_and_waits.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
WALL, S = 1_798_000_000_000, 1_000_000


def day(ready, heard, more=()):
    """An answer asked for at 10 s, whose sound is there at `ready`, heard at `heard`."""
    us = lambda at: int(at * S)
    rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (ready, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
            (heard, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(heard), "took_ms": round((heard - 10) * 1000)})]
    for at, topic, body in more:
        rows.append((at, topic, body))
    return R.read([(WALL + round(at * 1000), topic, body) for at, topic, body in rows])[0]


def turn(line, state, at):
    return at, "hearing/turn", {"line": line, "state": state, "since_us": int(at * S)}


class Ready(unittest.TestCase):
    def spent(self, one):
        return {why: round(ms, -1) for why, ms in one["spent"].items() if ms >= 20}

    def test_what_it_waits_for(self):
        one = day(10.3, 10.4)
        self.assertEqual((round(one["maker"]), round(one["waits"]), self.spent(one)), (300, 100, {"nothing": 100}))
        # A noise: a line opens as it is ready, ends, and is judged a second later as nobody's.
        noise = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 10.5), (10.6, "hearing/line", {"line": "l-2", "final": True}),
                 (11.5, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int(11.5 * S)})]
        one = day(10.3, 11.6, noise)
        self.assertEqual(self.spent(one), {"they talk": 200, "not judged": 1000, "nothing": 100})
        self.assertEqual(list(one["whose"]), ["no words"])
        # The asker goes on in the very line it answers.
        self.assertEqual(self.spent(day(10.3, 11.4, [turn("l-1", "speaking", 10.0), turn("l-1", "ended", 11.3)])), {"the asker": 1000, "nothing": 100})
        # A voice that was there already is waited for by no answer.
        self.assertEqual(self.spent(day(10.3, 10.8, [turn("l-3", "goes_on", 9.0), turn("l-3", "ended", 12.0)])), {"nothing": 500})
        # Its last answer still sounds.
        before = [(9.0, "speaker/played", {"of": "d-0-s1", "from": 0, "to": 240, "start_us": 9 * S, "end_us": 11 * S, "level": 0.3})]
        self.assertEqual(self.spent(day(10.3, 11.1, before)), {"its own": 700, "nothing": 100})


unittest.main()
