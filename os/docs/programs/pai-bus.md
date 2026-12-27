# `pai-bus`: inspects the lamp bus from a shell

## What it owns

It lists topics, actions and services, follows `logs`, and can tap a topic or save a recording. `pub` writes one JSON message. `replay` publishes a recording and `call` sends a request to the named service. The topics and service names come from the command line or recording. The tables below show fixed endpoints.

## What it never does

A tap does not consume another reader’s copy of a message.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `logs` | – | – |

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/bus/src/main.rs`](../../../os/crates/bus/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/bus/tests`
- From `os/` run `cargo test --locked -p pai-bus --test it cli::`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests. To observe a running virtual lamp, point `tap` at its bus root and select a topic.

## Start reading here

`os/crates/bus/src/main.rs` maps the shell arguments to bus operations.
