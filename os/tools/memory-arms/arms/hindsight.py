#!/usr/bin/env python3
"""Arm 1: Hindsight 1.4.1 as shipped. Each talk is one document; the settings are its own.

    hindsight.py FOLDER     from its image: BENCH_MODEL_URL is the broker's address as the container sees it; DOCKER_CONTEXT picks the machine
                            with HINDSIGHT=…/bin/hindsight-api and HINDSIGHT_MODELS=FOLDER (../hindsight/fetch.sh makes both): without a
                            container, from its own package with the database inside, under `sandbox-exec` with SANDBOX
    HINDSIGHT_KEPT=OUT/arm  asks a store that an earlier run has filled and takes nothing in; no program may still be on it
    HINDSIGHT_API_DATABASE_URL  a database that stands already, for the same
    HINDSIGHT_TOGETHER=20   gives so many talks at once and lets it work on them side by side, as its makers do; before a question all are in
    HINDSIGHT_CONTEXT       what the record is, in a sentence, as its makers ask for with every talk

It is asked as its makers ask it over long talk in their own benchmark (`_recall_kwargs`, vectorize-io/agent-memory-benchmark), and tells each
found fact as its own answer has it: its words, its dates, how many facts prove it, and the passage it came from, once. Hindsight says which talk a fact came
from, not which line, so `ids` is empty. A forget takes the talk's document away and gives it again without the lines.

It runs in the Docker network `memory-arms`, which must let it reach the broker and nothing else: in the machine Docker runs
on, `iptables` on DOCKER-USER lets that network's answers and the broker's address and port through and refuses the rest.
The arm looks before it takes a line, and won't start if the outside answers."""
import contextlib, glob, json, os, re, signal, socket, subprocess, sys, time, urllib.error, urllib.parse, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

PROGRAM, MODELS = os.environ.get("HINDSIGHT"), os.environ.get("HINDSIGHT_MODELS", "")
IMAGE = os.environ.get("HINDSIGHT_IMAGE", "ghcr.io/vectorize-io/hindsight:1.4.1")
PORT = int(os.environ.get("HINDSIGHT_PORT", "18888"))
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
BANK = f"http://127.0.0.1:{PORT}/v1/default/banks/lamp"
NETWORK = os.environ.get("HINDSIGHT_NETWORK", "memory-arms")
OUTSIDE = "import socket; socket.create_connection(('1.1.1.1', 443), 4)"
NAME = "import socket; socket.getaddrinfo('example.com', 443)"  # a lookup goes out too, and a program can put words into the name
CONTEXT = os.environ.get("HINDSIGHT_CONTEXT", "What was said to a desk robot (`lamp`) and what it answered. Each row: when, who said it, the words.")
ASK = {"budget": "high", "max_tokens": 32768, "include": {"entities": None, "chunks": {"max_tokens": 16384}}}
TOGETHER = int(os.environ.get("HINDSIGHT_TOGETHER", "1"))
KEPT = os.environ.get("HINDSIGHT_KEPT")
# The image's two models, run by ONNX Runtime: an Intel Mac has no PyTorch new enough. BGE takes no words in front and is read at its first token.
ONNX = {"EMBEDDINGS_PROVIDER": "onnx", "EMBEDDINGS_ONNX_MODEL_ID": "BAAI/bge-small-en-v1.5", "EMBEDDINGS_ONNX_POOLING": "cls",
        "EMBEDDINGS_ONNX_QUERY_PREFIX": "", "EMBEDDINGS_ONNX_PASSAGE_PREFIX": "", "EMBEDDINGS_ONNX_DIMENSIONS": "384",
        "EMBEDDINGS_ONNX_MODEL_PATH": f"{MODELS}/bge-small-en-v1.5/onnx/model.onnx", "EMBEDDINGS_ONNX_TOKENIZER_NAME_OR_PATH": f"{MODELS}/bge-small-en-v1.5",
        "RERANKER_PROVIDER": "onnx", "RERANKER_ONNX_MODEL_ID": "hindsight-ai/hs-rerank-1",
        "RERANKER_ONNX_MODEL_PATH": f"{MODELS}/hs-rerank-1/onnx/model.onnx", "RERANKER_ONNX_TOKENIZER_NAME_OR_PATH": f"{MODELS}/hs-rerank-1"}


def call(method, path, body=None, timeout=900):
    ask = urllib.request.Request(BANK + path, None if body is None else json.dumps(body).encode(), {"content-type": "application/json"}, method=method)
    with urllib.request.urlopen(ask, timeout=timeout) as answer:
        return json.loads(answer.read() or b"{}")


def local(at_ms):
    return datetime.fromtimestamp(at_ms / 1000, ZONE)


