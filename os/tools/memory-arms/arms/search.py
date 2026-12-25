#!/usr/bin/env python3
"""Arm 0: whole words and three-letter pieces in PostgreSQL, no model. The floor every product must beat.

    search.py FOLDER        (needs PostgreSQL 16's programs: PG_BIN, else the PATH)

Each line is searched by its words (`english`: stems, small words dropped) and by its three-letter pieces (`pg_trgm`), 40 of
each; the two orders are joined by reciprocal rank with the usual 60, and the best 20 lines are told oldest first.
SEARCH_TOLD=N tells N lines, to give the answer model as much to read as a product does: more text or better memory?

SEARCH_ASKER=1 searches for the question with the asker's name before it, as the lines have theirs: "mine" doesn't say whose.
SEARCH_ONCE=1 tells lines of the same speaker and the same words once, as the newest, with how often and since when.

EMBED_URL and EMBED_MODEL, an embedding server on this machine, add a third order by the same rule: by meaning. Each line is
one vector, compared with the question's one by one (the order pgvector gives without an index; the vectors are kept in
memory here, so a forget drops them). It needs numpy, and no model that writes."""
import json, os, subprocess, sys, tempfile, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

TOLD, RANK_JOIN = int(os.environ.get("SEARCH_TOLD", "20")), 60
EACH = 2 * TOLD
ASKER, ONCE = os.environ.get("SEARCH_ASKER") == "1", os.environ.get("SEARCH_ONCE") == "1"
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
END = "~~end~~"
EMBED = os.environ.get("EMBED_URL", "")
# How Qwen3-Embedding wants a question put; a line goes in as it is. EMBED_ASKED_AS is another model's way, or none.
ASKED_AS = os.environ["EMBED_ASKED_AS"] if "EMBED_ASKED_AS" in os.environ else ("Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:")


class Meaning:
    """A vector for each line, and the lines nearest to a question."""

    def __init__(self):
        import numpy
        self.np, self.lines, self.known, self.table = numpy, {}, {}, None

    def vectors(self, texts):
        ask = urllib.request.Request(EMBED + "/embeddings", json.dumps({"model": os.environ["EMBED_MODEL"], "input": texts}).encode(),
                                     {"content-type": "application/json"})
        with urllib.request.urlopen(ask, timeout=300) as answer:
            rows = self.np.array([row["embedding"] for row in json.loads(answer.read())["data"]], dtype="float32")
        return rows / self.np.linalg.norm(rows, axis=1, keepdims=True)

    def load(self, lines):
        self.table = None
        new = list({told(line).split("] ", 1)[1] for line in lines} - self.known.keys())
        if new:
            self.known.update(zip(new, self.vectors(new)))
        self.lines.update({line["id"]: told(line).split("] ", 1)[1] for line in lines})

    def forget(self, ids):
        self.table = None
        for name in ids:
            self.lines.pop(name, None)
        self.known = {words: self.known[words] for words in set(self.lines.values())}

    def nearest(self, words, most):
        """The ids of the nearest lines, nearest first; of two that say the same, the newer first."""
        if not self.lines:
            return []
        ids, asked = list(self.lines), self.vectors([ASKED_AS + words])[0]
        if self.table is None:
            place = {said: at for at, said in enumerate(self.known)}
            self.table = self.np.stack(list(self.known.values())), [place[self.lines[name]] for name in ids]
        near = self.table[0] @ asked
        if ONCE:
            newest = {at: name for name, at in zip(ids, self.table[1])}
            return [newest[at] for at in sorted(newest, key=lambda at: (-near[at], -at))[:most]]
        near = near[self.table[1]]
        return [ids[at] for at in sorted(range(len(ids)), key=lambda at: (-near[at], -at))[:most]]


