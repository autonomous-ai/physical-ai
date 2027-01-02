# MemOS 2.0.33, written before its first run with a model in the comparison of 2 January 2027

Newest on PyPI on that day, Apache 2.0. Run as its makers say for one's own machine: README, "Self-Host the MemOS Service", option B, without Docker. Their server, with
Neo4j and Qdrant beside it in the versions of their `docker/docker-compose.yml`, all three behind the lock (`shut.sb`: this machine alone, and no name looked up outside). One run, no second setting.

| what | as it runs here | its makers |
|---|---|---|
| packages | their own `docker/requirements.txt` (`makers.txt`, untouched), each by checksum, Python 3.11 | the same |
| settings | `docker/.env.example` | the file their README copies to `.env` |
| embedding | **`bge-m3`, 1,024 numbers, by Ollama (id `790764642607`)** | `.env.example` takes `text-embedding-v4`, which is only to be had in the cloud. `bge-m3` is the one their `.env.example-full` names, at an address on one's own machine |
| reranker | `cosine_local` | `.env.example`, and all their pages on setting it up. *The full file has `bge-reranker-v2-m3` as a service of its own; left out, as the README's way has none* |
| preferences as a kind of their own | off | off unless switched on; they would need Milvus as a third database |
| lines an `add` | **2**, the speaker in front, each with its `chat_time` | `batch_size=2` in `evaluation/scripts/locomo/locomo_ingestion.py` and `longmemeval/lme_ingestion.py` |
| `async_mode` | `sync` | the README's example. Their default is `async`; see below |
| adds side by side | up to 10, within one talk | `WORKERS=10` in `run_locomo_eval.sh`. *It changes nothing: a written memory is made of its own two lines alone, and the step that would join it with older ones is empty in this version (`_get_maybe_merged_memory`)* |
| search | `fast`, **20** memories, least score 0.45, near doubles left out, the question's own time as `reference_time` | `TOPK=20` and `SEARCH_MODE` of the same scripts; the rest is the default |
| handed over | the memories' words, one a line, as it orders them | `locomo_search.py` |

**What we add:** nothing to its page, no word on habits, things or places. The lamp and `log`, where it tells what it did itself, are its `assistant`, everybody else its `user` (Touch's ruling, 17:05, for all systems that know these two roles alone; the small week has no `log`). One cube for the whole room.

**What to know of it**

- **Why not in the background:** by its code `/scheduler/wait` reads what is still to do from Redis, and the README's way has no Redis. It then says "idle" at once, and a question would come before
  its memories were written.
- **If its model can't be reached it reports no error and keeps the bare words as a memory.** Tried: an address where nobody answers, and the add came back as a success. The arm counts these in its log
  and says the number at the end. *More than a few, and the run is broken and not poor.*
- **So it is with the embedding.** By itself it waits 5 s for it (`MOS_EMBEDDER_TIMEOUT`), three times; after that it keeps the memory without one, where no search by meaning finds it, and a search
  answers as if it had found nothing. On a machine with other work that happens. Here it waits **900 s**; that changes no result, only how long it is given. The arm counts both, and a search that
  fails three times ends the run.
- **To hold it while our Qwen is another's:** `kill -STOP` on the arm's own process (`arms/memos.py`), a minute's wait until what it had begun is through, then the broker; `kill -CONT` behind it. A broker
  that is gone while the arm runs fills the memory with bare words.
- **Its page asks for what "the user" would remember,** and of the assistant only what the user took up. The lamp's own deeds and what it saw are the assistant's here. That may cost it, and it is its own.
- It says which add a memory came from and not which line, so `ids` stays empty. When something changes, old and new both stay.
- The README's step "create a memory cube" answers 400 here, as it wants a user first. Their benchmarks leave it out, and so does the arm.
- Price: one call of our Qwen for each two lines, some 1,600 tokens in. Disk: 1.0 GB for the programs, 1.2 GB for the embedding, and the record's own beside it. Its log holds people's words: it stays in OUT.

      memos/fetch.sh FOLDER;  ollama pull bge-m3
      MEMOS=FOLDER SANDBOX=memos/shut.sb EMBED_URL=http://127.0.0.1:11434/v1 EMBED_MODEL=bge-m3 BENCH_MODEL_URL=http://127.0.0.1:PORT/memos/v1 \
        python3 -B bench.py RECORD OUT -- python3 -B arms/memos.py

It takes five ports from 18960 on, or from `MEMOS_PORT`.

*Tried before its first run with a model: the made-up month, 3,000 lines and 206 questions, on a newer Mac with a stand-in for the model that gives each line back, and the real `bge-m3`. 1,500 adds, none left
nothing; no question of the 206 found nothing; 60 of 65 made-up answers stood in what was found, 694 letters in the middle, 0.17 s a question. The words of both forgets were in none of its memories,
and still in five of its files.*
