#!/usr/bin/env python3
import base64, contextlib, io, json, pathlib, sys, tempfile, unittest, unittest.mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
sys.argv = sys.argv[:1] + ["none"]
import after_reading, read


def hits(ear, kind, read_, not_read):
    return [dict(ear=ear, kind=kind, words=["So", "Stop."])] * read_ + [dict(ear=ear, kind=kind, words=["So", ""])] * not_read


class AfterReading(unittest.TestCase):
    def table(self, *some):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            held = after_reading.table(dict(played=80, minutes=15), sum(some, []))
        return held, out.getvalue()

    def test_the_bars(self):
        today = hits("today", "real", 20, 14) + hits("today", "own", 1, 9)
        self.assertTrue(self.table(today, hits("taught", "real", 30, 21), hits("taught", "own", 2, 20))[0])
        self.assertFalse(self.table(today, hits("taught", "real", 29, 22), hits("taught", "own", 2, 20))[0])
        held, out = self.table(today, hits("taught", "real", 30, 21), hits("taught", "own", 3, 19))
        self.assertFalse(held)
        self.assertIn("| taught | 80 | 51 | 30 | 15 | 22 | 3 | 12.0 |", out)

    def test_a_hit_not_read_holds_nothing(self):
        held, out = self.table(hits("taught", "real", 30, 0), [dict(ear="taught", kind="own", words=[], error="late")])
        self.assertFalse(held)
        self.assertIn("NOT ALL READ", out)

    def test_the_whole_way(self):
        def said(topic, at, body, pcm=b""):
            return json.dumps(dict(header=dict(topic=topic, at_us=at * 1000, at_unix_ms=at), payload_b64=base64.b64encode(json.dumps(body).encode() + pcm).decode())) + "\n"

        with tempfile.TemporaryDirectory() as top:
            run = pathlib.Path(top, "one")
            run.mkdir()
            block = lambda n: b"\n" + bytes([n % 256]) * 640
            (run / "mic2_over_voice.jsonl").write_text("".join(said("mic2/over_voice", 20 * n, {}, block(n)) for n in range(1, 401)))
            (run / "humans_faces_tracked.jsonl").write_text(said("humans/faces/tracked", 4000, dict(faces=[])))
            told = pathlib.Path(top, "hits.json")
            told.write_text(json.dumps(dict(played=2, minutes=1, hits=[
                dict(ear="taught", kind="real", run="one", at_us=4_000_000), dict(ear="today", kind="own", run="one", at_us=6_000_000),
                dict(ear="today", kind="own", run="one", at_us=1_000_000)])))
            asked = []

            def reads(job):
                asked.append(job[1])
                return dict(job[0], words="Stop.")

            with unittest.mock.patch.object(read, "read", reads), contextlib.redirect_stdout(io.StringIO()) as out:
                after_reading.main(told, top)
        # 2.03 s before the hit to 0.02 s behind it: blocks 99 to 201 of 20 ms.
        self.assertIn(b"".join(block(n)[1:] for n in range(99, 202)), asked)
        self.assertEqual(len(asked), 4)
        self.assertIn("('today', 'own', 'no sound'): 1", out.getvalue())


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1])
