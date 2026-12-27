# `pai-learn`: what it has learned about the people

## What it owns

It keeps a list of what the lamp has learned about each known person up to date, from that person's own lines, between conversations with the lamp. `pai-memory` keeps the lists. Both `pai-mind` and `pai-thought` read them by speaker id.

It also has each day that is over written down, and each week: `pai-memory` gives the text, the model answers, and `pai-memory` checks and keeps it.

## What it never does

- It does not change what the lamp does. `pai-mind` and `pai-thought` read the lists and decide.
- It does not judge whether a line was said to the lamp. That is `pai-mind`.
- It does not store the talk, the list or what a night kept, and doesn't judge what may be kept. That is `pai-memory`.
- It does not say what a person did after an act. `pai-thought` is told that itself, in order.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/senses` | kept | `pai-gate` |
| `mind/thread` (not yet) | kept | not yet: `pai-mind` |
| `world/state` | kept | `pai-world` |

## What it writes

No topic.

## Asks

| It asks | Answered by |
|---|---|
| `memory/night` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `memory/remember` | `pai-memory` |

## Its code and tests

- **Code:** `os/crates/learn`
- **On a lamp:** `os/deploy/product/pai-learn.service`
- **Tests:** beside the code and in `os/crates/learn/tests/by_person.rs`, `os/crates/learn/tests/list.rs`, `os/crates/learn/tests/program.rs`, `os/crates/learn/tests/restart.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-learn`
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 15 fixed rules here and marked 5 to go. The two of the notes went with them. Of the rest, the ones people notice most:

| Rule | What replaces it |
|---|---|
| The list runs at most every 5 min (`EVERY_US`) | It runs at its own low rank, and new talk starts it |
| At most 40 entries of 200 characters (`MOST_ENTRIES`, `MOST_ENTRY_CHARS`) | Every fact is kept, and `pai-memory` ranks by meaning which ones matter now |

## Run it alone

The virtual lamp runs it with `--learn FILE`, and `os/tools/night-pages/night_pages.py` plays a whole night there with a stand-in for the model. The engine makes one list with no bus:

```sh
pai-learn list --second-config FILE < new.json
```

`FILE` is the voice's model settings, which name the file with their key. What goes in and comes out is in [learn.md](../learn.md), "The list".

## Start reading here

- `os/crates/learn/src/lib.rs` reads whether a conversation with the lamp is open.
- `os/crates/learn/src/learner.rs`: the list: when to make it, and what is new since the last.
- `os/crates/learn/src/list-prompt.md` and `os/crates/learn/src/list.rs`: what the model is told, and how its answer is read.
- `os/crates/learn/src/night.rs`, `by_night.rs` and `night/prompt.rs`: the night, its place on the lamp, and what the model is told.
- `os/crates/learn/src/main.rs`: the topic, the learner's thread, and the `list` command.
- The long page: [learn.md](../learn.md).
