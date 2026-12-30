"""Only synthetic D22 fixtures. No audio output."""
from contextlib import redirect_stderr, redirect_stdout
import io
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import wave

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lamp_listen as listener
from test_lamp_pair import fixture


class Listen(unittest.TestCase):
    def test_only_the_flags_and_no_decision_for_uncertainty(self):
        rows = [(f"{n:02}", None, bytes([n, 0]), {}) for n in range(1, 5)]
        with patch.object(listener.lamp_pair, "load_run", return_value=(None, [])), \
             patch.object(listener.lamp_pair, "clips", return_value=rows):
            played = []
            answers = iter(["", "m", "?", "s"])
            def ask(question):
                self.assertTrue(played)
                self.assertTrue(question.startswith(f"{played[-1][0]:02} "))
                return next(answers)
            result = listener.listen(None, None, ["04", "01", "03"], ask, played.append)
            self.assertEqual([p[0] for p in played], [4, 4, 1, 3])
            self.assertEqual(result, ["04=missing", "03=said"])

    def test_unknown_or_duplicate_inputs_are_rejected_before_play(self):
        for ids in ([], ["57"], ["99"], ["02", "02"]):
            with self.assertRaises(ValueError):
                listener.listen(None, None, ids, self.fail, self.fail)

    def test_capture_to_wav_in_memory(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "run"
            _, bus = fixture(folder, "private-key")
            paths = sorted(folder.iterdir())
            with patch.object(subprocess, "run") as run:
                heard = listener.listen(folder, bus, ["01"], lambda _: "s")
            self.assertEqual(heard, ["01=said"])
            run.assert_called_once()
            self.assertTrue(run.call_args.kwargs["check"])
            with wave.open(io.BytesIO(run.call_args.kwargs["input"])) as w:
                self.assertEqual((w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getnframes()),
                                 (1, 2, 16000, 640))
            self.assertEqual(sorted(folder.iterdir()), paths)

    def test_no_playback_with_unconfirmed_evidence(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stderr(io.StringIO()) as msg:
            folder = Path(tmp) / "run"
            _, bus = fixture(folder, "private-key", end="failed")
            self.assertEqual(listener.listen(folder, bus, ["01"], self.fail, self.fail), [])
            self.assertNotIn("private", msg.getvalue())

    def test_terminal_output_only_returns_the_scorer_arguments(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "run"
            _, bus = fixture(folder, "private-key")
            args = ["lamp_listen.py", "--phonon", str(folder), "--phonon-bus", str(bus), "--ids", "01"]
            with patch.object(sys, "argv", args), patch.object(subprocess, "run") as player, redirect_stdout(io.StringIO()) as out:
                with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                    listener.main()
                player.assert_not_called()
                with patch.object(sys, "stdin") as user, patch.object(sys, "stderr") as terminal:
                    user.isatty.return_value = terminal.isatty.return_value = True
                    with patch("builtins.input", side_effect=["no"]):
                        listener.main()
                    player.assert_not_called()
                    with patch("builtins.input", side_effect=["yes", "m"]):
                        listener.main()
                    player.assert_called_once()
                self.assertEqual(out.getvalue(), "--heard 01=missing\n")

    def test_player_error_does_not_sign_a_decision(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(io.StringIO()) as out:
            folder = Path(tmp) / "run"
            _, bus = fixture(folder, "private-key")
            with patch.object(subprocess, "run", side_effect=subprocess.CalledProcessError(1, "test")):
                with self.assertRaises(subprocess.CalledProcessError):
                    listener.listen(folder, bus, ["01"], self.fail)
            self.assertEqual(out.getvalue(), "")


if __name__ == "__main__":
    unittest.main()
