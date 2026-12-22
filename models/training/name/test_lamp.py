"""lamp.py's candidate 3 inputs (--windows, --office) and its model of any depth (--hidden), on made-up
sound: no recording, no person, no download. Skipped where lamp.py's own imports are missing."""

import argparse
import importlib.util
import tempfile
import unittest
import wave
from pathlib import Path

import numpy as np

HAVE = all(importlib.util.find_spec(m) for m in ("onnxruntime", "onnx", "sklearn"))
if HAVE:
    import lamp


def write_wav(path: Path, samples: np.ndarray) -> None:
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(16_000)
        out.writeframes(samples.astype("<i2").tobytes())


HEAD = "file\tbegan_ms\tkind\tscore\tlabel\tsource\twhy\n"


@unittest.skipUnless(HAVE, "lamp.py needs onnxruntime, onnx and scikit-learn")
class LampTests(unittest.TestCase):
    def test_windows_are_listed_by_their_list_and_unsure_ones_only_cut(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            (folder / "positives.tsv").write_text(HEAD + "w-1000.wav\t1000\theard\t0.95\tcalled\tperson\t\n")
            (folder / "negatives.tsv").write_text(HEAD + "w-2000.wav\t2000\tnear\t0.6\tnot_called\tperson\t\n")
            (folder / "unsure.tsv").write_text(HEAD + "w-3000.wav\t3000\tnear\t0.7\tnot_called\tperson\tretry\n")
            listed, near = lamp.windows([str(folder)])
            self.assertEqual(listed, [(folder / "w-1000.wav", True), (folder / "w-2000.wav", False)])
            # A positive's and an unsure window's hearing are cut from the office hours; a negative's isn't.
            self.assertEqual(near, [1.0, 3.0])
            self.assertEqual(lamp.windows([str(folder / "none")]), ([], []))

    def test_office_hours_cut_10_s_around_each_hearing_and_drop_short_pieces(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            rate, first_ms = 16_000, 1_700_000_000_000
            # 200 s of sound, numbered by the second it is in.
            samples = np.repeat(np.arange(200, dtype=np.int16), rate)
            write_wav(folder / "part-a.wav", samples)
            (folder / "starts.tsv").write_text(f"# file\tfirst_ms\tlast_ms\tlost_ms\npart-a.wav\t{first_ms}\t{first_ms + 200_000}\t0\n")
            # Hearings at 50 s and 75 s (cut 40 to 85 s), 190 s (cut 180 to 200 s: 85 to 180 is kept), and
            # one long before the part, which cuts nothing.
            near = [first_ms / 1000 + at for at in (50.0, 75.0, 190.0, -500.0)]
            pieces = lamp.office([str(folder / "starts.tsv")], near, None)
            spans = [(int(p[0]), int(p[-1]) + 1) for p in pieces]
            self.assertEqual(spans, [(0, 40), (85, 180)])
            # At most a minute: the first piece whole, then 20 s of the next.
            capped = lamp.office([str(folder / "starts.tsv")], near, 1.0)
            self.assertEqual([len(p) / rate for p in capped], [40.0, 20.0])
            # A piece left under 30 s is dropped: hearings at 25 s and 55 s leave 0-15 s and 65-200 s.
            pieces = lamp.office([str(folder / "starts.tsv")], [first_ms / 1000 + 25, first_ms / 1000 + 55], None)
            self.assertEqual([(int(p[0]), int(p[-1]) + 1) for p in pieces], [(65, 200)])

    def test_hidden_sizes_are_read_and_bounded(self):
        self.assertEqual(lamp.hidden_sizes("64,64"), (64, 64))
        self.assertEqual(lamp.hidden_sizes("256,128,64"), (256, 128, 64))
        for bad in ("0,64", "2000", "", "a,b"):
            with self.assertRaises((argparse.ArgumentTypeError, ValueError)):
                lamp.hidden_sizes(bad)

    def test_a_model_of_any_depth_exports_as_it_scores(self):
        rng = np.random.default_rng(3)
        x = rng.normal(size=(300, 16, 96)).astype(np.float32)
        y = (x[:, 0, 0] > 0).astype(np.int8)
        for hidden in ((8,), (16, 8), (16, 8, 4)):
            with tempfile.TemporaryDirectory() as folder:
                model = lamp.Flat(0, hidden).fit(x, y)
                path = Path(folder) / "name.onnx"
                model.export(path)
                got = lamp.onnx_scores(str(path), x[:20])
                self.assertLess(float(np.abs(got - model.scores(x[:20])).max()), 1e-4, hidden)


if __name__ == "__main__":
    unittest.main()
