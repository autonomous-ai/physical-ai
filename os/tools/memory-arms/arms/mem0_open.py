#!/usr/bin/env python3
"""Arm 3: Mem0, the open version, as shipped, with its built-in Qdrant store and the parts it advises (`nlp`, word search).

    uv venv -q --python 3.12 V && uv pip install -q --python V/bin/python 'mem0ai[nlp]==2.2.1' 'fastembed==0.10.0' \\
      'en-core-web-sm @ https://github.com/explosion/spacy-models/releases/download/en_core_web_sm-3.8.0/en_core_web_sm-3.8.0-py3-none-any.whl'
    V/bin/python mem0_open.py --prepare        once, with the network: the two embedding models, no words sent
    V/bin/python -I mem0_open.py FOLDER        with BENCH_MODEL_URL (the broker's) and SANDBOX, as arms/everos.py

It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if the
outside answers: Mem0 reports its use to its maker unless told not to, and goes to OpenAI or OpenRouter when an address is
missing or an old key lies in the environment.

- Two lines are one `add`, as in the makers' own benchmarks of a long record (`CHUNK_SIZE = 2`): with more, an answer longer than its 2,000
  tokens is cut off, can't be read, and by its code that is "nothing to remember". A talk still ends where it ends. Each line goes in as `[date time] who: words`, since the open version takes no date for a talk and would
  read "yesterday" from the day of the run; its own `custom_instructions` say so (DATES). Its `created_at` is the time of the first of the two, which `add` takes from the metadata.
- One memory for the whole room (`user_id` = "room"): a question may be about anybody.
- It can say which talk a memory came from (we put that beside it), not which line, so `ids` stays empty.
- Forget: every memory of a talk that held such a line goes, by its own `delete`, and the talk's other lines are added
  again. Its `delete` keeps the words in the history file, and the last ten messages stay for the next `add`: both are
  wiped here, or the words would come back. Its store's file on the disk still holds them until it is written over."""
import functools, json, os, socket, sys, time
from datetime import datetime, timezone
from zoneinfo import ZoneInfo

CACHE = os.environ.get("BENCH_CACHE", os.path.expanduser("~/.cache/memory-arms"))
DENSE, SIZE = "thenlper/gte-large", 1024  # its own default with FastEmbed, in its code and its guide
AT_ONCE, TOLD = 2, 200  # both as its makers measure it over long records: github.com/mem0ai/memory-benchmarks; `search` alone would give 20
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
ROOM = {"user_id": "room"}
DATES = ("Each message begins with the date and time it was said, in square brackets. That is its Observation Date: work out "
         "'yesterday', 'next week' and the like from it, and from no other date. Leave the brackets out of the memory.")
# The same words every arm gets for lines that nobody said, and only where there are some.
UNSAID = {"camera": " A line from 'camera' was said by nobody: it tells what was seen at that time.",
          "log": " A line from 'log' was said by nobody: it tells what the lamp did or noticed itself."}


def told(memory):
    said = datetime.fromisoformat(memory["created_at"]).astimezone(ZONE)
    return f"[{said:%Y-%m-%d %H:%M}] {memory['memory']}"


def said(line):
    at = datetime.fromtimestamp(line["at_ms"] / 1000, ZONE)
    return {"role": "assistant" if line["who"] in ("lamp", "log") else "user", "content": f"[{at:%Y-%m-%d %H:%M}] {line['who']}: {line['text']}"}


