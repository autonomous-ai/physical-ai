"""python3 -B -I test_stops_land.py: made-up records alone."""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("land", os.path.join(os.path.dirname(os.path.abspath(__file__)), "stops_land.py"))
L = importlib.util.module_from_spec(spec)
spec.loader.exec_module(L)


def case(until, heard=(), began=8_000):
    """A story from 8 s to `until`; "Stop." from 16.0 to 16.4 and from 18.9 to 19.3 s."""
    events = [{"t": "speaker/played", "at": at, "b": {"level": 0.2}} for at in range(began, until, 20)]
    events += [{"t": topic, "at": at, "b": body} for topic, at, body in heard]
    return {"id": "smooth-11", "said": [{"from": 4_000, "to": 7_000}, {"from": 16_000, "to": 16_400}, {"from": 18_900, "to": 19_300}], "events": events}


EAR, LINE = ("stop/heard", 16_500, {}), ("call/verdict", 16_900, {"kind": "stop"})


class Lands(unittest.TestCase):
    def test_the_first_lands(self):
        (landed, ms, who), = L.judged(case(16_600, [EAR, LINE]))
        self.assertEqual((landed, ms, who), (True, 180, "both"))
        self.assertEqual(L.judged(case(16_600, [LINE]))[0][2], "a line")

    def test_only_the_second_does(self):
        stops = L.judged(case(19_500, [("stop/heard", 19_400, {})]))
        self.assertEqual([(landed, who) for landed, _, who in stops], [(False, "nobody"), (True, "its own ear")])

    def test_neither_does(self):
        self.assertEqual([landed for landed, *_ in L.judged(case(40_000))], [False, False])

    def test_it_had_ended_by_itself(self):
        self.assertEqual([landed for landed, *_ in L.judged(case(17_600))], [False])

    def test_it_wasnt_telling(self):
        self.assertEqual(L.judged(case(12_000)), [])


if __name__ == "__main__":
    unittest.main()
