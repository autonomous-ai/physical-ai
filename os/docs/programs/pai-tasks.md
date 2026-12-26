# `pai-tasks`: the agents: long work

## What it owns

When a [scheduled skill](../schedule.md#running-a-skill-at-a-time-someone-asks-for) is due, it reads the instruction privately and acknowledges it once the task is saved.

It hands long work to an agent, such as a coding agent on the person's computer or the lamp's own, and follows it to the end.

- **The person's yes:** work is prepared first, and starts only after a fresh yes. A yes that comes through `pai-act` is checked here against `pai-mind`'s verdict.
- **One start:** the start is saved before it is sent, so a restart never sends the same work twice.
- **What is known of the work:** what the agent did, asked and answered, and what the person was told.
- **The agent's part of a skill:** the steps of a skill that need an agent, kept inside limits.
- **A tidy when the room is empty:** it asks a model for the person's routines, for the lamp's memory.

## What it never does

- It doesn't decide that work is wanted, or word it: `pai-mind` does.
- It doesn't say the news aloud: `pai-voice` does.
- It doesn't do a quick look on the web: `pai-search` does.
- It doesn't keep a reminder: `pai-schedule` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/verdict` | kept | `pai-mind` |
| `gate/hold` | kept | `pai-gate` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `schedule/due` | – | `pai-schedule` |
| `tasks/request` | event | `pai-mind`, `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `brain/calls` | – | no program |
| `brain/config` | – | no program |
| `brain/cut` | – | no program |
| `brain/reply` | – | no program |
| `brain/run` | – | no program |
| `brain/turn` | – | no program |
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `skills/tasks` | – | `pai-peek` |
| `tasks/approvals` | – | no program |
| `tasks/engines` | – | no program |
| `tasks/progress` | kept | `pai-act`, `pai-control`, `pai-mind`, `pai-thought`, `pai-world` |
| `tasks/sign_in` | kept | `pai-thought`, `pai-world` |
| `tasks/status` | – | `pai-control`, `pai-peek`, `pai-voice`, `pai-world` |
| `tasks/step` | – | `pai-control`, `pai-peek` |

## Asks

| It answers | Asked by |
|---|---|
| `tasks/prepare` | `pai-act`, `pai-cloud`, `pai-control`; not yet: `pai-mind` |
| `tasks/run` | `pai-act`, `pai-cloud`, `pai-control`; not yet: `pai-mind` |
| `tasks/status` | `pai-act`, `pai-cloud`, `pai-control`; not yet: `pai-mind` |

| It asks | Answered by |
|---|---|
| `memory/routines` | `pai-memory` |
| `schedule/call` | `pai-schedule` |
| `skills/open` | `pai-skills` |

## Its code and tests

- **Code:** `os/crates/tasks`
- **On a lamp:** `os/deploy/product/pai-tasks.service`
- **Tests:** beside the code and in `os/crates/tasks/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-tasks`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `idle-shift`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `task`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 319 fixed rules here and marked 80 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| How long a task's spoken answer is (`TELL_LINE`, and the 800 and 1,200 characters in `guidance_for`) | The agent's answer reaches the brain as a fact, and the brain words it |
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
