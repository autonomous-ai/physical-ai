# `pai-name`: hears its name

## What it owns

It hears "Hey Lamp" and "Lamp ơi" in the sound itself, before there are any
words. It owns:

- **the score:** how sure the name model is, many times a second;
- **what is one hearing:** a run of high scores is one call, said once on
  `name/heard` with its best score and how long ago it was;
- **the first sign,** `name/rising`, said as soon as the score reaches the bar,
  so that the lamp can react before the name is over;
- **the near miss,** `name/near`, for a score under the bar.

It keeps no sound: a fraction of a second, then only numbers.

## What it never does

- It does not decide that the lamp was called. `pai-call` does, from this score
  and other facts.
- It does not turn the head. `pai-attention` asks for that and `pai-body` moves.
- It does not hear "stop". `pai-stop` does, with its own model and this crate's
  code.
- It does not open the microphone. `pai-voice` does, and shares the sound.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `mic2/audio` | – | `pai-voice` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `name/heard` | – | `pai-body`, `pai-call`, `pai-control`, `pai-expression`, `pai-skills`, `pai-thought`, `pai-voice`, `pai-world`; not yet: `pai-attention` |
| `name/near` | – | `pai-call`, `pai-voice` |
| `name/rising` | – | `pai-attention`, `pai-voice` |
| `name/step` | – | `pai-voice` |

## Its code and tests

- **Code:** `os/crates/name`
- **On a lamp:** `os/deploy/product/pai-name.service`
- **Tests:** beside the code and in `os/crates/name/tests/it/quiet_models.rs`, `os/crates/name/tests/it/review_2026_10_14.rs`, `os/crates/name/tests/it/shared_models.rs`, `os/crates/name/tests/it/step_models.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-name`
- **Scenes that check a topic it writes:** `act-turns`

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

Look at these first. This is a reading of the code, not a ruling:

- `DEFAULT_LEAST`, 0.9 (`main.rs`): the score from which the name counts as
  heard. It is a detector's bar, so it may be signal processing. But a call just
  under it turns no head, and a person would ask why.

`SAME_CALL`, 320 ms, only joins two peaks of one call. It reads as signal
processing.

## Run it alone

It needs a microphone and its models. `pai-sim` starts it only together with
`pai-ears`. From `os/`:

```sh
cargo build --release --locked -p pai-sim -p pai-bus -p pai-body -p pai-control -p pai-ears -p pai-name
mkdir -p -m 700 ~/.lampsim
env -u XDG_RUNTIME_DIR target/release/pai-sim run ~/.lampsim/name --page
```

Open the page it prints, allow the microphone and say "Hey Lamp". In place of
`--page`, `--microphone` uses this computer's own microphone and needs `ffmpeg`.
The models are fetched once, so the first start needs the network. No key. Watch:

```sh
target/release/pai-bus --root ~/.lampsim/name/bus tap name/heard
```

- **With models and a sound file, no microphone:** `pai-name check MODELS_DIR
  FILE...` prints the scores and touches no bus.
- **With none of these:** the tests above. Those that need the models are
  skipped.
- **Scene:** `python3 os/tools/brain-v3-acceptance/run-scene.py first-hey` shows
  what the others do with the name. It does not run this program: `pai-sim` says
  `name/heard` in its place.

## Start reading here

- `os/crates/name/src/main.rs`: the options, the loop, and what is said on the bus.
- `os/crates/name/src/said.rs`: how scores become one hearing. Short, and the
  heart of it.
- `os/crates/name/src/hear.rs`: the three models, from sound to score.
- `os/crates/name/src/embed.rs`: how several time steps share the work.
- `os/crates/name/examples/name_replay.rs`: scores recordings at several bars.

Long pages: [name.md](../name.md), and [train-call.md](../train-call.md) for
training the model.
