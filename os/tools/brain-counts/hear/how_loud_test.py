#!/usr/bin/env python3
"""python3 -B how_loud_test.py: made recordings with a known loudness, in the recorder's own shape."""
import base64, contextlib, gzip, io, json, math, os, struct, tempfile, unittest

import how_loud

T, U = 50_000_000_000, 1_798_360_000_000


def tone(dbfs, n=320):
    top = 32768 * 10 ** (dbfs / 20) * math.sqrt(2)
    return struct.pack(f"<{n}h", *(round(top * math.sin(i * 0.3)) for i in range(n)))


def piece(folder, over_db, silent_db, packed):
    """Twenty seconds of the lamp's voice with two calls over it, then two calls into silence. The third call no name's ear has, only a line."""
    os.makedirs(folder)
    head = lambda topic, s: {"topic": topic, "at_us": T + int(s * 1e6), "at_unix_ms": U + int(s * 1e3), "seq": int(s * 50), "boot": "b"}

    def put(topic, all_):
        name = os.path.join(folder, topic.replace("/", "_") + ".jsonl")
        with (gzip.open(name + ".gz", "wt") if packed else open(name, "w")) as to:
            to.writelines(json.dumps({"header": head(topic, s), **one}) + "\n" for s, one in all_)
            to.write('{"header": {"at_us"')  # a recorder that was stopped

    calls = {6: over_db, 13: over_db, 25: silent_db - 60, 32: silent_db - 60}
    level = lambda s: next((loud for at, loud in calls.items() if at <= s < at + 0.5), -40 if s < 20 else -80)
    put("mic2/over_voice", [(i / 50, {"payload_b64": base64.b64encode(b'{"sequence":1}\n' + tone(level(i / 50))).decode()}) for i in range(2000)])
    put("speaker/played", [(i / 50, {"payload": {"of": "a", "from": 0, "to": 480, "start_us": T + i * 20000, "end_us": T + i * 20000 + 20000, "level": 0.5}}) for i in range(1000)])
    put("speaker/volume", [(0, {"payload": {"volume": 80, "muted": False}})])
    put("ears/level", [(i / 10, {"payload": {"level_db": -15 if i < 200 else level(i / 10) if i / 10 >= 25 and level(i / 10) > -80 else -60.0,
                                             "floor_db": -60.0, "own_voice": i < 202}}) for i in range(400)])
    put("name/heard", [(at + 0.6 + more, {"payload": {"hearing": n, "score": score, "ago_ms": int((0.6 + more) * 1000)}})
                       for n, at in ((1, 6), (2, 13), (4, 32)) for more, score in ((0, 0.6), (0.1, 0.9))])
    line = lambda words, at: (at + 2, {"payload": {"line": "l", "final": True, "words": words, "start_us": T + int(at * 1e6)}})
    put("hearing/line", [line("Hey Lamp, a SECRET.", 6), line("Hey Liz, a SECRET.", 25), line("No SECRET here.", 28)])


class HowLoud(unittest.TestCase):
    def test_a_known_difference_comes_out_and_no_word(self):
        with tempfile.TemporaryDirectory() as at:
            people, macs = os.path.join(at, "people"), os.path.join(at, "macs")
            piece(people, -14, 23, True)
            piece(macs, -20, 20, False)
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                how_loud.main(["--they-said-yes", people, "--macs", macs])
            told = told.getvalue()
        self.assertIn("4 calls, 2 into silence, 2 over its voice", told)
        self.assertIn("at the base:  23.0 dB", told)
        self.assertIn("over its voice at 80: -14.0 dBFS", told)
        self.assertIn("nobody calling: -40.0 dBFS", told)
        self.assertIn("+3.0 dB into silence", told)
        self.assertIn("over its voice at 80: +6.0 dB, so they raise their voice by +3.0 dB more", told)
        self.assertNotIn("SECRET", told)

    def test_people_only_with_their_yes(self):
        with self.assertRaises(SystemExit):
            how_loud.main(["people", "--macs", "macs"])


if __name__ == "__main__":
    unittest.main()
