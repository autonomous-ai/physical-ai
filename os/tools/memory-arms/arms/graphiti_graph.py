#!/usr/bin/env python3
"""Arm 4: Graphiti 1.0.1 as shipped, with Neo4j 5.26, the database of its makers' own quick start. One talk is one episode.

    uv venv -q --python 3.12 V && uv pip install -q --python V/bin/python graphiti-core==1.0.1
    V/bin/python graphiti_graph.py FOLDER     BENCH_MODEL_URL the broker; EMBED_URL and EMBED_MODEL an embedding server,
                                              GRAPH_BOLT its own empty Neo4j, e.g. bolt://127.0.0.1:17687, on this machine alone

It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if
the outside answers; its reports to its maker are off. It is asked as its makers ask
it over a long talk (zep-papers, `zep_locomo_search.py`): 20 facts, put in order by a cross-encoder and each told with the days it
was true, and 20 things with what is known of them, by words and by meaning. It says which talk a fact came from, not which line, so `ids` is empty. A forget
removes the talk's episode and adds the talk again without the lines.

**Not with Relate, the database that runs inside it:** there Graphiti's search by words wants the question's first word to stand
in a fact and lets the others count for nothing, as relate-db 1.0.1 reads `group_id:"g" AND (a b c)` so. "Where does the sister
fly to?" finds nothing by words. Nor with the FalkorDB that runs inside it, which isn't made for a Mac with an Intel chip.

The embedding is the one its makers name for running at home, `nomic-embed-text` with 768 numbers. Talks go in one after the
other, as its makers ask for. GRAPH_AT is a folder for the graph that stays: a run that was stopped goes on behind the last talk
that is in `talks.jsonl` there. A talk that can't be taken in, after its own tries and once more, is left out, counted in
`look` as `broken`, and its reason is written there without a word of it."""
import asyncio, contextlib, json, os, socket, sys, time
from datetime import datetime, timezone
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
DIM = int(os.environ.get("EMBED_DIM", "768"))
GROUP, SOURCE = "lamp", "What was said to a desk robot (lamp) and what it answered"
# Its `source_description` is shown to the model for JSON alone and never for a talk, so this goes as its `custom_extraction_instructions`.
NOBODY = {"camera": "A line from 'camera' was said by nobody: it tells what was seen at that time.",
          "log": "A line from 'log' was said by nobody: it tells what the lamp did or noticed itself."}


def nobody(lines):
    return " ".join(said for who, said in NOBODY.items() if any(line["who"] == who for line in lines)) or None


def shut():
    if os.environ.get("ARM_IS_SHUT") != "1":
        os.environ |= {"ARM_IS_SHUT": "1", "GRAPHITI_TELEMETRY_ENABLED": "false"}
        os.execvp("sandbox-exec", ["sandbox-exec", "-f", os.environ["SANDBOX"], sys.executable, *sys.argv])
    with contextlib.suppress(OSError):
        socket.create_connection(("1.1.1.1", 443), 4)
        raise SystemExit("graphiti: the sandbox lets it reach the outside")
    with contextlib.suppress(OSError):  # a name that is looked up goes out as well, and can hold words
        socket.getaddrinfo("example.com", 443)
        raise SystemExit("graphiti: the sandbox lets it look up names outside")


def day(at):
    return at.astimezone(ZONE).strftime("%Y-%m-%d %H:%M") if at else None


PROBE = "Where is the cup?", ["It rained all day.", "The cup stands on the desk."]


