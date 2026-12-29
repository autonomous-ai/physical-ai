# Days later, it still has it right

The MEMORY row "Days later, it still has it right" (#13091; a 10 is "Right 19 times in 20 about any day of the last
month, and it says so when it doesn't know"), counted on the memory side: what `pai-memory` (the built binary,
`--memory-days`) hands the mind for a question about a day. No LLM: whether the model then says it right is not here.

```sh
# from os/ of this branch; the cargo shim and rrun pick the build Mac (the Mac Studio first while it has room):
cargo build --locked --release -p pai-memory --bin pai-memory
~/lamp-rows/v2/rrun 'python3 -I tools/brain-counts/memory-days-later/days.py --binary target/release/pai-memory
  --model ~/models/minilm-l6-v2-models-2026-12-08 --out /tmp/days-minilm.json'
~/lamp-rows/v2/rrun 'python3 -I tools/brain-counts/memory-days-later/days.py --binary target/release/pai-memory
  --out /tmp/days-words.json'
python3 -I tools/brain-counts/memory-days-later/days.py --self-test   # the month, the questions, the scoring
```

`--model DIR` is the product's MiniLM; days.py gives memory `PAI_MEMORY_SEMANTIC_MODEL` and the two SHA-256s of
`os/deploy/product/pai-memory.service`, and the run is void unless the start line says `semantic backend=local`.
Without `--model` memory says it has no model and serves by words and names. It writes only `--out` and one temp
folder under `/tmp`, which it removes. The day boundary is `--utc-offset-minutes 0`; the run is void if the UTC day
changes during it.

## How the mind asks

A question about a day is answered with the model's `recall` function (`os/crates/mind/src/remembered.rs` `tool`,
`asked_for`: `words`, `from`, `to`, days `YYYY-MM-DD`, at most 14). pai-mind turns it into memory's `recall`
(`os/crates/mind/src/bus_door.rs` `recall_ask`): `with_room`, `fused`, `limit` 200 (`RECALL_ENTRIES`), `max_bytes`
32768 (`RECALL_BYTES`), `recall_v2`, `stem`, `told_first`, `person` when the lamp knows who speaks, `query` when the
model gave words, `day_from`/`day_to` when it gave days. With words, `found_for` asks once with `words_first` and
again without; the second answer is what is handed over. Each handed entry is a kept thing or an exchange with words
(`recalled_line`); none at all and the model is told `nothing_found` (`remembered.rs` `told`). days.py sends exactly
these asks and scores the second answer.

The day a question names ("on Tuesday", "last week") is worked out here, as the model does from the date and the
`day` tool it is told: a wrong date from the model is not counted.

## What is planted

An invented month (`month()`): the 30 days before today, three invented people (`p-a1…` Orla, `p-b2…` Bram, `p-c3…`
Cyrus) and the room (no person). On each day each of the four says one thing of that day only ("I mended the brass
kite under the bridge") and ten everyday lines about three topics everyone keeps coming back to (kayak, violin,
greenhouse): 44 exchanges a day. Each person also has a thing kept on 3 days. Nobody says anything on 3 days (11, 18
and 25 days ago). Nine old things, kept (6) or said (3) 21 to 29 days ago, each person one on each topic; the chatter
of the days after mentions each topic 240 to 275 times, more than the 200 entries pai-mind takes (#9762: older kept
things crowded out by newer, weaker matches). 1,206 lines, all invented.

## The questions, by kind

Each dated question is asked twice per asker (Orla, Bram, Cyrus, the room): with no words ("what did I tell you on
…?", "what happened on …?"), and with the words of one thing of those days (a day with nothing: words said on another
day).

| Kind | Days | Right means | Bar |
|---|---|---|---|
| yesterday | 1 day back | every planted thing of that asker that day (its own thing, a kept one, an old one) is handed over, and nothing from another day | 19 in 20 (95%) |
| days_3_7 | 3 to 7 days back | as yesterday | 95% |
| days_8_30 | 8 to 30 days back (not the empty days) | as yesterday | 95% |
| weekday | "on Monday" … "on Sunday": the last one before yesterday (2 to 8 days back) | as yesterday | 95% |
| week | four 7-day spans (1-7, 8-14, 15-21, 22-28 days back) | as yesterday, for every day of the span | 95% |
| nothing | the 3 days nobody spoke | nothing at all is handed over, so the model is told `nothing_found` | 95% |
| older_after_newer | no days (a month is more than 14): the words of an old thing, asked by its person | the old thing is handed over | 95% |

"Nothing from another day": pai-mind writes each entry under its own day, but a day's question answered with lines
of other days next to it is how a wrong day gets told as that day; any entry outside the asked days is a miss.

## What this does not cover

- The model: whether it picks the right date, asks with words or not, and says the right thing from what it is
  handed. That needs the relay key (#13091 "Blocked by").
- `memory/week` and `memory/today`, the pages the mind has before every line (the last seven days as memory wrote
  them down): they live only on the bus (see `../memory-same/README.md`), so "yesterday" here is only the `recall`
  path, not the page that also carries it.
- The nightly summaries, tiers and chapters: the month is planted in one go, no night passes.
- Built and run on macOS (the Mac Studio), not a lamp's Linux on ARM.

## Result, 29 Dec 2026 (Mac Studio, macOS)

`pai-memory` of `first/brain-v3` `7de9657a9b`, built through the cargo shim on the Mac Studio
(`leo@mac-studio-robots.local`). With the model: MiniLM `minilm-l6-v2-models-2026-12-08` (SHA-256s checked), start
line `semantic backend=local`. 1,206 lines planted, 329 questions. "Most handed" is the largest handover of the kind
(pai-mind's cap is 200 entries, 32 KiB).

| Kind | Words and names (no model) | With MiniLM | Most handed | Bar |
|---|---|---|---|---|
| yesterday | 8 of 8 | 8 of 8 | 22 entries | met |
| days_3_7 | 40 of 40 | 40 of 40 | 22 | met |
| days_8_30 | 160 of 160 | 160 of 160 | 23 | met |
| weekday | 56 of 56 | 56 of 56 | 23 | met |
| week | 32 of 32 | 32 of 32 | 155 (21 KB) | met |
| nothing | 24 of 24 | 24 of 24 | 0 | met |
| older_after_newer | 9 of 9 | 9 of 9 | 200 (the cap; 26-28 KB) | met |

No misses. A day's own things, its kept things and its old ones came back on every day of the month and from every
asker; no entry from outside the asked days came with them; the three silent days handed over nothing. The nine old
things each came back past 240-275 newer, weaker mentions of the same word that filled the handover to its 200 entries:
the #9762 cause does not show at this head, by words or by meaning.

What this does not say: the 7 of 10 asked by hand on the lamp (8088014649) lost its points after memory, or in a
question this month does not hold (a span over 14 days, an asker the eyes did not place, the week page).
