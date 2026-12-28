import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import silent

T0 = 1_798_426_500_000


def every(program, topic, times, run="r", start=1):
    return [(topic, T0 + int(t * 1000), program, run, start + i) for i, t in enumerate(times)]


def found(*rows):
    return silent.look(sorted((r for some in rows for r in some), key=lambda r: r[1]))


class Silent(unittest.TestCase):
    def test_both_recordings_are_read(self):
        short = '{"t": "gate/hold", "at": 1798426500378, "by": "gate", "boot": "ab", "seq": 7, "b": {}}'
        own = ('{"n":3,"recv_us":9,"header":{"topic":"gate/hold","kind":"latest","enc":"json","type":"pai_msgs/GateHold",'
               '"source":"gate","boot":"ab","seq":7,"at_us":5,"at_unix_ms":1798426500378,"clock":"x"},"payload_b64":"e30="}')
        want = ("gate/hold", 1798426500378, "gate", "ab", 7)
        self.assertEqual((silent.row(short), silent.row(own)), (want, want))
        self.assertIsNone(silent.row('{"topic":"gate/hold","declaration":{}}'))

    def test_one_that_stood_still_is_told_and_one_topic_at_rest_is_not(self):
        steady = every("act", "act/now", range(60))
        rests = every("gate", "gate/hold", range(60)) + every("gate", "gate/said", [0, 59])
        stood = every("mind", "call/open", [t for t in range(60) if not 20 < t < 50])
        kept = found(steady, rests, stood)[3]
        self.assertEqual([kept[p][0][0] for p in ("act", "gate", "mind")], [1000, 1000, 30_000])

    def test_one_that_never_came_back_counts_to_the_end(self):
        kept = found(every("act", "act/now", range(60)), every("mind", "call/open", range(10)))[3]
        self.assertEqual(kept["mind"][0], (50_000, T0 + 9_000))

    def test_a_hole_of_the_recording_is_nobodys_silence(self):
        times = [*range(10), *range(40, 50)]
        _, _, holes, kept, _, _ = found(every("act", "act/now", times), every("gate", "gate/hold", times))
        self.assertEqual((len(holes), kept["act"][0][0]), (1, 1000))

    def test_rows_never_got_are_counted_and_a_new_run_begins_anew(self):
        first = [r for r in every("act", "act/now", range(10)) if r[4] not in (4, 5)]
        again = every("act", "act/now", range(10, 20), run="s")
        self.assertEqual(found(first, again)[5], {"act/now": 2})

    def test_who_speaks_now_and_then_is_not_judged(self):
        said = []
        silent.show(found(every("act", "act/now", range(3600)), every("name", "name/heard", [5, 3000])), said.append)
        self.assertIn("not judged: name", "\n".join(said))


if __name__ == "__main__":
    unittest.main()
