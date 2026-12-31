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
        np.testing.assert_array_equal(feature, P.features(np.pad(x, (33, 731))))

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
        refs = np.stack([np.vstack([np.eye(4), -np.ones(4)])]*3)
        plain = np.zeros((3,4))
        self.assertEqual(P.control(refs, plain), (15,3))
        self.assertEqual(P.label(np.zeros(4), refs), "plain")
        self.assertEqual(P.label(np.ones(4), refs), "?")
        self.assertEqual(P.control(np.ones_like(refs), plain), (0,0))
        self.assertEqual(P.control(refs, refs[:,0]), (15,0))
        refs[0] = np.roll(refs[0], 1, axis=0)
        self.assertLess(P.control(refs, plain)[0], 14)

    def test_control_counts_only_within_the_two_pairs(self):
        plain = np.zeros((3, 4))
        for a, b in (("happy", "excited"), ("amused", "playful"),
                     ("happy", "amused"), ("sad", "playful")):
            with self.subTest(a=a, b=b):
                refs = np.stack([np.vstack([np.eye(4), -np.ones(4)])]*3)
                i, j = (P.STYLES.index(name) for name in (a, b))
                refs[0, [i, j]] = .95 * refs[0, [j, i]]
                self.assertEqual(P.label(refs[0, i], refs[1:]), b)
                right, neutral = P.control(refs, plain)
                self.assertEqual(neutral, 3)
                if (a,b) in (("happy", "excited"), ("amused", "playful")):
                    self.assertEqual(right, 15)
                else:
                    self.assertLess(right, 14)

    def test_control_never_credits_plain_or_uncertainty_as_sad(self):
        refs = np.stack([np.vstack([np.eye(4), -np.ones(4)])]*3)
        for change, result in ((np.zeros(4), "plain"), (np.ones(4), "?")):
            refs[0, P.STYLES.index("sad")] = change
            self.assertEqual(P.label(change, refs[1:]), result)
            self.assertLess(P.control(refs, np.zeros((3, 4)))[0], 15)

    def references(self, root):
        for n in range(1,4):
            group = root/str(n)
            group.mkdir()
            hz = 185 + n
            save(group/"plain.wav", signal(hz))
            save(group/"repeat.wav", signal(hz+.05))
            for style, args in zip(P.STYLES, [(hz+35,), (hz,.5,.2,35), (hz,.35), (hz,.5,.1), (hz-35,)]):
                save(group/(style+".wav"), signal(*args))

    def test_cli_outputs_only_fixed_ids_and_features(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.references(root)
            a, b = root/"directed", root/"plain"
            a.mkdir()
            b.mkdir()
            save(a/"feeling-01.wav", signal(225))
            save(b/"feeling-01.wav", signal(190))
            save(a/"feeling-02.wav", signal(191.1))
            save(b/"feeling-02.wav", signal(191))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                P.measure(root, a, b)
            lines = out.getvalue().splitlines()
            self.assertEqual(lines[0], "controls 15/15 directed, 3/3 plain")
            self.assertTrue(lines[2].endswith(P.STYLES[0]))
            self.assertTrue(lines[3].endswith("plain"))
            self.assertEqual(sum(s.endswith("? ? ? ? ?") for s in lines), 8)
            self.assertNotIn(temp, out.getvalue())

    def test_copied_groups_and_padding(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.references(root)
            with contextlib.redirect_stdout(io.StringIO()):
                P.measure(root)
            for path in (root/"1").glob("*.wav"):
                (root/"2"/path.name).write_bytes(path.read_bytes())
            with self.assertRaisesRegex(SystemExit,"Repeated sound"):
                P.measure(root)
            a, b = root/"a.wav", root/"b.wav"
            save(a, signal(213))
            save(b, np.pad(signal(213),(3,267)))
            with self.assertRaisesRegex(SystemExit,"Repeated sound"):
                seen = set()
                P.measured(a,seen)
                P.measured(b,seen)

    def test_no_reused_pair_or_borrowed_reference(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.references(root)
            a, b = root/"directed", root/"plain"
            a.mkdir()
            b.mkdir()
            save(a/"feeling-01.wav", signal(225))
            for hz in (225,186):
                save(b/"feeling-01.wav", signal(hz))
                out = io.StringIO()
                with contextlib.redirect_stdout(out), self.assertRaisesRegex(SystemExit,"Repeated sound"):
                    P.measure(root,a,b)
                self.assertNotIn("feeling-",out.getvalue())

    def test_bad_plain_control_stops_before_opening_test_pairs(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.references(root)
            save(root/"2"/"repeat.wav",signal(222.1))
            out = io.StringIO()
            with contextlib.redirect_stdout(out), self.assertRaisesRegex(SystemExit,"Control missed"):
                P.measure(root,root,root)
            self.assertIn("15/15 directed, 2/3 plain",out.getvalue())
            self.assertNotIn("feeling-",out.getvalue())

    def test_truncated_wav(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/"short.wav"
            save(path,signal(190))
            data = path.read_bytes()
            path.write_bytes(data[:len(data)//2])
            with self.assertRaises(ValueError):
                P.samples(path)


if __name__ == "__main__":
    unittest.main()
