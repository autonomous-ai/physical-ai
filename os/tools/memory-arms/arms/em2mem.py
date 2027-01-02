#!/usr/bin/env python3
"""Arm: EM²Mem, the long memory of LightMem-Ego (github.com/zjunlp/LightMem-Omni, MIT, `research/em2mem` at COMMIT), for the week of EgoLife alone (egolife.py).

    git clone https://github.com/zjunlp/LightMem-Omni HOME && git -C HOME checkout 0fe4a6016261b09f2c70a1c0e53466b2c9beba1f
    uv venv -q --python 3.12 V && uv pip install -q --python V/bin/python torch numpy openai pydantic tenacity filelock python-dotenv pillow opencv-python-headless igraph scikit-learn tqdm
    EM2MEM_HOME=HOME V/bin/python em2mem.py build RECORD WORK        its own six steps over the whole week, once. Begun again it goes on: each answer is kept in WORK/.cache
    EM2MEM_HOME=HOME EM2MEM_WORK=WORK bench.py RECORD OUT -- V/bin/python em2mem.py      the questions
    V/bin/python em2mem.py --test                                    what of it needs neither its code nor a model

Both want BENCH_MODEL_URL, the broker (…/v1), EMBED_URL and EMBED_MODEL, an embedding server in OpenAI's form; with SANDBOX, a profile for `sandbox-exec`, it runs shut in, as the other arms do.

**As it comes:** its own scripts in their own order with their own settings (script/3_…sh, 4_…sh, 6_eval.sh): a caption and an event record for each half minute, its views of 3 and 10 minutes and an hour, triples of all four, facts from ten half minutes at a time held against
the older ones; asked, the three events that a model picks from what was found by meaning and by words. Nothing of its code is changed on the disk.
**What had to be another thing, each for all arms alike or for want of it here:**
- its model is ours: its two names for OpenAI's are asked at the broker, in the chat form in place of OpenAI's newer one, with the same schema for an answer that has one;
- its embedding is its own, Qwen3-Embedding-4B, which is the one for all arms too; asked at a server (EMBED_MODEL), where it may be made smaller to fit, and not on a card;
- its step 2, the translation, is egolife.py's, so that every arm reads the same words. A line of `camera` is what was seen, each other line what somebody said, in the half minutes of the clock;
- **there is no film here,** so its three pictures of each half minute and what it writes of them stay empty, as its code has it where a film is missing. Its makers' 66.0 of 100 had them.
**How it is asked:** it builds its memory of the whole week once and cuts it at the time of each question by itself (`index(until_time)`), as in its makers' own test. So `load` and `settle` do nothing here, and the time of `build` is the load. It is given the question alone: its makers
give it the four answers as well, already for picking the events, and no other arm has that. What it would lay before the model that answers is handed on whole as `found`; `ids` are the lines of the half minutes it picked. It can't forget.
A fact is cut by when it was last seen, its makers' own way: one that was true on Tuesday and seen again on Friday is missing for a question asked on Wednesday."""
import json, os, re, subprocess, sys, time, types, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

COMMIT = "0fe4a6016261b09f2c70a1c0e53466b2c9beba1f"
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
PERSON, NAMED, SCALES, HALF = "A1_JAKE", "gpt-5-mini", ("30sec", "3min", "10min", "1h"), 30


def shut():
    if os.environ.get("SANDBOX") and os.environ.get("ARM_IS_SHUT") != "1":
        os.environ["ARM_IS_SHUT"] = "1"
        os.execvp("sandbox-exec", ["sandbox-exec", "-f", os.environ["SANDBOX"], sys.executable, *sys.argv])


def rows(*path):
    with open(os.path.join(*path), encoding="utf-8") as file:
        return [json.loads(row) for row in file if row.strip()]


def clock(seconds):
    return int(f"{seconds // 3600:02d}{seconds % 3600 // 60:02d}{seconds % 60:02d}")


