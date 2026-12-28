#!/usr/bin/env python3
import contextlib, io, json, pathlib, sys, tempfile, unittest, unittest.mock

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

    def test_a_reading_that_broke_off_is_none_without_words(self):
        some = rows("real", 3, today=3, quiet=3, since=3) + rows("own", 1, today=0, quiet=0, since=0)
        self.assertEqual((some[0]["reader"], some[0]["way"]), ("better", "today"))
        some[0] = dict({k: v for k, v in some[0].items() if k != "words"}, error="late")
        # Read, and no words in it: that counts.
        some[7] = dict(some[7], words="")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            read.table(some)
        self.assertEqual((some[7]["reader"], some[7]["way"]), ("better", "quiet"))
        self.assertIn("| real | 2 | better | 2 | 1 | 2 |", out.getvalue())
        self.assertIn("| real | 3 | quick | 3 | 3 | 3 |", out.getvalue())
        self.assertIn("| real | 2 | either | 2 | 2 | 2 |", out.getvalue())

    def test_a_stream_that_breaks_or_says_nothing_is_an_error(self):
        said = lambda words: json.dumps(dict(type="Results", is_final=True, channel=dict(alternatives=[dict(transcript=words)])))

        def with_service(*says):
            class Socket:
                def __init__(self, *_):
                    self.says = list(says)

                def receive(self):
                    one = self.says.pop(0)
                    if isinstance(one, Exception):
                        raise one
                    return one

                def send(self, *_):
                    pass

                close = send
            sys.modules["stt_arm_deepgram"] = type("arm", (), dict(Socket=Socket, QUERY=[("language", "en")], read_key=lambda *_: "https://none.test"))
            read.refused = 0
            try:
                return read.read((dict(reader="quick"), bytes(6400)))
            finally:
                del sys.modules["stt_arm_deepgram"]

        with unittest.mock.patch.dict("os.environ", RELAY_ENV="none"):
            self.assertEqual(with_service(said("Stop."), None)["words"], "Stop.")
            self.assertEqual(with_service(said(""), None)["words"], "")
            self.assertEqual(with_service(ConnectionError())["error"], "broke off")
            self.assertEqual(with_service(said("So"), ConnectionError())["error"], "broke off")
            self.assertEqual(with_service(None)["error"], "no answer")

    def test_the_better_reader_is_asked_whole(self):
        asked = []

        class Service:
            status, body = 200, json.dumps(dict(results=dict(channels=[dict(alternatives=[dict(transcript="Stop.")])]))).encode()

            def __init__(self, host, timeout):
                asked.append(host)

            def request(self, *what):
                asked.append(what)

            def getresponse(self):
                return self

            def read(self):
                return self.body

            def close(self):
                pass

        with unittest.mock.patch("http.client.HTTPSConnection", Service):
            self.assertEqual(read.whole("https://none.test", read.PATHS["better"], "k", bytes(6400)), "Stop.")
            Service.status = 503
            with self.assertRaisesRegex(OSError, "HTTP 503"):
                read.whole("https://none.test", read.PATHS["better"], "k", bytes(6400))
        self.assertEqual(asked[0], "none.test")
        method, path, body, _ = asked[1]
        self.assertEqual((method, body[:4], len(body)), ("POST", b"RIFF", 6444))
        self.assertTrue(path.startswith("/api/v1/ai/v1/audio/transcriptions?model=nova-3-general&language=en&smart_format=true&keyterm=Lamp"))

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