class Graph:
    def __init__(self, folder):
        from graphiti_core import Graphiti
        from graphiti_core.cross_encoder.openai_reranker_client import OpenAIRerankerClient
        from graphiti_core.driver.neo4j_driver import Neo4jDriver
        from graphiti_core.embedder.openai import OpenAIEmbedder, OpenAIEmbedderConfig
        from graphiti_core.llm_client import LLMRuntime, LLMTransport
        from graphiti_core.llm_client.config import LLMConfig
        from graphiti_core.llm_client.openai_generic_client import OpenAIGenericClient
        name = os.environ.get("BENCH_MODEL", "stand-in")
        config = LLMConfig(api_key="none", model=name, base_url=os.environ["BENCH_MODEL_URL"])
        client = OpenAIGenericClient(config=config)
        embed = OpenAIEmbedderConfig(api_key="none", embedding_model=os.environ["EMBED_MODEL"], embedding_dim=DIM, base_url=os.environ["EMBED_URL"])
        folder = os.environ.get("GRAPH_AT", folder)
        self.store, self.kept = os.environ.get("GRAPH_FILES", ""), os.path.join(folder, "talks.jsonl")
        self.cross, self.order = OpenAIRerankerClient(config=config), None  # with the client their README hands it, it can't ask at all
        self.graph = Graphiti(graph_driver=Neo4jDriver(uri=os.environ["GRAPH_BOLT"], user="neo4j", password="none"), llm_runtime=LLMRuntime(model=LLMTransport(client).model(name)),
                              embedder=OpenAIEmbedder(config=embed), cross_encoder=self.cross)
        self.talks, self.episodes, self.empty, self.broken = {}, {}, set(), set()
        self.before = {}
        if os.path.exists(self.kept):
            with open(self.kept, encoding="utf-8") as rows:
                self.before = {row["talk"]: row for row in map(json.loads, rows)}

    async def how_to_order(self):
        """The cross-encoder asks the model for the chance of a single word. Where that doesn't come, or puts the rain before the cup, it's RRF."""
        try:
            first = (await self.cross.rank(PROBE[0], PROBE[1]))[0][0]
            self.order = "cross_encoder" if first == PROBE[1][1] else "rrf"
            why = None if self.order != "rrf" else "the wrong one first"
        except Exception as error:
            self.order, why = "rrf", type(error).__name__
        print(f"graphiti: facts in order by {self.order}", why or "", file=sys.stderr, flush=True)

    async def keep(self, name):
        lines = self.talks[name]
        if not lines:
            return
        body = "\n".join(f"{line['who']}: {line['text']}" for line in lines)
        begun, kept, why = time.monotonic(), None, None
        for _ in range(2):
            try:
                kept = await self.graph.add_episode(name=name, episode_body=body, source_description=SOURCE, group_id=GROUP,
                                                    custom_extraction_instructions=nobody(lines),
                                                    reference_time=datetime.fromtimestamp(lines[0]["at_ms"] / 1000, timezone.utc))
                break
            except Exception as error:  # whatever it is, the record goes on; what it said may hold people's words
                why = type(error).__name__
        self.note(name, {"talk": name, "episode": kept and kept.episode.uuid, "facts": len(kept.edges) if kept else 0, "things": len(kept.nodes) if kept else 0,
                         "s": round(time.monotonic() - begun, 1), "why": why}, write=True)

    def note(self, name, row, write=False):
        self.episodes[name] = row["episode"]
        (self.broken.discard if row["episode"] else self.broken.add)(name)
        (self.empty.discard if row["facts"] or row["things"] else self.empty.add)(name)
        if write:
            with open(self.kept, "a", encoding="utf-8") as rows:
                rows.write(json.dumps(row) + "\n")

    async def do(self, asked):
        op = asked["op"]
        if op == "load":
            name = "talk-" + asked["lines"][0]["id"]
            self.talks[name] = asked["lines"]
            if name in self.before:
                self.note(name, self.before[name])
            else:
                await self.keep(name)
        elif op == "ask":
            if self.order is None:
                await self.how_to_order()
            facts = await self.graph.search(asked["text"], group_ids=[GROUP], scope="edges", reranker=self.order, limit=20)
            things = await self.graph.search(asked["text"], group_ids=[GROUP], scope="nodes", reranker="rrf", limit=20)
            told = [json.dumps({key: value for key, value in (("fact", edge.fact), ("true_from", day(edge.valid_at)),
                    ("true_until", day(edge.invalid_at))) if value}, ensure_ascii=False) for edge in facts.edges]
            told += [json.dumps({"thing": node.name, "known": node.summary}, ensure_ascii=False) for node in things.nodes]
            return {"found": "\n".join(told), "ids": []}
        elif op == "forget":
            for name, lines in self.talks.items():
                left = [line for line in lines if line["id"] not in asked["ids"]]
                if len(left) < len(lines):
                    self.talks[name] = left
                    if self.episodes[name]:
                        await self.graph.remove_episode(self.episodes[name], GROUP)
                    await self.keep(name)
        elif op == "look":
            return {**await self.look(asked["words"]), "talks": len(self.talks), "empty": len(self.empty), "broken": len(self.broken)}
        elif op == "about":
            return {"name": "graphiti", "version": "1.0.1", "settings": {"graph": "neo4j 5.26", "search": "20 facts by cross-encoder if the model can, 20 things by RRF", "embedding": os.environ["EMBED_MODEL"], "dim": DIM, "one_after_the_other": True}}
        elif op != "settle":
            return {"cannot": f"no op {op}"}
        return {"ok": True}

    async def look(self, words):
        """`places`: facts, things and talks in its graph; `files`: its files on the disk, in GRAPH_FILES."""
        if not words:
            return {"places": 0, "files": 0}
        from graphiti_core.errors import GraphitiError
        told = []
        for kind in (self.graph.edges.entity, self.graph.nodes.entity, self.graph.nodes.episode):
            with contextlib.suppress(GraphitiError):
                told += [str(row.model_dump(exclude={"fact_embedding", "name_embedding"})) for row in await kind.get_by_group_ids([GROUP])]
        files = [os.path.join(at, name) for at, _, names in os.walk(self.store) for name in names]
        return {"places": sum(words.lower() in row.lower() for row in told), "files": sum(words.lower().encode() in open(file, "rb").read().lower() for file in files)}


async def main(folder):
    arm = Graph(os.path.abspath(folder))
    await arm.graph.build_indices_and_constraints()
    try:
        while row := await asyncio.to_thread(sys.stdin.readline):
            print(json.dumps(await arm.do(json.loads(row))), flush=True)
    finally:
        await arm.graph.close()


if __name__ == "__main__":
    shut()
    asyncio.run(main(sys.argv[1]))