def half_minutes(lines):
    """[(day, begins, ends, entries, ids)], in s of the day: the week in the clock's half minutes, each with what was seen and said in it, as its scripts read it."""
    first, out = None, []
    for line in lines:
        at = datetime.fromtimestamp(line["at_ms"] / 1000, ZONE)
        first = first or at.date()
        if re.fullmatch(r"day\d", line["id"]):
            continue
        day, second = (at.date() - first).days + 1, at.hour * 3600 + at.minute * 60 + at.second
        begins = second - second % HALF
        if not out or out[-1][:2] != (day, begins):
            out.append((day, begins, begins + HALF, [], []))
        seen = line["who"] == "camera"
        out[-1][3].append({"start": second, "text": line["text"] if seen else f"{line['who']}: {line['text']}", "type": "caption" if seen else "transcript"})
        out[-1][4].append(line["id"])
    for day, begins, ends, entries, _ in out:
        for entry, behind in zip(entries, [*entries[1:], {"start": ends - 1}]):
            last = ends - 1 if entry["type"] == "caption" else behind["start"]
            entry["start"], entry["end"] = clock(entry["start"]), clock(max(last, entry["start"]))
    return out


def name_of(day, entries):
    """The id that its scripts give a half minute."""
    return f"DAY{day}_{str(min(e['start'] for e in entries)) + '00'}_{str(max(e['end'] for e in entries)) + '00'}"


