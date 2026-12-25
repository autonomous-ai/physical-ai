# `pai-thought`: the stream: one continuing conversation with the model, a step at a time

## What it owns

The stream: one conversation with a model that goes on all day. As soon as one step ends the next begins.

- **What each step is told:** what happened since the last one, the world as it is now, the camera's newest pictures, and what was said. It also keeps the conversation short enough, by summing up its older part.
- **What the step decided,** read from the model's answer: what it sees, feels and thinks, and up to 8 actions. All of it goes on `thought/step`; the actions go on `act/request`.
- **What it wants to know:** a `search` on the web, which it asks for itself. What came is told to a later step.
- **Whether a line it heard was meant for the lamp,** as the model reads it, on `thought/listening`.
- **The feeling held, and awake or asleep,** on `mood/state`. Sleep is parked in the code today: the lamp is always awake, though [brain-v3.md](../brain-v3.md) still describes the sleep rule.
- **Its own notes of what it saw today,** in words, kept for one day.

## What it never does

- It does not write the lamp's words. It says "greet him"; `pai-mind` writes the line.
- It does not reach a motor, a light or a skill, or decide who goes first. That is `pai-act`.
- It does not have the last word on whether a line was for the lamp. That is `pai-mind`'s judge, which takes the stream's yes.
- It does not work out who is there or hold the camera. That is `pai-world` and `pai-eyes`. What the lamp remembers past today is `pai-memory`'s.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `call/verdict` | kept | `pai-mind` |
| `camera/decoded` (the design's; not seen in the code) | kept | by the design, not seen in the code: `pai-eyes` |
| `hearing/line` | event | `pai-voice` |
| `memory/ahead` | kept | `pai-memory` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `memory/pages` | kept | `pai-memory` |
| `memory/today` (the design's; not seen in the code) | kept | `pai-memory` |
| `memory/week` (the design's; not seen in the code) | kept | `pai-memory` |
| `name/heard` | – | `pai-name` |
| `robot/online` | – | – |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `schedule/due` | – | `pai-schedule` |
| `skills/changed` | kept | `pai-skills` |
| `voice/camera_permit` | – | `pai-voice` |
| `voice/line` | – | `pai-voice` |
| `world/events` | event | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-light`, `pai-mind`, `pai-skills`, `pai-voice` |
| `mind/state` | kept | `pai-world` |
| `mood/state` | kept | `pai-body`, `pai-control`, `pai-expression`, `pai-gate`, `pai-skills`, `pai-tasks`, `pai-world` |
| `thought/listening` | – | no program |
| `thought/step` | event | `pai-mind` |

## Asks

| It answers | Asked by |
|---|---|
| `mood/feel` | no program |

| It asks | Answered by |
|---|---|
| `camera/glimpse` | `pai-eyes` |
| `camera/ring` (the design's; not seen in the code) | by the design, not seen in the code: `pai-eyes` |
| `memory/page` | `pai-memory` |
| `memory/recall` (the design's; not seen in the code) | `pai-memory` |
| `search/ask` | `pai-search` |
| `skills/brief` | `pai-skills` |

## Its code and tests

- **Code:** `os/crates/thought`
- **On a lamp:** `os/deploy/product/pai-thought.service`
- **Tests:** beside the code and in `os/crates/thought/tests/opening40.rs`, `os/crates/thought/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-thought`
- **Scenes that check a topic it writes:** `act-rank`, `act-turns`, `first-joke`, `first-two-talking`, `idle-feeling`, `idle-shift`, `living-heard`, `seam-answer-waits`, `seam-asked-stop`, `seam-looks-line`, `seam-record`, `seam-same-ask`, `thought-finds-thing`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-mood`, `thought-tools`, `thought-welcome`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 76 fixed rules here and marked 36 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| The prompt says "most often it is a look", and names some moves "for big moments only" | The question stays. The examples show it, and the stream is told what its body did lately |
| A feeling is locked for 5 s (`FELT_STAYS_US`), outlasts "calm" for 20 s (`CALM_WAITS_US`) and ends after 90 s (`FELT_HOLD_US`) | The stream is told its own feeling and since when. An end by time stays only for when steps stop coming |
| With nobody speaking for 10 s, it is told so; below that, nothing (`QUIET_TOLD_AFTER`) | It is always told how long since anyone spoke |
| A routine is "due now" from 5 min before to 5 min after (`DUE_WITHIN_MINUTES`) | Each routine comes with its time to go, always |
| A line is for the lamp if the answer's prose begins with "for me:" (`FOR_ME`) | A field of its own in the step's record |
| A talk that names no line is tied to the newest one (`answered`) | The model names the line it answers, or none |
| At most 3 moves go inside a talk (`MOVES_MOST`), and "glance" goes left and right in turn | `pai-act` gives the body's turn, and the model names the side |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-thought pai-world
```

It builds both programs and runs them beside `pai-sim`, the virtual lamp, until Ctrl-C. `pai-world` is there because the stream takes no step without the world; alone it only says `mood/state`. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap thought/step     # each step's record
pai-bus --root BUS tap mood/state       # the feeling, and awake: every second
```

The model here is scripted, and by default it answers that nothing happens. To see actions, start with a script, then make someone leave and come back:

```sh
os/tools/program-pages/alone.sh pai-thought pai-world -- --thought-script "$PWD/os/crates/sim/scenes/thought-step.thought.json"
pai-sim people 0 LAMP     # wait 90 s: pai-world must say "left" first
pai-sim people 1 LAMP     # the arrival begins a step, with actions
```

Steps come a few a second and most have no action. To see only the others, add `| grep -v '"actions":\[\]'` to the tap.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-step`: a person arrives, and the step's actions reach the head, the light and the voice. It needs no key.

## Start reading here

- `os/deploy/robots/lamp/thought/`: what the model is told at the start of the day. `character.md` is who the lamp is, `record.md` the form of its answer.
- `os/crates/thought/src/stream.rs`: when a step begins, what each one is told, and how the conversation is kept short.
- `os/crates/thought/src/record.rs`: the model's answer, read into answers and actions.
- `os/crates/thought/src/rest.rs`: the feeling held, and the parked sleep rule. `os/crates/thought/src/main.rs` is the loop around it all.
- The long page is [thought.md](../thought.md).
