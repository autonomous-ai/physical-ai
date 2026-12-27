"""python3 -B -I test_busworth.py"""
import contextlib, gzip, importlib.util, io, json, os, tempfile, unittest

spec = importlib.util.spec_from_file_location("busworth", os.path.join(os.path.dirname(os.path.abspath(__file__)), "busworth.py"))
B = importlib.util.module_from_spec(spec)
spec.loader.exec_module(B)


class Worth(unittest.TestCase):
    def test_a_value_said_again_is_not_new_and_no_word_comes_out(self):
        rows = [("a/state", {"on": True, "at_us": n}) for n in range(9)] + [("a/state", {"on": False, "at_us": 9})]
        rows += [("b/ghost", {"text": "green tea", "seq": n}) for n in range(5)]
        rows += [("memory/people/p_00aa", {"about": "his sister"}), ("memory/people/p_00bb", {"about": "a dog"})]
        with tempfile.TemporaryDirectory() as folder:
            with gzip.open(os.path.join(folder, "bus.jsonl.gz"), "wt") as out:
                for n, (topic, body) in enumerate(rows):
                    out.write(json.dumps({"t": topic, "at": 1000 * n + (900_000 if n > 9 else 0), "by": "x.12.3", "b": body}) + "\n")
                out.write('{"t": "a/state", "at": 1, "b": {"on')
            kept, printed = os.path.join(folder, "out.json"), io.StringIO()
            live = os.path.join(folder, "live.json")
            with open(live, "w") as file:
                json.dump({"a/state": {"pub": ["pai-a"], "sub": ["pai-b", "pai-c", "pai-bus"]}, "b/ghost": {"pub": ["pai-a"], "sub": []}, "c/quiet": {"pub": [], "sub": []}}, file)
            with contextlib.redirect_stdout(printed):
                B.main([folder, "--out", kept])
                B.main(["--with", live, kept])
            text = printed.getvalue() + open(kept).read()
            counted = json.load(open(kept))
        self.assertEqual(counted["seconds"], 17)
        self.assertEqual((counted["topics"]["a/state"]["said"], counted["topics"]["a/state"]["new"]), (11, 2))
        self.assertEqual(counted["topics"]["b/ghost"]["new"], 1)
        self.assertEqual(counted["topics"]["memory/people/<id>"]["said"], 2)
        for word in ("green", "sister", "dog", "00aa"):
            self.assertNotIn(word, text)
        by = {r["topic"]: r for r in B.table(json.loads('{"a/state": {"pub": ["pai-a"], "sub": ["pai-b", "pai-c", "pai-bus"]}, "b/ghost": {"pub": [], "sub": []}}'), counted)}
        self.assertEqual(by["a/state"]["sub"], ["pai-b", "pai-c"])
        self.assertAlmostEqual(by["a/state"]["for_nothing_per_s"], 9 * 2 / counted["seconds"], 2)
        self.assertAlmostEqual(by["b/ghost"]["for_nothing_per_s"], 5 / counted["seconds"], 2)
        self.assertIn("nobody connected, never said on these lists: 1", text)


if __name__ == "__main__":
    unittest.main()
