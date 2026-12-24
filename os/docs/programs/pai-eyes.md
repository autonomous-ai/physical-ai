# `pai-eyes`: reads the camera: faces, who, doing

## What it owns

It is the only program that opens the camera, and only while the voice's
`voice/camera_permit` keeps saying yes. It looks a few times a second. It owns:

- **the faces now:** where each is, if it is turned to the lamp, if it speaks;
- **who it is:** the face prints of people who asked to be remembered, and of
  nobody else;
- **if someone is there** (`room/presence`), sitting down and standing up;
- **what the person does and how they seem:** reading, on a call, a raised hand,
  tired;
- **what was seen of eating, drinking and a break,** for the skills, from the
  perception service on the owner's yes ([seen.md](../seen.md));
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

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | – |
| `body/joint_states` | – | `pai-body` |
| `camera/image` | – | – |
| `expression/state` | – | `pai-expression` |
| `humans/bodies/tracked` | – | – |
| `humans/faces/tracked` | – | – |
| `humans/hands/wanted` | – | `pai-control` |
| `memory/forgot` | – | `pai-memory` |
| `mic2/audio` | – | `pai-voice` |
| `room/activity` | – | – |
| `room/presence` | – | – |
| `room/stood_up` | – | – |
| `voice/activity` | – | `pai-voice` |
| `voice/camera_permit` | – | `pai-voice` |
| `voice/heard` | – | `pai-voice` |
| `voice/privacy` | – | `pai-voice` |
| `voice/state` | – | `pai-voice` |
| `voice/turn` | – | `pai-voice` |

From the hardware: the camera.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `camera/decoded` (the design's; not seen in the code) | kept | by the design, not seen in the code: `pai-thought` |
| `camera/image` | – | `pai-control`, `pai-npu`, `pai-voice` |
| `eyes/camera_closed` | – | `pai-voice` |
| `eyes/light` | – | no program |
| `eyes/near` | – | `pai-body`, `pai-voice` |
| `humans/bodies/tracked` | – | `pai-world` |
| `humans/doing` | – | `pai-skills` |
| `humans/doing_more` | – | `pai-skills` |
| `humans/doing_now` | – | `pai-world` |
| `humans/doing_seen` | – | no program |
| `humans/faces/tracked` | – | `pai-control`, `pai-peek`, `pai-selftest`, `pai-skills`, `pai-voice`, `pai-world` |
| `humans/familiar` | – | `pai-voice`, `pai-world` |
| `humans/gestures` | – | `pai-world` |
| `humans/hands/tracked` | – | `pai-control` |
| `humans/posture` | – | `pai-skills` |
| `humans/seems` | – | no program |
| `room/activity` | – | `pai-skills`, `pai-voice`, `pai-world` |
| `room/presence` | – | `pai-act`, `pai-peek`, `pai-skills`, `pai-world` |
| `room/stood_up` | – | `pai-control`, `pai-skills`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `camera/glimpse` | `pai-thought` |
| `camera/reauthorize` | no program |
| `camera/ring` (the design's; not seen in the code) | by the design, not seen in the code: `pai-thought` |
| `eyes/known` | no program |
| `eyes/photo` | no program |
| `eyes/who` | `pai-skills`, `pai-voice`; by the design, not seen in the code: `pai-cloud`; not yet: `pai-memory`, `pai-mind` |

| It asks | Answered by |
|---|---|
| `camera/reauthorize` | – |
| `npu/activity` | `pai-npu` |
| `npu/asd` | `pai-npu` |
| `npu/body` | `pai-npu` |
| `npu/expression` | `pai-npu` |
| `npu/look` | `pai-npu` |
| `voice/say` | `pai-voice` |

## Its code and tests

- **Code:** `os/crates/eyes`
- **On a lamp:** `os/deploy/product/pai-eyes.service`
- **Tests:** beside the code and in `os/crates/eyes/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-eyes`
- **Scenes that check a topic it writes:** `first-arrival-awake`, `mind-arrives`, `seam-nobody-told`

<!-- /facts -->

## Rules to go

None marked yet: the audit of 24 Dec 2026 didn't read this program.

Look at these first. This is a reading of the code, not a ruling:

- `FOCUS_US`, 30 s, and `TIRED_US`, 60 s (`friend.rs`): how long the signs must
  last before a person is called focused or tired.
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
