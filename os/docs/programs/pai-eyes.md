# `pai-eyes`: tracks people and activity in the camera view

## What it owns

It is the only program that opens the camera, and only while the gate's
`gate/senses` keeps saying open. It looks a few times a second. It owns:

- **the faces now:** where each is, if it is turned to the lamp, if it speaks;
- **who it is:** the face prints of people who asked to be remembered, and of
  nobody else;
- **if someone is there** (`room/presence`), sitting down and standing up;
- **what the person does and how they seem:** reading, on a call, a raised hand,
  tired;
- **what was seen of eating, drinking and a break,** for the skills and `pai-world`, from
  the perception service, only on the owner's yes ([seen.md](../seen.md); it was
  the program `pai-seen`): without the account's connection each copy is dropped;
- **the newest picture,** for the programs allowed to ask for one.

The design's ring of pictures (`camera/ring`) is not in the code; `camera/glimpse`,
one picture for one ask, is.

## What it never does

- It does not aim the head at a face. `pai-attention` asks, and `pai-body` moves.
- It does not decide to greet or to react. `pai-thought` decides, from what
  `pai-world` tells it.
- It does not say in words what a picture shows. The models that `pai-thought`
  and `pai-mind` ask do.
- It does not keep what was seen over the days, and it does not run
  the chip that its models use (`pai-npu`).
- No picture passes a closed gate, nor before the lamp has said that it looks.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | `pai-health` |
| `body/joint_states` | – | `pai-body` |
| `camera/image` | – | `pai-eyes` |
| `expression/state` | kept | `pai-expression` |
| `gate/senses` | kept | `pai-gate` |
| `humans/bodies/tracked` | – | `pai-eyes` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `humans/hands/wanted` | – | `pai-control` |
| `memory/forgot` | – | `pai-memory` |
| `mic2/audio` | – | `pai-sound` |
| `room/activity` | – | `pai-eyes` |
| `room/presence` | – | `pai-eyes` |
| `room/stood_up` | – | `pai-eyes` |
| `update/status` | – | `lamp-update` |
| `voice/now` | – | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

From the hardware: the camera.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `camera/image` | – | `pai-bridge`, `pai-control`, `pai-eyes`, `pai-npu` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `eyes/light` | – | `pai-world` |
| `eyes/near` | – | – |
| `humans/bodies/tracked` | – | `pai-eyes`, `pai-world` |
| `humans/doing` | – | `pai-world` |
| `humans/doing_more` | – | `pai-world` |
| `humans/doing_now` | – | `pai-world` |
| `humans/doing_seen` | – | – |
| `humans/faces/tracked` | – | `pai-eyes`, `pai-light`, `pai-selftest`, `pai-skills`, `pai-world` |
| `humans/familiar` | – | `pai-world` |
| `humans/gestures` | – | `pai-world` |
| `humans/hands/tracked` | – | – |
| `humans/posture` | – | `pai-world` |
| `room/activity` | – | `pai-eyes`, `pai-world` |
| `room/presence` | – | `pai-eyes`, `pai-skills`, `pai-world` |
| `room/stood_up` | – | `pai-eyes`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `camera/glimpse` | `pai-control`, `pai-mind`, `pai-thought` |
| `camera/reauthorize` | `pai-eyes` |
| `eyes/known` | `pai-skills`, `pai-world` |
| `eyes/photo` | `pai-cloud` |
| `eyes/who` | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-memory`, `pai-mind`, `pai-skills` |

| It asks | Answered by |
|---|---|
| `camera/reauthorize` | `pai-eyes` |
| `npu/activity` | `pai-npu` |
| `npu/asd` | `pai-npu` |
| `npu/body` | `pai-npu` |
| `npu/look` | `pai-npu` |

## Its code and tests

- Start in [`os/crates/eyes/src/main.rs`](../../../os/crates/eyes/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-eyes.service`
- **Tests:** beside the code and in `os/crates/eyes/tests`
- From `os/` run `cargo test --locked -p pai-eyes`.
- **Scenes that check a topic it writes:** `come-back`, `first-arrival-awake`, `mind-arrives`, `seam-nobody-told`

<!-- /facts -->

## Rules to go

None marked yet: the audit of 24 Dec 2026 didn't read this program.

Look at these first. This is a reading of the code, not a ruling:

- `CUE_SPEAKING_S`, 10 s of `CUE_WINDOW_US`, 20 s (`doing_now.rs`): how much
  speaking counts as "on a call".
- `REGULAR_FROM`, 2.0, and `CLOSE_FROM`, 8.0 (`who.rs`): when a known person
  becomes "regular" or "close".
- `FACE_LEFT_US`, 3.5 s (`away.rs`): how long after a face is gone, in a room
  seen empty, before nobody is there.

## Run it alone

The program needs Linux and the lamp's camera. **`pai-sim` never starts it.** With
these flags `pai-sim` runs the eyes' own code (find a face, read it, know it)
inside itself, on your camera. From `os/`:

```sh
cargo build --release --locked -p pai-sim -p pai-bus -p pai-body -p pai-control
mkdir -p -m 700 ~/.lampsim
env -u XDG_RUNTIME_DIR target/release/pai-sim run ~/.lampsim/eyes --page --faces=mouth,seems,who
```

Open the page it prints and allow the camera. In place of `--page`,
`--camera=always` uses this computer's camera and needs `ffmpeg`. The models are
fetched once, so the first start needs the network. No key. Watch:

```sh
target/release/pai-bus --root ~/.lampsim/eyes/bus tap humans/faces/tracked
```

`who` keeps face prints in the lamp's folder; `pai-sim forget-faces DIR` removes
them.

- **With a recording and the models:** `pai-eyes-replay --recording DIR --people
  FILE --models DIR` runs the real decisions with no camera.
- **With nothing:** the tests above. `pai-sim people 1 DIR` puts a stand-in person
  in front of the lamp.
- **Scene:** `python3 os/tools/brain-v3-acceptance/run-scene.py first-arrival`
  shows what an arrival does. It does not run this program: the person is
  written in the scene.

## Start reading here

- `os/crates/eyes/src/lib.rs`: the list of its parts, a line or more for each.
- `os/crates/eyes/src/main.rs`: `run`, the loop, one look after another.
- `os/crates/eyes/src/bus_out.rs`: everything it says about people.
- `os/crates/eyes/src/away.rs`, then `activity.rs`: is someone there, and are they
  sitting.
- `os/crates/eyes/src/who.rs`: who is known, and what is kept.

Long pages: [eyes.md](../eyes.md), [presence.md](../presence.md),
[vision-eval.md](../vision-eval.md).
