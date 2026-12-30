#!/usr/bin/env python3
"""python3 -B how_loud_test.py: made recordings with a known loudness, in the recorder's own shape."""
import contextlib, gzip, io, json, os, tempfile, time, unittest

import how_loud

T, U = 50_000_000_000, 1_798_360_000_000


def piece(folder, call=20, rest=20, raised=0, packed=False, volumes=((0, 80),)):
    """Two calls into the lamp's voice, which ends 0.8 s after each begins, and two into silence. One of these no name's ear has, only a line."""
    os.makedirs(folder)
    calls = {6: True, 13: True, 25: False, 32: False}
    speaks = lambda s: any(at - 5 <= s < at + 0.8 for at, over in calls.items() if over)

    def level(s):
        for at, over in calls.items():
            if at <= s < at + 3:
                return -15 if speaks(s) else -60 + (call if s < at + 1.2 else rest + raised * over)
        return -15 if speaks(s) else -60

    def put(topic, all_):
        name = os.path.join(folder, topic.replace("/", "_") + ".jsonl")
        with (gzip.open(name + ".gz", "wt") if packed else open(name, "w")) as to:
            for s, says in all_:
                to.write(json.dumps({"header": {"topic": topic, "at_us": T + int(s * 1e6), "at_unix_ms": U + int(s * 1e3), "seq": 1}, "payload": says}) + "\n")
            to.write('{"header": {"at_us"')  # a recorder that was stopped

    put("ears/level", [(i / 10, {"level_db": level(i / 10), "floor_db": -60.0, "own_voice": speaks(i / 10 - 0.2) or speaks(i / 10)}) for i in range(400)])
    put("speaker/played", [(i / 50, {"of": "a", "start_us": T + i * 20000, "end_us": T + i * 20000 + 20000, "level": 0.5}) for i in range(1000) if speaks(i / 50)])
    put("speaker/volume", [(s, {"volume": volume, "muted": False}) for s, volume in volumes])
    put("name/heard", [(at + 0.6 + more, {"hearing": n, "score": score, "ago_ms": int((0.6 + more) * 1000)})
                       for n, at in ((1, 6), (2, 13), (4, 32)) for more, score in ((0, 0.6), (0.1, 0.9))])
    line = lambda words, at: (at + 2, {"line": "l", "final": True, "words": words, "start_us": T + int(at * 1e6)})
    put("hearing/line", [line("Hey Lamp, a SECRET.", 6), line("Hey Liz, a SECRET.", 25), line("No SECRET here.", 28)])


def run(*args):
    told = io.StringIO()
    with contextlib.redirect_stdout(told):
        how_loud.main(list(args))
    return told.getvalue()


class HowLoud(unittest.TestCase):
    def setUp(self):
        at = tempfile.TemporaryDirectory()
        self.addCleanup(at.cleanup)
        self.people, self.macs = os.path.join(at.name, "people"), os.path.join(at.name, "macs")

    def test_a_known_difference_comes_out_and_no_word(self):
        piece(self.people, call=26, rest=23, raised=5, packed=True)
        piece(self.macs)
        told = run(self.people, "--macs", self.macs)
        self.assertIn("people: 2 calls into silence, 2 into its voice", told)
        self.assertIn("the call, into silence: 26.0 dB", told)
        self.assertIn("into its voice at 80: 28.0 dB (28 to 28, 2 calls), so +5.0 dB; its name heard 2 of 2", told)
        self.assertIn("+6.0 dB into silence", told)
        self.assertIn("at 80 by +5.0 dB (a Mac's +0.0 taken off)", told)
        self.assertNotIn("SECRET", told)

    def test_the_lamp_itself_is_never_taken_for_the_caller(self):
        for louder in (0, 6):
            with self.subTest(louder=louder):
                folder = f"{self.people}{louder}"
                piece(folder, rest=10 + louder, raised=louder)
                self.assertIn(f"at 80: {10 + 2 * louder:.1f} dB", run(folder))

    def test_a_call_counts_by_when_it_was_said_and_once(self):
        piece(self.people)
        clock = lambda s: time.strftime("%H:%M:%S", time.localtime(U / 1000 + s))
        self.assertIn("0 calls into silence, 1 into its voice", run(self.people, "--from", clock(4), "--to", clock(7)))
        # Its line is told at 8 s, and it is no call of that time.
        self.assertIn("0 calls into silence, 0 into its voice", run(self.people, "--from", clock(7), "--to", clock(9)))

    def test_a_volume_nobody_told_is_beside_no_other(self):
        for volumes in ((), ((39, 80),)):
            with self.subTest(volumes=volumes):
                people, macs = f"{self.people}{len(volumes)}", f"{self.macs}{len(volumes)}"
                piece(people, raised=5, volumes=volumes)
                piece(macs, volumes=volumes)
                told = run(people, "--macs", macs)
                self.assertIn("at a volume nobody told: no Mac beside it", told)
                self.assertNotIn("they raise their voice over", told)


if __name__ == "__main__":
    unittest.main()
