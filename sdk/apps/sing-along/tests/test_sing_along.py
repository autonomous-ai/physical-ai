"""Sing along's own part: the tune it makes (only from a key and a tempo), keeping time, and the app's answers.

Run from the repository root: python3 -I -m unittest discover -s sdk/apps/sing-along/tests
No network: the singing server and the lamp are stand-ins. Every note here is made up; no real song is in it."""

import asyncio
import inspect
import io
import json
import re
import sys
import time
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE / "src"))
sys.path.insert(0, str(HERE.parent / "sing" / "src"))

from sing import app as singing  # noqa: E402
from sing_along import app, beat, harmony  # noqa: E402

NOTE = re.compile(r"^(C|C#|D|Eb|E|F|F#|G|Ab|A|Bb|B)(-?\d)$")


def midi(name: str) -> int:
    letter, octave = NOTE.match(name).groups()
    return harmony.NAMES.index(letter) + 12 * (int(octave) + 1)


class Harmony(unittest.TestCase):
    def test_keys_are_read_as_said(self):
        self.assertEqual(harmony.parse_key("A minor"), (9, "minor"))
        self.assertEqual(harmony.parse_key("F#m"), (6, "minor"))
        self.assertEqual(harmony.parse_key("Bb"), (10, "major"))
        self.assertEqual(harmony.parse_key("Db major"), (1, "major"))
        self.assertEqual(harmony.parse_key("e minor"), (4, "minor"))
        for nothing in ("", "H major", "C lydian-ish", "loud"):
            self.assertIsNone(harmony.parse_key(nothing), nothing)

    def test_every_note_is_in_the_keys_five_note_scale_and_the_voices_range(self):
        for key in ("C major", "A minor", "F#m", "Eb", "B minor"):
            tonic, mode = harmony.parse_key(key)
            for line in harmony.phrases(key, 6, seed="t"):
                for note in line["notes"]:
                    m = midi(note["pitch"])
                    self.assertIn((m - tonic) % 12, harmony.PENTATONIC[mode], (key, note))
                    self.assertTrue(harmony.LOW <= m <= harmony.HIGH, (key, note))

    def test_each_phrase_is_exactly_its_bars_and_comes_home_long(self):
        for bars, per in ((2, 4), (2, 3), (1, 4)):
            for line in harmony.phrases("G major", 4, bars=bars, beats_per_bar=per, seed="x"):
                self.assertEqual(sum(n["beats"] for n in line["notes"]), bars * per)
                last = line["notes"][-1]
                self.assertEqual((midi(last["pitch"]) % 12, last["beats"]), (7, 2))

    def test_it_sings_vocables_only_never_words(self):
        for line in harmony.phrases("D minor", 8, seed="w"):
            for note in line["notes"]:
                self.assertIn(note["word"], harmony.VOCABLES)

    def test_the_same_seed_is_the_same_tune_and_another_another(self):
        self.assertEqual(harmony.phrases("C", 2, seed="a"), harmony.phrases("C", 2, seed="a"))
        self.assertNotEqual(harmony.phrases("C", 2, seed="a"), harmony.phrases("C", 2, seed="b"))

    def test_nothing_of_the_music_but_its_key_can_come_in(self):
        # The copyright line, held by the shape of the code: the tune is made from a key, a count, its bars and a
        # seed. No parameter takes notes, a melody, a recording or words.
        self.assertEqual(list(inspect.signature(harmony.phrases).parameters),
                         ["key", "count", "bars", "beats_per_bar", "seed"])
        with self.assertRaises(ValueError):
            harmony.phrases("not a key", 1)


