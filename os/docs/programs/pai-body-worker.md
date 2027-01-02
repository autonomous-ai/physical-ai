# `pai-body-worker`: runs the supervised motor loop

## What it owns

The [body supervisor](pai-body.md) passes configuration, process identities and private channels. On Linux the worker drives the hardware, reports joint readback and returns motion or stop results over those channels.

## What it never does

It offers no independent motion commands on the bus. The supervisor owns the public requests.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/body/src/bin/pai-body-worker.rs`](../../../os/crates/body/src/bin/pai-body-worker.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/body/tests`
- From `os/` run `cargo test --locked -p pai-body`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the shared body package tests. The worker needs a supervisor and its private startup arguments to run on hardware.

## Start reading here

`os/crates/body/src/bin/pai-body-worker.rs` checks the launch arguments. `os/crates/body/src/runtime/native.rs` runs the device loop.
