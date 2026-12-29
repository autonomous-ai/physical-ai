"""Synthetic checks on the two reader facts. No recording or model."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_day as blind
from test_blind_day import ask


def history():
    for i in range(61):
        at = 900_000 + i * 1000
        yield at, "world/state", dict(at_ms=at, seq=200 + i, people=[],
                                      signals=dict(faces=dict(at_us=at * 1000)),
                                      here=dict(someone=True, since_us=100_000_000))


def sample(rows):
    events = [*rows, ask(959_990, "root")]
    events.sort(key=lambda r: r[0])
    line, = blind.render(events, "blind")
    return line.split("arrived last minute ")[1].split("  said before ")


class Context(unittest.TestCase):
    def test_no_evidence_during_gap(self):
        rows = list(history())
        self.assertEqual(sample(rows)[0], "no")
        self.assertEqual(sample(rows[:10] + rows[-10:])[0], "unknown")
        self.assertEqual(sample(rows[-5:])[0], "unknown")

    def test_at_restart_a_new_clock_is_not_an_arrival(self):
        rows = list(history())
        rows[-1][2].update(at_ms=3500, seq=2, here=dict(someone=True, since_us=3_000_000))
        rows.insert(-1, (959_980, "world/state", dict(rows[-1][2], at_ms=3480, seq=1)))
        self.assertEqual(sample(rows)[0], "unknown")

    def test_world_restart_with_host_clock_still_running(self):
        rows = list(history())
        rows[-2][2].update(seq=1, here=dict(someone=True, since_us=959_000_500))
        rows[-1][2].update(seq=2, here=dict(someone=True, since_us=959_000_500))
        self.assertEqual(sample(rows)[0], "unknown")

    def test_world_before_first_presence_is_not_an_empty_desk(self):
        rows = list(history())[-4:]
        for _, _, world in rows[:2]:
            del world["here"]
        for _, _, world in rows[2:]:
            world["here"]["since_us"] = 959_000_000
        self.assertEqual(sample(rows)[0], "unknown")
        rows[0][2]["here"] = dict(someone=False, since_us=957_000_000)
        self.assertEqual(sample(rows)[0], "yes")
        rows[0][2]["seq"] = 500  # The earlier presence predates a restart.
        self.assertEqual(sample(rows)[0], "unknown")
        rows[-1][2]["people"] = [dict(near=True, here_s=0, visit=dict(id="stay"))]
        self.assertEqual(sample(rows)[0], "yes")

    def test_first_observed_stay_after_confirmed_empty(self):
        rows = list(history())
        rows[-1][2].update(at_ms=3500, seq=3, here=dict(someone=True, since_us=3_000_000,
                                                       nobody_since_us=100_000))
        rows.insert(-1, (959_980, "world/state", dict(rows[-1][2], at_ms=3480, seq=2)))
        self.assertEqual(sample(rows)[0], "yes")

    def test_tracked_second_visitor_even_if_gone_again(self):
        rows = list(history())
        rows[-5][2]["people"] = [dict(here_s=0, near=True, visit=dict(id="stay"))]
        self.assertEqual(sample(rows)[0], "yes")

    def test_no_stay_on_an_untracked_face(self):
        rows = list(history())
        rows[-1][2]["people"] = [dict(here_s=0, near=True)]
        self.assertEqual(sample(rows)[0], "unknown")

    def test_far_face_alone_does_not_arrive_at_the_desk(self):
        rows = list(history())
        rows[-1][2]["people"] = [dict(here_s=0, near=False, visit=dict(id="far"))]
        self.assertEqual(sample(rows)[0], "no")

    def test_first_open_look_in_a_tie(self):
        rows = list(history())
        at, topic, world = rows.pop()
        rows.extend([(at, topic, dict(world, people_in_view=0, muted=True)),
                     (at, topic, dict(world, people_in_view=1, people=[dict(near=True)])),
                     (at, topic, dict(world, people_in_view=0))])
        rows.insert(-3, ask(at - 10, "root"))
        for mode in ("blind", "holder"):
            line, = blind.render(rows, mode)
            self.assertIn("in view 1, near 1", line)
        rows[-2], rows[-1] = rows[-1], rows[-2]
        self.assertIn("in view 0, near 0", blind.render(rows, "blind")[0])

    def test_call_ends_between_two_looks_at_the_same_time(self):
        at, topic, world = list(history())[-1]
        rows = [ask(at - 10, "root"),
                (at, "world/doing", dict(kind="on_a_call", sure=1)),
                (at, topic, dict(world, people_in_view=0)),
                (at, "world/doing", dict(kind="other")),
                (at, topic, dict(world, people_in_view=1)),
                (at, topic, dict(world, people_in_view=0))]
        self.assertIn("in view 1,", blind.render(rows, "blind")[0])

    def test_cache_uses_last_look_and_expires(self):
        at, topic, world = list(history())[-1]
        for delay, expected in [(1, "0"), (2999, "0"), (3000, "unknown")]:
            rows = [(at, topic, dict(world, people_in_view=1)),
                    (at, topic, dict(world, people_in_view=0)),
                    ask(at + delay, "root")]
            self.assertIn(f"in view {expected},", blind.render(rows, "blind")[0])

    def test_missing_count_does_not_support_an_unseen_vote(self):
        rows = list(history())
        rows.insert(-1, ask(959_990, "root"))
        self.assertIn("in view unknown,", blind.render(rows, "blind")[0])

    def test_body_at_the_selected_look_only(self):
        at, topic, world = list(history())[-1]
        present = dict(world, people_in_view=0, signals=dict(world["signals"], body={
            "at_us": 1, "keypoints": [{}] * 5 + [dict(x=0.2, score=1), dict(x=0.6, score=1)]}))
        empty = dict(world, people_in_view=0)
        rows = [ask(at - 1, "root"), (at, topic, present), (at, topic, empty)]
        for mode in ("blind", "holder"):
            self.assertIn("body somebody", blind.render(rows, mode)[0])
        rows[1], rows[2] = rows[2], rows[1]
        self.assertIn("body none", blind.render(rows, "blind")[0])
        rows = [(at, topic, present), ask(at + blind.WORLD_LASTS_MS, "root")]
        self.assertIn("body unknown", blind.render(rows, "blind")[0])

    def test_incomplete_body_data(self):
        self.assertEqual(blind.body_at(dict(body={"score": 0.9})), "no points")
        self.assertEqual(blind.body_at(dict(body={"keypoints": [{}] * 7})), "unknown")
        self.assertEqual(blind.body_at(dict(body="invalid")), "unknown")

    def test_own_retry_with_missing_request(self):
        rows = list(history())
        rows.extend([(959_991, "mind/decision", dict(cause_id="root-again-1", says=["speech"])),
                     (959_995, "voice/line", dict(by="lamp", text="private umbrella", ask="speech"))])
        self.assertEqual(sample(rows)[1], "no")
        rows[-1][2]["ask"] = "root-again-2"
        self.assertEqual(sample(rows)[1], "no")
        rows[-1][2]["ask"] = "prior"
        self.assertEqual(sample(rows)[1], "yes")


if __name__ == "__main__":
    unittest.main()
