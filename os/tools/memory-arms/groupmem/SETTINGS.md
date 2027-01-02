# What Bench M2 (b) sets up, written before its first run in the comparison of 2 January 2027

*Mastra changed once, before any answer of it had been judged: until `d3e7411057` the arm called `observe()` alone, so it made its notes of 30,000 tokens in one go. Touch found it (8303193976).*

**The embedding, for every system whose makers name none for running at home:** Qwen3-Embedding-4B, as Ollama's `qwen3-embedding:4b` (id `df5bd2e3c74c`, Q4_K_M, 2.5 GB,
2,560 numbers a text). A system that wants fewer takes the first 1,024, as the model is made for. A question goes in as the system itself puts it.

| row | arm | settings |
|---|---|---|
| Mastra | `arms/mastra.mjs`, `@mastra/memory` 1.45.0, `@mastra/core` 1.91.0, `@mastra/libsql` 1.35.1 | `observationalMemory: { model }` and nothing more: all its defaults. One thread. `lamp` and `log` are the assistant, everybody else the user (8304374023). After each talk its own `beginTurn`: `start`, `step(0).prepare`, `end`, and then its background work is waited for. Asked, it hands over all its notes and the talk since, as an agent of its would get it |
| word search | `arms/search.py` | `SEARCH_TOLD=20`, no embedding; else as it comes. On the outside test run on 25 December and 1 January |
| everything, as far as it fits | `arms/whole.py` | `WHOLE_MOST` = 3 characters for each token the model takes in all. The oldest lines fall out. A ceiling only where nothing falls out |
| our search of 25 December, with a second look | `arms/ask_again.py` over `arms/search.py` | `SEARCH_TOLD=200 ASK_AGAIN=2`, the embedding above. **Not the lamp's program** |
| ours today | `arms/lamp_memory.py`: S+B's own `pai-memory`, unchanged, started by `os/tools/memory-exam/mem.py` | the switches `mem.py` sets, as in the exam's sitting A; only what a guest said goes after 30 days, and here nobody is a guest; asked by the question's words alone |
| ours, the draft | Mood 2's and core-loop-m2's | theirs |

One run each. For the exam's page: core-loop-m2's `week.py found`, then `os/tools/memory-exam/answer.py`.
