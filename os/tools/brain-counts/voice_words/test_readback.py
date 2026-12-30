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

    def test_four_phonon_groups(self):
        groups = [b for b, spec in rb.BLOCKS.items() if spec[2] == "phonon"]
        self.assertEqual(set(groups), {"ph-short", "ph-long", "ph-names", "ph-mixed"})
        self.assertEqual(rb.prompts("ph-names"), rb.prompts("names"))
        self.assertEqual(len({p["text"] for b in groups for p in rb.prompts(b)}), 40)
        mixed = rb.prompts("ph-mixed")
        self.assertIn("Frühstück", mixed[0]["text"])
        self.assertIn("xin chào", mixed[5]["text"])
        self.assertNotEqual(rb.digest(mixed), rb.digest(list(reversed(mixed))))

    def test_no_clip_no_credit(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp) / "test"
            rows, bus = fixture(root, "fixture", end="dropped")
            items = rb.prompts("ph-short")
            (root / "run.json").write_text(json.dumps(dict(block="ph-short", lamp="fixture",
                                            build="testing", prompts=rb.digest(items))))
            rows[0]["id"] = items[0]["id"]
            (root / "plays.jsonl").write_text(json.dumps(rows[0]))
            args = SimpleNamespace(folder=root, bus=bus, listen=False)
            with patch.object(rb, "read") as read, redirect_stdout(StringIO()) as out:
                rb.check(args)
            read.assert_not_called()
            self.assertIn("measured 0 /10", out.getvalue())

    def test_names(self):
        items = rb.prompts("names")
        self.assertEqual(len({len(p["text"]) for p in items}), 10)
        self.assertTrue(all(len(p["text"].split()) <= 4 for p in items))
        self.assertEqual(rb.tokens("8:05", "en"), rb.tokens("eight oh five", "en"))
        self.assertNotEqual(rb.tokens("125", "en"), rb.tokens("one hundred twenty four", "en"))

    def test_journal(self):
        with TemporaryDirectory() as tmp, redirect_stdout(StringIO()) as out:
            folder = Path(tmp)
            items = rb.prompts("names")
            (folder / "run.json").write_text(json.dumps(dict(block="names", lamp="fixture",
                                            build="testing", prompts=rb.digest(items))))
            lines = [json.dumps(dict(id=p["id"], line="spoken",
                                events={"act/progress":[{"id":p["id"]}]})) for p in items]
            (folder / "plays.jsonl").write_text("\n".join(lines))
            records = [f"{10+i}.50 pai-speak: {len(p['text'])} letters from elevenlabs: "
                       f"connected 50 ms, answered 100 ms, first sound {50+i} ms, "
                       "whole 8 ms; 220 ms in all" for i,p in enumerate(items)]
            args = SimpleNamespace(folder=folder, journal=folder/"journal")
            args.journal.write_text("\n".join(records))
            rb.journal(args)
            self.assertIn("within 200 ms 1 /10", out.getvalue())
            for bad in [records[:-1], records + records[:1], records[:1]*10,
                        [s.replace("elevenlabs", "openai") for s in records],
                        [s.replace("whole 8 ms", "whole never") for s in records]]:
                args.journal.write_text("\n".join(bad))
                with self.assertRaises(ValueError):
                    rb.journal(args)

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
