#!/usr/bin/env python3
"""Arm: MemOS 2.0.33 as its makers say to run it at home (README, "Self-Host", option B): its own server with Neo4j and Qdrant beside it.

    memos.py FOLDER     MEMOS the folder ../memos/fetch.sh made; BENCH_MODEL_URL the broker; EMBED_URL and EMBED_MODEL serve its
                        embedding, `bge-m3`; SANDBOX a profile that lets it reach this machine alone. MEMOS_PORT, and the four behind it

Its settings are docker/.env.example's, but for the model and the embedding; ../memos/SETTINGS.md has each with its reason.

- Two lines are one `add`, each with its speaker in front and its own time as `chat_time`, as in its makers' benchmarks
  (evaluation/scripts/locomo). The lamp and its own log are the assistant, everybody else the user.
- `async_mode` is "sync", as in the README's example: by its code an add in the background can't be waited for without Redis,
  as `/scheduler/wait` then says "idle" at once. So each add is through when it answers.
- One cube for the whole room: a question may be about anybody.
- It tells each memory's words, as its makers' benchmarks do. It says which add a memory came from, not which line, so `ids` is empty.
- An add that left no memory is counted in `empty`. A search that fails is answered as if nothing were found, so the arm looks into the log, asks
  again, and ends the run at the third time: nothing found always means it found nothing.
- When its model doesn't answer, MemOS keeps the bare words as a memory and reports no error. When the
  embedding doesn't, it keeps a memory that no search by meaning finds, and reports none either; by itself it waits 5 s for it, here 900. The arm
  counts both in its log and says them at the end: more than a few, and the number belongs in no table.
- Forget: each memory of an add that held such a line goes by its own `delete_memory`, and the other line is added again."""
import concurrent.futures, contextlib, json, os, signal, socket, subprocess, sys, time, urllib.error, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

HOME = os.environ.get("MEMOS", "")
PORT = int(os.environ.get("MEMOS_PORT", "18960"))  # its server; then Neo4j's two and Qdrant's two
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
TOLD, AT_ONCE, WORKERS = 20, 2, 10  # TOPK, batch_size and WORKERS of evaluation/scripts/run_locomo_eval.sh and its ingestion
OWN = ("lamp", "log")  # what it said, and what it tells of its own deeds
ROOM, WORD = "room", "only-on-this-machine"
TRY = "import socket\ntry: {}\nexcept OSError: print('refused')"  # silence is no pass: a Python that can't start behind the lock has tried nothing
WAYS = {"reach the outside": "socket.create_connection(('1.1.1.1', 443), 4)", "look up a name outside": "socket.getaddrinfo('example.com', 443)"}


def call(path, body, timeout=1800):
    ask = urllib.request.Request(f"http://127.0.0.1:{PORT}/product/{path}", json.dumps(body).encode(), {"content-type": "application/json"})
    with urllib.request.urlopen(ask, timeout=timeout) as answer:
        return json.loads(answer.read())


def local(at_ms):
    return datetime.fromtimestamp(at_ms / 1000, ZONE)


def answers(url):
    try:
        urllib.request.urlopen(url, timeout=5).read()
        return True
    except urllib.error.HTTPError:
        return True
    except OSError:
        return False


