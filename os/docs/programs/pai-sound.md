# `pai-sound`: the sound card: both microphones in, the loudspeaker out, and its own voice taken out of what it hears

## What it owns

It owns the loudspeaker and microphone 2, the one in the head: it plays what it is given and gives out what it hears, with the lamp's own sound taken out.

- **The loudspeaker.** It plays the sound on `speaker/play`, one ask after the other, and tells on `speaker/played` which samples really sounded, when, how loud, and how each ask ended: `whole`, `dropped` or `failed`. Where a block was lost it plays silence of the same length.
- **Microphone 2, twice.** `mic2/audio` has the lamp's own sound taken out, and says of each 20 ms whether what is left is still the lamp's (`own`: yes, no, or not known). `mic2/over_voice` is the same moment with a person who talks over the lamp kept in it.
- **The closed microphone.** While `gate/senses` is shut, or has said nothing for 1.5 s, the microphone is closed, not only silent. The loudspeaker plays on.
- **The volume.** It serves `volume/call`: the level, the mute and the night's limits, kept when the power goes. Its code is the crate `pai-volume`.
- **The self-test's loudspeaker check.** It answers `selftest/speaker/request` from what the microphone heard the last time the lamp spoke, and plays nothing for it.

One program has both devices because only who knows what is played can take it out of what is heard. If a device goes, it is tried again every 250 ms, and `diagnostics` says which one doesn't open.

## What it never does

- It does not open microphone 1, the one in the base. `pai-ears` does. It reads `mic1/audio` only on the virtual lamp, in place of microphone 2; `speaker1/play` too is said only there, and `pai-sim` plays it.
- It knows nothing of words, lines or talks. `pai-hear` makes words of the sound, and `pai-speak` makes sound of words.
- It does not decide whether something may be said, or when. `pai-speak` does, by what `pai-gate` and `pai-act` allow. Nobody but `pai-speak` may give it sound.
- It does not change the volume by itself. A change is taken from `pai-act` alone, the night's limits from `pai-skills`.
- It does not keep or send any sound.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/senses` | kept | `pai-gate` |
| `mic1/audio` | – | `pai-ears`, `pai-voice` |
| `selftest/speaker/request` | – | `pai-selftest` |
| `speaker/play` | – | `pai-speak` |

From the hardware: the microphones.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `mic2/audio` | – | `pai-eyes`, `pai-hear`, `pai-name`, `pai-selftest` |
| `mic2/over_voice` | – | `pai-hear`, `pai-name`, `pai-stop` |
| `selftest/speaker` | – | `pai-selftest` |
| `speaker/played` | – | `pai-cloud`, `pai-ears`, `pai-expression`, `pai-hear`, `pai-light`, `pai-mind`, `pai-name`, `pai-speak`, `pai-world` |
| `speaker1/play` | – | no program |

To the hardware: the speaker.

## Its code and tests

- **Code:** `os/crates/sound`
- **On a lamp:** `os/deploy/product/pai-sound.service`
- **Tests:** beside the code and in `os/crates/sound/tests/as_it_was.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-sound`
- **Scenes that check a topic it writes:** `act-two-marks`, `light-at-its-lowest`, `story-due`, `task-long-talk`, `thought-gave-way`

<!-- /facts -->

## Rules to go

None listed. The register (`os/tools/rules-check/register/sound.tsv`) calls all its fixed numbers plumbing. The audit of 24 Dec 2026 was made before this program.

## Run it alone

`alone.sh` doesn't know it: it needs a sound card, or `pai-sim`'s sound.

**With nothing but Rust,** from `os/`. The tests in `serve/tests.rs` run its whole loop on a real bus, with a made card and microphone; nothing is heard:

```sh
cargo test --locked -p pai-sound
```

**With a recorded pair,** what the microphone heard (16 kHz) and what the loudspeaker played (24 kHz), both raw 16-bit from the same moment on, to see what it would call the lamp's own:

```sh
cargo run --release --locked -p pai-sound --example own -- MIC.pcm RENDER.pcm
```

**With the other programs of a talk,** and no key, speaker or network: a developer's example has its questions asked aloud by the computer's own voices, and counts the answers that were lost. It starts the real `pai-sound`, `pai-hear`, `pai-speak`, `pai-mind`, `pai-act`, `pai-gate` and `pai-controls`, with a stand-in for speech to text, the voice and both models. From `os/`, with `/tmp/clips` and `/tmp/al` as folders of your choice (keep the second path short):

```sh
export F=pai-bus/sim-paths,pai-sim/sim-paths
export P="-p pai-mind -p pai-act -p pai-gate -p pai-controls -p pai-bus -p pai-sim -p pai-sound -p pai-hear -p pai-speak"
sh -c 'cargo build --release --locked --features $F $P --bins && cargo build --release --locked --features $F $P --example answers_aloud'
python3 tools/answers-aloud/clips.py /tmp/clips
target/release/examples/answers_aloud /tmp/al target/release /tmp/clips 1 --part 1/4
```

Add `--echo -10 --late 40` and the lamp hears itself, as in a room. No scene runs the real `pai-sound`: `pai-sim` says `speaker/played` in its place. `python3 os/tools/brain-v3-acceptance/run-scene.py story-due` shows what the others do with that.

## Start reading here

- `os/crates/sound/src/serve.rs`: the threads, and what goes on and off the bus.
- `os/crates/sound/src/player.rs`: which sound is next, what has sounded, and how an ask ended. No device and no clock.
- `os/crates/sound/src/card.rs`: the loudspeaker's thread. It writes silence where there is no sound.
- `os/crates/sound/src/microphone.rs`: the microphone's thread, and the gate that closes it.
- `os/crates/sound/src/reference.rs`: keeps what was played in step with what is heard. The canceller itself is in the crate `os/crates/audio`.
- `os/crates/sound/src/volume.rs`: starts the volume's service, which is `os/crates/volume/src/service.rs`.

Long pages: [hear-and-speak.md](../hear-and-speak.md), [volume.md](../volume.md), [steady-reference.md](../steady-reference.md) and [speaker-check.md](../speaker-check.md).
