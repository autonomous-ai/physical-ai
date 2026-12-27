# `pai-tasks`: the agents: long work

## What it owns

It hands long work to an agent, such as a coding agent on the person's computer or the lamp's own, and follows it to the end.

- **The person's yes:** the line that asked for the work is the yes, so work from `pai-mind` starts without a second question. A skill `pai-thought` asks for in answer to a line counts as the person's only if `call/verdict` says that line was for the lamp. Signing a person's computer in does ask first, and that answer is checked here against the same verdict.
- **One start:** the start is saved before it is sent, so a restart never sends the same work twice.
- **What is known of the work:** what the agent did, asked and answered, and what the person was told.
- **Its part of a skill:** a skill's page and the steps that need an agent, and a skill's own script, which it runs without one. All are kept inside limits.
- **A skill at a set time:** when a [scheduled skill](../schedule.md#running-a-skill-at-a-time-someone-asks-for) is due, it reads the instruction privately and acknowledges it once the task is saved, or once `pai-act` has taken a skill that has steps of its own.
- **A tidy when the room is empty:** it asks a model for the person's routines, for the lamp's memory.

## What it never does

- It doesn't decide that work is wanted: `pai-mind` does, and `pai-thought` for a skill.
- It doesn't say the news aloud: `pai-mind` words it, and `pai-speak` says it.
- It doesn't do a quick look on the web: `pai-search` does.
- It doesn't keep a reminder: `pai-schedule` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/verdict` | kept | `pai-mind` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `schedule/due` | – | `pai-schedule` |
| `tasks/request` | event | `pai-mind`, `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `agent/step` | – | `pai-control` |
| `skills/tasks` | – | no program |
| `tasks/engines` | – | no program |
| `tasks/progress` | kept | `pai-act`, `pai-control`, `pai-mind`, `pai-thought`, `pai-world` |
| `tasks/sign_in` | kept | `pai-thought`, `pai-world` |
| `tasks/status` | – | `pai-control`, `pai-voice`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `tasks/run` | `pai-act`, `pai-cloud`, `pai-control` |
| `tasks/stop` | `pai-act`, `pai-cloud`, `pai-control` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `memory/routines` | `pai-memory` |
| `schedule/call` | `pai-schedule` |
| `skills/open` | `pai-skills` |

## Its code and tests

- **Code:** `os/crates/tasks`
- **On a lamp:** `os/deploy/product/pai-tasks.service`
- **Tests:** beside the code and in `os/crates/tasks/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-tasks`
- **Scenes that check a topic it writes:** `act-two-marks`, `light-at-its-lowest`, `task-long`, `task-long-talk`, `thought-gave-way`, `thought-skill-twice`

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
- **A stand-in:** `pai-sim run DIR --brain --tasks`. It is a part of `pai-sim` that answers like this program, with one scripted tool step. None of this crate's code runs. Use it to test the programs that ask.

With either `pai-sim` line, see what is said, where `DIR` is the lamp's folder:

    pai-bus --root DIR/bus tap tasks/status

The acceptance scene uses the stand-in, so it tests the asking side (`pai-mind`), not this crate:

    python3 os/tools/brain-v3-acceptance/run-scene.py task

[simulator-lamp.md](../simulator-lamp.md), "Who starts each part", has the details.

## Start reading here

- `os/crates/tasks/src/engine.rs`: the rules of a piece of work, from prepared to told. `handle` takes a request; `begin_launch` and `finish_launch` are the one start.
- `os/crates/tasks/src/runtime/bus_tasks.rs` and `os/crates/tasks/src/runtime/bus_yes.rs`: what the other programs ask, and how the answer to a sign-in is checked.
- `os/crates/tasks/src/harness.rs`: agents on the person's computers.
- `os/crates/tasks/src/direct.rs` and `os/crates/tasks/src/one_session.rs`: the lamp's own agent, and its one kept conversation.
- The long pages: [tasks.md](../tasks.md) and [tasks-contract.md](../tasks-contract.md).
