# `pai-tasks`: runs longer jobs and reports their progress

## What it owns

When a [scheduled skill](../schedule.md#running-a-skill-at-a-time-someone-asks-for) is due, it reads the instruction privately and acknowledges it once the task is saved.

It hands long work to an agent, such as a coding agent on the person's computer or the lamp's own, and follows it to the end.

- **The person's yes:** work is prepared first, and starts only after a fresh yes. A yes that comes through `pai-act` is checked here against `pai-mind`'s verdict.
- **One start:** the start is saved before it is sent, so a restart never sends the same work twice.
- **What is known of the work:** what the agent did, asked and answered, and what the person was told.
- **The agent's part of a skill:** the steps of a skill that need an agent, kept inside limits.
- **A tidy when the room is empty:** it asks a model for the person's routines, for the lamp's memory.

The `tasks/` service list includes operations available only with app support or an answering port enabled.

## What it never does

- It doesn't decide that work is wanted, or word it: `pai-mind` does.
- It doesn't say the news aloud: `pai-speak` does.
- It doesn't do a quick look on the web: `pai-search` does.
- It doesn't keep a reminder: `pai-schedule` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `call/verdict` | kept | `pai-mind` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `schedule/due` | – | `pai-schedule` |
| `tasks/request` | event | `pai-mind`, `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/tasks` | – | `pai-act`, `pai-mind`, `pai-thought`, `pai-world` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `agent/step` | – | `pai-bridge`, `pai-control`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `skills/tasks` | – | `pai-world` |
| `tasks/engines` | – | `pai-world` |
| `tasks/progress` | kept | `pai-act`, `pai-control`, `pai-mind`, `pai-thought`, `pai-world` |
| `tasks/sign_in` | kept | `pai-thought`, `pai-world` |
| `tasks/status` | – | `lamp-update`, `pai-control`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `tasks/ack_speech` | – |
| `tasks/answer` | – |
| `tasks/answer_ask` | `pai-act` |
| `tasks/app_engine_default` | `pai-cloud` |
| `tasks/app_engine_default_state` | `lamp-update`, `pai-cloud` |
| `tasks/ask_person` | `pai-control` |
| `tasks/asked` | `pai-control` |
| `tasks/cancel` | – |
| `tasks/claim_speech` | – |
| `tasks/forget_sessions` | `pai-mind` |
| `tasks/get_observation` | `pai-mind` |
| `tasks/get_progress` | – |
| `tasks/get_task` | `pai-act` |
| `tasks/list` | – |
| `tasks/observe` | – |
| `tasks/prepare` | – |
| `tasks/read` | `pai-mind` |
| `tasks/remote_default` | `pai-act` |
| `tasks/remote_default_clear` | `pai-act` |
| `tasks/run` | – |
| `tasks/session` | – |
| `tasks/sign_in_confirm` | `pai-act` |
| `tasks/sign_in_start` | `pai-act` |
| `tasks/sign_in_state` | `pai-act` |
| `tasks/status` | `pai-act`, `pai-control` |
| `tasks/stop` | `pai-act` |
| `tasks/targets` | `pai-act`, `pai-control`, `pai-mind` |
| `tasks/tasks_now` | `pai-act` |
| `tasks/told` | – |
| `tasks/work` | – |
| `tasks/work_list` | – |
| `tasks/work_told` | `pai-mind` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `memory/routines` | `pai-memory` |
| `schedule/call` | `pai-schedule` |
| `skills/open` | `pai-skills` |

## Its code and tests

- Start in [`os/crates/tasks/src/main.rs`](../../../os/crates/tasks/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-tasks.service`
- **Tests:** beside the code and in `os/crates/tasks/tests`
- From `os/` run `cargo test --locked -p pai-tasks --lib bus_tasks::`.
- **Scenes that check a topic it writes:** `act-two-marks`, `door-phone`, `door-said`, `light-at-its-lowest`, `news-on-the-phone`, `skill-light-out`, `story-talked-into`, `task-long`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `thought-skill-twice`, `warning-talked-into`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 319 fixed rules here and marked 80 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| How long a skill's spoken answer is (`TELL_LINE`) | The agent's answer reaches the brain as a fact, and the brain words it |
| A result can be said for 10 min only (`SPEECH_AGE_MS`) | It comes with its age |
| An answer is told only after a second look 10 s later (`WATCH_CONFIRM_MS`) | The fault under it: a turn that waits for its own background work reads as idle |
| An answer not yet told loses its session after 60 s (`UNTOLD_CLOSE_MS`) | It closes when the answer was told |
| A skill's agent that stops to ask something is ended as failed (`ended_as`) | The question goes to the person, through the brain |
| A watch's answer is read from its first word, "holds:" or a dash (`WATCH_LINE`) | A typed result: holds, doesn't, or can't tell |

## Run it alone

`alone.sh` doesn't take this program, because it needs an agent. Without a lamp, three things work:

- **Its tests,** from `os/`: `cargo test --locked -p pai-tasks`. They need no agent.
- **The real program on the virtual lamp:** `pai-sim run DIR --brain --agent`. It needs the developer's own relay key; without one, the stand-in below answers.
- **A stand-in:** `pai-sim run DIR --brain --tasks`. It is a part of `pai-sim` that answers like this program, with two scripted steps. None of this crate's code runs. Use it to test the programs that ask.

With either `pai-sim` line, see what is said, where `DIR` is the lamp's folder:

    pai-bus --root DIR/bus tap tasks/status

The acceptance scene uses the stand-in, so it tests the asking side (`pai-mind`), not this crate:

    python3 os/tools/brain-v3-acceptance/run-scene.py task

[simulator-lamp.md](../simulator-lamp.md), "Who starts each part", has the details.

## Start reading here

- `os/crates/tasks/src/engine.rs`: the rules of a piece of work, from prepared to told. `handle` takes a request; `begin_launch` and `finish_launch` are the one start.
- `os/crates/tasks/src/runtime/bus_tasks.rs` and `os/crates/tasks/src/runtime/bus_yes.rs`: what the other programs ask, and how a yes is checked.
- `os/crates/tasks/src/harness.rs`: agents on the person's computers.
- `os/crates/tasks/src/direct.rs` and `os/crates/tasks/src/one_session.rs`: the lamp's own agent, and its one kept conversation.
- The long pages: [tasks.md](../tasks.md) and [tasks-contract.md](../tasks-contract.md).
