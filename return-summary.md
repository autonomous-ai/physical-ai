# Returning to news on the virtual lamp

[Runtime 34ee416f0](https://github.com/autonomous-ai/physical-ai/tree/34ee416f0199cea9e41eeaa330026d35a34dad2b)
extends `first/build-5-c` (ae26488d0). The [Linux build](https://github.com/autonomous-ai/physical-ai/actions/runs/51879629810)
used identical Rust sources at 33c45a33c, before the documentation commit.
[Scene plan and workflow](https://github.com/autonomous-ai/physical-ai/tree/9496e80bd94296bb1a5f39206fcd5ee822c5d8e2)
and [the four recording archives](https://github.com/autonomous-ai/physical-ai/actions/runs/51881326462)
are separate from the runtime change.

**20 of 20 passed, five in each case.** The 20 plays included 25 returns because each visitor play included
the requester coming back as well. All 25 returns had one completed turn each. The 15 jobs and five timers
cleared after their respective turns finished. See the [per-scene table](return-table.md).

## What a pass means

Each seed ran once at normal speed. The same model scripts saw the programs’ actual prompts in all 20 scenes.
The model for thinking proposes a greeting on recognition after an absence unless the talker has the turn.
The talk model combines the greeting and news only when it gets the listener's return and the corresponding items.
The simulated job was started by speech. Its completion came through the simulator's task service. The timer was set by speech
and came due through the scheduler. These plays check routing and delivery with scripted models, simulated people,
a simulated task runner and a simulated voice. They cannot establish a live model's choice of words or test a physical lamp.

- **News** requires a finished job waiting while the requester is away, one greeting with the result and a cleared job.
- **Two** adds a tea timer. The lamp was muted while it came due and unmuted 1.5 s after the return.
  Both items must clear after one reply.
- **None** requires one ordinary greeting. There is no job or timer.
- **Visitor** requires a different known person to hear only a greeting. The requester returns 21 s later,
  after the visitor has left. Only then can the result be spoken or cleared.

The recorder covers 16 s after the requester's return. Checks include the two model prompts, all spoken lines after
departure, matching successful `say` and `talk` outcomes, and the job and timer states. The single news turn is recorded
on `voice/said` and `voice/line`. A standalone greeting appears as an exact `voice/line` with a matching voice outcome.
A silent check of whether a second item was heard does not count as another spoken turn.

## Recount

Unpack each archive under its own folder named `plays-0` through `plays-3`. From this evidence branch run
`python3 os/tools/brain-v3-acceptance/recount-return.py PATH_TO_PLAYS`. It checks all 20 recordings and writes
`return-table.md`. In the table, job, timer, speech and finish references are the `n` values in each `rec.jsonl`.
Arrival times come from the scene. The two speech times in visitor rows are relative to the visitor and requester
arrivals respectively. The job durations for successive groups of four seeds were 20, 28, 40, 52 and 67 seconds.
