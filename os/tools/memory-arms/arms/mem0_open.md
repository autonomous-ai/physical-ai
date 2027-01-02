# Mem0, open, 2.2.1: its settings, written before its first run in the comparison of 2 January 2027

Newest on PyPI on that day (25 September 2026). As it comes, by its makers' own advice for a long record. One run, no second setting. It had been run with a model on 25 December, with
other settings and by somebody else; what came of that wasn't looked at for this page.

| setting | here | its default | where its makers say so |
|---|---|---|---|
| memories handed over a question | **200** | 20 | `docs.mem0.ai/core-concepts/memory-evaluation`: every score of theirs over long records is "at a top_200 retrieval budget", one search and no more, some 7,000 tokens; `--top-k` 200 in `mem0ai/memory-benchmarks` |
| lines an `add` | **2** | whatever is handed over | `CHUNK_SIZE = 2` in `benchmarks/beam/run.py` and `benchmarks/longmemeval/run.py` there (LoCoMo: 1) |
| embedding | `thenlper/gte-large` with FastEmbed, 1,024 numbers | OpenAI's, by the network | `docs.mem0.ai/components/embedders/models/fastembed`: the default in Python, and in its code. Its other way for home, `nomic-embed-text`, needs Ollama |
| word search and names | on (`mem0ai[nlp]`, `Qdrant/bm25`, `en_core_web_sm`) | on where they're installed | its v3 search: meaning, words and names together |
| store | Qdrant in its own file | the same | its quickstart |
| least score | 0.1 | 0.1 | |
| reranker | none | none | |
| temperature, tokens an answer | 0.1 and 2,000 | the same | its code |

**What we add, as it can't do it by itself**
- **When something was said.** `add` has a `timestamp`, "Platform-only … Not supported in OSS", and without it the page tells the model that today is the day of the talk. So each line begins with its date
  and time, and its own `custom_instructions` say that this is the day to go by. `created_at` is the time of the first of the two lines; what is found is told with it, oldest first.
- **One memory for the whole room** (`user_id` = "room"), who spoke stands in front of each line.

- **Who is who:** it knows two roles. `lamp`, and `log`, in which the lamp tells what it did itself, are the assistant; everybody else is the user, a `camera` too.
- **Lines nobody said:** only where there are some, its instructions have a sentence more for each kind, in the words every arm gets: a line from `camera` "was said by nobody: it tells what was seen at
  that time", one from `log` "was said by nobody: it tells what the lamp did or noticed itself". Without such lines each call is the same to the letter as before.

**What to know of it**
- **Why two lines and not a whole talk:** an answer is cut off at 2,000 tokens. One that is cut off can't be read, and its code takes that for "nothing to remember", with no error (`memory/main.py`,
  `_add_to_vector_store`). Until today this arm gave it a whole talk at once, up to 50 lines in the exam's week. `talks_that_left_no_memory` counts only talks of which nothing at all is left.
- **Its published scores are those of its paid platform,** which has a reading of times that the open version lacks. By its makers the open one is "directionally similar", not the same.
- It never changes or drops what it wrote: when something changes, old and new both stay.
- It says what it remembers and not which line that came from, so `ids` stays empty.
- `gte-large` reads English, and 512 tokens of a text at most.
- **Price:** one call of our Qwen for each two lines, its page alone some 8,000 tokens in, one after the other, as each is told what the last ones left.

**The lock** must refuse a connection outside and the lookup of a name outside, or the arm doesn't start: `groupmem/shut.sb` as of `aca5287f91`.

Run, on a Mac (`sandbox-exec`), the two models fetched once before with `--prepare`:

    MEM0_CORES=2 SANDBOX=groupmem/shut.sb BENCH_MODEL_URL=http://127.0.0.1:PORT/mem0/v1 \
      python3 -B bench.py RECORD OUT -- V/bin/python -I arms/mem0_open.py

*Tried before this was pushed: 160 made-up lines with a stand-in for the model, which gives each line back as a memory. 12 talks, none left nothing, 12 of 12 made-up answers among what was found,
0.13 s a question.*
