"""python3 -B -I test_kept_in_sight.py"""
import base64, contextlib, gzip, importlib.util, io, json, math, os, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("kept", os.path.join(HERE, "kept_in_sight.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
WALL = 1_798_000_000_000


def record(seconds, age, place=lambda s: (0.4, 0.5), yaw=lambda s: 0.0, to="thing", pitch=lambda s: 5.0, shoulder=lambda s: 0.0):
    """A minded second each, and the pose ten times in it."""
    minds = [(WALL + s * 1_000, {"at_us": (1_000 + s) * 1_000_000, "attends": {"to": to, "step": "s-1", "since_us": 1, "seen_at_us": int((1_000 + s - age(s)) * 1e6), **({"at": dict(zip("xy", place(s)))} if to == "thing" else {})}})
             for s in range(seconds)]
    poses = [(WALL + tenth * 100, {"base_yaw": yaw(tenth / 10), "head_pitch": pitch(tenth / 10), "shoulder": shoulder(tenth / 10), "elbow": 0.0}) for tenth in range(-200, seconds * 10)]
    return minds, poses


def says(*args, **more):
    with contextlib.redirect_stdout(io.StringIO()):
        return K.show(K.measure(*record(*args, **more)))


class Kept(unittest.TestCase):
    def test_a_place_told_each_second_that_stays(self):
        self.assertEqual(says(900, lambda s: 1.0), "FRESH holds · STAYS holds · STILL holds")

    def test_one_that_grows_old(self):
        self.assertEqual(says(900, lambda s: s % 60).split(" · ")[0], "FRESH MISSED")
        # As old as it is because the head has turned away: that's no fault of it.
        away = says(900, lambda s: s % 60 if s % 60 > 5 else 1.0, yaw=lambda s: 0.0 if s % 60 <= 5 else 40.0)
        self.assertEqual(away.split(" · ")[0], "FRESH holds")

    def test_how_often_the_mind_speaks_changes_nothing(self):
        """Arena's: each place new as it's told, and the next 9.5 s later: 1.5 of 9.5 s too old, whether it is said again each second, twice or four times as often."""
        for each in (1_000, 500, 250):
            minds = [(WALL + ms, {"at_us": (10 ** 6 + ms) * 1_000, "attends": {"to": "thing", "step": "s-1", "since_us": 1, "seen_at_us": (10 ** 6 + ms - ms % 9_500) * 1_000, "at": {"x": 0.4, "y": 0.5}}})
                     for ms in sorted({*range(0, 760_000, each), *range(0, 760_000, 9_500)})]
            got = K.measure(minds, [(WALL + tenth * 100, {"base_yaw": 0.0}) for tenth in range(-200, 7_600)])
            self.assertAlmostEqual(K.older(got["ages"], 8_000_000) / 1e6, 120, delta=2)
            self.assertAlmostEqual(K.at_share(got["ages"], 5), 4.75, delta=0.1)
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertTrue(K.show(got).startswith("FRESH MISSED"))
        self.assertEqual(K.older([(0, 8_000_000)], 8_000_000), 0)
        # A new place every 8.5 s, 349 to 351 ms old as it comes: 67.92, 68 and 68.08 of 680 s.
        for ms, says_ in ((349, "holds"), (350, "holds"), (351, "MISSED")):
            for each in (1_000, 500, 250):
                minds = [(WALL + at, {"at_us": (10 ** 6 + at) * 1_000, "attends": {"to": "thing", "step": "s-1", "since_us": 1, "seen_at_us": (10 ** 6 + at - at % 8_500 - ms) * 1_000, "at": {"x": 0.4, "y": 0.5}}})
                         for at in sorted({*range(0, 680_001, each), *range(0, 680_001, 8_500)})]
                with contextlib.redirect_stdout(io.StringIO()):
                    said = K.show(K.measure(minds, [(WALL + tenth * 100, {"base_yaw": 0.0}) for tenth in range(-200, 6_801)]))
                self.assertEqual(said.split(" · ")[0], f"FRESH {says_}", (ms, each))

    def test_one_that_wanders_while_the_lamp_stands_still(self):
        wanders = lambda s: (0.4 + (s % 2) * 0.05, 0.5)
        self.assertEqual(says(900, lambda s: 1.0, wanders).split(" · ")[1], "STAYS MISSED")
        # With a head that moves between the two pictures nothing can be said of it.
        self.assertEqual(says(900, lambda s: 1.0, wanders, yaw=lambda s: s % 4).split(" · ")[1], "STAYS too few")
        self.assertEqual(K.measure(*record(900, lambda s: 1.0, wanders, yaw=lambda s: s % 4))["moved"], 899)

    def test_a_head_that_twitches(self):
        twitch = lambda s: 6.0 if s % 5 < 0.5 else 0.0
        self.assertEqual(says(900, lambda s: 1.0, yaw=twitch).split(" · ")[2], "STILL MISSED")
        # A nod as well (Look-up); and not an arm that goes up as the head goes down by as much: it points where it did.
        self.assertEqual(says(900, lambda s: 1.0, pitch=twitch).split(" · ")[2], "STILL MISSED")
        self.assertEqual(says(900, lambda s: 1.0, pitch=twitch, shoulder=lambda s: -twitch(s)).split(" · ")[2], "STILL holds")
        # One turn that stays is no twitch, nor is a breath of a degree.
        self.assertEqual(K.swings([(n * 100, 0.0 if n < 50 else 20.0) for n in range(100)]), 0)
        self.assertEqual(K.swings([(n * 100, math.sin(n / 5)) for n in range(300)]), 0)
        self.assertEqual(K.swings([(n * 100, 6.0 if n in (10, 11, 60) else 0.0) for n in range(100)]), 2)

    def test_too_little_says_nothing(self):
        self.assertEqual(says(500, lambda s: 1.0), "TOO FEW")
        self.assertEqual(says(900, lambda s: 1.0, to="person"), "TOO FEW")

    def test_the_record_as_the_bus_writes_it(self):
        minds, poses = record(3, lambda s: 1.0)
        wire = lambda at, topic, body: json.dumps({"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})
        rows = [wire(at, "mind/state", body) for at, body in minds] + [wire(at, "body/joint_states", {"name": list(pose), "position": [math.radians(one) for one in pose.values()]}) for at, pose in poses]
        with tempfile.TemporaryDirectory() as folder:
            name = os.path.join(folder, "bus.jsonl.gz")
            with gzip.open(name, "wt") as file:
                file.write("\n".join([*rows, rows[0], "not a line", '{"t": "mind/state"}']))
            got = K.read([name])
            self.assertEqual((len(got[0]), len(got[1])), (3, 230))
            self.assertEqual(K.read([name], WALL + 1_000)[0][0][0], WALL + 1_000)


if __name__ == "__main__":
    unittest.main()
