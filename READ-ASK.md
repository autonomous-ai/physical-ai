READ ASK 801fffea80 · lampOS PM for the thought reviewer · #12964 · mirror/thought-finished

Please review the link between a job, its outcome and its age in the current prompt. Adds no rule.

## What build 3 told the model

I captured the scripted model's input on `c7d7b0bfb4` with the existing storm example and a task outcome at 13 s. The first moment after the end already said `0 s ago, your act: task be a storm (did, your ask)`. Three seconds later the current moment had no such line. History grouped the start and end under `At 09:32 on Tuesday, 4 moments alike`. It gave the minute and the result. It lost the age of that particular end.

The earlier [seed 56 recording on build 3-g](https://github.com/autonomous-ai/physical-ai/actions/runs/51835181830) shows why that matters. At the second knock the picture said `a task ended 2 s ago`. The task words were in history. The world tracks a change in the count of jobs, so that age has no job identity. The scripted model was instructed to repeat. Those six repeat starts prove the task service accepts repeats after completion. They cannot establish how a live model would decide.

## What changed

The first moment still gives the end once. At 16 s the prompt now also identifies which work ended three seconds earlier.

```text
Last work ended 3 s ago, your act: task be a storm (did, your ask, act-it-out).
```

[Thought reads the outcome](os/crates/thought/src/main.rs#L372) and [uses the existing event history](os/crates/thought/src/stream.rs#L1669). A skill name comes from the matching ask on `tasks/progress` when available. Ordinary jobs can be identified only as jobs when the bus supplies no skill or own words. A person's goal, note and identity stay private. No new storage, bus call, model call, timer, cap or change to task admission.

## Checks on Mac 1

The new three-second assertion failed on the original prompt and passed after the change. [The test](os/crates/thought/src/tests.rs#L1636) covers the first end, a later refusal, another person's interrupted skill, the age of that cut, private words, and forgetting. A dropped request leaves the previous end intact. The extra line stays out of history.

From `os/`, `cargo fmt --all --check`, `cargo clippy --locked -p pai-thought --all-targets -- -D warnings` and `cargo test --locked -p pai-thought` passed. All 194 tests passed. Linux, ARM64, lamp hardware and live-model repeat frequency remain unmeasured.
