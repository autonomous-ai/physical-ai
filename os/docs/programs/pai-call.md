# `pai-call`: was the lamp called? One verdict for each line, before its words are known

## What it owns

One question for each line heard: was it for the lamp? The answer is `call/verdict`, and no other program judges it.

- **Called or not, and why:** the name, a touch, the talk still open after the lamp spoke, or the stream saying the line was for it.
- **What kind of line it is:** a stop, a pause, or something to answer. A stop heard in the sound comes first; the words come after. When the sound can't tell "stop" from "wait", it says `unsure` until the words do.
- **Early, then settled.** A call or a stop is said at once, so others can act on it. Then each line gets one `settled` verdict after its words are read. The voice answers by that one.
- **The time the talk stays open** after a call and after the lamp's own words.

## What it never does

- It does not hear anything itself. `pai-name` hears the name in the sound, `pai-stop` hears a stop, `pai-voice` makes the words.
- It does not stop anything. `pai-gate` asks a stop on `act/request`, and `pai-voice` cuts the speech.
- It does not answer a line or write words. That is `pai-mind`.
- It does not think about a line with no name in it. That is `pai-thought`; `pai-call` only takes its yes.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `controls/touch` | – | `pai-controls` |
| `hearing/line` | event | `pai-voice` |
| `hearing/turn` | kept | `pai-voice` |
| `lamps/plan` | kept | `pai-lamps` |
| `name/heard` | – | `pai-name` |
| `name/near` | – | `pai-name` |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-lamps`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `skills/events` | – | `pai-skills` |
| `stop/heard` | event | `pai-stop` |
| `thought/listening` | – | `pai-thought` |
| `voice/line` | – | `pai-voice` |
| `voice/state` | – | `pai-voice` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `call/verdict` | kept | `pai-act`, `pai-gate`, `pai-mind`, `pai-tasks`, `pai-thought`, `pai-voice`, `pai-world` |

## Its code and tests

- **Code:** `os/crates/call`
- **On a lamp:** `os/deploy/product/pai-call.service`
- **Tests:** beside the code and in `os/crates/call/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-call`
- **Scenes that check a topic it writes:** `first-hold-silent`, `first-pause`, `first-stop`, `thought-lets-go`, `thought-reply`

<!-- /facts -->

## Rules to go

Marked by the program's builder on #12831, 24 Dec:

| Rule | What replaces it |
|---|---|
| The stop and pause words: `STOPS`, `PAUSES`, `PAUSE_PAIRS`, `WITH_IT`, `ASKS`, `SHORT` (4 words), `NOT` | One action, `stop`, for `pai-mind`'s model, sent through `pai-gate`. With the line it is told two facts: what the lamp was saying or doing as the line began, and that `pai-stop` may have heard a stop. The lists go only once a lamp shows that the model does better |
| `WINDOW_US` (20 s after the lamp's words) and `CALL_CARRIES_US` (15 s after a call): any line in that time is for the lamp | The model's judgment. It is the product owner's own rule, so it is theirs to change |
| "Hey Lamp" found in the words (`GREETINGS`, `NAMES`), and a near hearing of it (`NEAR_SCORE`, 0.8) | Nothing: it goes when `pai-name` alone is good enough |
| `STREAM_WITHIN_US` (14 s): how long a line waits when the stream gives no answer | Mostly gone since group 20: the stream answers for each line once, so its no ends the wait. What is left is for a stream that is down |

By the same marks, the stop heard in the sound stays a reflex, and matching a name, a touch or a stop to its line by time is plumbing and stays.

The audit of the same day read 27 fixed rules here and marked 6 to go.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-call
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap call/verdict                       # leave this running
pai-sim hear "Hey Lamp, what time is it?" LAMP            # called, why `name`; then the same line `settled`
pai-sim hear "The kettle is on" LAMP                      # wait 30 s first, so the talk is no longer open
```

A line with no name, outside an open talk, gets its settled "not called" only after 14 s: it waits for the stream, which isn't running here.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py seam-one-judge`: "stop the timer" is a request, "stop" is a stop, and "the bus stop is far" is neither. It needs no key: the models are scripted.

## Start reading here

- `os/crates/call/src/lib.rs`: all of the judging, with no bus. Read the notes at the top, then the `Call` type: one method for each thing it hears.
- `os/crates/call/src/asked.rs`: the word lists: what a line's words ask for.
- `os/crates/call/src/main.rs`: the topics in and out, and the loop.
- `os/crates/call/src/tests.rs`: each case as a small test, many of them from a real lamp.
- The long page is [call.md](../call.md).