def lay_out(record, work):
    """The week as its step 2 would leave it, and which lines are in which half minute."""
    sync = os.path.join(work, "sync")
    os.makedirs(sync, exist_ok=True)
    hours, ids = {}, {}
    for day, begins, ends, entries, of in half_minutes(rows(record, "lines.jsonl")):
        hours.setdefault((day, begins // 3600), []).append({"video_file": f"DAY{day}_{PERSON}_{clock(begins):06d}00.mp4", "data": entries})
        ids[name_of(day, entries)] = of
    for (day, hour), pieces in hours.items():
        with open(os.path.join(sync, f"{PERSON}_DAY{day}_{hour:02d}000000.json"), "w", encoding="utf-8") as file:
            json.dump(pieces, file, ensure_ascii=False)
    with open(os.path.join(work, "lines-of.json"), "w", encoding="utf-8") as file:
        json.dump(ids, file)
    return sum(map(len, hours.values()))


def chat_of(given):
    """Its messages in the chat form: its texts as they are, its pictures as addresses."""
    out = []
    for message in [{"role": "user", "content": given}] if isinstance(given, str) else given:
        content = message["content"]
        if not isinstance(content, str):
            parts = []
            for part in content:
                if "text" in part:
                    parts.append({"type": "text", "text": part["text"]})
                elif part.get("image_url"):
                    url = part["image_url"]
                    parts.append({"type": "image_url", "image_url": url if isinstance(url, dict) else {"url": url}})
                else:
                    raise ValueError(f"em2mem: a part of another kind: {sorted(part)}")
            content = parts if any(part["type"] != "text" for part in parts) else "\n".join(part["text"] for part in parts)
        out.append({"role": message["role"], "content": content})
    return out


class Asked:
    """OpenAI's `responses` as its code calls it, asked at the broker in the chat form."""
    def __init__(self):
        from openai import OpenAI
        self.client = OpenAI(api_key="none", base_url=os.environ["BENCH_MODEL_URL"], timeout=900)
        self.model = os.environ.get("BENCH_MODEL", "bench")

    def create(self, model, input, **more):
        said = self.client.chat.completions.create(model=self.model, messages=chat_of(input)).choices[0].message.content
        return types.SimpleNamespace(output_text=re.sub(r"^.*</think>", "", said or "", flags=re.S).strip())

    def parse(self, model, input, text_format, **more):
        shape = {"type": "json_schema", "json_schema": {"name": text_format.__name__, "schema": text_format.model_json_schema()}}
        said = self.client.chat.completions.create(model=self.model, messages=chat_of(input), response_format=shape).choices[0].message.content or ""
        return types.SimpleNamespace(output_parsed=text_format.model_validate_json(said[said.index("{"):said.rindex("}") + 1]))


class Embedding:
    """In place of its models on a card: the one embedding for all arms."""
    def __init__(self, *_, **__):
        pass

    def load_model(self, *_, **__):
        pass

    def encode_text(self, texts, batch_size=64, **_):
        import numpy
        texts, out = [texts] if isinstance(texts, str) else list(texts), []
        for at in range(0, len(texts), 64):
            ask = urllib.request.Request(os.environ["EMBED_URL"].rstrip("/") + "/embeddings", json.dumps({"model": os.environ["EMBED_MODEL"], "input": [text or " " for text in texts[at:at + 64]]}).encode(),
                                         {"content-type": "application/json", "authorization": "Bearer none"})
            with urllib.request.urlopen(ask, timeout=900) as answer:
                out += [one["embedding"] for one in sorted(json.load(answer)["data"], key=lambda one: one["index"])]
        return numpy.array(out, dtype="float32")

    def encode(self, content, modality="text", **more):
        if modality != "text":
            raise ValueError("em2mem: only texts are embedded here")
        return self.encode_text(content, **more)


def its_code():
    """Its package as it lies on the disk, with our model and our embedding put in where it reaches for its own."""
    home = os.path.join(os.path.abspath(os.environ["EM2MEM_HOME"]), "research/em2mem")
    is_at = subprocess.run(["git", "-C", home, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if is_at != COMMIT:
        sys.exit(f"em2mem: its code is at {is_at or 'no commit'}, wanted {COMMIT}")
    sys.path.insert(0, os.path.join(home, "src"))
    sys.modules["decord"] = types.SimpleNamespace(VideoReader=None, cpu=None)  # reads films; there is none
    os.environ |= {"OPENAI_API_KEY": "none", "OPENAI_BASE_URL": os.environ["BENCH_MODEL_URL"], "OPENAI_MODEL": NAMED}
    import em2mem.embedding
    import em2mem.embedding.embedding_wrapper
    em2mem.embedding.EmbeddingModel = em2mem.embedding.embedding_wrapper.EmbeddingModel = Embedding
    from em2mem.llm import openai_gpt
    begin = openai_gpt.OpenAIModel.__init__

    def init(self, *given, **more):
        begin(self, *given, **more)
        self.sync_client, self.async_client = types.SimpleNamespace(responses=Asked()), None
    openai_gpt.OpenAIModel.__init__ = init
    return home


def step(script, *given):
    """One of its scripts, run as it is, in a program of its own."""
    begun = time.time()
    done = subprocess.run([sys.executable, os.path.abspath(__file__), "step", script, *given])
    if done.returncode:
        sys.exit(f"em2mem: {script} ended with {done.returncode}")
    print(f"{os.path.basename(script)} {time.time() - begun:.0f} s", flush=True)


def build(record, work):
    import shutil
    record, work = os.path.abspath(record), os.path.abspath(work)
    os.makedirs(os.path.join(work, ".cache"), exist_ok=True)
    print("half minutes", lay_out(record, work), flush=True)
    os.chdir(work)
    cell, facts, event = "cell", "facts", f"cell/{PERSON}_record.json"
    begun = time.time()
    step("preprocess/multimodal_memory_cell/generate_fine_caption.py", "--sync-dir", "sync", "--output", "captions.json")
    step("preprocess/multimodal_memory_cell/build_multimodal_event_record.py", "--input", "captions.json", "--output", event, "--sync-dir", "sync", "--person", PERSON,
         "--video-search-root", "no-film", "--frames-dir", "no-frames", "--num-keyframes", "3", "--model", NAMED, "--max-workers", "8")
    step("preprocess/multimodal_memory_cell/generate_temporal_context_views.py", "--person", PERSON, "--json-path", event, "--save-path", f"{cell}/temporal_context_views")
    for scale in SCALES:
        step("preprocess/multimodal_memory_cell/build_episodic_graph.py", "--input-file", event if scale == "30sec" else f"{cell}/temporal_context_views/temporal_context_views_{scale}.json",
             "--output-dir", f"{cell}/{scale}", "--person", PERSON, "--model", NAMED, "--max-workers", "8")
    step("preprocess/semantic_graph/build_semantic_candidate.py", "--episodic-file", f"{cell}/30sec/episodic_triplets_30sec_{NAMED}.json", "--output-dir", facts, "--model", NAMED)
    found = [name for name in os.listdir(facts) if name.startswith("semantic_candidates_")]
    if len(found) != 1:
        sys.exit(f"em2mem: {len(found)} files of candidates")
    if found[0] != f"semantic_candidates_{NAMED}.json":  # its own scripts name this file by two names of the one model
        shutil.move(os.path.join(facts, found[0]), os.path.join(facts, f"semantic_candidates_{NAMED}.json"))
    step("preprocess/semantic_graph/consolidate_semantic_graph.py", "--semantic-file", f"{facts}/semantic_candidates_{NAMED}.json", "--output-dir", facts, "--model", NAMED)
    with open(event, encoding="utf-8") as file:
        kept = json.load(file)
    with open("captions.json", encoding="utf-8") as file:
        failed = sum("Error generating" in one["text"] for one in json.load(file))
    print(json.dumps({"build_s": round(time.time() - begun), "half_minutes": len(kept), "no_caption": failed, "no_record": sum(one["text_enrichment_status"] != "success" for one in kept)}), flush=True)
    with open("built.json", "w", encoding="utf-8") as file:
        json.dump({"build_s": round(time.time() - begun)}, file)


class Holds:
    """The model that would answer, for its code: it keeps what was laid before it and says nothing."""
    laid = None

    def generate(self, messages, **_):
        self.laid = messages
        return ""


class Memory:
    def __init__(self, work):
        home = its_code()
        os.chdir(work)
        from em2mem.llm import LLMModel, PromptTemplateManager
        from em2mem.memory import EM2Memory
        sys.path.insert(0, home)
        from eval.eval import build_episodic_caption_file_map, build_episodic_sidecar_file_maps, filter_existing_files, load_json
        self.holds = Holds()
        self.memory = EM2Memory(embedding_model=Embedding(), retriever_llm_model=LLMModel(model_name=NAMED), respond_llm_model=self.holds, prompt_template_manager=PromptTemplateManager(),
                                max_rounds=5, max_errors=5, episodic_cache_tag="cell")
        self.memory.set_retrieval_top_k(episodic=3, semantic=10, visual=3)  # script/6_eval.sh
        captions = filter_existing_files(build_episodic_caption_file_map("cell", PERSON))
        triples, graphs = build_episodic_sidecar_file_maps("cell", NAMED)
        if set(captions) != set(SCALES) or set(triples) != set(SCALES) or set(graphs) != set(SCALES):
            sys.exit(f"em2mem: not all it built was found: {sorted(captions)}, {sorted(triples)}, {sorted(graphs)}")
        self.memory.load_episodic_captions(caption_files=captions)
        self.memory.load_episodic_sidecar(triplet_files=triples, graph_files=graphs)
        self.memory.load_semantic_triples(data=load_json(f"facts/semantic_graph_{NAMED}.json"))
        self.memory.load_visual_clips(embeddings_path=None, clips_data=load_json(f"cell/{PERSON}_record.json"))
        self.memory.prepare_episodic_dense_index(force_rebuild=False)
        self.lines_of, self.first = load_json("lines-of.json"), None

    def ask(self, text, at_ms):
        at = datetime.fromtimestamp(at_ms / 1000, ZONE)
        until = int(f"{(at.date() - self.first).days + 1}{at:%H%M%S}{at.microsecond // 10000:02d}")
        self.holds.laid = None
        self.memory.answer(query=text, choices=None, until_time=until)
        if self.holds.laid is None:
            return {"found": "", "ids": []}
        parts = [part["text"] for part in self.holds.laid[-1]["content"] if part.get("type") == "text"]
        found = "\n".join(parts[1:]).strip()
        picked = re.search(r"Chosen event anchors: \[([^\]]*)\]", found)
        names = re.findall(r"DAY\d+_\d+_\d+", picked[1]) if picked else []
        late = [name for name in names if int(name[3] + name.split("_")[1].zfill(8)) > until]
        if late:
            sys.exit(f"em2mem: {len(late)} events from after the question")
        known = {re.sub(r"_0+(?=\d)", "_", name): ids for name, ids in self.lines_of.items()}
        return {"found": found, "ids": [line for name in names for line in known.get(re.sub(r"_0+(?=\d)", "_", name), [])]}


def main():
    told = os.dup(1)
    os.dup2(2, 1)  # its code prints; the bench reads one line an answer
    memory = Memory(os.path.abspath(os.environ["EM2MEM_WORK"]))
    talks = 0
    for row in sys.stdin:
        asked = json.loads(row)
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            talks += 1
            memory.first = memory.first or datetime.fromtimestamp(asked["lines"][0]["at_ms"] / 1000, ZONE).date()
        elif op == "ask":
            answer = memory.ask(asked["text"], asked["at_ms"])
        elif op == "look":
            answer = {"places": 0, "files": 0, "talks": talks, "empty": 0}
        elif op == "about":
            answer = {"name": "em2mem", "version": COMMIT[:10], "settings": {"events": 3, "facts": 10, "embedding": os.environ["EMBED_MODEL"], "pictures": "none: no film", **json.load(open("built.json", encoding="utf-8"))}}
        elif op != "settle":
            answer = {"cannot": f"no op {op}"}
        os.write(told, (json.dumps(answer, ensure_ascii=False) + "\n").encode())


def test():
    day = datetime(2026, 12, 7, 9, 5, tzinfo=ZONE).timestamp() * 1000
    line = lambda n, s, who, text, d=0: {"id": n, "at_ms": round(day + (s + d * 86400) * 1000), "who": who, "text": text}  # noqa: E731
    week = [line("day1", 0, "camera", "Day 1 …"), line("a", 0.5, "camera", "Jake sits."), line("b", 3, "Shure", "Hi."), line("c", 9, "Jake", "Hello."), line("d", 31, "Shure", "Tea?"), line("day2", 0, "camera", "Day 2 …", 1), line("e", 29, "camera", "Jake reads.", 1)]
    one, two, three = half_minutes(week)
    assert one[:3] == (1, 32700, 32730) and one[4] == ["a", "b", "c"] and two[4] == ["d"] and three[0] == 2 and three[4] == ["e"]
    assert [(e["start"], e["end"], e["type"]) for e in one[3]] == [(90500, 90529, "caption"), (90503, 90509, "transcript"), (90509, 90529, "transcript")], one[3]
    assert name_of(1, one[3]) == "DAY1_9050000_9052900" and one[3][1]["text"] == "Shure: Hi."
    assert chat_of("a") == [{"role": "user", "content": "a"}] and chat_of([{"role": "user", "content": [{"type": "input_text", "text": "a"}, {"type": "text", "text": "b"}]}])[0]["content"] == "a\nb"
    assert chat_of([{"role": "user", "content": [{"type": "input_image", "image_url": "data:x"}]}])[0]["content"][0]["image_url"] == {"url": "data:x"}
    print("test: green")


if __name__ == "__main__":
    os.umask(0o077)
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 4 and sys.argv[1] == "build":
        shut()
        build(*sys.argv[2:])
    elif len(sys.argv) > 2 and sys.argv[1] == "step":
        import runpy
        script = os.path.join(its_code(), sys.argv[2])
        sys.argv = [script, *sys.argv[3:]]
        runpy.run_path(script, run_name="__main__")
    elif len(sys.argv) == 2:
        shut()
        main()
    else:
        sys.exit(__doc__)
