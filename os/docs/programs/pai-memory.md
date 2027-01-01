# `pai-memory`: stores and recalls what the lamp has learned

## What it owns

Everything the lamp remembers from one day to the next, on its own disk. No other program opens these files.

- **The store:** the talk the lamp took part in, and what people asked it to keep, for each person apart. What nobody known said belongs to the room (`everyone`).
- **The pages:** plain text for each day, each person, the place and the lamp itself, written from the notes in `thought/step`, and the `learned` lists from `pai-learn`, one for each person and one for the room.
- **Forgetting:** it removes what a person asks it to, then tells the others on `memory/forgot`.
- **Recall ahead of the turn:** when a known person begins a line, it looks up what it knows of them at once. `memory/ahead` says only that it is ready, never the words.
- **Who may ask what:** each of its services takes named programs only.

## What it never does

- It does not decide what is worth noting. `pai-thought` writes the notes, and `pai-learn` makes the list.
- It does not run the language model that sums up a day. `pai-learn` asks for the night's material and sends the result back here.
- It does not recognise anyone. It asks `pai-eyes` who is at the lamp.
- It does not keep reminders and timers. That is `pai-schedule`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `memory/rules` | – | `pai-memory` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `memory/ahead` | kept | `pai-mind`, `pai-thought` |
| `memory/forgot` | – | `pai-mind`, `pai-seen`, `pai-tasks`, `pai-thought`, `pai-world` |
| `memory/forgot_one` | – | `pai-mind`, `pai-tasks`, `pai-thought`, `pai-world` |
| `memory/pages` | kept | `pai-mind`, `pai-thought`, `pai-world` |
| `memory/people/<person>` | – | `pai-thought`, `pai-world` |
| `memory/rules` | – | `pai-expression`, `pai-memory`, `pai-thought` |
| `memory/today` | kept | `pai-world` |
| `memory/week` | kept | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `memory/forget` | `pai-cloud`, `pai-control`, `pai-mind`, `pai-thought` |
| `memory/night` | `pai-learn` |
| `memory/note` | `pai-act` |
| `memory/page` | `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/person` | `pai-skills` |
| `memory/recall` | `pai-control`, `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/record` | `pai-act`, `pai-mind`, `pai-thought` |
| `memory/remember` | `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/routines` | `pai-tasks` |

| It asks | Answered by |
|---|---|
| `eyes/who` | `pai-eyes` |
| `thought/forget` | `pai-thought` |

## Its code and tests

- Start in [`os/crates/memory/src/main.rs`](../../../os/crates/memory/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-memory.service`
- **Tests:** beside the code and in `os/crates/memory/tests`
- From `os/` run `cargo test --locked -p pai-memory --lib server::`.
- **Scenes that check a topic it writes:** `asked-from-then-on`, `come-back-told`, `forget-everything`, `once-away`, `seam-forget`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 239 fixed rules here and marked 67 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| Lines that end in "?" are sorted last (`TOLD_FIRST`) | Ranking by meaning, with the same question asked twice folded into one |
| A thing the lamp noticed that no read has used for 30 days is deleted (`UNUSED_DAYS`) | It is kept with its age and ranked by meaning |
| A list of common words is taken out of a search (`TALK_WORDS`), and a search of only common words finds nothing | Ranking by meaning |
| A search that names a span of days covers 14 at most (`SPAN_DAYS`) | Any span. The answer's size is the only bound |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-memory
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. For this program it also starts `pai-sim` with the developer kit and `--full`; its files go in `LAMP/memory`. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap memory/ahead        # once a second, state `none`; leave this running
pai-bus --root BUS pub hearing/line event '{"line":"try-1","final":false,"called":{"open":false},"start_us":1}' --type pai_msgs/HearingLine
```

`pai-world` has to run beside it, as memory takes the line from there. `memory/ahead` then names line `try-1`, with `known` false: the line is placed on nobody, so nothing is recalled. Its services answer only the programs they name, so `pai-bus call` from your shell is refused.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-note`. Memory runs beside the lamp. Yesterday's page must reach the stream. Of the two notes the script asks for together, only the day's event may reach the bus and today's page. The old personal note must reach no page. `pai-learn` writes the personal lists. It needs no key: the models are scripted.

## Start reading here

- `os/crates/memory/src/server/services.rs`: the services on the bus, and who may ask each.
- `os/crates/memory/src/pages.rs`: the plain pages, and the notes taken from `thought/step`.
- `os/crates/memory/src/ahead.rs`: the recall made as a line begins.
- `os/crates/memory/src/days.rs`: the database the product uses (`--memory-days`). It is large: start from `os/crates/memory/src/days_protocol.rs`, the requests it takes.
- The long page: [memory.md](../memory.md), then [memory-days.md](../memory-days.md).
