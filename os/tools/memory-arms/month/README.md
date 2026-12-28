# A made-up month, asked through the talk's own request

What stands behind the row "It remembers what you told it", counted on 26 December 2026.
Everything here is invented: 8,007 lines of three people who don't exist, 60 questions with
their answer (`rule.key`), and 40 questions about who is who (`whose.jsonl`, without answers).

| Row | What it is | Told in comment |
|---|---|---|
| 94 of 120 | the 60 twice, each with the asker's own list alone: `lists/each-*` 48, `lists/who-*` 46 | 8079846915 |
| 96 of 120 | the 60 twice with one list of the room, 48 and 48 | 8078996734 |

- **Head:** `pai-memory` built at `3b27542445`; the list's words as in `0f0dd87b45` (`mirror/one-list`).
- **Model:** the talk's own, not thinking, temperature as in `request.json`, two rounds at most.
- **What it is not:** the running lamp. `request.json` is the talk's request of 26 December, with its
  functions of then. `talk.py` puts the days and the list in as `pai-mind` did, and calls `pai-memory` itself.
- **Judging is not in here.** hear-m2 judged each answer blind against its key, then read all by hand.

## Run it

`pai-memory` needs its meaning model and the tokenizer, both pinned in `os/deploy/product/models.json`.

```sh
cd os/tools/memory-arms
export PAI_MEMORY=…/pai-memory PAI_MEMORY_SEMANTIC=on PAI_MEMORY_SEMANTIC_MODEL=FOLDER \
  PAI_MEMORY_SEMANTIC_MODEL_SHA256=… PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256=…   # model.onnx, tokenizer.json
python3 -B broker.py 18788 calls.jsonl &     # holds the key; its settings are in the README above
EACH=month/lists/each- SIDES=one ASK_ENTRIES=1 \
  WHY_DAYS="days are YYYY-MM-DD, oldest first, at most 14 of them" \
  python3 -B month/talk.py http://127.0.0.1:18788/v1 month/request.json EMPTY_FOLDER out.json 900
```

- Without any model: `DRY=1` before it loads the month, builds the 60 requests and stops. Tried so on
  28 December from this folder: a good minute without the meaning model. The 40 can't be tried dry.
- The 40: `QUESTIONS=month/whose.jsonl`. No list: `SIDES=as_is`.
- With the meaning model the month takes some six minutes to load; a line's vector takes that long.
- A list anew: `WHO=nerys TELL=1 python3 -B month/learn.py URL month/list-prompt-who.md NEW.json 2359`
  (the last word is when to stop, UTC). Without `TELL`: `list-prompt.md`.
