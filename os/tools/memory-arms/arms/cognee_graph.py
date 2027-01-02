#!/usr/bin/env python3
"""Arm: Cognee 1.6.21 as shipped, its own embedded stores, one piece of the record (a talk) one document.

    ../cognee/fetch.sh V                         once, with the network: its packages by checksum and its embedding model
    V/venv/bin/python -I cognee_graph.py FOLDER       with BENCH_MODEL_URL (the broker's), SANDBOX and BENCH_CACHE=V/models

It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone (../cognee/shut.sb),
and won't start if the outside answers or a name there can be looked up; its reports to its
maker are off. What is set, and where its makers advise it, is in ../cognee/SETTINGS.md.
Each talk is stored by `remember`, which waits until the graph is built; `settle` runs its `improve` over what came since.
A talk it fails on counts as one that left no memory; Cognee takes it up again by itself with the next one.
Found by `recall` with `only_context`: the prompt it would give a model, with the question in it. It can't say which line
something came from, so `ids` is empty. A forget removes the talk's document and adds the talk again without the lines."""
import asyncio, json, os, socket, sys, tempfile
from datetime import datetime
from zoneinfo import ZoneInfo

CACHE = os.environ.get("BENCH_CACHE", os.path.expanduser("~/.cache/memory-arms"))
EMBED, RECORD = "perplexity-ai/pplx-embed-v1-0.6b", "record"
SEARCH = {"chunks_top_k": 20, "entities_top_k": 20}
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))


def settings(folder):
    """All it is told. Nothing else of the environment reaches it: an old key or address there would be used."""
    kept = {name: os.environ[name] for name in ("PATH", "HOME", "TMPDIR", "LANG", "BENCH_ZONE", "BENCH_CACHE", "SANDBOX") if name in os.environ}
    return kept | {
        "ARM_IS_SHUT": "1", "TELEMETRY_DISABLED": "true", "LITELLM_LOCAL_MODEL_COST_MAP": "True", "HF_HUB_OFFLINE": "1",
        "SYSTEM_ROOT_DIRECTORY": os.path.join(folder, "system"), "DATA_ROOT_DIRECTORY": os.path.join(folder, "data"),
        "COGNEE_LOGS_DIR": os.path.join(folder, "logs"), "LOG_LEVEL": "WARNING", "HF_HOME": CACHE, "TIKTOKEN_CACHE_DIR": os.path.join(CACHE, "tiktoken"),
        "LLM_PROVIDER": "custom", "LLM_MODEL": "hosted_vllm/" + os.environ.get("BENCH_MODEL", "stand-in"),
        "LLM_ENDPOINT": os.environ.get("BENCH_MODEL_URL", "http://127.0.0.1").removesuffix("/").removesuffix("/chat/completions"), "LLM_API_KEY": "none",
        "EMBEDDING_PROVIDER": "fastembed", "EMBEDDING_MODEL": EMBED, "EMBEDDING_DIMENSIONS": "1024", "EMBEDDING_MAX_COMPLETION_TOKENS": "512"}


def said(line):
    return f"[{datetime.fromtimestamp(line['at_ms'] / 1000, ZONE):%Y-%m-%d %H:%M}] {line['who']}: {line['text']}"


class Cognee:
    def __init__(self, folder):
        import cognee
        from cognee.tasks.ingestion.data_item import DataItem
        self.cognee, self.item, self.folder = cognee, DataItem, folder
        self.talks, self.failed, self.new = {}, [], False  # each talk: its lines and the documents they became

    async def keep(self, name, lines):
        document = self.item(data="\n".join(map(said, lines)), label=name, literal_text=True)
        self.talks[name], self.new = (lines, []), True
        try:
            kept = await self.cognee.remember(document, dataset_name=RECORD, self_improvement=False)
            self.talks[name] = (lines, [item["id"] for item in kept.items])
        except Exception as fault:  # its own tries are used up: told, and the record goes on
            self.failed.append(name)
            print(f"{name} failed: {type(fault).__name__}", file=sys.stderr, flush=True)

    async def settle(self):
        if self.new:
            made = await self.cognee.improve(RECORD)
            self.new = False
            print("improve:", [(stage.stage, stage.status) for stage in made.stages if stage.status != "skipped"], file=sys.stderr, flush=True)

    async def ask(self, text):
        found = await self.cognee.recall(text, query_type=self.cognee.SearchType.HYBRID_COMPLETION, datasets=[RECORD], only_context=True,
                                         retriever_specific_config=SEARCH)
        return "\n".join(row.text for row in found)

    async def forget(self, ids):
        for name, (lines, documents) in list(self.talks.items()):
            left = [line for line in lines if line["id"] not in ids]
            if len(left) < len(lines):
                for document in documents:
                    await self.cognee.forget(data_id=document, dataset=RECORD)
                self.talks[name] = ([], [])
                if left:
                    await self.keep(name, left)

    def look(self, words):
        files = [os.path.join(at, name) for at, _, names in os.walk(self.folder) for name in names]
        holds = sum(words.lower().encode() in open(file, "rb").read().lower() for file in files) if words else 0
        return {"files": holds, "talks": sum(bool(lines) for lines, _ in self.talks.values()), "empty": len(self.failed)}

    async def do(self, asked):
        op = asked["op"]
        if op == "load":
            await self.keep("talk-" + asked["lines"][0]["id"], asked["lines"])
        elif op == "settle":
            await self.settle()
        elif op == "ask":
            return {"found": await self.ask(asked["text"]), "ids": []}
        elif op == "forget":
            await self.forget(set(asked["ids"]))
        elif op == "look":
            return self.look(asked["words"])
        elif op == "about":
            return {"name": "cognee", "version": self.cognee.__version__, "settings": {"embedding": EMBED, "dim": 1024, "search": "HYBRID_COMPLETION", **SEARCH,
                    "stores": "its own embedded ones", "improve": "once, before a question", "model": os.environ["LLM_MODEL"]}}
        else:
            return {"cannot": f"no op {op}"}
        return {"ok": True}


async def main(folder, out):
    arm = Cognee(folder)
    while row := await asyncio.to_thread(sys.stdin.readline):
        print(json.dumps(await arm.do(json.loads(row))), file=out, flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "--prepare":
        with tempfile.TemporaryDirectory() as folder:
            told = settings(folder)
            os.environ.clear()
            os.environ.update({name: value for name, value in told.items() if name != "HF_HUB_OFFLINE"})
            from cognee.infrastructure.databases.vector.embeddings import get_embedding_engine
            import tiktoken
            tiktoken.get_encoding("cl100k_base")  # counts the text for a model whose own counting it doesn't know
            asyncio.run(get_embedding_engine().embed_text(["a lamp on a desk"]))
        sys.exit(print("its embedding model is here"))
    if os.environ.get("ARM_IS_SHUT") != "1":
        os.execvpe("sandbox-exec", ["sandbox-exec", "-f", os.environ["SANDBOX"], sys.executable, "-I", *sys.argv], settings(os.path.abspath(sys.argv[1])))
    for outside in (lambda: socket.create_connection(("1.1.1.1", 443), 4).close(), lambda: socket.getaddrinfo("example.com", 443)):
        try:
            outside()
        except OSError:
            continue
        raise SystemExit("cognee: the sandbox lets it reach the outside, or look up a name there")
    answers, sys.stdout = sys.stdout, sys.stderr  # a library's own print must not land in the answers
    asyncio.run(main(os.path.abspath(sys.argv[1]), answers))
