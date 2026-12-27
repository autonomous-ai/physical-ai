# `pai-play`: keeps the retired playback entry point callable

## What it owns

Existing installers and units still invoke this binary. It takes no input, prints `pai-play: off, nothing listening` to standard error and returns success.

## What it never does

It opens no listening socket and plays no sound. [Sound](pai-sound.md) drives the speaker.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/play/src/main.rs`](../../../os/crates/play/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-play.service`
- **Tests:** in `os/crates/play/tests/inactive.rs`
- From `os/` run `cargo test --locked -p pai-play --test inactive`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

The integration test launches the installed entry point and checks both the exit status and the exact line printed.

## Start reading here

`os/crates/play/src/main.rs` is the whole program.
