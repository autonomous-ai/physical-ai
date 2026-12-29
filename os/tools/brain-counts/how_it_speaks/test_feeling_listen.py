"""python3 -B -I test_feeling_listen.py: made-up records alone; nothing is played."""
import base64, contextlib, importlib.util, io, json, tempfile, unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("feeling", HERE / "feeling_listen.py")
F = importlib.util.module_from_spec(spec)
spec.loader.exec_module(F)
WANT = {case["id"]: case["want"] for case in json.loads((HERE / "feeling10.json").read_text(encoding="utf-8"))}


class Feeling(unittest.TestCase):
    def run_of(self, folder):
        """Ten answers of 0.9 s, a question every 10 s. Of the sixth a block is missing. Microphone 2 has only silence."""
        with (folder / "cases.jsonl").open("w") as cases, (folder / "bus.jsonl").open("w") as bus:
            for n, name in enumerate(F.IDS, 1):
                print(json.dumps({"id": name, "said": [{"from": 10_000 * n, "to": 10_000 * n + 500}]}), file=cases)
                at, key = 10_000 * n + 1_000, str(n)
                for topic, body in (("mind/decision", dict(id=key, cause="line", cause_id="c" + key)), ("act/progress", dict(id=key, cause=key, kind="speech", status="started", at_us=at * 1000)),
                                    ("speaker/played", {"of": key, "start_us": at * 1000, "end_us": at * 1000 + 900_000, "level": 0.3, "to": 21_600, "ended": "whole", "from": 0})):
                    print(json.dumps({"t": topic, "at": at, "b": body}), file=bus)
                for k in range(45):
                    for topic, sample in (("mic1/audio", n), ("mic2/audio", 0)):
                        if n == 6 and k == 20:
                            continue
                        head = json.dumps({"sample_rate": 16000, "sample_format": "S16LE", "channels": 1, "sequence": n * 1000 + k}).encode()
                        print(json.dumps({"header": {"topic": topic, "boot": "x", "at_us": at * 1000 + k * 20_000, "at_unix_ms": at}, "payload_b64": base64.b64encode(head + b"\n" + bytes([sample, 0]) * 320).decode()}), file=bus)

    def test_from_the_record_to_the_count(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
            run, folder = Path(tmp) / "run", Path(tmp) / "clips"
            run.mkdir()
            self.run_of(run)
            F.cut(run, folder)
            self.assertIn("9 of 10 answers cut", out.getvalue())
            with F.wave.open(str(folder / "feeling-03.wav")) as file:
                self.assertEqual(set(file.readframes(10)), {3, 0}, "the third answer, by microphone 1")
            # A hears all as wanted and one of them twice. B takes the fourth for another, and is no help with the seventh.
            now, played, asked = [None], [], []
            def play(path):
                now[0] = path.stem
                played.append(path.stem)
            def person(other, again=()):
                again = set(again)
                def ask(text):
                    asked.append(text)
                    if now[0] in again:
                        again.discard(now[0])
                        return ""
                    feel = other.get(now[0], WANT[now[0]])
                    return "0" if feel is None else str(F.FEELS.index(feel) + 1)
                return ask
            silent = lambda text: None
            F.listen(folder, "A", person({}, ["feeling-02"]), play, silent)
            self.assertEqual((len(played), played.count("feeling-02")), (10, 2))
            F.listen(folder, "B", person({"feeling-04": "gentle", "feeling-07": None}), play, silent)
            self.assertFalse(any("feeling-" in text for text in asked), "nobody is told which it is")
            with self.assertRaises(SystemExit):
                F.listen(folder, "A", person({}), play, silent)
            marks = F.score(folder)
        self.assertEqual([name for name, mark in marks.items() if mark != "yes"], ["feeling-04", "feeling-06", "feeling-07"])
        self.assertEqual(marks["feeling-06"], "?")
        self.assertIn("7 of 10; not to be heard 1; the two said the same in 7", out.getvalue())

    def test_each_has_an_order_of_their_own(self):
        self.assertNotEqual(F.order("A"), F.order("B"))
        self.assertEqual(F.order("A"), F.order("A"))
        self.assertEqual(sorted(F.order("A")), F.IDS)


if __name__ == "__main__":
    unittest.main()
