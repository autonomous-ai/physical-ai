#!/usr/bin/env python3
import contextlib, io, json, pathlib, sys, tempfile, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
import read


def rows(kind, number, **has):
    """`number` pieces; `has` says in how many of them each way has the word."""
    return [dict(file=f"{kind}{n}", kind=kind, reader=reader, way=way, words="Stop." if n < has[way] else "So")
            for n in range(number) for reader in read.PATHS for way in read.WAYS]


class Read(unittest.TestCase):
    def held(self, real, own):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            held = read.table(rows("real", 20, **real) + rows("own", 20, **own))
        return held, out.getvalue()

    def test_the_bars(self):
        own = dict(today=1, quiet=3, since=1)
        self.assertTrue(self.held(dict(today=8, quiet=13, since=15), own)[0])
        self.assertFalse(self.held(dict(today=8, quiet=12, since=12), own)[0])
        self.assertFalse(self.held(dict(today=8, quiet=13, since=18), own)[0])
        self.assertFalse(self.held(dict(today=8, quiet=13, since=13), dict(own, quiet=4))[0])

    def test_a_piece_not_read_in_every_way_counts_nowhere(self):
        some = rows("real", 3, today=3, quiet=3, since=3) + rows("own", 1, today=0, quiet=0, since=0)
        some[0] = dict({k: v for k, v in some[0].items() if k != "words"}, error="late")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            read.table(some)
        self.assertIn("| real | 2 | either | 2 | 2 | 2 |", out.getvalue())

    def test_the_three_ways(self):
        pcm = bytes([1]) * 40000
        self.assertEqual(read.sound(pcm, 30000, "today"), pcm[:30000])
        self.assertEqual(read.sound(pcm, 30000, "quiet"), pcm[:30000] + bytes(9600))
        self.assertEqual(read.sound(pcm, 30000, "since"), pcm[:36400])

    def test_the_whole_way_with_no_service(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = pathlib.Path(folder)
            plan = [dict(file=f"{n}.pcm", kind=kind, cut=30000) for n, kind in enumerate(("real", "own"))]
            for one in plan:
                (folder / one["file"]).write_bytes(bytes(40000))
            (folder / "plan.json").write_text(json.dumps(plan))
            before, read.read = read.read, lambda job: dict(job[0], words="Stop.", s=1.0)
            try:
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    read.main(folder)
            finally:
                read.read = before
            self.assertIn("12 readings, not read: {}", out.getvalue())
            self.assertEqual(len((folder / "read.jsonl").read_text().splitlines()), 12)


if __name__ == "__main__":
    unittest.main()
