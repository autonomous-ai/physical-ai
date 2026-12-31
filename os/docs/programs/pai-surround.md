# `pai-surround`: coordinates local setup and maintenance

## What it owns

It reads local configuration and credentials, accepts maintenance requests over HTTP on a private Unix socket and records the operation and staged release on disk. Loopback TCP is an explicit preview option.

## What it never does

Planning and diagnosis leave the network and running services alone. Maintenance requires the configuration and command-line switches together.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/surround/src/main.rs`](../../../os/crates/surround/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/surround/tests`
- From `os/` run `cargo test --locked -p pai-surround`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests. With a private configuration file, the doctor and plan modes inspect it without applying changes.

## Start reading here

`os/crates/surround/src/main.rs` selects a mode and starts the maintenance worker.
