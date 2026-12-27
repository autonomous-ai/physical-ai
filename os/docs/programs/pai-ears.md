# `pai-ears`: reads microphone 1: the room's sounds

## What it owns

It hears the room, not the words. It owns microphone 1, in the base, and says:

- **how loud the room is** (`ears/level`), beside the room's own quiet, which it
  measures over the last 30 s;
- **a sudden sound** (`ears/sudden`), short and far above that quiet;
- **what kind of sound it is** (`ears/classes`): the likeliest five of
  eleven everyday kinds, by name ("a dog barking", "knocking"), each with how
  sure it is, heard by microphone 2, in the head, as `pai-sound` gives it. It
  puts no bar on them: who reads them decides. Beside
  them the scores of speech, music, laughter, a door and footsteps, always.

Asked with a sound attached (`ears/somebody`, from `pai-hear` alone), it answers
how sure the same model is that somebody speaks in it, in the second where it is
surest. It puts no bar on that either, the sound is gone with the answer, and it
needs no yes to room sounds: it is given a line, never the room.

It listens only while the voice's lease on `voice/privacy` says yes. It names
sounds only with a person's yes to room sounds. It keeps no sound.

## What it never does

- It does not hear words, or when a person's turn starts and ends. `pai-voice`
  does, on microphone 2.
- It does not hear the name (`pai-name`) or "stop" (`pai-stop`).
- It does not react to a knock. `pai-expression` glances, and `pai-thought`
  decides anything more, from what `pai-world` tells it.
- It does not decide if it may listen. `pai-voice` gives the lease, and
  `pai-gate` holds the mute.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/senses` | kept | `pai-gate`, `pai-hear` |
| `mic1/audio` | – | `pai-voice` |
| `mic2/audio` | – | `pai-sound`, `pai-voice` |
| `speaker/played` | – | `pai-hear`, `pai-sound` |
| `voice/state` | – | `pai-speak`, `pai-voice` |

From the hardware: microphone 1.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `ears/classes` | – | `pai-skills`, `pai-world` |
| `ears/level` | – | `pai-hear`, `pai-voice` |
| `ears/sudden` | – | `pai-world` |
| `mic1/audio` | – | `pai-control`, `pai-hear`, `pai-name`, `pai-sound`, `pai-voice` |

## Asks

| It answers | Asked by |
|---|---|
| `ears/somebody` | no program |

## Its code and tests

- **Code:** `os/crates/ears`
- **On a lamp:** `os/deploy/product/pai-ears.service`
- **Tests:** beside the code and in `os/crates/ears/tests/body_sounds_stay_home.rs`, `os/crates/ears/tests/its_own_sounds.rs`, `os/crates/ears/tests/pcm_bus.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-ears`
- **Scenes that check a topic it writes:** `thought-knock`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 51 fixed rules here and marked 8 to go. One is gone since: a quiet moment was never put to the model and told as five zeros. The ones people notice most:

| Rule | What replaces it |
|---|---|
| After a sudden sound, none for 1 s (`rest_ms`) | Nothing: `pai-world` already merges them |

## Run it alone

It needs a microphone and its models. `pai-sim` starts it only together with
`pai-name`. From `os/`:

```sh
cargo build --release --locked -p pai-sim -p pai-bus -p pai-body -p pai-control -p pai-ears -p pai-name
mkdir -p -m 700 ~/.lampsim
env -u XDG_RUNTIME_DIR target/release/pai-sim run ~/.lampsim/ears --page
```

Open the page it prints and allow the microphone. In place of `--page`,
`--microphone` uses this computer's own microphone and needs `ffmpeg`. The models
are fetched once, so the first start needs the network. No key. Turning the
microphone on is your yes to room sounds. Then clap, and watch:

```sh
target/release/pai-bus --root ~/.lampsim/ears/bus tap ears/sudden
```

- **With only a sound file** (16 kHz, one channel, 16-bit): `pai-ears check
  FILE...` prints its sudden sounds. No model, no bus.
- **With nothing:** the tests above. `pai-sim sound door DIR` and `pai-sim clap DIR`
  put a sound on the bus in this program's place, to try who listens.
- **Scene:** `python3 os/tools/brain-v3-acceptance/run-scene.py thought-knock`
  shows what a knock does. It does not run this program: `pai-sim` says the knock.

## Start reading here

- `os/crates/ears/src/lib.rs`: the `Listener`: level, quiet, sudden. No hardware.
- `os/crates/ears/src/privacy_runtime.rs`: the loop a lamp runs: open the
  microphone, listen, close it.
- `os/crates/ears/src/privacy.rs`: when it may listen. One comment there says the
  model never runs on a lamp with no slide; the code does run it, with the yes.
- `os/crates/ears/src/classes.rs`: the model, its sounds and music styles.
- `os/crates/ears/src/somebody.rs`: `ears/somebody`, "is there a voice in this?".
- `os/crates/ears/src/main.rs`: the options and `check`.

Long pages: [ears.md](../ears.md), [sound-events.md](../sound-events.md).
