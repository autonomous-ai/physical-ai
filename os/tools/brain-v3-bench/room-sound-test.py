#!/usr/bin/env python3
"""room_sound.py's tests: the commands each case plays, in order, with nothing played aloud."""
import importlib.util
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


rs = load("room_sound", "room_sound.py")


class Proc:
    def __init__(self, log, cmd):
        self.log, self.cmd = log, cmd
        log.append(("start", cmd))

    def terminate(self):
        self.log.append(("stop", self.cmd))

    def wait(self):
        return 0


class Fake:
    """Records every command, and moves a clock by 1 s for each one run to its end."""

    def __init__(self):
        self.log, self.now = [], 1000.0

    def run(self, cmd, check):
        self.log.append(("run", cmd))
        if "-o" in cmd:
            open(cmd[cmd.index("-o") + 1], "w").close()
        self.now += 1.0

    def popen(self, cmd):
        return Proc(self.log, cmd)

    def clock(self):
        return self.now

    def sleep(self, s):
        self.log.append(("sleep", s))
        self.now += s


def player(fake, workdir):
    return rs.Player("Karen", 150, run=fake.run, popen=fake.popen, clock=fake.clock, sleep=fake.sleep,
                     workdir=workdir)


class Cases(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.fake = Fake()
        self.p = player(self.fake, self.dir.name)

    def tearDown(self):
        self.dir.cleanup()

    def test_plain_is_the_say_voice_as_before(self):
        start, end = self.p.play("plain", "Hey Lamp, what time is it?")
        self.assertEqual(self.fake.log, [("run", ["say", "-v", "Karen", "-r", "150", "Hey Lamp, what time is it?"])])
        self.assertEqual((start, end), (1_000_000, 1_001_000))

    def test_far_is_rendered_then_played_11_db_lower(self):
        self.p.play("far", "Hey Lamp, what time is it?")
        (_, render), (_, play) = self.fake.log
        self.assertEqual(render, ["say", "-v", "Karen", "-r", "150", "-o", os.path.join(self.dir.name, "far.aiff"),
                                  "Hey Lamp, what time is it?"])
        self.assertEqual(play, ["afplay", "-v", "0.2818", os.path.join(self.dir.name, "far.aiff")])

    def test_busy_starts_the_room_before_the_line_and_stops_it_after(self):
        start, end = self.p.play("busy", "Hey Lamp, what time is it?")
        kinds = [k for k, _ in self.fake.log]
        # The four voices rendered once, started, a second's lead, the line, a second after, all four stopped.
        self.assertEqual(kinds, ["run"] * 4 + ["start"] * 4 + ["sleep", "run", "sleep"] + ["stop"] * 4)
        started = [c for k, c in self.fake.log if k == "start"]
        self.assertTrue(all(c[:3] == ["afplay", "-v", "0.1585"] for c in started))
        self.assertEqual([c[3] for c in started], [os.path.join(self.dir.name, "bed-%s.aiff" % v) for v in rs.BED_VOICES])
        line = [c for k, c in self.fake.log if k == "run"][-1]
        self.assertEqual(line[-1], "Hey Lamp, what time is it?")
        self.assertEqual(end - start, 1000)
        # The bed is rendered once: a second busy line plays the same files.
        self.fake.log.clear()
        self.p.play("busy", "Hey Lamp, turn the light warmer.")
        self.assertEqual(sum(1 for k, _ in self.fake.log if k == "run"), 1)

    def test_the_room_stops_even_when_the_line_fails(self):
        def fail(cmd, check):
            self.fake.log.append(("run", cmd))
            if cmd[0] == "say" and "-o" not in cmd:
                raise RuntimeError("say failed")
            if "-o" in cmd:
                open(cmd[cmd.index("-o") + 1], "w").close()
        self.p.run = fail
        with self.assertRaises(RuntimeError):
            self.p.play("busy", "Hey Lamp, what time is it?")
        self.assertEqual(sum(1 for k, _ in self.fake.log if k == "stop"), 4)

    def test_heldout_plays_the_voice_s_call_then_the_rest_in_the_bench_s_voice(self):
        self.p.play("heldout", "Hey Lamp, what time is it?", clip="/clips/a01.wav")
        self.assertEqual(self.fake.log, [("run", ["afplay", "/clips/a01.wav"]),
                                         ("run", ["say", "-v", "Karen", "-r", "150", "what time is it?"])])

    def test_heldout_takes_its_clips_in_turn_and_needs_one_and_a_line_that_opens_with_the_call(self):
        clips = os.path.join(self.dir.name, "clips")
        os.mkdir(clips)
        self.p.heldout_dir = clips
        with self.assertRaises(ValueError):  # no clips yet
            self.p.play("heldout", "Hey Lamp, what time is it?")
        for name in ("b.wav", "a.aiff", "notes.txt"):
            open(os.path.join(clips, name), "w").close()
        for _ in range(3):
            self.p.play("heldout", "Hey Lamp", clip=None)
        self.assertEqual([c[1] for k, c in self.fake.log if k == "run"],
                         [os.path.join(clips, n) for n in ("a.aiff", "b.wav", "a.aiff")])
        self.fake.log.clear()
        with self.assertRaises(ValueError):
            self.p.play("heldout", "What time is it?", clip="/clips/a01.wav")
        with self.assertRaises(ValueError):
            self.p.play("loud", "Hey Lamp, what time is it?")
        self.assertEqual(self.fake.log, [])


class LiveCall(unittest.TestCase):
    def test_play_gives_the_line_s_own_span_in_seconds_from_the_call(self):
        fake = Fake()
        clock = iter([100.0])

        class P:
            def __init__(self, voice, rate, clock):
                self.args = (voice, rate)

            def play(self, case, text, clip):
                # The bed's second before the line, then a 2 s line.
                return 101_000.0, 103_000.0

        real, mono = rs.Player, rs.time.monotonic
        rs.Player, rs.time.monotonic = P, lambda: next(clock)
        rs._players.clear()
        try:
            self.assertEqual(rs.play("busy", "Hey Lamp, what time is it?", "Karen", 150), (1.0, 3.0))
            self.assertIn(("Karen", 150), rs._players)
        finally:
            rs.Player, rs.time.monotonic = real, mono
            rs._players.clear()
        self.assertEqual(fake.log, [])


class Rules(unittest.TestCase):
    def test_the_room_never_says_the_name(self):
        self.assertFalse([t for t in rs.BED_TALK if rs.has_name(t)])

    def test_levels(self):
        self.assertAlmostEqual(rs.gain(0), 1.0)
        self.assertAlmostEqual(rs.gain(20), 0.1)
        # Four voices at 16 dB under add to about 10 dB under the line.
        import math
        self.assertAlmostEqual(-10 * math.log10(len(rs.BED_VOICES) * rs.gain(rs.BED_UNDER_DB) ** 2), 10, delta=0.1)
        self.assertAlmostEqual(rs.FAR_UNDER_DB, 20 * math.log10(2.5 / 0.7), delta=0.1)

    def test_the_busy_room_at_most_once_an_hour(self):
        h = 3_600_000
        self.assertTrue(rs.busy_due(None, 5 * h))
        self.assertFalse(rs.busy_due(5 * h, 5 * h + h - 1))
        self.assertTrue(rs.busy_due(5 * h, 6 * h))

    def test_after_the_call(self):
        self.assertEqual(rs.after_call("Hey Lamp, what time is it?"), "what time is it?")
        self.assertEqual(rs.after_call("hey lamp. Look left."), "Look left.")
        self.assertEqual(rs.after_call("Hey Lamp"), "")


if __name__ == "__main__":
    unittest.main()
