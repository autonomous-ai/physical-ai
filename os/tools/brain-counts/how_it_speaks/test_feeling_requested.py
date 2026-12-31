"""Synthetic bus events only."""
import base64
import importlib.util
import json
import lzma
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def load(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


F = load("feeling_requested")
fixture = load("test_own_sound")
fit = load("feeling_fit")


def final(answer="a", line="l", over="whole"):
    return (1, "mind/decision", dict(id=answer, cause="line", cause_id=line, said=True, over=over))


def feel(name, n=1, answer="a", line="l"):
    mark = answer + ("-feel" if not n else f"-f{n}")
    request = {"from": "talk", "id": mark, "cause": line, "at_us": 42,
               "action": {"kind": "feel", "what": name}}
    if not n:
        return [(1, "act/request", request)]
    request["when"] = {"of": line, "mark": mark}
    return [(1, "act/request", request), (2, "voice/phrase", dict(of=line, mark=mark, at_us=54))]


class Requested(unittest.TestCase):
    def test_ordinary_is_positive_evidence(self):
        self.assertEqual(F.direction("a", [final(), *feel("calm", 0)]), "calm")
        self.assertEqual(F.direction("a", [final()]), "?")
        self.assertEqual(F.direction("a", [final(), *feel("calm", 1)]), "?")
        self.assertEqual(F.direction("a", [final(), *feel("happy", 0)]), "?")

    def test_known_requests_in_any_order(self):
        for name in F.FEELINGS - {"calm"}:
            events = feel(name)
            self.assertEqual(F.direction("a", [*events[::-1], final(), *events]), name)
        self.assertEqual(F.direction("a", [final(), *feel("word to keep private")]), "?")

    def test_dropped_change_and_ambiguous_repetition(self):
        events = [final(), *feel("sad")]
        for more in (feel("sad", 2)[1:], feel("happy", 2)[:1], feel("happy"), feel("sad", 3)):
            self.assertEqual(F.direction("a", events + more), "?")
        for half in (0, 1):
            self.assertEqual(F.direction("a", [final(), feel("happy")[half]]), "?")

    def test_order_by_mark_number_with_leading_calm(self):
        events = [final(), *feel("sad"), *feel("calm", 2)]
        self.assertEqual(F.direction("a", events[::-1]), "sad,calm")
        self.assertEqual(F.direction("a", events + feel("calm", 0)), "calm,sad,calm")
        events.extend(feel("excited", 4))
        self.assertEqual(F.direction("a", events), "?")

    def test_numeric_order_including_tenth_and_repeated_requests(self):
        expected = ["happy", "excited"] * 5
        events = [final()]
        for i, name in enumerate(expected, 1):
            events.extend(feel(name, i))
        self.assertEqual(F.direction("a", events[::-1] + events), ",".join(expected))

    def test_same_line_another_answer_and_wrong_origin(self):
        events = [final(), *feel("sad", answer="aa"), *feel("playful", answer="a2")]
        self.assertEqual(F.direction("a", events), "?")
        self.assertEqual(F.direction("a", events + feel("happy")), "happy")
        for key, value in (("cause", "different"), ("from", "thought"), ("when", None),
                           ("when", {"of": "l", "mark": "a-m1"})):
            request, phrase = feel("amused")
            request[2][key] = value
            self.assertEqual(F.direction("a", [final(), request, phrase]), "?")

    def test_unfinished_or_inconsistent_answer(self):
        for decisions in ([], [final(over=None)], [final(over="cut")],
                          [final(), final(line="other")], [final(), final(over="cut")]):
            self.assertEqual(F.direction("a", decisions + feel("sad")), "?")

    def test_cli_compressed_real_envelope_synthetic_cases(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            fixture.record(run, "feeling", skip=(7,), twice=(8,))
            bus = run / "bus.jsonl"
            rows = [json.loads(s) for s in bus.read_text().splitlines()]
            for row in rows:
                if row["t"] == "mind/decision":
                    row["b"].update(said=True, over="whole")
                if row["t"] == "speaker/played" and row["b"]["of"].startswith("d-9-"):
                    row["b"]["ended"] = "dropped"
            for n, choices in enumerate([["happy"], ["calm"], [], ["excited"], ["sad","calm"],
                                         ["playful"], ["happy"], ["sad"], ["happy"], ["amused"]], 1):
                for j, choice in enumerate(choices, 1):
                    for _, topic, body in feel(choice, 0 if n == 2 else j, f"d-{n}-0", f"l-{n}"):
                        if n == 4 and topic == "act/request":
                            continue
                        rows.append(dict(t=topic, at=1_798_000_000_000+10_000*n, b=body))
            with lzma.open(bus, "wt") as out:
                for row in rows:
                    print(json.dumps({"header": {"topic": row["t"], "at_unix_ms": row["at"]},
                                      "payload_b64": base64.b64encode(json.dumps(row["b"]).encode()).decode()}), file=out)
            actual = subprocess.check_output([sys.executable, "-B", "-I", F.__file__, tmp], text=True)
            expected = ["happy", "calm", "?", "?", "sad,calm", "playful", "?", "?", "?", "amused"]
            self.assertEqual(actual.splitlines(), [f"{case} {choice}" for case, choice in zip(F.IDS, expected)])


class Fit(unittest.TestCase):
    def test_every_direction_must_fit(self):
        for target, good in (("gentle", "sad,calm"), ("glad", "happy,excited"),
                             ("amused", "playful,amused"), ("calm", "calm")):
            self.assertEqual(fit.fit(target, good), "yes")
            self.assertEqual(fit.fit(target, "?"), "?")
            self.assertEqual(fit.fit(target, good + ",curious"), "no")
            self.assertEqual(fit.fit(target, "surprised," + good), "no")
        self.assertEqual(fit.fit("calm", "calm,sad"), "no")
        self.assertEqual(fit.fit("glad", "happy,amused,excited"), "no")

    def test_key_and_table_by_id(self):
        key = [{"id": case, "want": "gentle"} for case in F.IDS]
        table = [case + " sad,calm" for case in F.IDS]
        table[0] = "feeling-01 ?"
        table[7] = "feeling-08 sad,happy"
        scores = fit.score("\n".join(table[::-1]), key)
        self.assertEqual(scores[0], ("feeling-01", "?"))
        self.assertEqual(scores[7], ("feeling-08", "no"))
        self.assertEqual(sum(mark == "yes" for _,mark in scores), 8)
        for bad in (table[1:], table + table[:1], table + ["feeling-11 happy"]):
            with self.assertRaises((KeyError, ValueError)):
                fit.score("\n".join(bad), key)
        for malformed in ("calm,?", "happy,", "notalabel", "calm sad"):
            table[0] = "feeling-01 " + malformed
            with self.assertRaises(ValueError):
                fit.score("\n".join(table), key)


if __name__ == "__main__":
    unittest.main()
