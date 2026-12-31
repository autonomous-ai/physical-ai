# `pai-sound`: carries sound between the head and the bus

## What it owns

It captures microphone 2 while `gate/senses` permits it. The speaker signal is the reference for echo cancellation. `mic2/audio` carries the cleaned sound and `mic2/over_voice` keeps evidence of a person talking over the lamp.

It takes `speaker/play` samples from [speech](pai-speak.md) and reports how far the device actually played on `speaker/played`. It also owns the volume service and the speaker test. While the senses are open it keeps the last four and a half seconds of the microphone, before anything is taken out, and of what was played beside it, in memory alone. It gives them to `pai-stop` and nobody else (`sound/pair`), and wipes them when the senses shut. The product starts the volume service when configured. The virtual lamp uses `mic1/audio` and `speaker1/play` in place of the devices.

## What it never does

Word recognition belongs to [hearing](pai-hear.md). Permission to capture comes from [the gate](pai-gate.md).

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/senses` | kept | `pai-gate` |
| `mic1/audio` | – | `pai-ears` |
| `output/caps` | – | `pai-sound` |
| `selftest/speaker/request` | – | `pai-selftest` |
| `speaker/play` | – | `pai-speak` |
| `speaker/state` | – | `pai-sound` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/sound` | – | `pai-act`, `pai-world` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `mic2/audio` | – | `pai-eyes`, `pai-hear`, `pai-name`, `pai-selftest`, `pai-world` |
| `mic2/over_voice` | – | `pai-hear`, `pai-name`, `pai-stop`, `pai-world` |
| `mic2/sleep_audio` | – | `pai-name`, `pai-world` |
| `output/caps` | – | `pai-light`, `pai-sound`, `pai-world` |
| `selftest/speaker` | – | `pai-selftest`, `pai-world` |
| `speaker/played` | – | `pai-cloud`, `pai-ears`, `pai-expression`, `pai-hear`, `pai-light`, `pai-mind`, `pai-name`, `pai-speak`, `pai-world` |
| `speaker/state` | – | `pai-sound`, `pai-world` |
| `speaker/volume` | – | `pai-world` |
| `speaker1/play` | – | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `volume/call` | `pai-act`, `pai-cloud`, `pai-skills` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/sound/src/main.rs`](../../../os/crates/sound/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-sound.service`
- **Tests:** beside the code and in `os/crates/sound/tests/as_it_was.rs`, `os/crates/sound/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-sound`.
- **Scenes that check a topic it writes:** `act-two-marks`, `door-phone`, `door-said`, `light-at-its-lowest`, `skill-light-out`, `story-due`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `warning-talked-into`

<!-- /facts -->

## Run it alone

Run the package tests above. In the virtual device tests, follow the input samples to the cleaned stream and the played cursor back to the caller.

## Start reading here

`os/crates/sound/src/serve.rs` connects the microphone and player. `os/crates/sound/src/volume.rs` starts the volume service.
