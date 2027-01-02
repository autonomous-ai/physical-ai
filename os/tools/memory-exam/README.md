# The robot's exam, number A: the lamp's own memory

A test alone, never to be joined: nothing of it runs on a lamp. It feeds S+B's `pai-memory`
(`c68beb989972d1a87510a1639d670f2f2d5045d2`), begun empty, with a log of the lamp, asks it each question by itself,
and hands what it found to one model. No people's words are in here; what the scripts write stays on the machine they run on.

| | |
|---|---|
| `lean.py`, `heard.py` | from the log: a small working copy, and each heard line's words by its id |
| `events.py` | what the lamp would have handed its memory, in order: each answered line with its answer, what was looked up for it, what it was asked to keep, each note of the day |
| `exam_caller.rs` | asks the memory over the bus as `pai-mind` and `pai-act` do, and words what it finds by `pai-mind`'s own functions (built as an example of `pai-mind`) |
| `clock.c` | gives the unchanged program the log's wall clock |
| `mem.py`, `sit.py` | runs it, feeds it, asks it: `found.jsonl` |
| `try_mem.py` | the same with made-up lines |
| `answer.py` | the model's turn: `answers.jsonl` and `given.jsonl` |

`found.jsonl`, a line each: `id`, `q`, `now_ms`, `standing` (the last days and today as they stand before the talk at every line),
`thinking_back` (what it finds by the question's own words, as the talk is told when it looks back), `whose` (each line's number: played, typed ...),
`rows` and `standing_rows` (the log's ids behind them), `ms`; or `id`, `q`, `failed`.

Sitting 3, the same memory and beside the talk all that stood in the lamp's list of what happened: `entries.py` (each entry once, out of the log), `all_that_was.py` (table, meaning, search),
`exam_embed.rs` (the memory's own meaning model by itself); `at_that_time.py` is Sounds' and reads the time a question asks about.

Sitting 4, what the nights wrote in place of the entries: `by_night.py` writes it from the third sitting's own table, piece by piece and read a second time; search, limits, times, page and model stay the third's.

Sitting 5, sitting 4's way with what the lamp told itself it saw among the day's lines: `seeing.py` (hear-m2's, out of the log), `join.py` (into the third sitting's table); `by_night.py` and the search stay as they are.
