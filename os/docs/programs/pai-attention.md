# `pai-attention`: chooses where the lamp looks

## What it owns

One focus: which face the lamp attends to, and why (`called`, `heard`, `speaking`, `facing` or `arrived`, in that order).

- **When the focus moves.** It stays on a face until another has a better reason, or until the face has been out of view for 1 s. While the lamp speaks, only a call by name moves it off a face still in view.
- **Where the head should aim:** `body/gaze_command` after each look of the eyes. With no face in the picture, it works out where the head of a person near must be from their body. While the stream attends to a thing or to nothing (`world/state`'s `signals.mind`), it says too that the head isn't to follow them, unless they call, speak or are in a talk.
- **When to ask for a turn to someone:** one `look` on `act/request` when the focus moves to a person who called, came or speaks, and one as each line the lamp hears begins, so they see it heard them.

## What it never does

- It does not move the servos. That is `pai-body`.
- It does not decide who gets the head when two programs want it. That is `pai-act`.
- It does not judge whether the lamp was called. That is `pai-mind`; the name's first sign comes from `pai-name`.
- It does not know who a face is. `pai-eyes` recognises people; the focus carries only a passing face id, never a name.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-controls`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world` |
| `attention/focus` | kept | `pai-world` |
| `body/gaze_command` | kept | `pai-body`, `pai-thought` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/attention/src/main.rs`](../../../os/crates/attention/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-attention.service`
- **Tests:** beside the code and in `os/crates/attention/tests/full_log.rs`, `os/crates/attention/tests/kinds.rs`, `os/crates/attention/tests/program.rs`
- From `os/` run `cargo test --locked -p pai-attention --lib`.
- **Scenes that check a topic it writes:** `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `door-phone`, `door-said`, `first-arrival`, `first-arrival-awake`, `first-joke`, `first-two-talking`, `go-on-after-wait`, `idle-shift`, `light-at-its-lowest`, `living-heard`, `mind-quiet-talk`, `news-on-the-phone`, `seam-answer-waits`, `seam-asked-stop`, `seam-looks-line`, `seam-record`, `seam-same-ask`, `seam-wish-left`, `thought-acts-first`, `thought-feeling-acts`, `thought-finds-thing`, `thought-hello-waits`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-no-room`, `thought-theirs-first`, `thought-tools`, `thought-waited`, `thought-welcome`, `warning-over-story`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 22 fixed rules here and marked 4 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| While the lamp speaks, its focus stays, unless someone else calls it (`settle`) | The fault under it: the motors' sound cuts the lamp's own answer |
| The one who called keeps the focus for 15 s (`CALLED_US`) | One fact from `pai-world`: is a conversation open? |
| No aim at a face smaller than 15% of the picture's height (`NEAR`) | The reflex stays for near faces. The stream asks for a look at someone far |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-attention
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap attention/focus     # the stand-in person, why `facing`; leave this running
pai-sim people 0 LAMP                      # in a third terminal: about 1 s later the focus is nobody
pai-sim people 1 LAMP                      # and someone again
```

`pai-bus --root BUS tap body/gaze_command` shows the aim made from the same looks.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py act-rank`. Someone comes in at the side and calls the lamp while the stream asks for a nod. The turn to that person must win the head. It needs no key: the models are scripted.

## Start reading here

- `os/crates/attention/src/lib.rs`: all of the judging. Read the notes at the top, then `reason` and `settle` (the focus), `aim` and `ask`.
- `os/crates/attention/src/main.rs`: the topics in and out, and the loop.
- `os/crates/attention/src/tests.rs`: each rule as a small case.
- The long page is [attention-focus.md](../attention-focus.md). ([attention.md](../attention.md) is about whom the voice answers, not this program.)
