# `pai-learn`: what it has learned about the people

## What it owns

When nobody has talked for a while, it asks a model for a short list of who each person is and what they like, from what they newly said, and one for the room, from all talk kept with the room and today's notes. The talker reads the room's list separately from the known addressee's own list. `pai-memory` keeps them as the `learned` pages.

## What it never does

- It does not change what the lamp does. `pai-thought` reads the notes and decides.
- It does not judge whether a line was said to the lamp. That is `pai-mind`.
- It does not store the talk or the list. That is `pai-memory`.
- It does not say what a person did after an act. `pai-thought` is told that itself, in order.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `mind/thread` (not yet) | kept | not yet: `pai-mind` |
| `world/state` | kept | `pai-world` |

## What it writes

No topic.

## Asks

| It asks | Answered by |
|---|---|
| `memory/recall` | `pai-memory` |
| `memory/remember` | `pai-memory` |

## Its code and tests

- **Code:** `os/crates/learn`
- **On a lamp:** `os/deploy/product/pai-learn.service`
- **Tests:** beside the code and in `os/crates/learn/tests/by_person.rs`, `os/crates/learn/tests/list.rs`, `os/crates/learn/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-learn`
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 15 fixed rules here and marked 5 to go. The two of the notes went with them. Of the rest, the ones people notice most:

| Rule | What replaces it |
|---|---|
| The list is made after 60 s of quiet, at most every 5 min (`QUIET_US`, `EVERY_US`) | It runs at its own low rank, and new talk starts it |
| At most 40 entries of 200 characters (`MOST_ENTRIES`, `MOST_ENTRY_CHARS`) | Every fact is kept, and `pai-memory` ranks by meaning which ones matter now |

## Run it alone

It needs a model, so the virtual lamp doesn't run it. The engine makes one list with no bus:

```sh
pai-learn list --second-config FILE < new.json
```

`FILE` is the voice's model settings, with their key. What goes in and comes out is in [learn.md](../learn.md), "The list".

## Start reading here

- `os/crates/learn/src/lib.rs`: what it takes from the bus: that somebody was heard.
- `os/crates/learn/src/learner.rs`: the list: when to make it, and what is new since the last.
- `os/crates/learn/src/list-prompt.md` and `os/crates/learn/src/list.rs`: what the model is told, and how its answer is read.
- `os/crates/learn/src/main.rs`: the topic, the learner's thread, and the `list` command.
- The long page: [learn.md](../learn.md).