class Postgres:
    """A server of its own in FOLDER, reached by a socket no other user can open, never by the network."""

    def __init__(self, folder):
        self.bin = os.environ.get("PG_BIN", "")
        self.data, self.door = os.path.join(folder, "pg"), tempfile.mkdtemp(prefix="arm0-")
        self.run("initdb", "-D", self.data, "-U", "bench", "-A", "trust", "-E", "UTF8", "--locale=C")
        self.run("pg_ctl", "-D", self.data, "-w", "-l", os.path.join(folder, "pg.log"), "-o", f"-c listen_addresses='' -k {self.door}", "start")
        self.psql = subprocess.Popen([os.path.join(self.bin, "psql"), "-h", self.door, "-U", "bench", "-d", "postgres", "-AtqX", "-v", "ON_ERROR_STOP=1"],
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def run(self, program, *args):
        subprocess.run([os.path.join(self.bin, program), *args], check=True, stdout=subprocess.DEVNULL)

    def ask(self, sql):
        self.psql.stdin.write(f"{sql};\n\\echo {END}\n")
        self.psql.stdin.flush()
        rows = []
        while (row := self.psql.stdout.readline()) != END + "\n":
            if not row:
                raise RuntimeError("psql ended")
            rows.append(row.rstrip("\n"))
        return rows

    def files(self, words):
        """How many of its files still hold the words, as bytes."""
        wanted, held = words.lower().encode(), 0
        for at, _, names in os.walk(self.data) if words else ():
            for name in names:
                with open(os.path.join(at, name), "rb") as file:
                    held += wanted in file.read().lower()
        return held

    def stop(self):
        self.psql.stdin.close()
        self.psql.wait()
        self.run("pg_ctl", "-D", self.data, "-m", "fast", "stop")
        os.rmdir(self.door)


def text(value):
    return "'" + value.replace("\0", "").replace("'", "''") + "'"


def told(row):
    said = datetime.fromtimestamp(row["at_ms"] / 1000, ZONE)
    often = f" (said {row['times']} times since {datetime.fromtimestamp(row['since'] / 1000, ZONE):%Y-%m-%d})" if row.get("times", 1) > 1 else ""
    return f"[{said:%Y-%m-%d %H:%M}] {row['who']}: {row['text']}{often}"


SEARCH = """
WITH asked AS (SELECT {q} AS words, replace(plainto_tsquery('english', {q})::text, '&', '|')::tsquery AS query),
word AS (SELECT n, row_number() OVER (ORDER BY ts_rank_cd(line.words, query) DESC, n DESC) AS place
         FROM {lines} line, asked WHERE line.words @@ query ORDER BY place LIMIT {each}),
piece AS (SELECT n, row_number() OVER (ORDER BY word_similarity(asked.words, line.text) DESC, n DESC) AS place
          FROM {lines} line, asked WHERE asked.words <% line.text ORDER BY place LIMIT {each}),
best AS (SELECT n, sum(1.0 / ({join} + place)) AS score FROM (SELECT * FROM word UNION ALL SELECT * FROM piece UNION ALL {meaning}) all_of GROUP BY n
         ORDER BY score DESC, n DESC LIMIT {told})
SELECT json_build_object('id', id, 'at_ms', at_ms, 'who', who, 'text', text, 'times', times, 'since', since) FROM {lines} line JOIN best USING (n) ORDER BY n"""

EVERY = "(SELECT *, 1 AS times, at_ms AS since FROM line)"
EACH_ONCE = """(SELECT * FROM (SELECT *, count(*) OVER same AS times, min(at_ms) OVER same AS since, max(n) OVER same AS newest FROM line
               WINDOW same AS (PARTITION BY who, text)) every WHERE n = newest)"""


def main(folder):
    db, meaning = Postgres(folder), Meaning() if EMBED else None
    try:
        db.ask("""CREATE EXTENSION pg_trgm;
            SET pg_trgm.word_similarity_threshold = 0.3;
            CREATE TABLE line (n bigserial PRIMARY KEY, id text UNIQUE NOT NULL, at_ms bigint NOT NULL, who text NOT NULL, room jsonb NOT NULL,
                heard real, text text NOT NULL, talk text NOT NULL, words tsvector GENERATED ALWAYS AS (to_tsvector('english', text)) STORED);
            CREATE INDEX ON line USING gin (words);
            CREATE INDEX ON line USING gin (text gin_trgm_ops)""")
        for asked in map(json.loads, sys.stdin):
            op, answer = asked["op"], {"ok": True}
            if op == "load":
                db.ask("INSERT INTO line (id, at_ms, who, room, heard, text, talk) VALUES " + ", ".join(
                    f"({text(x['id'])}, {int(x['at_ms'])}, {text(x['who'])}, {text(json.dumps(x['room']))}, "
                    f"{'NULL' if x['heard'] is None else float(x['heard'])}, {text(x['text'])}, {text(x['talk'])})" for x in asked["lines"]))
                if meaning:
                    meaning.load(asked["lines"])
            elif op == "ask":
                words = f"{asked['who']}: {asked['text']}" if ASKER else asked["text"]
                near = meaning.nearest(words, EACH) if meaning else []
                third = (f"SELECT line.n, near.place FROM unnest(ARRAY[{', '.join(map(text, near))}]::text[]) WITH ORDINALITY near(id, place) "
                         "JOIN line ON line.id = near.id")
                rows = [json.loads(row) for row in db.ask(SEARCH.format(q=text(words), lines=EACH_ONCE if ONCE else EVERY, each=EACH, told=TOLD, join=RANK_JOIN, meaning=third))]
                answer = {"found": "\n".join(map(told, rows)), "ids": [row["id"] for row in rows]}
            elif op == "forget":
                db.ask(f"DELETE FROM line WHERE id IN ({', '.join(map(text, asked['ids'])) or 'NULL'})")
                if meaning:
                    meaning.forget(asked["ids"])
            elif op == "look":
                places, talks = db.ask(f"SELECT count(*) FILTER (WHERE strpos(lower(text), lower({text(asked['words'])})) > 0), count(DISTINCT talk) FROM line")[0].split("|")
                db.ask("CHECKPOINT")
                answer = {"places": int(places), "files": db.files(asked["words"]), "talks": int(talks), "empty": 0}
            elif op == "about":
                answer = {"name": "search", "version": db.ask("SHOW server_version")[0],
                          "settings": {"each": EACH, "told": TOLD, "rank_join": RANK_JOIN, "words": "english", "pieces": 0.3, "asker": ASKER, "once": ONCE,
                                       "meaning": os.environ["EMBED_MODEL"] if meaning else None}}
            elif op != "settle":
                answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer), flush=True)
    finally:
        db.stop()


main(sys.argv[1])
