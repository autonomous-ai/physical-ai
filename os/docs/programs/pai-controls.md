# `pai-controls`: reports touches, button presses and the privacy slide

## What it owns

It turns hands on the lamp into messages. It owns:

- **reading** the touch pads on the head, the main button, the reset button and
  the privacy slide. (The touch strip on the base is not in use now.)
- **what the hand did:** a touch, a tap, a stroke, a pet, a long hold;
- **that it is over,** once for each contact, on `controls/touch_ended`: what it
  was, from when till when, and whether the pads were lost in the middle of it
  ([0.572](../contract/0.572.md));
- **what that asks for,** sent with it on `controls/touch`: one request if the
  lamp is speaking, one if it is quiet, one if it is asleep. These are requests.
  They do not say that anything was done;
- **the slide's position,** on `controls/state`, many times a second.

## What it never does

- It does not stop or mute the lamp. `pai-gate` says the stop. It asks for
  the mute, or its lift, on `gate/mute`; `pai-gate` keeps it.
- It does not open or close a microphone or the camera. `pai-gate` gives that
  permission, from the slide it reads here.
- It does not turn the lamp off or reset it. `pai-setup` does, when asked.
- It does not feel a push on the arm (`pai-body` does), or choose the answer to a
  pet: `pai-expression` and `pai-light` answer at once, and whether there is more
  to it is `pai-thought`'s. No skill begins by a touch alone any more.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/hand` | – | `pai-body` |
| `gate/muted` | kept | `pai-gate` |

From the hardware: touch pads, button, slide.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `controls/gesture` | – | `pai-control`, `pai-world` |
| `controls/pet` | – | `pai-control`, `pai-light`, `pai-world` |
| `controls/state` | – | `pai-gate`, `pai-selftest`, `pai-world` |
| `controls/touch` | – | `pai-control`, `pai-gate`, `pai-mind`, `pai-setup`, `pai-world` |
| `controls/touch_ended` | – | `pai-world` |
| `controls/touch_state` | – | `pai-body`, `pai-light`, `pai-selftest`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `robot/shutdown_request` | – | `pai-setup` |

## Services and actions

No fixed bus service or action provided.

| It asks | Answered by |
|---|---|
| `gate/mute` | `pai-gate` |

## Its code and tests

- Start in [`os/crates/controls/src/main.rs`](../../../os/crates/controls/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-controls.service`
- **Tests:** beside the code and in `os/crates/controls/tests`
- From `os/` run `cargo test --locked -p pai-controls`.
- **Scenes that check a topic it writes:** `seam-tap-stop`

<!-- /facts -->

## Rules to go

None marked yet: the audit of 24 Dec 2026 didn't read this program.

Look at these first. This is a reading of the code, not a ruling:

- `HEAD_SLEEP_US`, 3 s (all four are in `touch.rs`): a hand kept on the
  head this long asks the lamp to sleep.
- `HEAD_PET_HOLD`, `PetOnly`: but a hand that pets never asks for sleep.
- `HEAD_STROKE_US`, 1 s: shorter is a tap, longer is a stroke.
- `PRIMARY_HOLD_US`, 2 s: the button held this long is a hold, not a press.

A held button may be a named reflex. The reset's long hold is safety, and stays.

## Run it alone

From the repository's root:

```sh
os/tools/program-pages/alone.sh pai-controls
```

It needs Rust, on macOS or Linux. It builds, starts the virtual lamp with this
program, and runs until Ctrl-C. In another terminal:

```sh
~/.lampsim/controls/alone/pai-bus --root ~/.lampsim/controls/bus tap controls/state --count 3
```

This is the real program. It has no pads or button here, so it says it is not
ready. To touch the virtual lamp:

```sh
~/.lampsim/controls/alone/pai-sim touch tap ~/.lampsim/controls
~/.lampsim/controls/alone/pai-sim button press ~/.lampsim/controls
```

Watch the tap with `tap controls/touch`, and the button with
`tap controls/gesture`. **`pai-sim` says these in the program's
place:** they try who listens, not this code. For the real gesture code, run the
tests above, or replay a file, from `os/`:

```sh
cargo run --locked -p pai-controls -- replay --touch --enable \
  --config crates/controls/fixtures/strip-711-controls.json \
  --pins crates/controls/fixtures/strip-711-pins-example.json \
  --input crates/controls/fixtures/strip-711-replay.jsonl --clock-id strip-711-authored
```

**Scene:** none runs this program. In a scene `pai-sim` says `controls/state`.

## Start reading here

- `os/crates/controls/src/touch.rs`: the gestures, their times and what each asks
  for. No hardware, so read it first.
- `os/crates/controls/src/touch_runtime.rs`: the loop: read, judge, say.
- `os/crates/controls/src/privacy.rs`: the slide.
- `os/crates/controls/src/touch_pins.rs`: which wire is which pad or button.
- `os/crates/controls/src/main.rs`: the commands. A lamp runs `serve --touch`;
  `engine.rs` and `runtime.rs` are the older way, without `--touch`.

Long pages: [controls.md](../controls.md),
[privacy-switch.md](../privacy-switch.md).
