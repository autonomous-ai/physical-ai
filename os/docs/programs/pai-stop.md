# `pai-stop`: hears "stop", "wait" and "hold on" in the sound

## What it owns

Hearing "stop", "wait" and "hold on" in the sound itself, so the lamp needn't wait for the words. It says so at once on `stop/heard`.

- **How sure is sure enough.** The bar is 0.9, lower while the lamp speaks (0.7) or a skill or an act moves it (0.8), when a word is harder to hear.
- **Whether it was a person.** It drops a word the lamp is saying itself, and a sound with no speech in it.
- **When it listens:** only while the lamp speaks, moves, runs a skill or shows an act somebody asked for, be it of light alone (`act/now`), and for 5 s after. With the lamp still there is nothing to stop.

It can't tell "stop" from "wait": one score covers all three, so `word` is left empty. It says what the word was heard over: the lamp's words, a move, both or nothing (`over`). It keeps no sound.

## What it never does

- It does not decide that a person said stop. That is `pai-mind`, which reads the words, and `pai-gate` while `pai-mind` is away. Without `pai-stop` the lamp still stops, later, by the words.
- It does not stop anything. `pai-gate` holds the motors as soon as it hears a word, and asks the stop on `act/request`; `pai-voice` cuts the speech, `pai-body` the move.
- It does not hear the lamp's name. That is `pai-name`; the two share its listening code.
- It does not hold the microphone, or take the lamp's own voice out of the sound. That is `pai-voice`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `mic2/over_voice` | – | `pai-sound`; by the design, not seen in the code: `pai-voice` |
| `skills/events` | – | `pai-skills` |
| `voice/line` | – | `pai-speak`; by the design, not seen in the code: `pai-voice` |
| `voice/playout` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-voice` |
| `voice/said` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-voice` |
| `voice/saying` | event | `pai-speak` |
| `voice/sentence` (the design's; not seen in the code) | event | by the design, not seen in the code: `pai-voice` |
| `voice/state` | – | `pai-speak`; by the design, not seen in the code: `pai-voice` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `stop/heard` | event | `pai-gate`, `pai-hear`, `pai-mind`, `pai-world` |

## Its code and tests

- **Code:** `os/crates/stop`
- **On a lamp:** `os/deploy/product/pai-stop.service`
- **Tests:** beside the code and in `os/crates/stop/tests/count.rs`, `os/crates/stop/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-stop`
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
