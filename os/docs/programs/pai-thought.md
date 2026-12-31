# `pai-thought`: keeps a running interpretation of what is happening

## What it owns

The stream: one conversation with a model that goes on all day. A step begins only when there is something new to understand, or something came that the lamp was waiting for ([when it thinks](../when-it-thinks.md)). In between it sees and hears as ever, with no step.

- **What each step is told:** what happened since the last one, the world as it is now, the camera's newest pictures, and what was said. It also keeps the conversation short enough, by summing up its older part.
- **What the step decided,** read from the model's answer: what it sees, feels and thinks, and up to 8 actions. All of it goes on `thought/step`; the actions go on `act/request`.
- **What it wants to know:** a `search` on the web, which it asks for itself. What came is told to a later step.
- **The name of what the lamp feels,** asked as an act, `feel`. `pai-expression` holds it.
- **Small looks:** where a spot of the room is unlike what it knows of it, or somebody looks at the lamp for a second, one small question to the model, "what is new here?" What it finds may begin a step.
- **What it waits for,** as its last steps said it, each with its hour if it has one. It lies on the disk, and a forget takes it.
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
| `act/holds/tasks` | – | `pai-tasks` |
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/gaze_command` | kept | `pai-attention` |
| `body/joint_states` | – | `pai-body` |
| `call/verdict` | kept | `pai-mind` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `memory/ahead` | kept | `pai-memory` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `memory/pages` | kept | `pai-memory` |
| `memory/people/<person>` | – | `pai-memory` |
| `memory/week` | kept | `pai-memory` |
| `mind/decision` | event | `pai-mind` |
| `mind/state` | kept | `pai-thought` |
| `robot/online` | – | `pai-health` |
| `setup/character` | – | `pai-setup` |
| `setup/language` | – | `pai-setup` |
| `skills/changed` | kept | `pai-skills` |
| `tasks/progress` | kept | `pai-tasks` |
| `tasks/sign_in` | kept | `pai-tasks` |
| `world/doing` | kept | `pai-world` |
| `world/events` | event | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-controls`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `look/at` | event | `pai-world` |
| `look/found` | event | `pai-world` |
| `mind/state` | kept | `pai-thought`, `pai-world` |
| `tasks/request` | event | `pai-tasks`, `pai-world` |
| `thought/step` | event | `pai-world` |
| `world/missed` | event | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `thought/forget` | `pai-memory` |
| `thought/found` | `pai-mind` |

| It asks | Answered by |
|---|---|
| `camera/glimpse` | `pai-eyes` |
| `memory/forget` | `pai-memory` |
| `memory/page` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `memory/record` | `pai-memory` |
| `memory/remember` | `pai-memory` |
| `search/ask` | `pai-search` |
| `services/linked` | `pai-services` |
| `skills/brief` | `pai-skills` |

## Its code and tests

- Start in [`os/crates/thought/src/main.rs`](../../../os/crates/thought/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-thought.service`
- **Tests:** beside the code and in `os/crates/thought/tests/full_log.rs`, `os/crates/thought/tests/opening40.rs`, `os/crates/thought/tests/program.rs`, `os/crates/thought/tests/senses_told.rs`
- From `os/` run `cargo test --locked -p pai-thought --bin pai-thought`.
- **Scenes that check a topic it writes:** `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `door-phone`, `door-said`, `first-joke`, `first-two-talking`, `go-on-after-wait`, `idle-feeling`, `idle-shift`, `light-at-its-lowest`, `living-heard`, `model-gone`, `news-on-the-phone`, `night-rest`, `seam-answer-waits`, `seam-asked-stop`, `seam-looks-line`, `seam-record`, `seam-same-ask`, `seam-wish-left`, `thought-acts-first`, `thought-feeling-acts`, `thought-finds-thing`, `thought-hello-waits`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-no-room`, `thought-skill-twice`, `thought-theirs-first`, `thought-tools`, `thought-waited`, `thought-welcome`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 76 fixed rules here and marked 36 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| The prompt says "most often it is a look", and names some moves "for big moments only" | The question stays. The examples show it, and the stream is told what its body did lately |
| With nobody speaking for 10 s, it is told so; below that, nothing (`QUIET_TOLD_AFTER`) | It is always told how long since anyone spoke |
| A routine is "due now" from 5 min before to 5 min after (`DUE_WITHIN_MINUTES`) | Each routine comes with its time to go, always |
| A line is for the lamp if the answer's prose begins with "for me:" (`FOR_ME`) | A field of its own in the step's record |
| A talk that names no line is tied to the newest one (`answered`) | The model names the line it answers, or none |
| At most 3 moves go inside a talk (`MOVES_MOST`), and "glance" goes left and right in turn | `pai-act` gives the body's turn, and the model names the side |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-thought pai-world
```

It builds both programs and runs them beside `pai-sim`, the virtual lamp, until Ctrl-C. `pai-world` is there because the stream takes no step without the world; alone it takes no step. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap thought/step     # each step's record
```

The model here is scripted, and by default it answers that nothing happens. To see actions, start with a script, then make someone leave and come back:

```sh
os/tools/program-pages/alone.sh pai-thought pai-world -- --thought-script "$PWD/os/crates/sim/scenes/thought-step.thought.json"
pai-sim people 0 LAMP     # wait 90 s: pai-world must say "left" first
pai-sim people 1 LAMP     # the arrival begins a step, with actions
```

Between two things that happen no step comes, often for minutes: that is right so. To see only the steps with an action, add `| grep -v '"actions":\[\]'` to the tap.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-step`: a person arrives, and the step's actions reach the head, the light and the voice. It needs no key.

## Start reading here

- `os/deploy/robots/lamp/thought/`: what the model is told at the start of the day. `character.md` is who the lamp is, `record.md` the form of its answer.
- `os/crates/thought/src/stream.rs`: when a step begins, what each one is told, and how the conversation is kept short.
- `os/crates/thought/src/record.rs`: the model's answer, read into answers and actions.
- `os/crates/thought/src/feeling.rs`: a step's mood answer, read as a feeling's name and how strong. `os/crates/thought/src/main.rs` is the loop around it all.
- The long page is [thought.md](../thought.md).
