# Requests during speech and dance on build 4-m

[Build](https://github.com/autonomous-ai/physical-ai/actions/runs/51869579775) · [Counted plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51871666409) · [One row per recording](plays.csv)

All 80 asks arrived once within 100 ms and got one successful answer. A separate comparison confirmed that the sender and receiver saw identical bytes in each of the 80 requests and 40 search replies.

| Request | During | Passed | Median delivery | Slowest delivery | Latest progress announcement | Latest answer |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `tasks/request` | Speech | 20/20 | 6.819 ms | 21.764 ms | 22.377 ms | 3,086.108 ms |
| `tasks/request` | Dance | 20/20 | 7.806 ms | 20.458 ms | 20.831 ms | 3,092.756 ms |
| `search/ask` | Speech | 20/20 | 0.044 ms | 0.076 ms | — | 4.362 ms |
| `search/ask` | Dance | 20/20 | 0.046 ms | 0.077 ms | — | 4.604 ms |

The requests began 3.30–6.45 seconds into the observed activity. Each task produced a single work ID and a successful `did` outcome. Each search returned the expected page to the caller.

## What was running

The [build branch](https://github.com/autonomous-ai/physical-ai/compare/c2dbd01bae64119c754750444d89f51e8516ea36...3650a32ad102394fd7b5009ece47404facc5df15) changes only the CI workflow. It builds the virtual lamp and `pai-search` from `first/build-4-m` at `c2dbd01bae`. Four Ubuntu x64 workers each ran 20 fresh lamps in sequence. The [four pilots](https://github.com/autonomous-ai/physical-ai/actions/runs/51871387842) do not count.

[Each play](../play-ask.py) cues one thought during an answer about the sea or during a dance. The request varies with the seed, as do the turn that makes the request and the time of the cue. Each topic has ten plays with `dance_529` and ten with `dance_body_wave`. The test checks the whole interval from send to receipt against `voice/state` speaking or the named act's `act/progress` start and completion.

The models and voice are scripted. The running `pai-thought` program sends the requests. The simulator's [task handler](../../../crates/sim/src/tasks/run.rs#L175-L226) does the work of `pai-tasks` in these plays. [The search service](../../../crates/search/src/main.rs#L133-L186) runs against the bus tests' [local page](../play.py#L158-L170). These are virtual bus measurements. They do not measure a physical speaker, a real computer job or an internet search.

## How to read the times

[The checker](../check-ask.py) follows Linux system calls with `strace`. It records the first send and **every** completed receive at the intended process. A receive may already be waiting when the sender writes, so its completion time is the entry stamp plus the duration. Tracing adds scheduling overhead.

- `arrival_ms` runs from send to completed receipt. A pass requires exactly one matching delivery in 0–100 ms, with the same source, boot, sequence and payload.
- For tasks, `ack_ms` runs to publication of progress with the ask ID. Repeated progress for the same work counts as one work ID. [Thought reads this saved state](../../../crates/thought/src/main.rs#L482-L490). `answer_ms` runs to the one work end (`status: done`) on `act/progress` received by thought for that ask. The simulator was set to run the task for three seconds.
- For search, `answer_ms` runs to the reply received by thought. The address must match the ask, and the answer must contain the expected page. The 100 ms limit applies to delivery of the request.
- `elapsed_ms` measures how far into the observed speech or dance the request was sent. `active_from_us`, `sent_us` and `active_to_us` are absolute timestamps on that play's worker.

## Recheck

Extract the four counted artifacts into separate folders named `plays-0` through `plays-3` under one directory. Run from this directory with Python 3.12. [compare.py](compare.py) replays the checker, verifies the CI verdicts, and separately compares the raw send and receive bytes and timestamps. It checks for seeds 1–80 and 20 plays in each group.

```sh
python3 -I compare.py /path/to/extracted/recordings plays.csv
```
