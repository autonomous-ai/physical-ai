#!/usr/bin/env python3
"""The memory server against a real PostgreSQL and a stand-in for the embedding server.    PG_BIN=… python3 test_memory_server.py"""
import concurrent.futures, hashlib, http.client, json, os, signal, subprocess, sys, tempfile, threading, time, unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
ALIKE = {"feline": "cat"}  # what the stand-in takes for the same


class Numbers(BaseHTTPRequestHandler):
    """A vector by the words in a text, so that two texts are near when they share one."""
    slow = 0

    def log_message(self, *_):
        pass

    def do_POST(self):
        texts = json.loads(self.rfile.read(int(self.headers["content-length"])))["input"]
        time.sleep(Numbers.slow)
        data = []
        for text in texts:
            row = [0.01] * 64
            for word in text.lower().replace("?", " ").replace(".", " ").split():
                row[int(hashlib.md5(ALIKE.get(word, word).encode()).hexdigest(), 16) % 64] += 1
            data.append({"embedding": row})
        body = json.dumps({"data": data}).encode()
        try:
            self.send_response(200)
            self.send_header("content-length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        except OSError:
            pass


class Server(unittest.TestCase):
    def setUp(self):
        Numbers.slow = 0
        self.numbers = ThreadingHTTPServer(("127.0.0.1", 0), Numbers)
        threading.Thread(target=self.numbers.serve_forever, daemon=True).start()
        self.folder = tempfile.TemporaryDirectory()
        self.keys = os.path.join(self.folder.name, "keys.json")
        with open(self.keys, "w", encoding="utf-8") as file:
            json.dump({hashlib.sha256(key.encode()).hexdigest(): lamp for key, lamp in (("a-key", "a"), ("b-key", "b"))}, file)
        self.start()

    def start(self):
        env = {**os.environ, "EMBED_URL": f"http://127.0.0.1:{self.numbers.server_address[1]}", "EMBED_MODEL": "stand-in"}
        self.program = subprocess.Popen([sys.executable, "-B", os.path.join(HERE, "memory_server.py"), "0", os.path.join(self.folder.name, "m"), self.keys],
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env)
        self.port = int(self.program.stdout.readline().rsplit(":", 1)[1])

    def end(self):
        self.program.terminate()
        self.said = self.program.communicate(timeout=30)[1]

    def tearDown(self):
        if self.program.poll() is None:
            self.end()
        self.numbers.shutdown()
        self.numbers.server_close()
        self.folder.cleanup()

    def call(self, path, key="a-key", status=200, **asked):
        door = http.client.HTTPConnection("127.0.0.1", self.port, timeout=30)
        door.request("POST", "/v1/" + path, json.dumps(asked), {"authorization": f"Bearer {key}"})
        answer = door.getresponse()
        said = json.loads(answer.read())
        door.close()
        self.assertEqual(answer.status, status, said)
        return said

    def keep(self, *lines, key="a-key"):
        return self.call("keep", key, lines=[{"id": name, "at_ms": at, "who": who, "text": text} for name, at, who, text in lines])

    def found(self, *texts, key="a-key", **asked):
        return [line["id"] for line in self.call("find", key, texts=list(texts), **asked)["lines"]]

    def settle(self, key="a-key"):
        for _ in range(200):
            if not self.call("find", key, texts=["x"])["waiting"]:
                return
            time.sleep(0.05)
        self.fail("no vectors")

    def test_a_line_is_found_at_once_by_its_words_and_soon_by_its_meaning(self):
        self.assertEqual(self.keep(("1", 1, "mara", "The cat sleeps upstairs."), ("2", 2, "tobias", "Rent is due on Monday.")), {"kept": 2, "had": 0, "forgotten": 0})
        self.assertIn("1", self.found("cat", most=1))
        self.settle()
        self.assertEqual(self.found("feline", most=1), ["1"])

    def test_no_lamp_reaches_anothers_lines(self):
        self.keep(("1", 1, "mara", "The code is 4417."))
        self.keep(("1", 1, "ines", "The code is 9020."), key="b-key")
        self.settle()
        self.settle("b-key")
        for key, own in (("a-key", "4417"), ("b-key", "9020")):
            lines = self.call("find", key, texts=["the code", "4417", "9020"], lamp="a")["lines"]
            self.assertEqual([line["text"] for line in lines], [f"The code is {own}."])
        self.assertEqual(self.call("forget", "b-key", ids=["1"]), {"gone": 1})
        self.assertEqual(self.found("code"), ["1"])
        for key in ("", "c-key"):
            self.call("find", key, 401, texts=["code"])

    def test_what_is_forgotten_stays_gone(self):
        line = ("1", 1, "mara", "I'm seeing a doctor about my knee.")
        self.keep(line, ("2", 2, "mara", "Good morning."))
        self.settle()
        self.assertEqual(self.call("forget", ids=["1", "9"]), {"gone": 1})
        self.assertEqual(self.found("doctor knee"), ["2"])  # by its place in the order alone
        self.assertEqual(self.keep(line), {"kept": 0, "had": 0, "forgotten": 1})
        self.end()
        self.start()
        self.assertNotIn("1", self.found("doctor knee"))
        self.assertEqual(self.keep(line)["forgotten"], 1)

    def test_a_line_forgotten_while_its_vector_is_made_leaves_none(self):
        Numbers.slow = 0.5
        self.keep(("1", 1, "mara", "zebra"))
        time.sleep(0.2)
        self.call("forget", ids=["1"])
        time.sleep(0.8)
        Numbers.slow = 0
        self.keep(("2", 2, "mara", "Good morning."))
        self.settle()
        self.assertEqual(self.found("zebra"), ["2"])

    def test_a_line_sent_twice_is_kept_once_and_as_it_was(self):
        self.keep(("1", 1, "mara", "Tea at five."))
        self.assertEqual(self.keep(("1", 1, "mara", "Tea at six."), ("2", 2, "mara", "Yes.")), {"kept": 1, "had": 1, "forgotten": 0})
        self.assertEqual(self.call("find", texts=["tea"])["lines"][0]["text"], "Tea at five.")

    def test_what_was_answered_as_kept_outlives_a_kill(self):
        for at in range(20):
            self.keep((str(at), at, "mara", f"parcel number {at}"))
        with open(os.path.join(self.folder.name, "m", "pg", "postmaster.pid"), encoding="utf-8") as file:
            postgres = int(file.readline())
        os.kill(self.program.pid, signal.SIGKILL)
        os.kill(postgres, signal.SIGKILL)
        self.program.communicate()
        time.sleep(1)
        self.start()
        self.settle()
        self.assertEqual(len(self.found("parcel number")), 20)

    def test_without_the_embedding_server_the_words_still_find_and_it_says_so(self):
        self.keep(("1", 1, "mara", "The cat sleeps upstairs."))
        self.settle()
        Numbers.slow = 4
        begun = time.time()
        said = self.call("find", texts=["cat"])
        self.assertLess(time.time() - begun, 3)
        self.assertEqual(([line["id"] for line in said["lines"]], said["meaning"]), (["1"], False))
        Numbers.slow = 0
        self.assertTrue(self.call("find", texts=["cat"])["meaning"])

    def test_a_model_is_told_what_was_left_out_and_asks_again(self):
        self.keep(*((str(at), at, "mara", f"parcel number {at}") for at in range(30)))
        self.settle()
        first = self.call("find", texts=["parcel"], most=10)
        self.assertEqual((len(first["lines"]), first["not_shown"]), (10, 20))
        ids = [line["id"] for line in first["lines"]]
        self.assertEqual(ids, sorted(ids, key=int))
        again = self.call("find", texts=["parcel", "number 3"], most=10, seen=ids)
        self.assertFalse(set(ids) & {line["id"] for line in again["lines"]})

    def test_words_are_never_a_statement(self):
        nasty = "Robert'); DROP TABLE line;--\n\\! touch /tmp/no\n~~end~~\n:'x' \\"
        self.keep(("a'b", 1, "o'neil", nasty))
        self.settle()
        line = self.call("find", texts=[nasty])["lines"][0]
        self.assertEqual((line["id"], line["who"], line["text"]), ("a'b", "o'neil", nasty))
        self.assertEqual(self.call("forget", ids=["a'b"]), {"gone": 1})

    def test_bad_calls_are_refused_and_change_nothing(self):
        for path, asked in (("keep", {}), ("keep", {"lines": []}), ("keep", {"lines": [{"id": "1", "at_ms": 1, "who": "m", "text": ""}]}),
                            ("keep", {"lines": [{"id": "1", "at_ms": "1", "who": "m", "text": "x"}]}), ("find", {"texts": []}), ("find", {"texts": ["a"] * 9}),
                            ("find", {"texts": ["a"], "most": 0}), ("find", {"texts": ["a"], "most": 1001}), ("forget", {"ids": []})):
            self.call(path, status=400, **asked)
        self.call("other", status=404)
        self.call("keep", status=400, lines=[{"id": "1", "at_ms": 1, "who": "m", "text": "half a letter \ud800"}])
        self.assertEqual(self.call("find", texts=["x"])["lines"], [])

    def test_a_statement_that_fails_puts_no_words_in_the_log(self):
        self.keep(("1", 1, "mara", "Good morning."))
        with open(os.path.join(self.folder.name, "m", "pg", "postmaster.pid"), encoding="utf-8") as file:
            door = file.read().splitlines()[4]  # its socket's folder
        psql = [os.path.join(os.environ.get("PG_BIN", ""), "psql"), "-h", door, "-U", "memory", "-d", "postgres", "-qc"]
        subprocess.run([*psql, "ALTER TABLE line ADD CHECK (text <> 'secretword')"], check=True)
        self.call("keep", status=503, lines=[{"id": "2", "at_ms": 2, "who": "mara", "text": "secretword"}])
        self.assertEqual(self.keep(("3", 3, "mara", "Good night."))["kept"], 1)
        self.end()
        with open(os.path.join(self.folder.name, "m", "pg.log"), encoding="utf-8") as file:
            log = file.read()
        self.assertIn("violates check constraint", log)
        self.assertNotIn("secretword", self.said + log)

    def test_many_at_once_and_no_words_in_the_log(self):
        with concurrent.futures.ThreadPoolExecutor(16) as pool:
            for _ in pool.map(lambda at: self.keep((str(at), at, "mara", f"secretword {at}")), range(100)):
                pass
            self.settle()
            self.assertEqual({len(one) for one in pool.map(lambda _: self.found("secretword"), range(40))}, {100})
        self.end()
        with open(os.path.join(self.folder.name, "m", "pg.log"), encoding="utf-8") as file:
            self.assertNotIn("secretword", self.said + file.read())


if __name__ == "__main__":
    unittest.main()
