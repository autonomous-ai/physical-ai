# memory-journal

Counts the MEMORY rows from a real lamp's journal: #13094 `pai-memory`, #13097 `memory/recall`,
#13098 `memory/people/`, #13099 `memory/week`, #13100 `memory/today`.

```sh
ssh <lamp> 'journalctl -u "pai-*" --since "YYYY-MM-DD HH:MM" -o short-iso-precise' | python3 -I score.py
python3 -I score.py --self-test   # an invented journal, no lamp needed
```

Use `-o short-iso-precise`: with `short-iso` (whole seconds) "before the first word" gives a
second of slack. Pipe straight in; don't keep the raw journal.

**Privacy.** It prints counts, codes and times only. Each line is matched against fixed shapes,
and only ids, numbers and codes are taken from it. Nothing anyone said or the lamp said is
printed or kept. The parsed lines, with file:line on `first/brain-v3`, are listed at the top of
`score.py`.

## Bars (each issue's "A 10 is")

- **pai-memory (#13094):** keeps what matters for good, finds it in half a second, and really
  forgets. Counted here: every answered turn had memory asked before its first word (n of n),
  every answered turn with words kept, a recall under 500 ms at p90, 0 refusals or timeouts.
- **memory/recall, /people/, /week, /today (#13097-#13100):** the right program publishes it,
  every program that needs it reads it and no other does, and no message is lost. Counted here:
  0 bus drops, 0 wrong-writer refusals, 0 page errors in the mind. For today there is also the
  board's "the same line up to twelve times a minute in an empty room".

## What each number means

| Number | From | Meaning |
|---|---|---|
| answered turns | `pai-mind: line L: ENDED; first words N ms` | heard lines the lamp started speaking an answer to (first words not `none`), one per line id |
| memory asked for the line | `pai-mind: memory for L: ...`, else a `pai-memory: recall` op | a line with words logs `memory for L` (mind/src/bus_door.rs:1907); a line with no words asks only the whole recall (:1922) and logs nothing in the mind, so for it an unpaired `recall` op between the line's arrival and its first word counts as asked |
| before the first word | the same lines | the recall's journal time is at or before the time the line came plus `first words` ms |
| spoken by itself | `pai-mind: decision D for C: said true` | decisions said whose cause is no answered heard line (moments, repairs) |
| quiet by code | the same line, `said false` | decisions that said nothing, by the contract's quiet code |
| kept | `pai-memory: OP person=.. ok` | `append`/`append_linked`/`keep`/`remember`/`correct`/`asked`/`remember_app_fact` that were not refused, out of the answered turns **with words** (those with a `memory for L`). A line with no words is never kept, by design (mind/src/lib.rs:3636) |
| store ops | the same line | every store op by name, ok or refused |
| refused, errors/timeouts | `refused error=CODE`, `memory service reply failed`, `did not finish its request in time` | pai-memory refusals by op:code, service failures and dropped clients |
| recall by words / whole | `memory for L: by words N ms, second answer X after N ms` | the words-only answer's time, the whole (words + meaning) answer's time, p50/p90/max, and how the second answer ended (there, refused, not there = timeout) |
| bus drops | `pai-bus: drops topic=memory/... subscriber=S dropped=N` | messages on memory/today, /week, /people lost to a slow reader |
| bus refusals | `pai-bus: memory/...: a message from .. refused` | a wrong program published on the topic |

**Not in the journal.** No program writes a line for each memory/today, /week or /people
message published or read. So who published it, who read it, how many and how late, and how
often the same today line came, can't be counted from the journal. Use `os/tools/bus-count` on
the lamp's bus record for those. The recall row's "every reader" has the same gap. Only drops
and refusals reach the journal.

## Kai (lamp-52e6, Brain v3 44153c77ed), read-only

Asked for `--since 2026-12-28 08:00`. The journal's first pai-* line in that window is
2026-12-29 08:30:01. Window 2026-12-29 08:30:01 .. 10:44:21 +0700, short-iso-precise.

- pai-memory: 7 answered turns (all `whole`). Memory asked before the first word in 7 of 7:
  3 lines with words (`memory for L`), 4 with no words (the whole recall only). Kept 3 (`append`)
  of 3 answered turns with words. 14 spoken by itself. Quiet: asked_before 6,
  others_are_talking 5, the_talks 5, superseded 2, already_said 1. Store ops: recall 104,
  said_by 27, append 3, nightly_* 4. 0 refused, 0 service errors, 0 timeouts.
- memory/recall: n=50. By words p50 86, p90 158, max 204 ms. Whole p50 182, p90 311, max 325 ms.
  Second answer there 50 of 50.
- memory/today, /week, /people: 0 drops, 0 wrong-writer refusals, 0 mind page errors.
  Published, read and repeat counts: not in the journal.