class MemOS:
    def __init__(self, folder):
        self.folder, self.programs, self.adds, self.again = folder, [], [], 0

    def begin(self):
        folder = self.folder
        for port in range(PORT, PORT + 5):
            with socket.socket() as door:
                if door.connect_ex(("127.0.0.1", port)) == 0:
                    raise SystemExit(f"memos: port {port} is another program's; MEMOS_PORT takes the first of five others")
        self.shut = ["sandbox-exec", "-f", os.path.abspath(os.environ["SANDBOX"])]
        for what, way in WAYS.items():
            if subprocess.run([*self.shut, sys.executable, "-c", TRY.format(way)], capture_output=True, text=True).stdout != "refused\n":
                raise SystemExit(f"memos: it isn't shown that the sandbox won't let it {what}; ../memos/shut.sb is the one")
        self.embedding_answers()
        api, bolt, web, rest, grpc = range(PORT, PORT + 5)
        home = os.path.abspath(HOME)
        env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "HOME": folder, "TZ": str(ZONE), "LANG": "en_US.UTF-8", "HF_HOME": os.path.join(home, "hf"), "HF_HUB_OFFLINE": "1"}
        conf, data = os.path.join(folder, "neo4j-conf"), os.path.join(folder, "neo4j-data")
        os.makedirs(conf)
        os.makedirs(data)
        with open(os.path.join(conf, "neo4j.conf"), "w", encoding="utf-8") as file:
            file.write(f"server.default_listen_address=127.0.0.1\nserver.bolt.listen_address=:{bolt}\nserver.http.listen_address=:{web}\n"
                       f"server.directories.data={data}\nserver.directories.logs={data}/logs\nserver.directories.run={data}/run\n"
                       f"server.directories.transaction.logs.root={data}/transactions\ndbms.usage_report.enabled=false\n")
        graph = {**env, "JAVA_HOME": os.path.join(home, "java/Contents/Home"), "NEO4J_HOME": os.path.join(home, "neo4j"), "NEO4J_CONF": conf}
        subprocess.run([*self.shut, os.path.join(home, "neo4j/bin/neo4j-admin"), "dbms", "set-initial-password", WORD], env=graph, check=True,
                       stdout=subprocess.DEVNULL)
        self.start("neo4j", [os.path.join(home, "neo4j/bin/neo4j"), "console"], graph, f"http://127.0.0.1:{web}")
        self.start("qdrant", [os.path.join(home, "qdrant/qdrant"), "--disable-telemetry"], {
            **env, "QDRANT__SERVICE__HOST": "127.0.0.1", "QDRANT__SERVICE__HTTP_PORT": str(rest), "QDRANT__SERVICE__GRPC_PORT": str(grpc),
            "QDRANT__STORAGE__STORAGE_PATH": os.path.join(folder, "qdrant-data"), "QDRANT__STORAGE__SNAPSHOTS_PATH": os.path.join(folder, "qdrant-snapshots")},
            f"http://127.0.0.1:{rest}/healthz")
        model, broker = os.environ.get("BENCH_MODEL", "stand-in"), os.environ["BENCH_MODEL_URL"].rstrip("/")
        kinds = ("MOS_CHAT", "MEMRADER", "MEMREADER_GENERAL", "PREFERENCE_EXTRACTOR", "FEEDBACK", "SUGGESTION", "MEMSCHEDULER")
        server = ["-I", "-m", "uvicorn", "memos.api.server_api:app", "--host", "127.0.0.1", "--port", str(api), "--workers", "1"]
        self.start("memos", [os.path.join(home, "venv/bin/python"), *server], {
            **env, "MEMOS_BASE_PATH": folder, "MOS_CUBE_PATH": os.path.join(folder, "cubes"),
            **{f"{kind}_MODEL": model for kind in kinds},
            **{f"{whose}_API_{what}": value for whose in ("OPENAI", "QWEN", "MEMRADER") for what, value in (("KEY", "none"), ("BASE", broker))},
            "MOS_EMBEDDER_BACKEND": "universal_api", "MOS_EMBEDDER_MODEL": os.environ["EMBED_MODEL"], "MOS_EMBEDDER_API_BASE": os.environ["EMBED_URL"],
            "MOS_EMBEDDER_API_KEY": "none", "MOS_EMBEDDER_TIMEOUT": "900", "EMBEDDING_DIMENSION": "1024", "MOS_RERANKER_BACKEND": "cosine_local",
            "NEO4J_BACKEND": "neo4j-community", "NEO4J_URI": f"bolt://127.0.0.1:{bolt}", "NEO4J_USER": "neo4j", "NEO4J_PASSWORD": WORD, "NEO4J_DB_NAME": "neo4j",
            "MOS_NEO4J_SHARED_DB": "false", "QDRANT_HOST": "127.0.0.1", "QDRANT_PORT": str(rest), "MEMSCHEDULER_USE_REDIS_QUEUE": "false", "ENABLE_CHAT_API": "false"},
            f"http://127.0.0.1:{api}/health", 600)
        return self

    def embedding_answers(self):
        ask = urllib.request.Request(os.environ["EMBED_URL"].rstrip("/") + "/embeddings", json.dumps({"model": os.environ["EMBED_MODEL"], "input": ["a word"]}).encode(),
                                     {"content-type": "application/json", "authorization": "Bearer none"})
        with urllib.request.urlopen(ask, timeout=120) as answer:
            size = len(json.loads(answer.read())["data"][0]["embedding"])
        if size != 1024:
            raise SystemExit(f"memos: {os.environ['EMBED_MODEL']} gives {size} numbers, bge-m3 gives 1024")

    def start(self, name, command, env, door, wait=180):
        with open(os.path.join(self.folder, f"{name}.log"), "w", encoding="utf-8") as log:
            program = subprocess.Popen([*self.shut, *command], env=env, cwd=self.folder, stdout=log, stderr=log, start_new_session=True)
        self.programs.append(program)
        until = time.time() + wait
        while not answers(door):
            if program.poll() is not None or time.time() > until:
                raise SystemExit(f"memos: {name} didn't start; its log is {name}.log in the arm's folder")
            time.sleep(0.5)

    def add(self, lines):
        said = [{"role": "assistant" if x["who"] in OWN else "user", "content": f"{x['who']}: {x['text']}", "chat_time": local(x["at_ms"]).isoformat()} for x in lines]
        asked = {"user_id": ROOM, "writable_cube_ids": [ROOM], "session_id": str(lines[0].get("talk", "talk")), "async_mode": "sync", "messages": said}
        for left in (2, 1, 0):  # a relay's hiccup is not the product's fault
            try:
                return lines, [row["memory_id"] for row in call("add", asked)["data"]]
            except (urllib.error.HTTPError, TimeoutError) as fault:
                if not left:
                    raise
                self.again += 1
                print(f"memos: add failed: {type(fault).__name__}", file=sys.stderr, flush=True)
                time.sleep(2 ** (4 - left))

    def load(self, lines):
        pairs = [lines[at:at + AT_ONCE] for at in range(0, len(lines), AT_ONCE)]
        with concurrent.futures.ThreadPoolExecutor(WORKERS) as side_by_side:
            self.adds += side_by_side.map(self.add, pairs)

    def ask(self, asked):
        for _ in range(3):
            before = self.broken()["searches_failed"]
            found = call("search", {"query": asked["text"], "user_id": ROOM, "readable_cube_ids": [ROOM], "top_k": TOLD, "mode": "fast",
                                    "reference_time": local(asked["at_ms"]).isoformat()})["data"]
            told = "\n".join(memory["memory"] for kind in ("text_mem", "pref_mem") for cube in found.get(kind) or [] for memory in cube["memories"])
            if told or self.broken()["searches_failed"] == before:
                return told
        raise SystemExit("memos: a search failed three times; it tells that in memos.log alone, and answers as if it had found nothing")

    def forget(self, ids):
        kept, again = [], []
        for lines, made in self.adds:
            left = [line for line in lines if line["id"] not in ids]
            if len(left) == len(lines):
                kept.append((lines, made))
                continue
            if made:
                call("delete_memory", {"writable_cube_ids": [ROOM], "memory_ids": made})
            again += [left] if left else []
        self.adds = kept + [self.add(lines) for lines in again]

    def look(self, words):
        """The memories that still hold the words, and the files of its folder that do; and the adds that left no memory."""
        places = files = 0
        if words:
            kept = call("get_all", {"user_id": ROOM, "mem_cube_ids": [ROOM], "memory_type": "text_mem"})["data"]
            places = json.dumps(kept, ensure_ascii=False).lower().count(words.lower())
            files = len(subprocess.run(["grep", "-rliaF", words, self.folder], capture_output=True, text=True).stdout.splitlines())
        return {"places": places, "files": files, "talks": len(self.adds), "empty": sum(not made for _, made in self.adds), "given_again": self.again, **self.broken()}

    def broken(self):
        """What it says in its log alone: how often its model gave no answer, or one that couldn't be read (then it keeps the bare words as a
        memory, or none), and how many memories it kept without an embedding, so that no search by meaning finds them."""
        with open(os.path.join(self.folder, "memos.log"), encoding="utf-8", errors="replace") as log:
            rows = log.read()
        return {"unread": rows.count("Exception during chat generation") + rows.count("Failed to decode JSON"),
                "no_embedding": rows.count("Error computing embedding for item"), "searches_failed": rows.count("Error in search_text")}

    def stop(self):
        for program in reversed(self.programs):
            with contextlib.suppress(ProcessLookupError):
                os.killpg(program.pid, signal.SIGTERM)
            try:
                program.wait(60)
            except subprocess.TimeoutExpired:
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(program.pid, signal.SIGKILL)


def main():
    arm = MemOS(os.path.abspath(sys.argv[1]))
    try:
        arm.begin()
        for asked in map(json.loads, sys.stdin):
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "memos", "version": "2.0.33", "settings": {"told": TOLD, "mode": "fast", "lines_an_add": AT_ONCE, "async_mode": "sync",
                          "embedding": os.environ["EMBED_MODEL"], "reranker": "cosine_local", "graph": "neo4j-community 5.26.6", "vectors": "qdrant 1.15.3"}}
            elif op == "load":
                arm.load(asked["lines"])
            elif op == "ask":
                answer = {"found": arm.ask(asked), "ids": []}
            elif op == "forget":
                arm.forget(set(asked["ids"]))
            elif op == "look":
                answer = arm.look(asked["words"])
            elif op != "settle":  # each add is through when it answers
                answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer), flush=True)
        print(f"memos: {len(arm.adds)} adds, {json.dumps(arm.broken())}", file=sys.stderr, flush=True)
    finally:
        arm.stop()


main()
