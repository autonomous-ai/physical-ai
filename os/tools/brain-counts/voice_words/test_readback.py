"""Synthetic data only. The SDK test uses a local FakeBridge."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import readback as rb
from test_lamp_pair import fixture


class Readback(unittest.TestCase):
    def test_languages(self):
        lines = [p["text"] for b in rb.LANGS for p in rb.prompts(b)]
        self.assertEqual(len(set(lines)), 80)
        self.assertEqual(rb.tokens("THÉ ?", "fr"), rb.tokens("the\u0301", "fr"))
        self.assertNotEqual(rb.tokens("trà", "vi"), rb.tokens("trả", "vi"))
        self.assertEqual(rb.tokens("我 们。", "zh"), ["我", "们"])
        self.assertNotEqual(rb.tokens("まだ", "ja"), rb.tokens("まで", "ja"))

    def test_score(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp) / "test"
            rows, bus = fixture(root, "test-secret")
            items = rb.prompts("vi")
            (root / "run.json").write_text(json.dumps(dict(block="vi", lamp="fixture",
                                            build="testing", prompts=rb.digest(items))))
            rows[0]["id"] = "vi01"
            log = root / "plays.jsonl"
            log.write_text(json.dumps(rows[0]))
            args = SimpleNamespace(folder=root, bus=bus, listen=False, cli="cli", model="model")
            for transcript, expected in [(items[0]["text"], "0 match"), ("Trà vẫn ấm", "1 review"),
                                         (None, "? review")]:
                with patch.object(rb.lamp_pair.audio.R, "listen", return_value=transcript) as read, \
                        redirect_stdout(StringIO()) as output:
                    rb.check(args)
                self.assertEqual(read.call_args.args[1:], ("vi", "cli", "model"))
                self.assertIn("edits " + expected, output.getvalue())
                self.assertIn("vi02 no confirmed clip", output.getvalue())
                self.assertNotIn("Trà", output.getvalue())
                self.assertNotIn("test-secret", output.getvalue())
            log.write_text(json.dumps(rows[0]) + "\n" + json.dumps(rows[0]))
            with self.assertRaises(ValueError):
                rb.load(root)

    def test_one_ask_per_line(self):
        with TemporaryDirectory() as tmp, patch("pai.connect") as connect, \
                patch.object(rb.time, "sleep"), redirect_stdout(StringIO()):
            robot = connect.return_value.__enter__.return_value
            robot.say.return_value = {"outcome": "spoken"}

            def subscribe(topic, receive, **_):
                if topic == "act/progress":
                    receive(dict(kind="speech", status="started", what="say",
                                 id=str(robot.say.call_count), at_us=1, took_ms=2))
                return StringIO()

            robot.subscribe.side_effect = subscribe
            for block in rb.BLOCKS:
                robot.say.reset_mock()
                args = SimpleNamespace(folder=Path(tmp) / block, address="test", build="test",
                                       lamp="test", block=block)
                rb.run(args)
                _, items, rows = rb.load(args.folder)
                self.assertEqual(len(rows), 10)
                self.assertEqual([call.args[0] for call in robot.say.call_args_list],
                                 [p["text"] for p in items])
                self.assertTrue(all(call.kwargs["retries"] == 0 for call in robot.say.call_args_list))
                with self.assertRaises(FileExistsError):
                    rb.run(args)

    def test_sdk_request(self):
        import pai
        from pai.testing import FakeBridge
        bridge = FakeBridge(fast=True)
        self.addCleanup(bridge.close)
        for name in rb.lamp_run.FIELDS:
            bridge.add_topic(name)
        sent = []

        def say(msg):
            sent.append(msg["text"])
            bridge.emit("act/progress", dict(kind="speech", status="started", what="say",
                                              id="synthetic", at_us=1, took_ms=2))
            return {"outcome": "spoken"}

        bridge.add_service("voice/say", say)
        with pai.connect(f"127.0.0.1:{bridge.port}") as robot:
            for block in rb.BLOCKS:
                item = rb.prompts(block)[0]
                row = rb.lamp_run.play_case(robot, item, recording=True)
                self.assertEqual(row["line"], "spoken")
                self.assertEqual(sent[-1], item["text"])
        self.assertEqual(len(sent), len(rb.BLOCKS))


if __name__ == "__main__":
    unittest.main()
