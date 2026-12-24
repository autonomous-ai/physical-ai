# `pai-memory`: what is known

## What it owns

Everything the lamp remembers from one day to the next, on its own disk. No other program opens these files.

- **The store:** the talk the lamp took part in, and what people asked it to keep, for each person apart. What nobody known said belongs to the room (`everyone`).
- **The pages:** plain text for each day, each person, the place and the lamp itself, written from the notes in `thought/step`, and the `learned` list from `pai-learn`.
- **Forgetting:** it removes what a person asks it to, then tells the others on `memory/forgot`.
- **Recall ahead of the turn:** when a known person begins a line, it looks up what it knows of them at once. `memory/ahead` says only that it is ready, never the words.
- **Who may ask what:** each of its services takes named programs only.

## What it never does

- It does not decide what is worth noting. `pai-thought` writes the notes, and `pai-learn` makes the list.
- It does not run the language model that sums up a day. `pai-voice` runs that at night, and `pai-tasks` tidies the pages; both hand the result back here.
- It does not recognise anyone. It asks `pai-eyes` who is at the lamp.
- It does not keep reminders and timers. That is `pai-schedule`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `hearing/line` | event | `pai-voice` |
| `mind/thread` (not yet) | kept | not yet: `pai-mind` |
| `thought/step` | event | `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `memory/ahead` | kept | `pai-mind`, `pai-thought` |
| `memory/forgot` | – | `pai-mind`, `pai-seen`, `pai-thought`, `pai-voice` |
| `memory/forgot_one` | – | `pai-mind`, `pai-thought` |

## Asks

| It answers | Asked by |
|---|---|
| `memory/forget` | `pai-cloud`, `pai-control`, `pai-mind` |
| `memory/note` | by the design, not seen in the code: `pai-act` |
| `memory/page` | `pai-thought` |
| `memory/person` | `pai-skills` |
| `memory/recall` | `pai-learn`, `pai-mind`; by the design, not seen in the code: `pai-thought`, `pai-voice` |
| `memory/remember` | `pai-learn`, `pai-mind` |
| `memory/routines` | `pai-tasks` |

| It asks | Answered by |
|---|---|
| `eyes/who` (not yet) | `pai-eyes` |

## Its code and tests

- **Code:** `os/crates/memory`
- **On a lamp:** `os/deploy/product/pai-memory.service`
- **Tests:** beside the code and in `os/crates/memory/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-memory`
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

Look at these first (our reading of the code, not a ruling):

- `FOLLOW_UP_AFTER_MS` (6 h), `FOLLOW_UP_WITHIN_MS` (14 days) and `FOLLOW_UP_OFFERS` (3): when the lamp may ask about something a person left open, and how often.
- `HABIT_LEAST_DAYS` (3), `HABIT_LEAST_SPAN_DAYS` (14) and `HABIT_QUIET_DAYS` (28): what counts as a habit, and when it stops being one.
- `FADE_DAYS` (90): when an unused episode, feeling or pattern is dropped.
- `SENSITIVE` (a word list in `os/crates/memory/src/sensitive.rs`): which sentences are too private to be kept by a rule.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-memory
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. For this program it also starts `pai-sim` with the developer kit and `--full`; its files go in `LAMP/memory`. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap memory/ahead        # once a second, state `none`; leave this running
pai-bus --root BUS pub hearing/line event '{"line":"try-1","final":false,"called":{"open":false},"start_us":1}' --type pai_msgs/HearingLine
```

`memory/ahead` then names line `try-1`, with `known` false: the line is placed on nobody, so nothing is recalled. Its services answer only the programs they name, so `pai-bus call` from your shell is refused.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-note`. Memory runs beside the lamp. A note of the day must land on today's page, a note about the person on theirs, and yesterday's page must reach the stream. It needs no key: the models are scripted.

## Start reading here

- `os/crates/memory/src/server/services.rs`: the services on the bus, and who may ask each.
- `os/crates/memory/src/pages.rs`: the plain pages, and the notes taken from `thought/step`.
- `os/crates/memory/src/ahead.rs`: the recall made as a line begins.
- `os/crates/memory/src/days.rs`: the database the product uses (`--memory-days`). It is large: start from `os/crates/memory/src/days_protocol.rs`, the requests it takes.
- The long page: [memory.md](../memory.md), then [memory-days.md](../memory-days.md).
