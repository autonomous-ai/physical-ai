# `pai-sound`: the sound card: both microphones in, the loudspeaker out, and its own voice taken out of what it hears

## What it owns

TO WRITE

## What it never does

TO WRITE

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

TO WRITE

## Run it alone

TO WRITE

## Start reading here

TO WRITE
