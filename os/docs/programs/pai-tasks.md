# `pai-tasks`: the agents: long work

## What it owns

It hands long work to an agent, such as a coding agent on the person's computer or the lamp's own, and follows it to the end.

- **The person's yes:** work is prepared first, and starts only after a fresh yes. A yes that comes through `pai-act` is checked here against `pai-call`'s verdict.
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
| `call/verdict` | kept | `pai-call` |
| `gate/hold` (the design's; not seen in the code) | kept | `pai-gate` |
| `mood/state` | kept | `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `brain/calls` | – | no program |
| `brain/config` | – | no program |
| `brain/cut` | – | no program |
| `brain/events` | – | `pai-voice` |
| `brain/reply` | – | no program |
| `brain/run` | – | no program |
| `brain/turn` | – | no program |
| `robot/outcome` | event | `pai-act`, `pai-call`, `pai-learn`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `skills/tasks` | – | `pai-peek` |
| `tasks/approvals` | – | no program |
| `tasks/engines` | – | no program |
| `tasks/status` | – | `pai-control`, `pai-peek`, `pai-skills`, `pai-voice`, `pai-world` |
| `tasks/step` | – | `pai-control`, `pai-peek` |

## Asks

| It answers | Asked by |
|---|---|
| `tasks/prepare` | `pai-cloud`, `pai-control`, `pai-mind`; not yet: `pai-act` |
| `tasks/run` | `pai-cloud`, `pai-control`, `pai-mind`; not yet: `pai-act` |
| `tasks/status` | `pai-cloud`, `pai-control`, `pai-mind`; not yet: `pai-act` |

| It asks | Answered by |
|---|---|
| `memory/routines` | `pai-memory` |

## Its code and tests

- **Code:** `os/crates/tasks`
- **On a lamp:** `os/deploy/product/pai-tasks.service`
- **Tests:** beside the code and in `os/crates/tasks/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-tasks`
- **Scenes that check a topic it writes:** `act-turns`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `reminder`, `task`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-welcome`

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

**Look at these first** (my reading of the code, not a ruling; [design-rules.md](../design-rules.md) has the ruling):

- `ALONE_FOR`, 15 min, and `AGAIN_AFTER_MS`, 20 h: when the person's routines are tidied.
- `KEPT_MS`, 12 h: a record of work with no change for this long goes.
- `WATCH_AT_MOST_MS`, 24 h: how long it keeps looking at one piece of work.

The person's yes is not one of these: it is a promise to the person, and stays.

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
