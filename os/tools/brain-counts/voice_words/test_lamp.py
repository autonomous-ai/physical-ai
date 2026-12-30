"""Local fixtures only. No lamp addresses or sound output."""
import base64
import gzip
import json
import sys
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lamp_list import cases
from lamp_score import inspect, report, recover_playback
from lamp_run import FIELDS, main, play_case


def example():
    return {"id": "01", "line": "spoken", "events": {
        "act/progress": [{"id": "trial", "at_us": 1000000, "took_ms": 995}],
        "speaker/played": [
            {"of": "trial", "from": 0, "to": 480, "start_us": 1000000, "end_us": 1020000, "level": .3},
            {"of": "trial", "from": 480, "to": 960, "start_us": 1020000, "end_us": 1040000,
             "level": .5, "ended": "whole"}],
    }}


class Counts(unittest.TestCase):
    def test_plan(self):
        all_rows = cases("core") + cases("more")
        self.assertEqual(len({r["text"] for r in all_rows}), 100)
        self.assertEqual(len({r["id"] for r in all_rows}), 100)
        for rows in (cases("core"), cases("more")):
            self.assertEqual(len(rows), 50)
            self.assertEqual([sum(c["kind"] == k for c in rows) for k in ("short", "long", "German", "Vietnamese")], [10, 10, 5, 5])
            self.assertTrue(all(c["kind"] in ("German", "Vietnamese") for c in rows[40:]))

    def test_never_pass_an_incomplete_or_late_play(self):
        for change, reason in (
            ({"from": 1}, "head"), ({"level": 0}, "first"), ({"to": 470}, "sample-range"),
            ({"of": "another"}, "overlap"), ({"end_us": 50000}, "bad-range"),
        ):
            row = example()
            row["events"]["speaker/played"][0].update(change)
            self.assertIn(reason, inspect(row)[1])
        for ended in [None, "dropped", "failed"]:
            row = example()
            row["events"]["speaker/played"][-1]["ended"] = ended
            self.assertIn("whole", inspect(row)[1])
        with self.assertRaises(ValueError):
            inspect(dict(example(), lead_ns=1))

    def test_at_the_bar_and_after_it(self):
        row = example()
        for ms in (999, 1000, 1001):
            row["events"]["act/progress"][0]["took_ms"] = ms
            self.assertEqual("first" in inspect(row)[1], ms > 1000)
        row["events"]["act/progress"].append(dict(id="again", at_us=1234, took_ms=2))
        self.assertIn("starts", inspect(row)[1])

    def test_refusal_and_silence(self):
        row = example()
        row["line"] = "refused"
        for b in row["events"]["speaker/played"]:
            b["level"] = 0
        self.assertEqual(inspect(row)[1], ["reply", "silent"])

    def test_no_assumed_review(self):
        with TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            folder = Path(tmp)
            (folder / "run.json").write_text(json.dumps(dict(block="core", lamp="fixture", build="fake")))
            log = folder / "plays.jsonl"
            log.write_text(json.dumps(example()) + "\n")
            self.assertEqual(report(folder)["all"]["clean"], 0)
            for label, expected in (("phonon\t0\tno", 1), ("other\t0\tno", 0),
                                    ("?\t0\tno", 0), ("phonon\t1\tno", 0), ("phonon\t0\tyes", 0)):
                (folder / "review.tsv").write_text("01\t" + label + "\n")
                self.assertEqual(report(folder)["all"]["clean"], expected)
            log.write_text(log.read_text() * 2)
            with self.assertRaises(ValueError):
                report(folder)

    def test_recorded_playback_requires_same_unique_start(self):
        start = dict(example()["events"]["act/progress"][0], kind="speech", what="say", status="started")
        samples = example()["events"]["speaker/played"]
        with TemporaryDirectory() as tmp, redirect_stdout(StringIO()) as out:
            folder = Path(tmp)
            (folder / "run.json").write_text(json.dumps(dict(block="core", lamp="fixture", build="fake")))
            row = example()
            row["events"]["speaker/played"] = []
            log = folder / "plays.jsonl"
            original = json.dumps(row) + "\n"
            log.write_text(original)
            (folder / "review.tsv").write_text("01\tphonon\t0\tno\n")
            self.assertEqual(report(folder)["all"]["clean"], 0)
            bus = folder / "bus.jsonl"
            for starts, played, clean in (
                ([start], samples, 1), ([], samples, 0), ([start, start], samples, 0),
                ([dict(start, at_us=1234)], samples, 0), ([dict(start, took_ms=1)], samples, 0),
                ([dict(start, id="other")], samples, 0), ([start], samples[:-1], 0),
                ([start], samples + [dict(samples[0], of="other")], 0),
            ):
                records = [{"t": "act/progress", "b": b} for b in starts]
                records.extend({"t": "speaker/played", "b": b} for b in played)
                bus.write_text("".join(json.dumps(r) + "\n" for r in records))
                self.assertEqual(report(folder, bus)["all"]["clean"], clean)
            raw = folder / "bus.jsonl.gz"
            with gzip.open(raw, "wt") as file:
                for topic, b in [("act/progress", start), *(("speaker/played", b) for b in samples)]:
                    payload = base64.b64encode(json.dumps(b).encode()).decode()
                    print(json.dumps({"header": {"topic": topic}, "payload_b64": payload}), file=file)
            self.assertEqual(report(folder, raw)["all"]["clean"], 1)
            recover_playback([row, row], raw)
            self.assertEqual(row["events"]["speaker/played"], [])
            row["events"]["speaker/played"] = samples[:1]
            recover_playback([row], raw)
            self.assertEqual(row["events"]["speaker/played"], samples[:1])
            self.assertEqual(log.read_text(), original)
            self.assertNotIn("trial", out.getvalue())

    def test_each_block_asks_once_per_target(self):
        with TemporaryDirectory() as tmp, patch("pai.connect") as connect, patch("lamp_run.time.sleep"), \
                redirect_stdout(StringIO()):
            robot = connect.return_value.__enter__.return_value
            callbacks = {}

            def subscribe(topic, receive, **options):
                callbacks[topic] = receive
                return StringIO()

            def say(text, **options):
                self.assertEqual(options, {"retries": 0, "timeout": 35})
                sent.append(text)
                row = example()["events"]
                callbacks["act/progress"](dict(row["act/progress"][0], kind="speech",
                                               status="started", what="say"))
                if len(sent) != 1 or block != "more":
                    for part in row["speaker/played"]:
                        callbacks["speaker/played"](part)
                return {"outcome": "spoken"}

            robot.subscribe.side_effect = subscribe
            robot.say.side_effect = say
            for block in ("core", "more"):
                sent = []
                folder = Path(tmp) / block
                with patch.object(sys, "argv", ["lamp_run.py", "fixture", str(folder), "--block",
                                                 block, "--build", "fake", "--lamp", "fixture", "--bus-recording"]):
                    main()
                self.assertEqual(sent, [c["text"] for c in cases(block)])
                self.assertEqual(report(folder)["all"]["clean"], 0)
                (folder / "review.tsv").write_text("".join(
                    f"{c['id']}\tphonon\t0\tno\n" for c in cases(block)))
                counts = report(folder)
                self.assertEqual([counts[k]["clean"] for k in
                                  ("short", "long", "names/numbers", "other-words")],
                                 [10 if block == "core" else 9, 10, 20, 10])

    def test_sdk_without_playback_topic(self):
        import pai
        from pai.testing import FakeBridge
        bridge = FakeBridge(fast=True)
        self.addCleanup(bridge.close)
        bridge.add_topic("act/progress")

        def answer(msg):
            bridge.emit("act/progress", dict(kind="speech", status="started", what="say",
                                             id="trial", at_us=1000000, took_ms=340))
            return {"outcome": "spoken"}

        bridge.add_service("voice/say", answer)
        with pai.connect(f"127.0.0.1:{bridge.port}") as robot:
            row = play_case(robot, cases("core")[0], recording=True)
        self.assertEqual(len(row["events"]["act/progress"]), 1)
        self.assertEqual(row["events"]["speaker/played"], [])
        self.assertIn("no-samples", inspect(row)[1])

    def test_sdk_round_trip(self):
        import pai
        from pai.testing import FakeBridge
        bridge = FakeBridge(fast=True)
        self.addCleanup(bridge.close)
        for name in FIELDS:
            bridge.add_topic(name)
        sent = []

        def answer(msg):
            sent.append(msg["text"])
            line, at = "trial", 1000000
            bridge.emit("act/progress", dict(kind="speech", status="started", what="say", id=line,
                                             at_us=at, took_ms=340))
            bridge.emit("speaker/played", {"of": line, "from": 0, "to": 480, "level": .4,
                                           "start_us": at, "end_us": at+20000})
            bridge.emit("speaker/played", {"of": line, "from": 480, "to": 480, "level": 0,
                                           "start_us": at+20000, "end_us": at+20000,
                                           "ended": "whole"})
            return {"outcome": "spoken"}

        bridge.add_service("voice/say", answer)
        with pai.connect(f"127.0.0.1:{bridge.port}") as robot:
            for c in (cases("core")[0], cases("core")[3]):
                row = play_case(robot, c)
                result, faults = inspect(row)
                self.assertEqual(faults, [])
                self.assertEqual(result["first_ms"], 340)
                self.assertNotIn(c["text"], json.dumps(row))
        self.assertEqual(sent, [cases("core")[i]["text"] for i in (0, 3)])
        self.assertEqual(set(FIELDS), {"act/progress", "speaker/played"})


if __name__ == "__main__":
    unittest.main()
