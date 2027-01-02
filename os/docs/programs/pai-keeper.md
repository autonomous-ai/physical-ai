# `pai-keeper`: supervises the lamp’s running parts

## What it owns

It reads health reports and unit state, reports which parts are running and can start, stop or restart them. It can pause the lamp while coordinating changes. Its command line also prepares the package layout.

## What it never does

Watching alone cannot restart a sick part. Automatic intervention requires `--act`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `robot/health` | – | `pai-health` |
| `voice/state` | – | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `robot/pause` | – | `pai-body`, `pai-control`, `pai-expression`, `pai-mind`, `pai-skills`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/keeper/src/main.rs`](../../../os/crates/keeper/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** beside the code and in `os/crates/keeper/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-keeper --lib keep::`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

The focused tests exercise decisions about failed parts and restarts. The full package suite also needs a filesystem that preserves the set-group-ID bit on directories.

## Start reading here

`os/crates/keeper/src/keep.rs` decides what to do about a report. `os/crates/keeper/src/package.rs` prepares the installation.
