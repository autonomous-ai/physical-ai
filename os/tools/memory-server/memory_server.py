#!/usr/bin/env python3
"""A lamp's lines on a server of ours: keep them, find them again, forget them. Made-up words only, until it is settled who may be told what.

    memory_server.py PORT FOLDER KEYS      PG_BIN: PostgreSQL 16's programs; EMBED_URL, EMBED_MODEL: the embedding server
                                           KEYS: a JSON file, {sha256 of a lamp's key: the lamp's name}

Every call is a POST with `authorization: Bearer KEY`. The key alone says whose lines they are; a call can't name another lamp.

/v1/keep    {"lines": [{"id", "at_ms", "who", "text"}]}           -> {"kept", "had", "forgotten"}: answered once they are on the disk
/v1/find    {"texts": ["…"], "most": 200, "seen": [ids]}          -> {"lines", "not_shown", "waiting", "meaning"}: oldest first
/v1/forget  {"ids": [ids]}                                        -> {"gone"}

A line is found by its words, by its three-letter pieces and by its meaning, the three orders joined by reciprocal rank: the
search that the memory bench scored (os/tools/memory-arms/arms/search.py). Several texts are searched at once and what they
find is told together, without the lines in `seen`. Only the order decides who is in, and `not_shown` says how many lines were
left out, so a model can ask again in its own words.

A line's vector is made after `keep` has answered. Until then the line is found by its words, and `waiting` counts such lines.
`meaning` is false when the embedding server didn't answer, and after a start until the vectors are read from the disk: the words
are searched all the same. A forgotten id is remembered
as an id alone, so a lamp that sends the line again doesn't bring it back."""
import concurrent.futures, contextlib, hashlib, json, os, queue, subprocess, sys, tempfile, threading, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import numpy

RANK_JOIN, PIECES = 60, 0.3  # as scored by the bench
ASKED_AS = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:"  # how Qwen3-Embedding wants a question
MOST_BYTES, MOST_LINES, MOST_TEXTS, MOST_TOLD = 4 << 20, 1000, 8, 1000  # one call's bounds
EMBED_WAIT_S = 2  # a find goes on by the words alone after this
END = "~~end~~"
TABLES = """
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE TABLE IF NOT EXISTS line (n bigserial PRIMARY KEY, lamp text NOT NULL, id text NOT NULL, at_ms bigint NOT NULL, who text NOT NULL, text text NOT NULL,
    words tsvector GENERATED ALWAYS AS (to_tsvector('english', text)) STORED, UNIQUE (lamp, id));
CREATE INDEX IF NOT EXISTS line_words ON line USING gin (words);
CREATE INDEX IF NOT EXISTS line_pieces ON line USING gin (text gin_trgm_ops);
CREATE TABLE IF NOT EXISTS meaning (n bigint PRIMARY KEY REFERENCES line ON DELETE CASCADE, vector bytea NOT NULL);
CREATE TABLE IF NOT EXISTS forgotten (lamp text NOT NULL, id text NOT NULL, PRIMARY KEY (lamp, id))"""
FIND = """
WITH asked AS (SELECT {q} AS words, replace(plainto_tsquery('english', {q})::text, '&', '|')::tsquery AS query),
word AS (SELECT n, row_number() OVER (ORDER BY ts_rank_cd(line.words, query) DESC, n DESC) AS place
         FROM line, asked WHERE lamp = {lamp} AND line.words @@ query ORDER BY place LIMIT {each}),
piece AS (SELECT n, row_number() OVER (ORDER BY word_similarity(asked.words, line.text) DESC, n DESC) AS place
          FROM line, asked WHERE lamp = {lamp} AND asked.words <% line.text ORDER BY place LIMIT {each}),
near AS (SELECT n, place FROM unnest(ARRAY[{near}]::bigint[]) WITH ORDINALITY near(n, place)),
best AS (SELECT n, sum(1.0 / ({join} + place)) AS score FROM (SELECT * FROM word UNION ALL SELECT * FROM piece UNION ALL SELECT * FROM near) all_of
         GROUP BY n ORDER BY score DESC, n DESC LIMIT {most})
SELECT json_build_object('n', n, 'id', id, 'at_ms', at_ms, 'who', who, 'text', text) FROM line JOIN best USING (n) WHERE lamp = {lamp}"""