class Hindsight:
    def __init__(self, folder):
        self.name, self.talks, self.given_again, self.program = f"bench-hindsight-{os.getpid()}", {}, 0, None
        with socket.socket() as port:
            if port.connect_ex(("127.0.0.1", PORT)) == 0:
                raise SystemExit(f"hindsight: port {PORT} is another program's; HINDSIGHT_PORT takes another")
        settings = {"HINDSIGHT_API_LLM_PROVIDER": "openai", "HINDSIGHT_API_LLM_BASE_URL": os.environ["BENCH_MODEL_URL"],
                    "HINDSIGHT_API_LLM_MODEL": os.environ.get("BENCH_MODEL", "stand-in"), "HINDSIGHT_API_LLM_API_KEY": "none",
                    "HINDSIGHT_API_LLM_TRACE_DETAIL": "metadata",
                    "HINDSIGHT_API_BANK_STATS_CACHE_TTL_SECONDS": "0",  # `settle` reads these counts; kept for 60 s, they made a forget look that slow
                    "HF_HUB_OFFLINE": "1", "TRANSFORMERS_OFFLINE": "1"}
        self.waiting = []
        self.kept = os.path.join(folder, ".pg0")
        (self.start_here if PROGRAM else self.start_in_docker)(folder, settings)
        until = time.time() + 300
        while True:
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{PORT}/health", timeout=5).read()
                break
            except (OSError, urllib.error.HTTPError):
                if time.time() > until or self.program and self.program.poll() is not None:
                    self.stop()
                    raise
                time.sleep(1)
        if not KEPT:
            call("PUT", "", {})

    def start_here(self, folder, settings):
        shut = ["sandbox-exec", "-f", os.path.abspath(os.environ["SANDBOX"])]
        subprocess.run([*shut, "/usr/bin/true"], check=True)  # a lock that isn't there would look like one that holds
        for way in (OUTSIDE, NAME):
            # It has to say that it was refused: a Python that falls over before it tries would look the same.
            tries = "try:\n " + way.replace("; ", "\n ") + "\nexcept OSError: print('refused')"
            if subprocess.run([*shut, sys.executable, "-c", tries], stdout=subprocess.PIPE, text=True).stdout.strip() != "refused":
                raise SystemExit("hindsight: the sandbox lets it reach the outside, or the try itself failed")
        for path in (ONNX["EMBEDDINGS_ONNX_MODEL_PATH"], ONNX["RERANKER_ONNX_MODEL_PATH"]):
            if not os.path.isfile(path):
                raise SystemExit("hindsight: HINDSIGHT_MODELS lacks a model; ../hindsight/fetch.sh first")
        env = {"PATH": os.path.dirname(PROGRAM) + ":/usr/bin:/bin:/usr/sbin:/sbin", "HOME": folder, "TZ": str(ZONE), "LANG": "en_US.UTF-8", **settings,
               **{f"HINDSIGHT_API_{key}": value for key, value in ONNX.items()}, "HINDSIGHT_API_HOST": "127.0.0.1", "HINDSIGHT_API_PORT": str(PORT)}
        if "HINDSIGHT_API_DATABASE_URL" in os.environ:
            env["HINDSIGHT_API_DATABASE_URL"] = os.environ["HINDSIGHT_API_DATABASE_URL"]
        else:
            env["HINDSIGHT_API_DATABASE_URL"] = self.database(shut, env, folder)
        self.log = os.path.join(folder, "hindsight.log")
        with open(self.log, "a") as log:
            self.program = subprocess.Popen([*shut, PROGRAM], env=env, cwd=folder, stdout=log, stderr=log)

    def database(self, shut, env, folder):
        # Under the lock its own start of the database never ends: `pg0 info` can't see the one it has just started. So it's started here, under the same lock.
        base = glob.glob(os.path.join(os.path.dirname(os.path.dirname(PROGRAM)), "lib/python*/site-packages/pg0/bin/pg0"))[0]
        told = subprocess.run([*shut, base, "start", *(f"--{key}=hindsight" for key in ("name", "username", "password", "database"))],
                              env=env, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True).stdout
        found = re.search(r"Connection URI: (\S+)", told)
        if not found:
            self.stop()
            raise SystemExit("hindsight: its database doesn't start: " + told[-600:])
        return found[1]

    def start_in_docker(self, folder, settings):
        subprocess.run(["docker", "run", "-d", "--rm", "--name", self.name, "--network", NETWORK, "-p", f"127.0.0.1:{PORT}:8888",
                        *(f"--env={key}={value}" for key, value in settings.items()), IMAGE], check=True, stdout=subprocess.DEVNULL)
        if subprocess.run(["docker", "exec", self.name, "python3", "-c", OUTSIDE], stderr=subprocess.DEVNULL).returncode == 0:
            self.stop()
            raise SystemExit(f"hindsight: the network {NETWORK} lets it reach the outside; shut it first")

    def keep(self, *names):
        items = []
        for name in names:
            lines = self.talks[name]
            if not lines:
                continue
            rows = "\n".join(f"[{local(x['at_ms']):%Y-%m-%d %H:%M}] {x['who']}: {x['text']}" for x in lines)
            items.append({"content": rows, "timestamp": local(lines[0]["at_ms"]).isoformat(), "context": CONTEXT, "document_id": name})
        if items:
            talk = {"items": items, "async": TOGETHER > 1}
            for left in (2, 1, 0):  # a talk it fails on is given again, as Graphiti's is; the same document takes its own place
                try:
                    return call("POST", "/memories", talk)
                except urllib.error.HTTPError as error:
                    if not left or error.code < 500:
                        raise
                    self.given_again += 1

    def load(self, lines):
        name = "talk-" + lines[0]["id"]
        self.talks[name] = lines
        self.waiting.append(name)
        if len(self.waiting) >= TOGETHER:
            self.give()

    def give(self):
        names, self.waiting = self.waiting, []
        self.keep(*names)

    def settle(self):
        self.give()
        while True:
            stats = call("GET", "/stats")
            if not stats.get("pending_operations") and not stats.get("pending_consolidation"):
                return
            time.sleep(1)

    def ask(self, asked):
        found = call("POST", "/memories/recall", {"query": asked["text"][:1900], "query_timestamp": local(asked["at_ms"]).isoformat(), **ASK})
        passages, rows = dict(found.get("chunks") or {}), []
        for fact in found["results"]:
            row = {key: fact[key] for key in ("text", "occurred_start", "occurred_end", "mentioned_at", "proof_count") if fact.get(key)}
            if passage := passages.pop(fact.get("chunk_id"), None):
                row["passage"] = passage["text"]
            rows.append(json.dumps(row, ensure_ascii=False))
        return "\n".join(rows)

    def forget(self, ids):
        for name, lines in self.talks.items():
            left = [line for line in lines if line["id"] not in ids]
            if len(left) < len(lines):
                self.talks[name] = left
                call("DELETE", f"/documents/{name}")
                self.keep(name)
        self.settle()

    def kept_in_part(self):
        """A talk of which it could read only some of the facts is told in its log alone, and nowhere else."""
        try:
            with open(self.log, errors="replace") as log:
                return sum("Fact extraction kept" in line for line in log)
        except (AttributeError, OSError):  # in a container its log lies elsewhere
            return None  # not looked at, which isn't none

    def look(self, words):
        """Where the words still are, by its own lists of memories and of whole talks; and the talks it kept nothing of."""
        q = urllib.parse.quote(words)
        places = sum(call("GET", f"/{kind}?limit=1&q={q}")["total"] for kind in ("memories/list", "documents")) if words else 0
        talks, at = [], 0
        while page := call("GET", f"/documents?limit=500&offset={at}")["items"]:
            talks, at = talks + page, at + len(page)
        where = ["grep", "-rliaF", words, self.kept] if self.program else ["docker", "exec", self.name, "grep", "-rliaF", words, "/home/hindsight/.pg0"]
        held = subprocess.run(where, capture_output=True, text=True).stdout if words else ""
        return {"places": places, "files": len(held.splitlines()), "talks": len(talks), "empty": sum(not talk["memory_unit_count"] for talk in talks),
                "given_again": self.given_again, "failed": call("GET", "/stats").get("failed_operations"),
                "kept_in_part": self.kept_in_part()}

    def stop(self):
        if PROGRAM:
            if self.program:
                self.program.terminate()
                try:
                    self.program.wait(60)
                except subprocess.TimeoutExpired:
                    self.program.kill()
            for pid in glob.glob(os.path.join(self.kept, "instances/*/data/postmaster.pid")):  # its database outlives it if it was cut short
                with contextlib.suppress(OSError, ValueError), open(pid) as file:
                    os.kill(int(file.readline()), signal.SIGINT)
            return
        subprocess.run(["docker", "stop", "-t", "5", self.name], stdout=subprocess.DEVNULL)


def main():
    arm = None
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))  # so that what it started ends with it
    try:
        for asked in map(json.loads, sys.stdin):
            arm = arm or Hindsight(os.path.abspath(KEPT or sys.argv[1]))
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "hindsight", "version": "hindsight-api-slim 1.4.1" if PROGRAM else IMAGE,
                          "settings": "its own; trace without words" + ("; the image's two models by ONNX Runtime" if PROGRAM else "")}
            elif KEPT and op in ("load", "settle", "forget"):
                answer = {"ok": True} if op != "forget" else {"cannot": "the store is an earlier run's"}
            elif op == "load":
                arm.load(asked["lines"])
            elif op == "settle":
                arm.settle()
            elif op == "ask":
                answer = {"found": arm.ask(asked), "ids": []}
            elif op == "forget":
                arm.forget(set(asked["ids"]))
            elif op == "look":
                answer = arm.look(asked["words"])
            else:
                answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer), flush=True)
    finally:
        if arm:
            arm.stop()


main()
