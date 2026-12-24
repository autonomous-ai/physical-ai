# `pai-learn`: what happened next

## What it owns

It has two jobs, both about what happened after.

- **The notes.** For each act of the lamp, one note on `learn/notes` of what the person did next: `cut_in`, `left`, `repeated` or `went_on`. It watches for 10 s, and the first of these to happen wins.
- **The list.** When nobody has talked for a while, it asks a model for a short list of who the people are and what they like, from the new talk and today's notes. `pai-memory` keeps it as the `learned` page.

`corrected` and `thanked` are in the message, but nothing says them yet: they need the words, and [brain-v3.md](../brain-v3.md) is ahead of the code here.

## What it never does

- It does not change what the lamp does. `pai-thought` reads the notes and decides.
- It does not judge whether a line was said to the lamp. That is `pai-call`.
- It does not store the talk or the list. That is `pai-memory`.
- It does not say how an act ended. Each actor does, on `robot/outcome` (`pai-world` still does it for some).

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/verdict` | kept | `pai-call` |
| `hearing/line` | event | `pai-voice` |
| `mind/decision` (not yet) | event | `pai-mind` |
| `mind/thread` (not yet) | kept | not yet: `pai-mind` |
| `mind/turn` (the design's; not seen in the code) | event | by the design, not seen in the code: `pai-mind` |
| `policy/decisions` (the design's; not seen in the code) | event | `pai-act`; not yet: `pai-choice` |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `world/events` | event | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `learn/notes` | event | `pai-thought` |

## Asks

| It asks | Answered by |
|---|---|
| `memory/recall` | `pai-memory` |
| `memory/remember` | `pai-memory` |

## Its code and tests

- **Code:** `os/crates/learn`
- **On a lamp:** `os/deploy/product/pai-learn.service`
- **Tests:** beside the code and in `os/crates/learn/tests/list.rs`, `os/crates/learn/tests/program.rs`, `os/crates/learn/tests/replay.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-learn`
- **Scenes that check a topic it writes:** `thought-learned`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 15 fixed rules here and marked 5 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| What someone does within 10 s of an act counts as their answer to it (`WATCH_US`) | The stream is told what followed each act and how soon, and judges whether it was an answer |
| A line up to 1 s after a cut act counts as cutting in (`CUT_GRACE_US`) | Both ends are stamped on one clock and compared |
| The list is made after 60 s of quiet, at most every 5 min (`QUIET_US`, `EVERY_US`) | It runs at its own low rank, and new talk starts it |
| At most 40 entries of 200 characters (`MOST_ENTRIES`, `MOST_ENTRY_CHARS`) | Every fact is kept, and `pai-memory` ranks by meaning which ones matter now |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-learn
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap learn/notes         # leave this running
pai-bus --root BUS pub robot/outcome event '{"ask":"try-1","cause":"try","who":"body","what":"move.nod","outcome":"did","at_us":1,"took_ms":500}' --type pai_msgs/RobotOutcome
```

About 10 s later one note comes: after `try-1`, `went_on`.

The notes need no model. The list does: it runs only with `--second-config FILE`, the voice's model settings with their key, and `pai-sim` does not pass it. `pai-learn list --second-config FILE` makes one list with no bus.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-learned`. A call that cuts a lean must give `cut_in`, and a nod that the person stays after must give `went_on`. It needs no key: the models are scripted.

## Start reading here

- `os/crates/learn/src/lib.rs`: the notes. The function `answer` holds the rule for `cut_in` and `repeated`.
- `os/crates/learn/src/learner.rs`: the list: when to make it, and what is new since the last.
- `os/crates/learn/src/list-prompt.md` and `os/crates/learn/src/list.rs`: what the model is told, and how its answer is read.
- `os/crates/learn/src/main.rs`: the topics, the learner's thread, and the `replay` and `list` commands.
- The long page: [learn.md](../learn.md).
