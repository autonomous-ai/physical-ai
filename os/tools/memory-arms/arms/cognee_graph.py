#!/usr/bin/env python3
"""Arm: Cognee 1.6.21 as shipped, its own embedded stores, six lines of a talk one document.

    ../cognee/fetch.sh V                         once, with the network: its packages by checksum and its embedding model
    V/venv/bin/python -I cognee_graph.py FOLDER       with BENCH_MODEL_URL (the broker's), SANDBOX and BENCH_CACHE=V/models

It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone (../cognee/shut.sb),
and won't start if the outside answers or a name there can be looked up; its reports to its
maker are off. What is set, and where its makers advise it, is in ../cognee/SETTINGS.md.
`load` only lays the lines by. `settle` gives all that came since the last question in one `remember`, which builds the graph and
then runs its `improve`; so nothing can be found before a `settle`, and bench.py always asks for one before a question. At the end
it is told of how many documents it has no facts.
Found by `recall` with `only_context`: the prompt it would give a model, with the question in it. It can't say which line
something came from, so `ids` is empty. A forget removes the documents that hold such a line and gives their other lines again."""
import asyncio, json, os, socket, sys, tempfile, uuid
from datetime import datetime
from zoneinfo import ZoneInfo

CACHE = os.environ.get("BENCH_CACHE", os.path.expanduser("~/.cache/memory-arms"))
EMBED, RECORD = "perplexity-ai/pplx-embed-v1-0.6b", "record"
SEARCH = {"chunks_top_k": 20, "entities_top_k": 20, "facts_top_k": 20, "max_edges_per_entity": 10}
WINDOW = 6  # lines to a document; a last one of a single line joins the one before
NOBODY = {"camera": " A line from 'camera' was said by nobody: it tells what was seen at that time.",
          "log": " A line from 'log' was said by nobody: it tells what the lamp did or noticed itself."}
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


def clock(line, form="%Y-%m-%d %H:%M"):
    return f"{datetime.fromtimestamp(line['at_ms'] / 1000, ZONE):{form}}"


def windows(lines):
    """The lines of one talk, six by six."""
    cut = [lines[at:at + WINDOW] for at in range(0, len(lines), WINDOW)]
    if len(cut) > 1 and len(cut[-1]) < 2:
        cut[-2:] = [cut[-2] + cut[-1]]
    return cut


def document(lines):
    who = list(dict.fromkeys(line["who"].split(" / ")[0] for line in lines))
    speak = ", ".join(name for name in who if name not in NOBODY)
    head = f"Part of a talk on {clock(lines[0])}" + (f", with {speak}." if speak else ".") + "".join(told for name, told in NOBODY.items() if name in who)
    return "\n".join([head, *(f"[{clock(line)}] {line['who']}: {line['text']}" for line in lines)])


class Cognee:
    def __init__(self, folder):
        import cognee
        from cognee.tasks.ingestion.data_item import DataItem
        self.cognee, self.item, self.folder = cognee, DataItem, folder
        self.waiting, self.kept, self.talks = [], {}, set()  # lines laid by, in windows; each document's lines; the talks given

    def load(self, lines):
        self.talks.add(lines[0]["talk"])
        self.waiting += windows(lines)

    async def settle(self):
        if not self.waiting:
            return
        given = []
        for lines in self.waiting:
            name = uuid.uuid5(uuid.NAMESPACE_OID, " ".join(line["id"] for line in lines))
            self.kept[name] = lines
            given.append(self.item(data=document(lines), data_id=name, label=lines[0]["id"], literal_text=True))
        self.waiting = []
        try:
            made = (await self.cognee.remember(given, dataset_name=RECORD, chunk_size=4096)).improve
        except Exception as fault:
            made = await self.go_on(fault)
        stages = [(stage.stage, stage.status) for stage in made.stages if stage.status != "skipped"] if made else None
        print(f"documents {len(given)}, improve {stages}", file=sys.stderr, flush=True)

    async def go_on(self, fault):
        """One document that fails stops all others of its run; the finished ones stay. So the rest is taken up again until no more get in."""
        left = len(self.kept) + 1
        while fault and (now := len(await self.missing())) < left:
            left = now
            print(f"stopped by {type(fault).__name__}, going on with {left}", file=sys.stderr, flush=True)
            try:
                await self.cognee.cognify(datasets=[RECORD], chunk_size=4096)
                fault = None
            except Exception as again:
                fault = again
        return await self.cognee.improve(RECORD)

    async def record(self):
        from cognee.modules.data.methods import get_datasets_by_name
        from cognee.modules.users.methods import get_default_user
        return (await get_datasets_by_name([RECORD], (await get_default_user()).id))[0]

    async def missing(self):
        """The documents it has no facts of, by its own mark for each. Their text may be found all the same: it goes in first."""
        from cognee.modules.data.methods import get_dataset_data
        from cognee.modules.pipelines.models.DataItemStatus import is_data_item_completed
        dataset = await self.record()
        done = {row.id for row in await get_dataset_data(dataset.id)
                if is_data_item_completed((row.pipeline_status or {}).get("cognify_pipeline", {}).get(str(dataset.id)))}
        return [name for name in self.kept if name not in done]

    async def cut(self):
        """How many documents became more than one piece."""
        from cognee.context_global_variables import set_database_global_context_variables
        from cognee.infrastructure.databases.graph import get_graph_engine
        dataset = await self.record()
        async with set_database_global_context_variables(dataset.id, dataset.owner_id):
            nodes, _ = await (await get_graph_engine()).get_graph_data()
        pieces = [str(node.get("document_id")) for _, node in nodes if node.get("type") == "DocumentChunk"]
        return sum(pieces.count(name) > 1 for name in set(pieces))

    async def ask(self, text):
        found = await self.cognee.recall(text, query_type=self.cognee.SearchType.HYBRID_COMPLETION, datasets=[RECORD], only_context=True,
                                         retriever_specific_config=SEARCH)
        return "\n".join(row.text for row in found)

    async def forget(self, ids):
        for name, lines in list(self.kept.items()):
            left = [line for line in lines if line["id"] not in ids]
            if len(left) < len(lines):
                await self.cognee.forget(data_id=name, dataset=RECORD)
                del self.kept[name]
                self.waiting += [left] if left else []
        await self.settle()

    async def look(self, words):
        files = [os.path.join(at, name) for at, _, names in os.walk(self.folder) for name in names] if words else []
        missing = await self.missing() if self.kept else []
        cut = await self.cut() if self.kept else 0
        print(f"documents {len(self.kept)}, without facts {len(missing)}, cut by its embedding's limit {cut}", file=sys.stderr, flush=True)
        empty = {line["talk"] for lines in self.kept.values() for line in lines} - {line["talk"] for name, lines in self.kept.items() if name not in missing for line in lines}
        return {"files": sum(words.lower().encode() in open(file, "rb").read().lower() for file in files), "talks": len(self.talks), "empty": len(empty)}

    async def do(self, asked):
        op = asked["op"]
        if op == "load":
            self.load(asked["lines"])
        elif op == "settle":
            await self.settle()
        elif op == "ask":
            return {"found": await self.ask(asked["text"]), "ids": []}
        elif op == "forget":
            await self.forget(set(asked["ids"]))
        elif op == "look":
            return await self.look(asked["words"])
        elif op == "about":
            return {"name": "cognee", "version": self.cognee.__version__, "settings": {"embedding": EMBED, "dim": 1024, "search": "HYBRID_COMPLETION", **SEARCH,
                    "stores": "its own embedded ones", "lines to a document": WINDOW, "given": "all since the last question at once", "model": os.environ["LLM_MODEL"]}}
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