class Mem0:
    def __init__(self, folder):
        for name in [n for n in os.environ if n.startswith(("OPENAI_", "OPENROUTER_", "MEM0_"))]:
            del os.environ[name]
        os.environ.update(MEM0_TELEMETRY="False", MEM0_DIR=os.path.join(folder, "mem0"), HF_HUB_OFFLINE="1", FASTEMBED_CACHE_PATH=CACHE)
        url = os.environ["BENCH_MODEL_URL"].removesuffix("/").removesuffix("/chat/completions")
        from mem0 import Memory
        from mem0.embeddings import fastembed as own
        # So many cores for the embedding and no more, as people sit at this machine: the numbers it gives are the same.
        own.TextEmbedding = functools.partial(own.TextEmbedding, threads=int(os.environ.get("MEM0_CORES", "2")))
        self.memory = Memory.from_config({
            "llm": {"provider": "openai", "config": {"model": os.environ.get("BENCH_MODEL", "stand-in"), "openai_base_url": url, "api_key": "none"}},
            "embedder": {"provider": "fastembed", "config": {"model": DENSE, "embedding_dims": SIZE}},
            "vector_store": {"provider": "qdrant", "config": {"path": os.path.join(folder, "qdrant"), "on_disk": True, "embedding_model_dims": SIZE}},
            "history_db_path": os.path.join(folder, "history.db"), "custom_instructions": DATES})
        if self.memory.vector_store._get_bm25_encoder() is False:
            raise RuntimeError("its word search has no model: run --prepare first")
        self.folder = folder
        self.talks = {}  # each add, its lines and the memories made from it

    def load(self, lines):
        made = []
        for at in range(0, len(lines), AT_ONCE):
            made += self.add(lines[at:at + AT_ONCE])
        self.talks[len(self.talks)] = (lines, made)

    def add(self, lines):
        at = datetime.fromtimestamp(lines[0]["at_ms"] / 1000, timezone.utc).isoformat()
        page = DATES + "".join(words for who, words in UNSAID.items() if any(line["who"] == who for line in lines))
        for wait in (2, 8, 30, None):  # a relay's hiccup is not the product's fault
            try:
                made = self.memory.add([said(line) for line in lines], **ROOM, metadata={"created_at": at}, prompt=page)["results"]
                return [row["id"] for row in made]
            except Exception as fault:
                print(f"add failed: {type(fault).__name__}", file=sys.stderr, flush=True)
                if wait is None:
                    raise
                time.sleep(wait)

    def ask(self, text):
        return "\n".join(map(told, sorted(self.memory.search(text, filters=ROOM, top_k=TOLD)["results"], key=lambda row: row["created_at"])))

    def forget(self, ids):
        gone, again, wiped = set(ids), [], []
        for at, (lines, made) in list(self.talks.items()):
            if any(line["id"] in gone for line in lines):
                for memory in made:
                    self.memory.delete(memory)
                wiped += made
                self.talks[at] = ([], [])
                again.append([line for line in lines if line["id"] not in gone])
        with self.memory.db.connection as kept:  # one step, after its own are done
            kept.executemany("DELETE FROM history WHERE memory_id = ?", [(memory,) for memory in wiped])
            kept.execute("DELETE FROM messages")
        self.memory.db.connection.execute("VACUUM")
        for lines in filter(None, again):
            self.load(lines)


    def look(self, words):
        """The memories that still hold the words, and the files of its folder that do; and the talks with no memory."""
        wanted, files = words.lower(), 0
        for folder, _, names in os.walk(self.folder):
            for name in names:
                with open(os.path.join(folder, name), "rb") as file:
                    files += bool(words) and wanted.encode() in file.read().lower()
        kept = [row["memory"] for row in self.memory.get_all(filters=ROOM, top_k=100_000)["results"]]
        return {"places": sum(bool(words) and wanted in memory.lower() for memory in kept), "files": files,
                "talks": sum(bool(lines) for lines, _ in self.talks.values()),
                "empty": sum(bool(lines) and not made for lines, made in self.talks.values()),
                "told_the_day_of_the_run": sum(f"{datetime.now():%Y-%m-%d}" in memory for memory in kept)}


def main():
    if sys.argv[1] == "--prepare":
        os.environ["FASTEMBED_CACHE_PATH"] = CACHE
        from fastembed import SparseTextEmbedding, TextEmbedding
        TextEmbedding(DENSE), SparseTextEmbedding("Qdrant/bm25")
        return print("both models are here")
    if "MEM0_SHUT" not in os.environ:
        os.environ["MEM0_SHUT"] = "yes"
        os.execvp("sandbox-exec", ["sandbox-exec", "-f", os.environ["SANDBOX"], sys.executable, "-I", *sys.argv])
    for outside in (lambda: socket.create_connection(("1.1.1.1", 443), 4).close(), lambda: socket.getaddrinfo("example.com", 443)):
        try:
            outside()
        except OSError:
            continue
        raise SystemExit("mem0: the sandbox lets it reach the outside, or look up a name there")
    out, sys.stdout = sys.stdout, sys.stderr  # a library's own print must not land in the answers
    arm = Mem0(sys.argv[1])
    for asked in map(json.loads, sys.stdin):
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            arm.load(asked["lines"])
        elif op == "ask":
            answer = {"found": arm.ask(asked["text"]), "ids": []}
        elif op == "forget":
            arm.forget(asked["ids"])
        elif op == "look":
            answer = arm.look(asked["words"])
        elif op == "about":
            answer = {"name": "mem0", "version": "2.2.1", "settings": {"told": TOLD, "lines_an_add": AT_ONCE, "threshold": 0.1, "embeddings": DENSE, "words": "Qdrant/bm25",
                      "store": "qdrant, its own file", "model": os.environ.get("BENCH_MODEL", "stand-in"), "ids": "a talk at best, not a line: left empty"}}
        elif op != "settle":
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer), file=out, flush=True)


main()