class Beat(unittest.TestCase):
    def test_the_next_downbeat_after_the_lead(self):
        grid = beat.Grid(bpm=120, beat_at=0.0, bar_at=1.0)  # a bar every 2 s, one at 1.0
        self.assertAlmostEqual(grid.next_onset(now=10.0, lead=0.0), 11.0)
        self.assertAlmostEqual(grid.next_onset(now=10.0, lead=1.5), 13.0)
        self.assertAlmostEqual(grid.next_onset(now=0.0, lead=0.0), 1.0)
        self.assertAlmostEqual(grid.next_onset(now=-6.0, lead=0.0), -5.0)  # an anchor ahead steps back

    def test_with_no_downbeat_known_the_next_beat(self):
        grid = beat.Grid(bpm=100, beat_at=5.0)
        self.assertAlmostEqual(grid.next_onset(now=5.1, lead=0.0), 5.6)

    def test_the_sound_is_asked_its_latency_early(self):
        self.assertAlmostEqual(beat.send_at(20.0, 0.18), 19.82)

    def test_a_sway_is_always_within_the_doors_move(self):
        for bpm in (40, 60, 92, 120, 174, 240):
            for beats in (4, 8, 16, 32):
                frames, step_ms = beat.sway(bpm, beats)
                if not frames:
                    continue
                self.assertTrue(beat.STEP_MS_LEAST <= step_ms <= beat.STEP_MS_MOST, (bpm, beats, step_ms))
                whole = (len(frames) - 1) * step_ms / 1000
                self.assertTrue(beat.MOVE_S_LEAST <= whole <= beat.MOVE_S_MOST, (bpm, beats, whole))
                self.assertEqual(frames[0], [0.0] * 5)
                self.assertEqual(frames[-1], [0.0] * 5)
                self.assertTrue(all(len(f) == 5 for f in frames))
                # whole counts, within the body's reach and speed (os/crates/body/src/moves.rs FARTHEST, FASTEST)
                self.assertTrue(all(isinstance(v, int) for f in frames for v in f))
                self.assertTrue(all(abs(f[j]) <= (200, 200, 150, 350, 350)[j] for f in frames for j in range(5)))
                fastest = max(abs(b[j] - a[j]) * 1000 / step_ms for a, b in zip(frames, frames[1:]) for j in range(5))
                self.assertLess(fastest, 800, (bpm, beats))

    def test_a_sway_goes_left_and_right_on_the_beat(self):
        frames, step_ms = beat.sway(120, 8)
        self.assertEqual(step_ms, 500)
        yaws = [f[2] for f in frames[1:-1]]
        self.assertTrue(all(a == -b for a, b in zip(yaws, yaws[1:])))


class StandInLamp:
    def __init__(self):
        self.played, self.moves, self.answers, self.stopped = [], [], [], 0
        self.leases = []
        self.next_id = 1

    async def say(self, text):
        raise AssertionError("sing-along says nothing")

    async def upload_sound(self, name, wav):
        pass

    async def request(self, op, *, on_id=None, **fields):
        id_ = self.next_id
        self.next_id += 1
        if on_id:
            on_id(id_)
        self.played.append((time.monotonic(), op, fields.get("name")))
        return {"ok": True}

    def lease(self, *parts, **_):
        lamp = self

        class Held:
            async def __aenter__(self):
                lamp.leases.append(parts)

            async def __aexit__(self, *_):
                pass
        return Held()

    async def move(self, frames, step_ms, *, wait=False):  # lampos's `move`: the door's op, frames and step_ms only
        self.moves.append({"frames": frames, "step_ms": step_ms})
        return {"ok": True}

    async def stop(self):
        self.stopped += 1

    async def answer(self, call, **answer):
        self.answers.append((call, answer))


class Server:
    """The singing server: what was queued, and a stream of silence for any song."""

    def __init__(self):
        self.bodies, self.cancelled = [], []

    def request(self, method, path, body=None, timeout=120):
        if method == "POST":
            self.bodies.append(body)
            return io.BytesIO(json.dumps({"id": f"s{len(self.bodies)}", "stream": "/s"}).encode())
        if method == "DELETE":
            self.cancelled.append(path)
            return io.BytesIO(b"")
        return io.BytesIO(b"RIFF....WAVEfmt " + b"data" + b"\0" * 4 + b"\0" * (singing.RATE * 2 * 12))


MADE_UP = {"title": "Made Up Tune", "bpm": 100, "public_domain": True,
           "lines": [{"notes": [{"word": "hey", "pitch": "C4", "beats": 1}, {"word": "ho", "pitch": "D4", "beats": 1}]}]}


