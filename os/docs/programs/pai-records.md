# `pai-records`: applies retention to closed voice records

## What it owns

It reads a retention policy, inventories recognized record directories, checks the live-process guard and writes a result file. The reporting mode turns the saved result into a diagnostic.

## What it never does

It leaves active and unrecognized records alone. Checking the inventory is dry by default.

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

- Start in [`os/crates/records/src/main.rs`](../../../os/crates/records/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-records.service`
- **Tests:** beside the code and in `os/crates/records/tests/records.rs`, `os/crates/records/tests/records_control.rs`, `os/crates/records/tests/release_pair_systemd.rs`, `os/crates/records/tests/support/release_pair/host.rs`
- From `os/` run `cargo test --locked -p pai-records --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests to exercise inventory, policy and result handling on test directories.

## Start reading here

`os/crates/records/src/main.rs` separates retention from reporting.
