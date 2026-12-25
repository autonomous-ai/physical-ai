# `pai-actions`: settings: volume, light, timers

## What it owns

It changes the lamp's settings when asked: volume, light and timers. It takes one named call with its arguments, does it once, reads the result back, and answers with what really happened. It never tries again by itself.

- **The speaker's volume:** it is the only program that sets it, and it keeps the person's volume when the power goes.
- **The person's own light:** it asks for it on `light/command`.
- **The list of what can be done now:** a light function is offered only while the ring answers.
- **The limits on light and volume** that are put on for a while.

## What it never does

- It doesn't draw the ring: `pai-light` does.
- It doesn't keep a timer or say when it is due: `pai-schedule` does. This program checks the ask and passes it on.
- It doesn't understand speech or choose the words: `pai-mind` picks the call, and `pai-voice` says the answer.
- It doesn't move the body: `pai-body` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/hold` | kept | `pai-gate` |
| `light/drawn` | – | – |
| `light/state` | – | – |
| `output/caps` | – | – |
| `speaker/state` | – | – |
| `voice/say` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-gate` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | by the design, not seen in the code: `pai-world` |
| `light/command` | kept | `pai-light`, `pai-peek`, `pai-selftest`, `pai-world` |
| `output/caps` | – | no program |
| `robot/outcome` | event | `pai-act`, `pai-control`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `speaker/state` | – | no program |
| `speaker/volume` | – | `pai-control` |

## Asks

| It answers | Asked by |
|---|---|
| `actions/call` | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind` |

| It asks | Answered by |
|---|---|
| `schedule/call` | `pai-schedule` |

## Its code and tests

- **Code:** `os/crates/actions`
- **On a lamp:** `os/deploy/product/pai-actions.service`
- **Tests:** beside the code and in `os/crates/actions/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-actions`
- **Scenes that check a topic it writes:** `act-turns`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `idle-shift`, `mind-both-know`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `skill-look`, `task`, `task-stop`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-tools`, `thought-welcome`

<!-- /facts -->

## Rules to go

None marked yet: the audit of 24 Dec 2026 didn't read this program.

**Look at these first** (my reading of the code, not a ruling; [design-rules.md](../design-rules.md) has the ruling):

- `STEP`, 20 points: how much "louder" or "quieter" is. The model can't ask for a little or a lot.
- `FLOOR`, 10 points: where "quieter" stops.
- `SNOOZE_DEFAULT_SECONDS`, 300: how long a snooze is when the person gives no time.
- `SAME_SET_WITHIN_MS`, 2 min: the same timer asked for again this soon is taken as one timer, not two.

## Run it alone

    os/tools/program-pages/alone.sh pai-actions

It builds the program and runs it beside `pai-sim`, the virtual lamp, with the developer kit, until Ctrl-C. It needs Rust. In another terminal, listen for the light it asks for:

    ~/.lampsim/actions/alone/pai-bus --root ~/.lampsim/actions/bus tap light/command

`actions/call` doesn't answer `pai-bus`, so ask by the program's socket, in a third terminal:

    printf '{"op":"call","name":"light_colour","args":{"colour":"blue"}}\n' | nc -U ~/.lampsim/actions/actions/call.sock

The virtual lamp has no speaker control, so try the light, not the volume.

No acceptance scene asks this program for anything yet. This one only starts it beside the others:

    python3 os/tools/brain-v3-acceptance/run-scene.py reminder

Until there is one, its own tests are the real check.

## Start reading here

- `os/crates/actions/src/lib.rs`: the list of functions, with the words the model reads, and the `Executive` that does one.
- `os/crates/actions/src/server.rs`: one call from start to end (`answer`), and who may ask (`CALLERS`).
- `os/crates/actions/src/sound.rs` and `os/crates/actions/src/light.rs`: the volume's rules and the light's.
- `os/crates/actions/src/schedule.rs`: the timer and reminder tools, and what the model is told after each.
- The long pages: [actions.md](../actions.md) and [tools.md](../tools.md).
