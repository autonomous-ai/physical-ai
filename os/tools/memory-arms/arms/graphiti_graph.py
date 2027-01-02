#!/usr/bin/env python3
"""Arm 4: Graphiti 1.0.1 as shipped, with Relate, the graph database that runs inside it. One talk is one episode.

    uv venv -q --python 3.12 V && uv pip install -q --python V/bin/python 'graphiti-core[relate]==1.0.1'
    V/bin/python graphiti_graph.py FOLDER     BENCH_MODEL_URL the broker; EMBED_URL and EMBED_MODEL an embedding server

It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if
the outside answers; its reports to its maker are off. The search is its default: facts, by words and by meaning, ten of
them, each told with the days it was true. It says which talk a fact came from, not which line, so `ids` is empty. A forget
removes the talk's episode and adds the talk again without the lines."""
import asyncio, contextlib, json, os, socket, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
GROUP, SOURCE = "lamp", "What was said to a desk robot (lamp) and what it answered"


def shut():
    if os.environ.get("ARM_IS_SHUT") != "1":
        os.environ |= {"ARM_IS_SHUT": "1", "GRAPHITI_TELEMETRY_ENABLED": "false"}
        os.execvp("sandbox-exec", ["sandbox-exec", "-f", os.environ["SANDBOX"], sys.executable, *sys.argv])
    with contextlib.suppress(OSError):
        socket.create_connection(("1.1.1.1", 443), 4)
        raise SystemExit("graphiti: the sandbox lets it reach the outside")


def day(at):
    return at.astimezone(ZONE).strftime("%Y-%m-%d %H:%M") if at else None


class Graph:
    def __init__(self, folder):
        from graphiti_core import Graphiti
        from graphiti_core.cross_encoder.openai_reranker_client import OpenAIRerankerClient
        from graphiti_core.driver.relate_driver import RelateDriver
        from graphiti_core.embedder.openai import OpenAIEmbedder, OpenAIEmbedderConfig
        from graphiti_core.llm_client import LLMRuntime, LLMTransport
        from graphiti_core.llm_client.config import LLMConfig
        from graphiti_core.llm_client.openai_generic_client import OpenAIGenericClient
        name = os.environ.get("BENCH_MODEL", "stand-in")
        config = LLMConfig(api_key="none", model=name, base_url=os.environ["BENCH_MODEL_URL"])
        client = OpenAIGenericClient(config=config)
        embed = OpenAIEmbedderConfig(api_key="none", embedding_model=os.environ["EMBED_MODEL"], embedding_dim=1024, base_url=os.environ["EMBED_URL"])
        self.store = os.path.join(folder, "graph.relate")
        self.graph = Graphiti(graph_driver=RelateDriver(self.store), llm_runtime=LLMRuntime(model=LLMTransport(client).model(name)),
                              embedder=OpenAIEmbedder(config=embed), cross_encoder=OpenAIRerankerClient(client=client, config=config))
        self.talks, self.episodes, self.empty = {}, {}, set()

    async def keep(self, name):
        lines = self.talks[name]
        if not lines:
            return
        body = "\n".join(f"{line['who']}: {line['text']}" for line in lines)
        kept = await self.graph.add_episode(name=name, episode_body=body, source_description=SOURCE, group_id=GROUP,
                                            reference_time=datetime.fromtimestamp(lines[0]["at_ms"] / 1000, ZONE))
        self.episodes[name] = kept.episode.uuid
        (self.empty.discard if kept.edges or kept.nodes else self.empty.add)(name)

    async def do(self, asked):
        op = asked["op"]
        if op == "load":
            name = "talk-" + asked["lines"][0]["id"]
            self.talks[name] = asked["lines"]
            await self.keep(name)
        elif op == "ask":
            found = await self.graph.search(asked["text"], group_ids=[GROUP])
            return {"found": "\n".join(json.dumps({key: value for key, value in (("fact", edge.fact), ("true_from", day(edge.valid_at)),
                    ("true_until", day(edge.invalid_at))) if value}, ensure_ascii=False) for edge in found.edges), "ids": []}
        elif op == "forget":
            for name, lines in self.talks.items():
                left = [line for line in lines if line["id"] not in asked["ids"]]
                if len(left) < len(lines):
                    self.talks[name] = left
                    await self.graph.remove_episode(self.episodes[name], GROUP)
                    await self.keep(name)
        elif op == "look":
            return {**await self.look(asked["words"]), "talks": len(self.talks), "empty": len(self.empty)}
        elif op == "about":
            return {"name": "graphiti", "version": "1.0.1", "settings": {"graph": "relate", "search": "its default", "embedding": os.environ["EMBED_MODEL"], "dim": 1024}}
        elif op != "settle":
            return {"cannot": f"no op {op}"}
        return {"ok": True}

    async def look(self, words):
        """`places`: facts, things and talks in its graph; `files`: its files on the disk."""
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
