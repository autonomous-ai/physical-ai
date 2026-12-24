# `pai-attention`: one focus: where it looks

## What it owns

One focus: which face the lamp attends to, and why (`called`, `speaking`, `facing` or `arrived`, in that order).

- **When the focus moves.** It stays on a face until another has a better reason, or until the face has been out of view for 1 s. While the lamp speaks, only a call by name moves it off a face still in view.
- **Where the head should aim:** `body/gaze_command` after each look of the eyes. With no face in the picture, it works out where the head of a person near must be from their body.
- **When to ask for a turn to someone:** one `look` on `act/request` when the focus moves to a person who called, came or speaks.

## What it never does

- It does not move the servos. That is `pai-body`.
- It does not decide who gets the head when two programs want it. That is `pai-act`.
- It does not judge whether the lamp was called. That is `pai-call`; the name's first sign comes from `pai-name`.
- It does not know who a face is. `pai-eyes` recognises people; the focus carries only a passing face id, never a name.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/verdict` | kept | `pai-call` |
| `humans/bodies/tracked` | – | `pai-eyes` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `name/heard` (not yet) | – | `pai-name` |
| `name/rising` | – | `pai-name` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act` |
| `attention/focus` | kept | `pai-world` |
| `body/gaze_command` | kept | `pai-body` |

## Its code and tests

- **Code:** `os/crates/attention`
- **On a lamp:** `os/deploy/product/pai-attention.service`
- **Tests:** beside the code and in `os/crates/attention/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-attention`
- **Scenes that check a topic it writes:** `act-rank`, `act-turns`, `first-arrival`, `first-joke`, `first-two-talking`, `seam-answer-waits`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-welcome`

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

Look at these first (our reading of the code, not a ruling):

- The fixed order of reasons (`Why` in `os/crates/attention/src/lib.rs`, not a constant): who wins the lamp's attention.
- `CALLED_US` (15 s) and `RISING_US` (2 s): how long the one who called keeps the focus, after a call and after the name's first sign.
- `NEAR` (0.15 of the picture's height): which people are too far away to turn to. `pai-world` has its own bar for near, 0.14: two programs judge one thing.
- `TURN_MS` (2 s): how long a turn to someone holds the head against other moves.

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
