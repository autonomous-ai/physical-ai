# `pai-turn-end`: estimates whether a speaker has finished a turn

## What it owns

This child of [hearing](pai-hear.md) loads a pinned model, writes a ready frame, then reads one audio request at a time on standard input and returns its result on standard output.

## What it never does

It opens no microphone and publishes no bus verdict. Its parent decides how to use the estimate.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/turn-end/src/main.rs`](../../../os/crates/turn-end/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/turn-end/tests/it/fast.rs`, `os/crates/turn-end/tests/it/parity.rs`
- From `os/` run `cargo test --locked -p pai-turn-end`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

The package tests check the worker protocol. A model file is needed for the separate installation check.

## Start reading here

`os/crates/turn-end/src/main.rs` documents the wire format, model check and worker lifetime.
