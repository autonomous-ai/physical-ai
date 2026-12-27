# `pai-expression`: idle life, listening signs, reactions

## What it owns

It plans the lamp's small body language, every 20 ms. It asks for head offsets on `expression/body`, and on `act/request` for light, a strong feeling's move and the glance at a sudden sound; all run out by themselves if it stops.

- **The turn's signs:** the listening, thinking and speaking postures, and the nods while it speaks. The sizes are in `os/deploy/product/settings/expression.json`.
- **Idle life in the head:** the breath, a slow drift, the sleep posture and waking.
- **What the lamp feels:** held here once the mind names it, shown in the head and the ring together, and said as `expression/state`'s `mood`.
- **The first answer:** the ring lifts when someone comes or looks back, and the lamp glances up at a sudden sound.

## What it never does

- It doesn't move a servo: `pai-body` adds its offsets to the pose, within the body's limits.
- It doesn't draw the ring: `pai-light` does, from every program's asks.
- It doesn't choose the feeling: the mind names it, and `pai-act` asks for it on `expression/feel`.
- It doesn't choose where to look (`pai-attention`) or play a named move (`pai-body`, asked by `pai-act`).

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/library` | – | `pai-act` |
| `act/now` | – | `pai-act` |
| `body/joint_states` | – | `pai-body` |
| `body/unplug_request` | – | `pai-skills` |
| `body/unplug_state` | – | `pai-body` |
| `expression/rest_request` | – | `pai-skills` |
| `gate/senses` | kept | `pai-gate`, `pai-hear` |
| `speaker/played` | – | `pai-hear`, `pai-sound` |
| `voice/now` | – | `pai-speak`; by the design, not seen in the code: `pai-voice` |
| `voice/playout` | – | by the design, not seen in the code: `pai-voice` |
| `voice/progress` | kept | by the design, not seen in the code: `pai-voice` |
| `voice/say` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-gate` |
| `voice/sound` | – | – |
| `voice/state` | – | `pai-speak`; by the design, not seen in the code: `pai-voice` |
| `voice/timing` | – | – |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world`; by the design, not seen in the code: `pai-voice` |
| `expression/body` | – | `pai-body`, `pai-selftest` |
| `expression/rest_state` | – | `pai-skills` |
| `expression/state` | kept | `pai-seen`, `pai-skills`, `pai-world` |
| `expression/unplug_state` | – | `pai-skills` |

## Asks

| It answers | Asked by |
|---|---|
| `expression/feel` | `pai-act` |

## Its code and tests

- **Code:** `os/crates/expression`
- **On a lamp:** `os/deploy/product/pai-expression.service`
- **Tests:** beside the code and in `os/crates/expression/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-expression`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `first-joke`, `first-two-talking`, `go-on-after-wait`, `idle-shift`, `light-at-its-lowest`, `living-heard`, `seam-answer-waits`, `seam-asked-stop`, `seam-looks-line`, `seam-record`, `seam-same-ask`, `seam-wish-left`, `slide-sleeps`, `thought-feeling-acts`, `thought-feelings`, `thought-hello-waits`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-mood`, `thought-tools`, `thought-waited`, `thought-welcome`

## Judgments in the register

| Rule | Why it is one |
|---|---|
| `expression/glow.rs LOW` | #12872's section 7 lets a feeling breathe in a light that is low and never in a work light; 1 and 2 of 5 are low, for a person who set 3 or more is using the light: ruled c8031042512 |

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). Marked by the idle life's builder on #12464, 24 Dec:

| Rule | What replaces it |
|---|---|
| The ring answers a look of 0.6 s (`LOOKED_US`) after 4 s away (`AWAY_US`), then rests 20 s (`LOOK_REST_US`), doubling up to 5 min (`LOOK_REST_MOST_US`) | Still a question: a named reflex, or the model's choice. The stream is already told "someone turned to you" |
| A feeling is locked for 5 s (`FELT_STAYS_US`) and ends after 90 s (`FELT_HOLD_US`) | The mind is told its own feeling and since when. An end by time stays only for when steps stop coming |
| No drift for 30 s after the body moved (`BODY_QUIET_US`) | Nothing. It goes when the breath, the drift and the body's shifts have one author |

The same builder would keep the breath, the drift (every 30 to 90 s) and the body's small shifts: they are life, not judgment. They should all be in one program, this one. When to sit or stand is on [pai-body's page](pai-body.md).

**What stays:** the easing of the head here, and in the body every strain and load limit and the fold when a joint is warm (safety).

The audit of the same day read 96 fixed rules here and marked 27 to go.

## Run it alone

    os/tools/program-pages/alone.sh pai-expression

It builds the program and runs it beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. In another terminal, see the head breathe (it says about 40 lines a second, so take a few):

    ~/.lampsim/expression/alone/pai-bus --root ~/.lampsim/expression/bus tap expression/body --count 3

For the light's first answer, tap `act/request`. In a third terminal empty the room, wait about 30 s, and let someone come:

    ~/.lampsim/expression/alone/pai-sim people 0 ~/.lampsim/expression
    ~/.lampsim/expression/alone/pai-sim people 1 ~/.lampsim/expression

The best acceptance scene is the feelings, in the head and the ring:

    python3 os/tools/brain-v3-acceptance/run-scene.py thought-feelings

## Start reading here

- `os/crates/expression/src/engine.rs`: the planner. `ingest` takes one input, `tick` decides what shows now. It opens no bus and reads no clock, so it is easy to test.
- `os/crates/expression/src/alive.rs`: the breath, the drift, sleep and waking.
- `os/crates/expression/src/notice.rs`: the light's first answer to a person, with its waits.
- `os/crates/expression/src/feeling.rs` and `os/crates/expression/src/glow.rs`: one feeling, in the head and in the ring.
- `os/crates/expression/src/runtime.rs`: the only file that opens the bus. What it reads, and what the gate holds.
- The long pages: [expression.md](../expression.md) and [alive.md](../alive.md).
