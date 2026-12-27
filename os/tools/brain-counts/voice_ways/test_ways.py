"""python3 -B -I test_ways.py: a made tone for a voice, noise for a whisper."""
import array, importlib.util, math, os, random, unittest

spec = importlib.util.spec_from_file_location("ways", os.path.join(os.path.dirname(os.path.abspath(__file__)), "ways.py"))
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)


def sound(seconds, hertz=0, loud=6000, click=False):
    chance, n = random.Random(1), int(seconds * W.RATE)
    fade = lambda at: min(1, at / 1200, (n - at) / 2400)
    one = lambda at: (math.sin(math.tau * hertz * at / W.RATE) + .3 * math.sin(2 * math.tau * hertz * at / W.RATE)) if hertz else chance.uniform(-1, 1)
    made = array.array("h", [int(loud * fade(at) * one(at)) for at in range(n)] + [0] * 1200)
    if click:
        made[1000] = 30000
    return made


class Ways(unittest.TestCase):
    def test_a_voice_and_a_whisper(self):
        voice, air = W.measured(sound(1, 240), 12), W.measured(sound(1), 12)
        self.assertGreater(voice["tone"], .9)
        self.assertAlmostEqual(voice["pitch"], 240, delta=8)
        self.assertLess(air["tone"], .1)
        self.assertEqual(W.judged("whispers", air, voice), {"way": True, "loud": True, "whole": True})
        self.assertFalse(W.judged("whispers", voice, voice)["way"])

    def test_slow_quiet_cut_and_clicked(self):
        plain, slow = W.measured(sound(1, 240), 12), W.measured(sound(1.4, 230), 12)
        self.assertEqual(W.judged("sleepy", slow, plain), {"way": True, "loud": True, "whole": True})
        self.assertFalse(W.judged("sleepy", plain, plain)["way"])
        self.assertFalse(W.judged("sleepy", W.measured(sound(1.4, 230, 2000), 12), plain)["loud"])
        self.assertFalse(W.judged("sleepy", W.measured(sound(1.4, 230)[:20000], 12), plain)["whole"])
        self.assertFalse(W.judged("sleepy", W.measured(sound(1.4, 230, click=True), 12), plain)["whole"])


unittest.main()
