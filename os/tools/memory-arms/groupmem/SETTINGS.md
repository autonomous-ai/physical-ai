# What Bench M2 (b) sets up, written before its first run in the comparison of 2 January 2027

**The embedding, for every system whose makers name none for running at home:** Qwen3-Embedding-4B, as Ollama's `qwen3-embedding:4b` (id `df5bd2e3c74c`, Q4_K_M, 2.5 GB,
2,560 numbers a text). A system that wants fewer takes the first 1,024, as the model is made for. A question goes in as the system itself puts it.

| row | arm | settings |
|---|---|---|
| word search | `arms/search.py` | `SEARCH_TOLD=20`, no embedding; else as it comes. On the outside test run on 25 December and 1 January |
| everything, as far as it fits | `arms/whole.py` | `WHOLE_MOST` = 3 characters for each token the model takes in all. The oldest lines fall out. A ceiling only where nothing falls out |
| our search of 25 December, with a second look | `arms/ask_again.py` over `arms/search.py` | `SEARCH_TOLD=200 ASK_AGAIN=2`, the embedding above. **Not the lamp's program** |
| ours today | `arms/lamp_memory.py`: S+B's own `pai-memory`, unchanged, started by `os/tools/memory-exam/mem.py` | the switches `mem.py` sets, as in the exam's sitting A; it keeps 30 days; asked by the question's words alone |
| ours, the draft | `arms/our_nights.py`: the exam's fourth sitting, its scripts called unchanged | none of its own; `AT_ONCE=4`, the lamp's own meaning model (`EXAM_EMBED`, `SEMANTIC`). A day is written down once the next has begun. Written for a lamp's day and **not turned for teams that write** |

One run each. For the exam's page: core-loop-m2's `week.py found`, then `os/tools/memory-exam/answer.py`.
