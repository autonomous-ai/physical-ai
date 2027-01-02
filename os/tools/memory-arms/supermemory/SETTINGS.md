# Supermemory's own server, v0.0.9, written before its first run with a real model (2 January 2027)

| | here | by its makers |
|---|---|---|
| version | `server-v0.0.9`, by its sum in `files.sha256` | the newest; asked by its API v5 |
| model | our Qwen, by `OPENAI_BASE_URL` and `OPENAI_MODEL` | their way for any server of OpenAI's form |
| embedding | `Xenova/bge-base-en-v1.5`, 768 numbers, inside it, by its sum | its default at home |
| what goes in | a talk is a document: `DATE:`, `CONVERSATION:`, then the lines; its `date` is the hour on the wall marked `Z` | the same in their measurement over long talks, `supermemoryai/memorybench` at `c43fa5dcd4`, `benchmarks/locomo/adapter.py`. *There a line is `who: text`; here its day and time stand before it, as every arm is told them* |
| what it is told of the record | `supportingContext`, their own words for LoCoMo turned from "two people" to "the people there"; where a talk has lines of `camera`, one sentence more: nobody said them, they tell what was seen; and with lines of `log` one that they tell what the lamp did or noticed itself | there |
| when memories are made | `dreaming: instant` | there, `configs/locomo.toml`. *Its plain default, `dynamic`, writes them some minutes later* |
| how | one talk after the other, the next once the last one's memories are written | there: "a later session can then be recorded as the older version of a fact" otherwise |
| search | `hybrid`, 30, with what each is linked to; least likeness 0.3, its default | there. *Its plain default is 10* |
| "today" | the question's own day, by the header `x-supermemory-reference-date` | there; not in their documentation, and they say so |
| told to the model | memories, then pieces of talks, each with its talk's day, the day it happened if that's another, and whether it still holds | there, `protocol/context.py` |
| its profile of a person | not asked for | not in their measurement over talks |
| reports to its maker | off, and no way out of the machine | |

**What isn't as it comes, and why**
- **With `SM_AT_ONCE=100`, for a record too long for one after the other:** so many talks go in together, oldest first, as their page on old records does it (`batch-ingest-historical-data`). At home
  the server looks for new talks once a minute, so one after the other is one a minute at best: 338 talks five hours and forty minutes, 2,369 a day and a half. *Six together took ten seconds.*
- The end of a talk's memories is read in the server's log: at home `dreamingStatus` isn't told.

**What to know of it**
- **Its source isn't public.** So it runs behind `shut.sb`: the broker's port, its own and the three of its inner engine (`3 * SM_PORT - 40000` and the two behind it) and no other program's, no name looked up outside, nothing read of home folders, other disks or `/tmp` but its own, nothing written elsewhere. The arm tries a name, a connection and a file beside it before it starts, and each has to be told as refused.
- Free up to 10,000 documents, for a single developer. Each run has its own store; the longest has 2,369.
- Its store is encrypted, so what is left of a word can't be counted in it; a talk can be taken out whole, a line can't.
- It says which talk something came from and not which line, so `ids` stays empty.
- Some 1.7 GB of memory, one more while it takes in. On the disk 0.9 GB for the program and its model, and the model once more in each store.

      supermemory/run.sh prepare SM
      SM_AT=SM SM_PORT=18940 SM_KEEP=STORE BENCH_MODEL=… BENCH_MODEL_URL=http://127.0.0.1:PORT/supermemory/v1 python3 -B bench.py RECORD OUT -- python3 -B arms/supermemory.py

`STORE/through.jsonl` says how far it is, without a word of the record. Stopped, the same line with a new OUT goes on behind the last talk, and gives a talk that had failed
once more. A question that was asked before gets what was found then, from `STORE/asked.jsonl`, as the store knows by now what came later; **that file holds people's words.**

*Tried to the end with a stand-in for the model (`stand_in.py`), which makes each line a memory: one after the other, six together, and stopped and gone on. On a Mac with Apple's chip; the program for Intel
is only checked by its sum.*
