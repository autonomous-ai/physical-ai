"""Only synthetic local fixtures. No recorded speech, model or lamp required."""
import base64
import contextlib
import gzip
import io
import json
from pathlib import Path
import sys
import tempfile
import subprocess
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tongue_read as tr
import tongue_time


class Tongue(unittest.TestCase):
    def test_only_whole_phrases(self):
        self.assertTrue(tr.contains("Hier ist Grün, richtig!", "ist grün"))
        self.assertTrue(tr.contains("Đa\u0300 Na\u0306\u0303ng", "Đà Nẵng"))
        self.assertFalse(tr.contains("Da Nang", "Đà Nẵng"))
        self.assertFalse(tr.contains("grünes", "grün"))
        self.assertFalse(tr.contains("rot blau", "blau rot"))
        self.assertFalse(tr.contains("rot und blau", "rot blau"))

    def test_right_answers_are_right_and_the_list_is_the_one_played(self):
        """Echo on #13165, 30 December: ten perfect answers were ten times "no", as the list's `want` is a note for people."""
        key = json.loads((Path(tr.__file__).parent / "tongue10.json").read_text(encoding="utf-8"))
        self.assertEqual([case["id"] for case in key], list(tr.NEEDS))
        self.assertEqual([case["want"][:2] for case in key], tr.LANGS)
        for name, text in zip(tr.IDS, tr.RIGHT):
            self.assertTrue(tr.answered(name, text), name)
            self.assertTrue(tr.answered(name, "In that language you say: " + text + " Try it!"), name)
            self.assertFalse(tr.answered(name, "Sorry, I don't know that one."), name)
        self.assertTrue(tr.answered("tongue-05", "1, 2, 3, 4, 5, 6, 7."))
        # As right as the list's own, and as likely.
        for name, text in (("tongue-02", "Hẹn gặp bạn ngày mai lúc tám giờ"), ("tongue-02", "Mai gặp lại lúc 8 giờ nhé"), ("tongue-03", "Ich bin hungrig, lass uns essen."),
                           ("tongue-08", "Cháu cảm ơn bác ạ"), ("tongue-10", "Hôm nay thời tiết đẹp")):
            self.assertTrue(tr.answered(name, text), text)
        self.assertFalse(tr.answered("tongue-08", "Cảm ơn anh"), "that's for a man")
        self.assertFalse(tr.answered("tongue-05", "eins, zwei, vier, drei, fünf, sechs, sieben"))
        self.assertFalse(tr.answered("tongue-06", "một, hai, ba, bốn, năm, bảy"))
        self.assertFalse(tr.answered("tongue-10", "hom nay troi dep"), "without its marks it's another word")

    def test_the_control_tells_a_reader_that_can_from_one_that_cannot(self):
        speak = lambda text, lang, folder: text.encode()
        with contextlib.redirect_stdout(io.StringIO()) as out:
            with patch.object(tr, "listen", lambda pcm, *rest: pcm.decode()):
                self.assertTrue(tr.control("c", "m", speak))
            with patch.object(tr, "listen", lambda pcm, lang, *rest: "Thank you." if lang == "vi" else pcm.decode()):
                self.assertFalse(tr.control("c", "m", speak))
        self.assertNotIn("geschlafen", out.getvalue())

    def test_mic(self):
        raw = b"\1\0"*320
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"mic.jsonl.gz"
            with gzip.open(path, "wt") as f:
                for topic in ("mic2/over_voice", "mic2/audio", "mic1/audio"):
                    for n in range(7):
                        a = {"sample_rate": 16000, "sample_format": "S16LE", "channels": 1, "sequence": n}
                        b = base64.b64encode(json.dumps(a).encode()+b"\n"+raw)
                        print(json.dumps({"header": {"topic": topic, "boot": "x", "at_us": n*20000},
                                          "payload_b64": b.decode()}), file=f)
            data = list(tr.blocks(path))
        self.assertEqual(len(data), 7)
        window = (20000, 120000)
        self.assertEqual(tr.extract(data, window), raw*5)
        self.assertIsNone(tr.extract(data[:3]+data[4:], window))
        self.assertIsNone(tr.extract(data[4:], window))
        self.assertIsNone(tr.extract(data, None))

    def test_extra_reminder_and_missing_case(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            with (run/"cases.jsonl").open("w") as cases, (run/"bus.jsonl").open("w") as f:
                for n, name in enumerate(tr.IDS, 1):
                    print(json.dumps({"id": name, "said": [{"from": 10000*n, "to": 10000*n+500}]}), file=cases)
                for i in range(11):
                    at = (i+1)*10000 + 1000 if i < 10 else 15000
                    def put(t, **b):
                        print(json.dumps(dict(t=t, at=at, b=b)), file=f)
                    key = str(i)
                    put("mind/decision", id=key, cause="line" if i<10 else "moment", cause_id="c"+key)
                    put("act/progress", id=key, cause=key, kind="speech", status="started", at_us=at*1000)
                    put("speaker/played", of=key, start_us=at*1000, end_us=at*1000+900000,
                        level=0.3, to=21600, ended="whole", **{"from": 0})
            self.assertEqual(tr.windows(run), [(n*10000000+1000000, n*10000000+1900000) for n in range(1,11)])
            (run/"cases.jsonl").write_text("")
            with self.assertRaises(ValueError):
                tr.windows(run)

    def test_blind_and_no_transcript(self):
        seen = []
        def listen(pcm, language, cli, model):
            seen.append(language)
            return "private answer" if pcm else None

        def open_key(*args, **kwargs):
            self.assertEqual(seen, ["de","vi"]*5)
            return json.dumps([{"id": name} for name in tr.IDS])

        out = io.StringIO()
        needs = {name: ["answer" if i%2 else "different"] for i, name in enumerate(tr.IDS)}
        with patch.object(tr, "listen", listen), patch.object(tr, "NEEDS", needs), patch.object(Path, "read_text", open_key), contextlib.redirect_stdout(out):
            tr.judge([None]+[b"clip"]*9, "unused", "unused")
        self.assertEqual(out.getvalue().splitlines(), [name+" "+("?" if i==0 else "yes" if i%2 else "no")
                                                       for i, name in enumerate(tr.IDS)])

    def test_full_run_reports_only_ids_and_marks(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            with (run/"cases.jsonl").open("w") as cases, (run/"bus.jsonl").open("w") as f:
                for n, name in enumerate(tr.IDS, 1):
                    at = 10000*n
                    print(json.dumps({"id": name, "said": [{"from": at-1500, "to": at-500}]}), file=cases)
                    rows = [
                        ("mind/decision", dict(id=name, cause="line", cause_id="line"+name)),
                        ("act/progress", dict(id=name, cause=name, kind="speech", status="started", at_us=at*1000,
                                              took_ms=1001 if n in (1, 2, 5, 9) else 1000)),
                        ("speaker/played", {"of": name, "start_us": at*1000, "end_us": at*1000+200000,
                                            "level": .2, "from": 0, "to": 4800, "ended": "whole"}),
                    ]
                    for t, b in rows:
                        print(json.dumps(dict(t=t, at=at, b=b)), file=f)
                    for j in range(10):
                        if n == 2 and j == 4:
                            continue
                        h = dict(topic="mic1/audio", boot="example", at_us=at*1000+j*20000)
                        audio = dict(sample_rate=16000, sequence=n*500+j, channels=1, sample_format="S16LE")
                        payload = json.dumps(audio).encode() + bytes([10]) + bytes([1, 0])*320
                        print(json.dumps(dict(header=h, payload_b64=base64.b64encode(payload).decode())), file=f)
            timing = io.StringIO()
            with contextlib.redirect_stdout(timing):
                tongue_time.timing(run)
            expected = [i + (" no" if n in (1, 2, 5, 9) else " yes") for n, i in enumerate(tr.IDS, 1)]
            self.assertEqual(timing.getvalue().splitlines(), expected)
            reader = run/"reader"
            reader.write_text("""#!/bin/sh
cat >/dev/null
echo hidden-example
echo private-diagnostic >&2
""")
            reader.chmod(0o700)
            result = subprocess.run([sys.executable, "-B", "-I", str(tr.HERE/"tongue_read.py"),
                                     str(run), "--cli", str(reader), "--model", "fixture"],
                                    capture_output=True, text=True, check=True)
            self.assertEqual(result.stderr, "")
            self.assertEqual(result.stdout.splitlines(), [i + (" ?" if i == tr.IDS[1] else " no") for i in tr.IDS])

    def test_unreadable_is_not_a_no(self):
        with patch.object(tr.subprocess, "run") as decode:
            decode.return_value.returncode = 1
            self.assertIsNone(tr.listen(b"\1\0", "de", "reader", "model"))
            self.assertIsNone(tr.listen(None, "vi", "reader", "model"))
            self.assertEqual(decode.call_count, 1)


if __name__ == "__main__":
    unittest.main()
