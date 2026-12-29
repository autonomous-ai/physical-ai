# `pai-stop`: detects spoken requests to stop

## What it owns

Hearing "stop", "wait" and "hold on" in the sound itself, so the lamp needn't wait for the words. It says so at once on `stop/heard`.

- **How sure is sure enough.** The bar is 0.9, lower while the lamp speaks (0.7) or a skill or an act moves it (0.8), when a word is harder to hear.
- **Whether it was a person.** It drops a word the lamp is saying itself, and a sound with no speech in it.
- **When it listens:** only while the lamp speaks, moves, runs a skill or shows an act somebody asked for, be it of light alone (`act/now`), and for 5 s after. With the lamp still there is nothing to stop.

It can't tell "stop" from "wait": one score covers all three, so `word` is left empty. It says what the word was heard over: the lamp's words, a move, both or nothing (`over`).

**Over the lamp's own voice it looks twice** (`stop/looked`). That voice hides a soft word, so there a score of 0.3 is a hint: it asks `pai-sound` for the last four seconds of the microphone and of what the speaker was given (`sound/pair`), takes the lamp's voice out of them, and lets the same model hear them again. It says what both looks gave, once for each hint. `pai-mind` goes by it only in a line nobody could read: there a stop word over the lamp's voice stands if its look without that voice keeps it at 0.7 ([call.md](../call.md)). For this it keeps four seconds of sound in memory while it listens, and writes none.

## What it never does

- It does not decide that a person said stop. That is `pai-mind`, which reads the words, and `pai-gate` while `pai-mind` is away. Without `pai-stop` the lamp still stops, later, by the words.
- It does not stop anything. `pai-gate` holds the motors as soon as it hears a word, and asks the stop on `act/request`; `pai-speak` cuts the speech, `pai-body` the move.
- It does not hear the lamp's name. That is `pai-name`; the two share its listening code.
- It does not hold the microphone, or take the lamp's own voice out of the sound as it comes. That is `pai-sound`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `mic2/over_voice` | – | `pai-sound` |
| `skills/events` | – | `pai-skills` |
| `voice/line` | – | `pai-speak` |
| `voice/playout` | – | – |
| `voice/said` | – | – |
| `voice/saying` | event | `pai-speak` |
| `voice/sentence` | event | – |
| `voice/state` | – | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `stop/heard` | event | `pai-gate`, `pai-hear`, `pai-mind`, `pai-world` |
| `stop/looked` | event | `pai-mind` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/stop/src/main.rs`](../../../os/crates/stop/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-stop.service`
- **Tests:** beside the code and in `os/crates/stop/tests/count.rs`, `os/crates/stop/tests/program.rs`
- From `os/` run `cargo test --locked -p pai-stop --lib`.
- **Scenes that check a topic it writes:** `act-turns`, `split-stop`

<!-- /facts -->

## Rules to go

None. The audit of 24 Dec 2026 read 8 fixed rules here and would keep them all: safety, a reflex, signal processing or plumbing.

## Run it alone

`alone.sh` can't start it: `pai-sim` has no microphone sound for it, and it needs two model files. The stop model itself is built in.

**With nothing but Rust,** the tests of its rules, from `os/`:

```sh
cargo test --locked -p pai-stop
```

**With the two files,** `melspectrogram.onnx` and `embedding_model.onnx`, in a folder `MODELS` (the download loop is in [train-call.md](../train-call.md)). `stop.wav` is one stop word, 16 kHz, one channel, 16 bits. Give full paths. From `os/`:

```sh
# the real program on a bus of its own, with your clip played to it
PAI_STOP_MODELS=MODELS PAI_STOP_SOUND=stop.wav cargo test --locked -p pai-stop --test program -- --ignored --nocapture
# how often a long recording of a room is taken for a stop
cargo run --release -p pai-stop --example room -- MODELS ROOM.wav
```

No scene runs the real `pai-stop`. In a scene, `stop sound` stands in for what it says. `python3 os/tools/brain-v3-acceptance/run-scene.py first-hold-stop` shows what the other programs do with it.

## Start reading here

- `os/crates/stop/src/lib.rs`: the bars and why each has its value, and `Once`: when a run of scores is one word.
- `os/crates/stop/src/main.rs`: the loop: when it listens, and what it says.
- `os/crates/stop/src/own.rs`: is the lamp saying the word itself? `os/crates/stop/src/speech.rs`: is anyone speaking?
- `os/crates/stop/tests/program.rs`: the whole program with a clip.
- The long page is [stop-word.md](../stop-word.md): the model, and how it was measured.
