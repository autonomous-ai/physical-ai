#!/usr/bin/env python3
"""stt_terms.py on made-up lines: a name won, a name heard where nobody said it, and nothing but the terms printed."""
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_common  # noqa: E402
import stt_terms  # noqa: E402

LINES = {"a.wav": "Lamp, cower down.", "b.wav": "Play the music_chill act", "c.wav": "The power went out again."}
WITHOUT = {"a.wav": "Lamp, power down.", "b.wav": "play the music chill act", "c.wav": "The power went out again."}
WITH = {"a.wav": "Lamp, cower down.", "b.wav": "Play the music chill act.", "c.wav": "The cower went out again."}


class Tests(unittest.TestCase):
    def test_what_is_won_and_what_is_heard_wrongly(self):
        with tempfile.TemporaryDirectory() as folder, redirect_stderr(StringIO()):
            folder = Path(folder)
            rows = ["file\tvoice\tkind\ttext\tspeech_end_s"]
            rows += [f"{file}\tv\task\t{text}\t1.0" for file, text in LINES.items()]
            rows.append("lost.wav\tv\task\tShy.\t1.0")
            (folder / "manifest.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
            (folder / "terms.txt").write_text("cower\nmusic_chill\nshy\n", encoding="utf-8")
            for name, run in (("without.tsv", WITHOUT), ("with.tsv", WITH)):
                stt_common.write(folder / name, [(file, hyp, "", "", "") for file, hyp in run.items()])
            out = StringIO()
            with redirect_stdout(out):
                stt_terms.main([str(folder), str(folder / "terms.txt"), str(folder / "without.tsv"),
                                str(folder / "with.tsv")])
        self.assertEqual(out.getvalue().splitlines()[1:], [
            "cower\t1\t0\t1\t0\t1",
            "music_chill\t1\t1\t1\t0\t0",
            "all\t2\t1\t2\t0\t1",
            "words wrong, without\t1 of 13",
            "words wrong, with\t1 of 13",
        ])


if __name__ == "__main__":
    unittest.main()
