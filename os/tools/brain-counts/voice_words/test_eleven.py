"""No network calls, credentials or speech files required."""
from email.message import Message
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

sys.path.insert(0, str(Path(__file__).resolve().parent))
import eleven


class Recorder(unittest.TestCase):
    def test_header_and_refusal(self):
        with TemporaryDirectory() as folder, patch.dict(os.environ, {
            "OUT": folder, "BASE": "https://speech.invalid/v1", "KEY": "fixture",
            "MODEL": "eleven_v4_turbo", "VOICE": "test",
        }, clear=True), patch.object(eleven.request, "build_opener") as opening:
            first = BytesIO(bytes(48000))
            first.headers = Message()
            first.headers["Content-Type"] = "audio/pcm"
            op = opening.return_value.open
            op.side_effect = [first, HTTPError("", 403, "refused", {}, None)]
            with self.assertRaisesRegex(SystemExit, "403"):
                eleven.main()
            self.assertEqual(op.call_count, 2)
            sent = op.call_args_list[0].args[0]
            self.assertEqual(sent.get_header("User-agent"), "brain-counts/1.0")
            self.assertEqual(json.loads(sent.data)["text"], eleven.lines()[0][2])
            self.assertTrue(Path(folder, "01.wav").exists())
            self.assertTrue(Path(folder, "02.started").exists())
            with self.assertRaisesRegex(SystemExit, "FileExistsError"):
                eleven.main()
            self.assertEqual(op.call_count, 2)


if __name__ == "__main__":
    unittest.main()
