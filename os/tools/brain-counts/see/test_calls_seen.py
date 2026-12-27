import contextlib, io, json, os, tempfile, unittest
import calls_seen as c


def read(at, doing, share):
    return (at, doing, c.who({"doing": doing, "confidence": share}))


class Calls(unittest.TestCase):
    def test_the_cue_and_the_model_are_told_apart_by_the_number(self):
        for twentieths in range(10, 21):
            # As the lamp writes it, and as a reader that widened the 32 bits does.
            for share in (twentieths / 20, twentieths / 20 + 1.2e-8):
                self.assertEqual(c.who({"doing": c.CALL, "confidence": share}), "cue")
        self.assertEqual(c.who({"doing": c.CALL, "confidence": 0.5512}), "model")
        self.assertEqual(c.who({"doing": c.CALL, "confidence": 0.45}), "unsure")
        self.assertIsNone(c.who({"doing": "eating", "confidence": 0.9}))

    def test_a_call_holds_until_the_next_read_and_no_longer_than_15_s(self):
        found = [read(0, c.CALL, 0.61), read(5, c.CALL, 0.6), read(10, "working", 0.8), read(100, c.CALL, 0.71)]
        self.assertEqual(c.spells(found), [{"from": 0, "to": 10, "cue": 5, "model": 5}, {"from": 100, "to": 115, "cue": 0, "model": 15}])

    def test_a_call_the_model_alone_tells_and_one_it_makes_up(self):
        found = [read(10, c.CALL, 0.61), read(200, c.CALL, 0.55), read(400, c.CALL, 0.77)]
        told = c.against([(0, 60), (190, 260)], found, c.spells(found))
        self.assertEqual([(x["cue_after_s"], x["model_after_s"]) for x in told["calls"]], [(None, 10), (10, None)])
        self.assertEqual(told["told_with_no_call"], {"cue": 0, "model": 1})
        self.assertEqual(told["stretches_of_the_model_alone"], {"in_a_call": 1, "all": 2})

    def test_a_run_is_read_and_an_empty_one_claims_nothing(self):
        with tempfile.TemporaryDirectory() as run:
            rows = [{"t": "humans/doing_now", "at": 5000, "by": "eyes", "b": {"doing": c.CALL, "confidence": 0.6}}, {"t": "voice/state", "at": 1, "by": "x", "b": {}}]
            with open(os.path.join(run, "bus.jsonl"), "w") as out:
                out.write("\n".join(map(json.dumps, rows)) + '\n{"t": "humans/doing_now", "at": 6')
            self.assertEqual(c.reads(run), [(5.0, c.CALL, "cue")])
        with contextlib.redirect_stdout(io.StringIO()) as out:
            c.say([], [])
        self.assertIn("says nothing of either", out.getvalue())


if __name__ == "__main__":
    unittest.main()
