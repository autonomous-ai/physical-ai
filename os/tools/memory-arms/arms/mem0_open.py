#!/usr/bin/env python3
"""Arm 3: Mem0, the open version, as shipped, with its built-in Qdrant store and the parts it advises (`nlp`, word search).

    uv venv -q --python 3.12 V && uv pip install -q --python V/bin/python 'mem0ai[nlp]==2.2.1' 'fastembed==0.10.0' \\
      'en-core-web-sm @ https://github.com/explosion/spacy-models/releases/download/en_core_web_sm-3.8.0/en_core_web_sm-3.8.0-py3-none-any.whl'
    V/bin/python mem0_open.py --prepare        once, with the network: the two embedding models, no words sent
    V/bin/python -I mem0_open.py FOLDER        with BENCH_MODEL_URL, BENCH_MODEL, BENCH_MODEL_KEY_FILE

Nothing but BENCH_MODEL_URL's host can be reached while it runs: Mem0 reports its use to its maker unless told not to, and
goes to OpenAI or OpenRouter when an address is missing or an old key lies in the environment.

- One talk is one `add`, each line as `[date time] who: words`, since the open version takes no date for a talk and would
  read "yesterday" from today's. Its `created_at` is the talk's own time, which `add` takes from the metadata.
- One memory for the whole room (`user_id` = "room"): a question may be about anybody.
- It can say which talk a memory came from (we put that beside it), not which line, so `ids` stays empty.
- Forget: every memory of a talk that held such a line goes, by its own `delete`, and the talk's other lines are added
  again. Its `delete` keeps the words in the history file, and the last ten messages stay for the next `add`: both are
  wiped here, or the words would come back. Its store's file on the disk still holds them until it is written over."""
import json, os, socket, sys, time
from datetime import datetime, timezone
from urllib.parse import urlsplit
from zoneinfo import ZoneInfo

CACHE = os.environ.get("BENCH_CACHE", os.path.expanduser("~/.cache/memory-arms"))
DENSE, SIZE, TOLD = "BAAI/bge-small-en-v1.5", 384, 20
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
ROOM = {"user_id": "room"}


def shut(url):
    """Only this host, and only from here on. Mem0, its libraries and theirs all go through these two."""
    host = urlsplit(url).hostname
    look, connect, known = socket.getaddrinfo, socket.socket.connect, set()

    def getaddrinfo(name, *args, **more):
        if (name.decode() if isinstance(name, bytes) else name) != host:
            raise OSError("this arm may reach the bench's model only")
        found = look(name, *args, **more)
        known.update(row[4][0] for row in found)
        return found

    def guarded(self, address):
        if self.family != socket.AF_UNIX and address[0] not in known | {host}:
            raise OSError("this arm may reach the bench's model only")
        return connect(self, address)
    socket.getaddrinfo, socket.socket.connect = getaddrinfo, guarded


def told(memory):
    said = datetime.fromisoformat(memory["created_at"]).astimezone(ZONE)
    return f"[{said:%Y-%m-%d}] {memory['memory']}"


def said(line):
    at = datetime.fromtimestamp(line["at_ms"] / 1000, ZONE)
    return {"role": "assistant" if line["who"] == "lamp" else "user", "content": f"[{at:%Y-%m-%d %H:%M}] {line['who']}: {line['text']}"}


class Mem0:
    def __init__(self, folder):
        for name in [n for n in os.environ if n.startswith(("OPENAI_", "OPENROUTER_", "MEM0_"))]:
            del os.environ[name]
        os.environ.update(MEM0_TELEMETRY="False", MEM0_DIR=os.path.join(folder, "mem0"), HF_HUB_OFFLINE="1", FASTEMBED_CACHE_PATH=CACHE)
        url = os.environ["BENCH_MODEL_URL"].removesuffix("/").removesuffix("/chat/completions")
        key = open(os.environ["BENCH_MODEL_KEY_FILE"]).read().strip() if os.environ.get("BENCH_MODEL_KEY_FILE") else "none"
        shut(url)
        from mem0 import Memory
        self.memory = Memory.from_config({
            "llm": {"provider": "openai", "config": {"model": os.environ["BENCH_MODEL"], "openai_base_url": url, "api_key": key}},
            "embedder": {"provider": "fastembed", "config": {"model": DENSE, "embedding_dims": SIZE}},
            "vector_store": {"provider": "qdrant", "config": {"path": os.path.join(folder, "qdrant"), "on_disk": True, "embedding_model_dims": SIZE}},
            "history_db_path": os.path.join(folder, "history.db")})
        if self.memory.vector_store._get_bm25_encoder() is False:
            raise RuntimeError("its word search has no model: run --prepare first")
        self.usage, self.usage_file = {"calls": 0, "in": 0, "out": 0}, os.path.join(folder, "usage.json")
        create = self.memory.llm.client.chat.completions.create

        def counted(*args, **more):
            answer = create(*args, **more)
            self.usage["calls"] += 1
            self.usage["in"] += answer.usage.prompt_tokens if answer.usage else 0
            self.usage["out"] += answer.usage.completion_tokens if answer.usage else 0
            with open(self.usage_file, "w") as file:
                json.dump(self.usage, file)
            return answer
        self.memory.llm.client.chat.completions.create = counted
        self.talks = {}  # each add, its lines and the memories made from it

    def load(self, lines):
        at = datetime.fromtimestamp(lines[0]["at_ms"] / 1000, timezone.utc).isoformat()
        for wait in (2, 8, 30, None):  # a relay's hiccup is not the product's fault
            try:
                made = self.memory.add([said(line) for line in lines], **ROOM, metadata={"created_at": at})["results"]
                break
            except Exception as fault:
                print(f"add failed: {type(fault).__name__}", file=sys.stderr, flush=True)
                if wait is None:
                    raise
                time.sleep(wait)
        self.talks[len(self.talks)] = (lines, [row["id"] for row in made])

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


def main():
    if sys.argv[1] == "--prepare":
        os.environ["FASTEMBED_CACHE_PATH"] = CACHE
        from fastembed import SparseTextEmbedding, TextEmbedding
        TextEmbedding(DENSE), SparseTextEmbedding("Qdrant/bm25")
        return print("both models are here")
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
        elif op == "about":
            answer = {"name": "mem0", "version": "2.2.1", "settings": {"told": TOLD, "threshold": 0.1, "embeddings": DENSE, "words": "Qdrant/bm25",
                      "store": "qdrant, its own file", "model": os.environ["BENCH_MODEL"], "ids": "a talk at best, not a line: left empty"}}
        elif op != "settle":
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer), file=out, flush=True)


main()
