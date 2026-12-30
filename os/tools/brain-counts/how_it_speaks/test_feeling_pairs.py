"""Synthetic signals only. No clips from the lamp or expected marks."""
import contextlib
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
import wave

import numpy as np


spec = importlib.util.spec_from_file_location("pair", Path(__file__).with_name("feeling_pairs.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)


def signal(hz, seconds=0.5, gain=.2, sweep=0):
    frequency = np.linspace(hz - sweep, hz + sweep, round(seconds * P.RATE))
    return gain * np.sin(np.cumsum(frequency) * (2*np.pi/P.RATE))


def save(path, x, rate=P.RATE):
    with wave.open(str(path), "wb") as f:
        f.setparams((1, 2, rate, 0, "NONE", ""))
        f.writeframes(np.rint(x * 32767).astype("<i2").tobytes())


class Acoustic(unittest.TestCase):
    def test_pitch(self):
        for hz in (76, 123, 207, 321, 420):
            pitch, span, _, _ = P.features(signal(hz))
            self.assertAlmostEqual(2**(pitch/12), hz, delta=.15)
            self.assertLess(span, .01)

    def test_range_and_padding(self):
        x = signal(200, sweep=40)
        feature = P.features(x)
        self.assertGreater(feature[1], 4)
        self.assertLess(feature[1], 6)
        padded = P.features(np.pad(x, (2400, 4800)))
        np.testing.assert_allclose(feature[:2], padded[:2], atol=.2)
        self.assertLess(abs(feature[2] - padded[2]), .2)

    def test_pitch_speed_level_units(self):
        with tempfile.TemporaryDirectory() as temp:
            a, b = Path(temp)/"directed.wav", Path(temp)/"plain.wav"
            save(a, signal(240, .4, .2))
            save(b, signal(120, .5, .1))
            np.testing.assert_allclose(P.delta(a, b), [12, 0, 25, 6.02], atol=.02)
            np.testing.assert_allclose(P.delta(b, a), [-12, 0, -20, -6.02], atol=.02)

    def test_silence_noise_and_short_input(self):
        for x in (np.zeros(P.RATE), np.ones(3600), np.random.default_rng(7).normal(size=P.RATE), signal(190, .08)):
            with self.assertRaises(ValueError):
                P.features(x)

    def test_bad_input(self):
        with tempfile.TemporaryDirectory() as temp:
            a = Path(temp)/"test.wav"
            save(a, signal(150), rate=16000)
            with self.assertRaises(ValueError):
                P.samples(a)
            with self.assertRaisesRegex(SystemExit, "Incomplete controls"):
                P.measure(Path(temp))

    def test_ambiguous_and_plain(self):
        refs = np.stack([np.eye(4)]*3)
        self.assertEqual(P.control(refs), 12)
        self.assertEqual(P.label(np.zeros(4), refs), "?")
        self.assertEqual(P.label(np.ones(4), refs), "?")
        self.assertEqual(P.control(np.ones_like(refs)), 0)
        refs[0] = np.roll(refs[0], 1, axis=0)
        self.assertLess(P.control(refs), 11)

    def test_cli_outputs_only_fixed_ids_and_features(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            a, b = root/"directed", root/"plain"
            a.mkdir()
            b.mkdir()
            for n in range(1,4):
                group = root/str(n)
                group.mkdir()
                save(group/"plain.wav", signal(190))
                for i, style in enumerate(P.STYLES):
                    save(group/(style+".wav"), signal(*[(225,.5,.2), (190,.5,.2,35),
                                                         (190,.35,.2), (190,.5,.1)][i]))
            save(a/"feeling-01.wav", signal(225))
            save(b/"feeling-01.wav", signal(190))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                P.measure(root, a, b)
            lines = out.getvalue().splitlines()
            self.assertEqual(lines[0], "controls 12/12")
            self.assertTrue(lines[2].endswith(P.STYLES[0]))
            self.assertEqual(sum(s.endswith("? ? ? ? ?") for s in lines), 9)
            self.assertNotIn(temp, out.getvalue())
            for n in range(1,4):
                for style in P.STYLES:
                    save(root/str(n)/(style+".wav"), signal(190))
            out = io.StringIO()
            with contextlib.redirect_stdout(out), self.assertRaisesRegex(SystemExit,"Control missed"):
                P.measure(root, a, b)
            self.assertNotIn("feeling-", out.getvalue())


if __name__ == "__main__":
    unittest.main()
