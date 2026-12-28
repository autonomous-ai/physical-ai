# `pai-settings`: stores guarded changes to local settings

## What it owns

The service reads a private catalog and saved values. A client can read state or send changes through its local socket. It checks the expected state, writes accepted changes to the file store and returns the result.

## What it never does

It refuses unguarded mutations. Serving without the enable switch leaves files, sockets and the bus alone.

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

- Start in [`os/crates/settings/src/main.rs`](../../../os/crates/settings/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/settings/tests/it/client.rs`, `os/crates/settings/tests/it/runtime.rs`, `os/crates/settings/tests/release_pair/fixture.rs`, `os/crates/settings/tests/release_pair.rs`
- From `os/` run `cargo test --locked -p pai-settings --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the package tests for a read, an accepted change and a stale write.

## Start reading here

`os/crates/settings/src/main.rs` parses operator requests. `os/crates/settings/src/runtime.rs` owns serving and diagnostics.