class Answers(unittest.TestCase):
    def setUp(self):
        self.server = Server()
        self.queued_by_sing = []

        def sing_queue(score):
            self.queued_by_sing.append(score)
            return {"id": "w1", "stream": "/s"}

        def no_look_up(*_):
            raise AssertionError("sing-along never looks a song up while music plays")

        patches = [mock.patch.multiple(singing, API="http://stand-in", KEY="k", VOICE="v", FOUND={}),
                   mock.patch.object(singing, "request", self.server.request),
                   mock.patch.object(singing, "queue", sing_queue),
                   mock.patch.object(singing, "look_up", no_look_up),
                   mock.patch.object(singing, "catalog", lambda: {"made-up-tune": dict(MADE_UP)})]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)

    def run_case(self, case):
        asyncio.run(asyncio.wait_for(case(), 10))

    def test_without_a_key_it_queues_nothing_and_says_why(self):
        async def case():
            lamp = StandInLamp()
            got = await app.App(lamp).answer_of("sing_along", {"bpm": 120})
            self.assertIn("key", got["error"])
            self.assertEqual(self.server.bodies, [])
        self.run_case(case)

    def test_not_set_up_is_said(self):
        async def case():
            with mock.patch.object(singing, "KEY", ""):
                got = await app.App(StandInLamp()).answer_of("sing_along", {"key": "C", "bpm": 120})
            self.assertIn("isn't set up", got["error"])
        self.run_case(case)

    def test_it_hums_in_the_musics_key_with_the_servers_transpose_off(self):
        async def case():
            lamp = StandInLamp()
            a = app.App(lamp)
            got = await a.answer_of("sing_along", {"key": "A minor", "bpm": 240, "phrases": 1})
            self.assertTrue(got["result"]["humming"])
            body = self.server.bodies[0]
            self.assertEqual(body["transpose"], 0)
            self.assertEqual(body["score"]["bpm"], 240)
            for note in body["score"]["lines"][0]["notes"]:
                self.assertIn((midi(note["pitch"]) - 9) % 12, harmony.PENTATONIC["minor"])
            a.singer.stop("test")
        self.run_case(case)

    def test_a_fresh_beat_fact_wins_and_the_first_note_waits_for_the_downbeat(self):
        async def case():
            lamp = StandInLamp()
            a = app.App(lamp)
            now = time.monotonic()
            downbeat = now + 0.6
            a.on_music({"bpm": 240, "beat_at_us": int(downbeat * 1e6), "bar_at_us": int(downbeat * 1e6),
                        "beats_per_bar": 4, "key": "D major"})
            got = await a.answer_of("sing_along", {"key": "F minor", "bpm": 90, "phrases": 1})
            self.assertEqual((got["result"]["key"], got["result"]["bpm"]), ("D major", 240))
            self.assertTrue(got["result"]["on_the_beat"])
            while not lamp.played:
                await asyncio.sleep(0.02)
            heard_at = lamp.played[0][0] + app.PLAY_LATENCY_S
            self.assertGreaterEqual(heard_at, downbeat - 0.02)
            self.assertLess(heard_at, downbeat + 0.25)
            await asyncio.sleep(0.05)
            self.assertEqual(len(lamp.moves), 1, "a sway with the line")
            self.assertEqual(lamp.leases, [("body",)], "under the body's lease")
            a.singer.stop("test")
        self.run_case(case)

    def test_an_old_beat_fact_is_not_used(self):
        clock = [100.0]
        a = app.App(StandInLamp(), clock=lambda: clock[0])
        a.on_music({"bpm": 128, "key": "C"})
        self.assertEqual(a.fresh_music()["bpm"], 128)
        clock[0] += app.FACT_LASTS_S + 0.1
        self.assertEqual(a.fresh_music(), {})

    def test_a_named_song_of_its_own_is_sung_with_its_words(self):
        async def case():
            a = app.App(StandInLamp())
            got = await a.answer_of("sing_along", {"song": "made up tune", "bpm": 120})
            self.assertEqual(got["result"]["singing"], "Made Up Tune")
            self.assertEqual(self.queued_by_sing[0]["bpm"], 120)
            self.assertEqual(self.server.bodies, [])
            a.singer.stop("test")
        self.run_case(case)

    def test_a_named_song_it_hasnt_got_is_hummed_never_looked_up(self):
        async def case():
            a = app.App(StandInLamp())
            got = await a.answer_of("sing_along", {"song": "Some Hit Of This Year", "key": "E", "bpm": 120})
            self.assertTrue(got["result"]["humming"])
            self.assertIn("not one of its public-domain songs", got["result"]["now"])
            self.assertEqual(self.queued_by_sing, [])
            a.singer.stop("test")
        self.run_case(case)

    def test_a_touch_or_the_stop_tool_ends_it(self):
        async def case():
            for stop in ("touch", "tool"):
                lamp = StandInLamp()
                a = app.App(lamp)
                await a.answer_of("sing_along", {"key": "C", "bpm": 240, "phrases": 2})
                await asyncio.sleep(0.1)
                if stop == "touch":
                    await a.on_touch({"kind": "pet"})
                else:
                    got = await a.answer_of("stop_singing_along", {})
                    self.assertTrue(got["result"]["stopped"])
                self.assertIsNone(a.singer.task)
                await asyncio.sleep(0.05)
                self.assertGreaterEqual(lamp.stopped, 1)
        self.run_case(case)


class Tools(unittest.TestCase):
    def test_the_tools_file_keeps_the_lamps_checks(self):
        tools = json.loads((HERE / "tools.json").read_text())["tools"]
        self.assertLessEqual(len(tools), 8)
        self.assertLessEqual((HERE / "tools.json").stat().st_size, 8 * 1024)
        for tool in tools:
            self.assertRegex(tool["name"], r"^[a-z][a-z0-9_]{0,29}$")
            self.assertLessEqual(len("sing-along") + len(tool["name"]), 47)
            self.assertLessEqual(len(tool["description"]), 150, tool["name"])
            self.assertLessEqual(len(json.dumps(tool["parameters"])), 1024)


if __name__ == "__main__":
    unittest.main()
