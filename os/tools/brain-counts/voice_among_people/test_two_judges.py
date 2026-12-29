"""python3 -B -I test_two_judges.py"""
import importlib.util, json, os, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


J, D = load("judges", "two_judges.py"), load("day", "test_voice_among_people.py")


class TwoJudges(unittest.TestCase):
    def one(self, build, seconds=12, asks=1, played=()):
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        more = build(day) or {}
        day.lamp("a", 10, 10 + seconds, "some words", line="ask", asks=asks, **more)
        for n in range(asks):
            day.tell(10 + n * seconds / asks, "act/progress", id=f"d-a-s{n + 1}", kind="speech", what="say", cause="d-a", at_us=int((10 + n * seconds / asks) * D.S), took_ms=100, status="started")
        clips = [(D.WALL + int(since * 1000), D.WALL + int(to * 1000), "x-01") for since, to in played]
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(self.changed(day.rows), key=lambda row: row["at"]))
            with open(os.path.join(folder, "cases.jsonl"), "w") as file:
                file.write(json.dumps({"id": "x-01", "said": [{"from": since, "to": to} for since, to, _ in clips]}) + "\n")
            self.assertEqual(J.clips(folder), clips)
            (found,), rest = J.rows(list(J.V.rows(folder)), J.clips(folder))
            J.main([folder])
        self.assertEqual(rest, [])
        hers = found["hers"]
        return hers["wrong"] if hers["wrong"] and hers["kind"] in J.K.KINDS else hers["kind"], sorted({why for _, whys in found["his"] for why in whys}), found["heard"]

    changed = staticmethod(lambda rows: rows)

    def test_where_the_two_part(self):
        self.assertEqual(self.one(lambda day: None), ("a long story", [], []))
        scrap = lambda day: day.somebody("scrap", 10.1, 10.2, words=False)
        # It stood still for a sound without a word: 0.58 s are heard, 0.15 aren't.
        self.assertEqual(self.one(lambda day: scrap(day) or {"hole": 0.58}), (["stood still for a sound without a word"], ["a line of nobody's"], ["stopped"]))
        self.assertEqual(self.one(lambda day: scrap(day) or {"hole": 0.15}), (["stood still for a sound without a word"], ["a line of nobody's"], []))
        # A piece 40 ms late: by_kind has it too, since f7ae3ce17b.
        self.assertEqual(self.one(lambda day: {"hole": 0.04}), (["a hole in its sound"], ["a hole"], ["stuttered"]))
        # A stop that was played: no case for the one, whole for the other, and as it should be.
        def stop(day):
            day.somebody("stop", 14, 14.5, lamp=False)
            day.tell(14.6, "call/verdict", line="stop", settled=True, called={"open": False}, kind="stop")
            return {"stopped": "stopped"}
        self.assertEqual(self.one(stop, seconds=5, played=[(13.9, 14.6)]), ("somebody stopped it", [], []))
        # It broke off by a sound without a word.
        self.assertEqual(self.one(lambda day: day.somebody("scrap", 13, 13.1, words=False) or {"stopped": "user_interrupted"}, seconds=3.2)[2], ["broke off"])

    def test_a_long_silence_between_two_parts_is_heard_and_only_by_kind_has_it(self):
        def later(rows):
            """The second part comes 3 s later."""
            for row in rows:
                body = row["b"]
                if "-s2" in str(body.get("of") or body.get("id")):
                    row = {**row, "at": row["at"] + 3_000, "b": {key: value + 3 * D.S if key in ("start_us", "end_us", "at_us") else value for key, value in body.items()}}
                yield row
        self.changed = lambda rows: list(later(rows))
        self.assertEqual(self.one(lambda day: None, asks=2), (["a silence between two parts"], [], ["waited"]))


if __name__ == "__main__":
    unittest.main()
