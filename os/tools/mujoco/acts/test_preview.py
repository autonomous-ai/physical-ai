"""Offline checks for the acts setup and anonymous viewing rounds.

Run with python3 -m unittest discover -s os/tools/mujoco/acts
"""
from contextlib import redirect_stdout
import hashlib
from io import StringIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import model
import viewers


class PreviewTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.out = self.root / "out"
        self.out.mkdir()

    def test_only_verified_geometry_is_cached_and_the_pointer_stays_put(self):
        pointer = self.root / "lamp.glb"
        data = b"test lamp"
        digest = hashlib.sha256(data).hexdigest()
        text = f"version https://git-lfs.github.com/spec/v1\noid sha256:{digest}\nsize {len(data)}\n"
        pointer.write_text(text)
        reply = {"objects": [{"actions": {"download": {"href": "unused"}}}]}
        def download(args):
            Path(args[args.index("-o") + 1]).write_bytes(data)
            return 0

        with patch("model.subprocess.check_output", return_value=json.dumps(reply)) as batch, \
             patch("model.subprocess.call", side_effect=download):
            cached = model.model(pointer, self.out)
            self.assertEqual(cached.read_bytes(), data)
            self.assertEqual(model.model(pointer, self.out), cached)
            batch.assert_called_once()
            cached.write_bytes(b"x" * len(data))
            self.assertEqual(model.model(pointer, self.out).read_bytes(), data)
            self.assertEqual(batch.call_count, 2)
        self.assertEqual(pointer.read_text(), text)

    def test_missing_or_duplicate_answers_cannot_count_as_a_round(self):
        folder = self.out / "viewers"
        names = ["peek", "bob"]
        for name in names:
            (self.out / f"{name}.png").write_bytes(name.encode())
        with patch.object(viewers, "HERE", self.root), redirect_stdout(StringIO()):
            viewers.deal(names, 3, folder)
            with self.assertRaisesRegex(SystemExit, "fresh directory"):
                viewers.deal(names, 3, folder)
        with self.assertRaisesRegex(SystemExit, "a.txt"):
            viewers.count(folder)
        answers = folder / "a.txt"
        answers.write_text("01 | one | 7\n01 | repeated | 8\n")
        with self.assertRaisesRegex(SystemExit, "line 2"):
            viewers.count(folder)
        answers.write_text("01 | one | 7\n")
        with self.assertRaisesRegex(SystemExit, "02"):
            viewers.count(folder)
        for viewer, score in zip("abc", (6, 7, 8)):
            sheets = sorted((folder / viewer).glob("*.png"))
            (folder / f"{viewer}.txt").write_text("".join(
                f"{i:02} | {sheet.read_text()} | {score}\n" for i, sheet in enumerate(sheets, 1)
            ))
        table = StringIO()
        with redirect_stdout(table):
            viewers.count(folder)
        for name in names:
            self.assertIn(f"| `{name}` | {name} · {name} · {name} | 7.0 |", table.getvalue())
