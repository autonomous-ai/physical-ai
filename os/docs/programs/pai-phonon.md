# `pai-phonon`: synthesizes speech locally for the lamp

## What it owns

When selected, it loads the pinned voice model and serves synthesis requests through `/run/pai-phonon/phonon.sock`. It returns audio to the speech program over the socket.

## What it never does

It leaves playback to [sound](pai-sound.md). With no selected voice it waits without fetching the model.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/phonon/src/main.rs`](../../../os/crates/phonon/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-phonon.service`
- **Tests:** beside the code and in `os/crates/phonon/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-phonon`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests. A full synthesis benchmark also requires the selected model.

## Start reading here

`os/crates/phonon/src/serve.rs` handles the local socket. `os/crates/phonon/src/engine.rs` runs synthesis.