class Refused(Exception):
    """What the caller did wrong, for a 400."""


def quoted(value):
    return "'" + value.replace("\0", "").replace("'", "''") + "'"


class Database:
    """A PostgreSQL of its own in FOLDER, reached by a socket no other user can open, over a few kept sessions. A statement holds
    people's words, so its log never gets one, not even of a statement that failed."""

    def __init__(self, folder, sessions=6):
        self.bin, self.data, self.door = os.environ.get("PG_BIN", ""), os.path.join(folder, "pg"), tempfile.mkdtemp(prefix="memory-")
        if not os.path.exists(os.path.join(self.data, "PG_VERSION")):
            self.run("initdb", "-D", self.data, "-U", "memory", "-A", "trust", "-E", "UTF8", "--locale=C")
        self.run("pg_ctl", "-D", self.data, "-w", "-l", os.path.join(folder, "pg.log"), "-o", f"-c listen_addresses='' -c log_min_error_statement=panic -c log_error_verbosity=terse -k {self.door}", "start")
        self.free = queue.LifoQueue()
        for _ in range(sessions):
            self.free.put(None)
        self.ask(TABLES)

    def run(self, program, *args):
        subprocess.run([os.path.join(self.bin, program), *args], check=True, stdout=subprocess.DEVNULL)

    def session(self):
        psql = subprocess.Popen([os.path.join(self.bin, "psql"), "-h", self.door, "-U", "memory", "-d", "postgres", "-AtqX", "-v", "ON_ERROR_STOP=1"],
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.say(psql, f"SET pg_trgm.word_similarity_threshold = {PIECES}; SET client_min_messages = warning")
        return psql

    @staticmethod
    def say(psql, sql):
        psql.stdin.write(f"{sql};\n\\echo {END}\n")
        psql.stdin.flush()
        rows = []
        while (row := psql.stdout.readline()) != END + "\n":
            if not row:
                raise RuntimeError("the database refused a statement")
            rows.append(row.rstrip("\n"))
        return rows

    def ask(self, sql):
        """The rows of one statement or one transaction. A session that failed is dropped, and the next call opens another."""
        psql = self.free.get()
        try:
            psql = psql or self.session()
            return self.say(psql, sql)
        except (RuntimeError, OSError):
            if psql:
                psql.kill()
                psql.wait()
            psql = None
            raise
        finally:
            self.free.put(psql)

    def stop(self):
        while not self.free.empty():
            if psql := self.free.get():
                psql.stdin.close()
                psql.wait()
        self.run("pg_ctl", "-D", self.data, "-m", "fast", "stop")
        with contextlib.suppress(OSError):
            os.rmdir(self.door)


def embed(texts, wait):
    """A row of length 1 for each text."""
    ask = urllib.request.Request(os.environ["EMBED_URL"] + "/embeddings", json.dumps({"model": os.environ["EMBED_MODEL"], "input": texts}).encode(),
                                 {"content-type": "application/json"})
    with urllib.request.urlopen(ask, timeout=wait) as answer:
        rows = numpy.array([row["embedding"] for row in json.loads(answer.read())["data"]], dtype="float32")
    return rows / numpy.linalg.norm(rows, axis=1, keepdims=True)


class Vectors:
    """One lamp's vectors in memory, compared one by one: the order pgvector gives without an index."""

    def __init__(self):
        self.lock, self.size, self.names, self.rows, self.at = threading.Lock(), 0, numpy.empty(0, "int64"), None, {}

    def add(self, names, rows):
        with self.lock:
            need = self.size + len(names)
            if self.rows is None or need > len(self.rows):
                bigger = numpy.zeros((max(1024, 2 * need), rows.shape[1]), "float32")
                named = numpy.full(len(bigger), -1, "int64")
                if self.size:
                    bigger[:self.size], named[:self.size] = self.rows[:self.size], self.names[:self.size]
                self.rows, self.names = bigger, named
            self.rows[self.size:need], self.names[self.size:need] = rows, names
            self.at.update(zip(names, range(self.size, need)))
            self.size = need

    def drop(self, names):
        """The vectors gone, their places left empty."""
        with self.lock:
            for at in filter(lambda at: at is not None, (self.at.pop(name, None) for name in names)):
                self.rows[at], self.names[at] = 0, -1

    def nearest(self, asked, most):
        """For each question the nearest lines, nearest first; of two that say the same, the newer first."""
        with self.lock:
            if not self.at:
                return [[] for _ in asked]
            names, near = self.names[:self.size].copy(), self.rows[:self.size] @ asked.T
        found = []
        for order in near.T:
            order = numpy.where(names < 0, -numpy.inf, order)
            some = numpy.argpartition(-order, most - 1)[:most] if most < len(order) else numpy.arange(len(order))
            edge = numpy.flatnonzero(order >= order[some].min())  # all that are level with the last one, so the newer of them wins
            best = edge[numpy.lexsort((-names[edge], -order[edge]))][:most]
            found.append([int(names[at]) for at in best if names[at] >= 0])
        return found


class Memory:
    def __init__(self, folder):
        self.db, self.vectors, self.lock, self.ready = Database(folder), {}, threading.Lock(), threading.Event()
        self.new, self.ended = threading.Event(), False
        self.pool = concurrent.futures.ThreadPoolExecutor(16)
        self.maker = threading.Thread(target=self.make, daemon=True)
        self.maker.start()

    def of(self, lamp):
        with self.lock:
            if lamp not in self.vectors:
                self.vectors[lamp], after = Vectors(), 0
                while rows := self.db.ask(f"SELECT n, encode(vector, 'hex') FROM meaning JOIN line USING (n) WHERE lamp = {quoted(lamp)} AND n > {after} ORDER BY n LIMIT 2000"):
                    names, kept = zip(*(row.split("|") for row in rows))
                    after = int(names[-1])
                    self.vectors[lamp].add(list(map(int, names)), numpy.stack([numpy.frombuffer(bytes.fromhex(one), "float32") for one in kept]))
            return self.vectors[lamp]

    def make(self):
        """First the vectors already made, from the disk. Then those of the lines that have none, the newest first, for as long as the server runs."""
        while not self.ended:
            self.new.clear()
            try:
                if not self.ready.is_set():
                    for lamp in self.db.ask("SELECT DISTINCT lamp FROM line"):
                        self.of(lamp)
                    self.ready.set()
                rows = [json.loads(row) for row in self.db.ask("SELECT json_build_array(n, lamp, who || ': ' || text) FROM line LEFT JOIN meaning USING (n) "
                                                              "WHERE vector IS NULL ORDER BY n DESC LIMIT 64")]
                if not rows:
                    self.new.wait(60)
                    continue
                made = embed([row[2] for row in rows], 300)
                there = set(self.db.ask("WITH made(n, vector) AS (VALUES " + ", ".join(f"({row[0]}::bigint, decode('{one.tobytes().hex()}', 'hex'))" for row, one in zip(rows, made))
                                        + "), held AS (SELECT n, vector FROM line JOIN made USING (n) FOR KEY SHARE OF line) "
                                          "INSERT INTO meaning SELECT * FROM held ON CONFLICT DO NOTHING RETURNING n"))
                for lamp in {row[1] for row in rows}:
                    mine = [at for at, row in enumerate(rows) if row[1] == lamp and str(row[0]) in there]
                    if mine:
                        vectors = self.of(lamp)
                        # `of` may just have read them from the table.
                        mine = [at for at in mine if rows[at][0] not in vectors.at]
                        if mine:
                            vectors.add([rows[at][0] for at in mine], made[mine])
                # A line forgotten between the two steps above leaves no vector behind.
                self.sweep([(row[1], row[0]) for row in rows])
            except (OSError, RuntimeError, ValueError, KeyError) as error:
                if not self.ended:
                    print(f"memory: no vectors yet: {type(error).__name__}", file=sys.stderr, flush=True)
                    self.new.wait(5)

    def sweep(self, made):
        held = set(self.db.ask(f"SELECT n FROM line WHERE n IN ({', '.join(str(n) for _, n in made)})"))
        for lamp, n in made:
            if str(n) not in held:
                self.of(lamp).drop([n])

    def keep(self, lamp, asked):
        lines = asked.get("lines")
        if not isinstance(lines, list) or not 0 < len(lines) <= MOST_LINES:
            raise Refused(f"lines: 1 to {MOST_LINES} of them")
        for line in lines:
            if not (isinstance(line, dict) and all(isinstance(line.get(key), str) and line[key] for key in ("id", "who", "text"))
                    and type(line.get("at_ms")) is int and 0 <= line["at_ms"] < 1 << 53 and len(line["id"]) <= 200):
                raise Refused("a line has id, who and text, none empty, and at_ms")
        rows = ", ".join(f"({at}, {quoted(x['id'])}, {x['at_ms']}::bigint, {quoted(x['who'])}, {quoted(x['text'])})" for at, x in enumerate(lines))
        kept, forgotten = map(int, self.db.ask(
            f"""WITH sent(place, id, at_ms, who, text) AS (VALUES {rows}), gone AS (SELECT id FROM forgotten WHERE lamp = {quoted(lamp)}),
            kept AS (INSERT INTO line (lamp, id, at_ms, who, text) SELECT {quoted(lamp)}, id, at_ms, who, text FROM sent
                WHERE id NOT IN (SELECT id FROM gone) ORDER BY place ON CONFLICT DO NOTHING RETURNING 1)
            SELECT (SELECT count(*) FROM kept), (SELECT count(*) FROM sent WHERE id IN (SELECT id FROM gone))""")[0].split("|"))
        self.new.set()
        return {"kept": kept, "had": len(lines) - kept - forgotten, "forgotten": forgotten}

    def find(self, lamp, asked):
        texts, most, seen = asked.get("texts"), asked.get("most", 200), asked.get("seen", [])
        if not isinstance(texts, list) or not 0 < len(texts) <= MOST_TEXTS or not all(isinstance(text, str) and text.strip() for text in texts):
            raise Refused(f"texts: 1 to {MOST_TEXTS} of them, none empty")
        if type(most) is not int or not 0 < most <= MOST_TOLD or not isinstance(seen, list) or not all(isinstance(one, str) for one in seen):
            raise Refused(f"most: 1 to {MOST_TOLD}; seen: ids")
        counts = self.pool.submit(self.db.ask, f"SELECT count(*), count(*) FILTER (WHERE vector IS NULL) FROM line LEFT JOIN meaning USING (n) WHERE lamp = {quoted(lamp)}")
        by_meaning = self.ready.is_set()
        try:
            if not by_meaning:
                raise ValueError("the vectors are still being read")
            near = self.of(lamp).nearest(embed([ASKED_AS + text for text in texts], EMBED_WAIT_S), 2 * most)
        except (OSError, ValueError, KeyError):
            by_meaning, near = False, [[] for _ in texts]
        rows = self.pool.map(self.db.ask, (FIND.format(q=quoted(text), lamp=quoted(lamp), each=2 * most, most=most, join=RANK_JOIN, near=", ".join(map(str, some)))
                                           for text, some in zip(texts, near)))
        found = {line["n"]: line for some in rows for line in map(json.loads, some)}
        seen = set(seen)
        new = sorted((line for line in found.values() if line["id"] not in seen), key=lambda line: (line["at_ms"], line.pop("n")))
        held, waiting = map(int, counts.result()[0].split("|"))
        return {"lines": new, "not_shown": max(0, held - len(new) - len(seen)), "waiting": waiting, "meaning": by_meaning}

    def forget(self, lamp, asked):
        ids = asked.get("ids")
        if not isinstance(ids, list) or not 0 < len(ids) <= MOST_LINES or not all(isinstance(one, str) and one for one in ids):
            raise Refused(f"ids: 1 to {MOST_LINES} of them")
        rows = self.db.ask(f"""WITH sent AS (SELECT DISTINCT unnest(ARRAY[{', '.join(map(quoted, ids))}]) AS id),
            noted AS (INSERT INTO forgotten SELECT {quoted(lamp)}, id FROM sent ON CONFLICT DO NOTHING)
            DELETE FROM line WHERE lamp = {quoted(lamp)} AND id IN (SELECT id FROM sent) RETURNING n""")
        # `FIND` reads `line`, so it can't tell these any more. Their vectors go now, or as soon as they are read from the disk.
        drop = self.pool.submit(lambda: self.of(lamp).drop(list(map(int, rows))))
        if self.ready.is_set():
            drop.result()
        return {"gone": len(rows)}

    def stop(self):
        self.ended = True
        self.new.set()
        self.maker.join(10)
        self.db.stop()


def server(port, folder, keys):
    memory = Memory(folder)

    class Door(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"
        disable_nagle_algorithm = True

        def log_message(self, *_):
            """No line of a call is ever logged: they are people's words."""

        def do_POST(self):
            begun, size = time.perf_counter(), self.headers.get("content-length", "")
            if not size.isdigit() or int(size) > MOST_BYTES:
                self.close_connection = True
                return self.answer(413, {"error": f"at most {MOST_BYTES} bytes, and their number told first"}, begun)
            body = self.rfile.read(int(size))
            lamp = keys.get(hashlib.sha256(self.headers.get("authorization", "").removeprefix("Bearer ").encode()).hexdigest())
            if lamp is None:
                return self.answer(401, {"error": "no lamp has this key"}, begun)
            do = {"/v1/keep": memory.keep, "/v1/find": memory.find, "/v1/forget": memory.forget}.get(self.path)
            if do is None:
                return self.answer(404, {"error": "keep, find or forget"}, begun)
            try:
                asked = json.loads(body)
                if not isinstance(asked, dict):
                    raise Refused("one JSON object")
                self.answer(200, do(lamp, asked), begun)
            except (Refused, ValueError) as error:
                self.answer(400, {"error": str(error) if isinstance(error, Refused) else "not JSON"}, begun)
            except (RuntimeError, OSError) as error:
                print(f"memory: {self.path} failed: {type(error).__name__}", file=sys.stderr, flush=True)
                self.answer(503, {"error": "not now; ask again"}, begun)

        def answer(self, status, said, begun):
            body = json.dumps(said, ensure_ascii=False).encode()
            self.send_response(status)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(body)))
            self.send_header("server-timing", f"all;dur={(time.perf_counter() - begun) * 1000:.1f}")
            self.end_headers()
            self.wfile.write(body)

    door = ThreadingHTTPServer(("127.0.0.1", port), Door)
    door.daemon_threads = True
    return memory, door


def main():
    port, folder, keys = int(sys.argv[1]), sys.argv[2], json.load(open(sys.argv[3], encoding="utf-8"))
    os.makedirs(folder, mode=0o700, exist_ok=True)
    memory, door = server(port, folder, keys)
    import signal
    signal.signal(signal.SIGTERM, lambda *_: threading.Thread(target=door.shutdown).start())
    print(f"memory: on 127.0.0.1:{door.server_address[1]}", flush=True)
    with contextlib.suppress(KeyboardInterrupt):
        door.serve_forever()
    memory.stop()


if __name__ == "__main__":
    main()
