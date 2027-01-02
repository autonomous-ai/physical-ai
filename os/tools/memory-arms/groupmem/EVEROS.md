# EverOS 1.8.0 on the outside test: its settings, written before its first run with a model

2 January 2027. `everos.sh` beside this file runs it. Its makers' own runs are in `benchmarks/` of
[their repository](https://github.com/EverMind-AI/EverOS) at `v1.8.0` (`d2b74780a443c6d7304ca9aa1bfdf36fdc6d7c9b`).
One of them, EverMemBench, is the same kind of record as ours here: groups of people talking for months.

| | here | by its makers |
|---|---|---|
| whose memory | one owner for the whole record; who said a line is its `sender_name` | the same: `adapters/evermembench.py`, `owner_of`; `run.py`, `run_add_phase` |
| a session | a group's day, in pieces of 50 lines, closed once | the same: `iter_raw_sessions`, `batch_size = 50` |
| the search | `llm_multiround`, 20 episodes | the same: `configs/evermembench.toml`, and so for LongMemEval and SubtleMemory. The program's own default is `hybrid` with -1; none of their five runs takes either |
| what it decides with | our one model, no thinking, the whole text of an episode | the whole text too (`EVEROS_LLMMR_DECIDER_FULL_TEXT=1`); their model is `qwen3.6-27B`, thinking |
| the person's profile | not told | the same: `include_profile = false` |
| the embedding | Qwen3-Embedding-4B, 1,024 numbers, Ollama's Q4_K_M | the same model, not made smaller |
| a reranker | none: this search doesn't use one | - |
| reflection | off | off as shipped |
| a step that fails | five tries, then on without it; how many is told | the same |
| longer waits | 600 s a call, 300 s an embedding, 3,600 s a session | 60, 30 and 360. They only keep a call that waits its turn from being given up |

**What the answer's page gets** is each episode with its time, subject, text and facts. Their own page has subject and text alone.

**What was wrong in `arms/everos.py` and is mended:**
- It asked the memory of whoever asks, by the bare user id, and kept each line under "author / role / group / …". The two never meet: 0 of 715 would have been found.
- It asked before the index held the newest notes. Where no file event arrives EverOS looks for them every 30 s, and till then its
  queues are empty. Tried with no model: 0 of 6 questions found anything before, 6 of 6 after.
- A failed step is tried again by EverOS later, up to half an hour; that counted as done.

**Where it runs:** an Apple Mac or Linux. Its database, `lancedb` 0.34, has no build for an Intel Mac.
