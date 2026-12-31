# `pai-health`: combines component reports into lamp health

## What it owns

The service reads `diagnostics` and the last self-test, checks expected parts and samples the board. It publishes health, board readings, heat and online status. Its command-line view reads the reports back for a person.

## What it never does

It reports a failing part. Restarting that part belongs to [keeper](pai-keeper.md).

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/state` | – | `pai-health` |
| `diagnostics` | – | `pai-air`, `pai-attention`, `pai-body`, `pai-controls`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-health`, `pai-hear`, `pai-keeper`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-name`, `pai-posture`, `pai-same-voice`, `pai-schedule`, `pai-seen`, `pai-settings`, `pai-sound`, `pai-speak`, `pai-stop`, `pai-surround`, `pai-tasks`, `pai-thought`, `pai-world` |
| `robot/health` | – | `pai-health` |
| `robot/selftest` | – | `pai-selftest` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `board/heat` | – | `lamp-update`, `pai-npu`, `pai-seen`, `pai-world` |
| `board/state` | – | `pai-cloud`, `pai-health`, `pai-name`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `robot/health` | – | `lamp-update`, `pai-cloud`, `pai-health`, `pai-keeper`, `pai-selftest`, `pai-skills`, `pai-world` |
| `robot/online` | – | `pai-act`, `pai-cloud`, `pai-light`, `pai-mind`, `pai-thought`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/health/src/main.rs`](../../../os/crates/health/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-health.service`
- **Tests:** beside the code and in `os/crates/health/tests/it/board.rs`, `os/crates/health/tests/it/heat.rs`, `os/crates/health/tests/it/program.rs`, `os/crates/health/tests/it/serve.rs`
- From `os/` run `cargo test --locked -p pai-health`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

The board test measures free space on the volume holding the temporary directory. On a nearly full disk set `TMPDIR` to a directory on a volume with space before running the suite.

## Start reading here

`os/crates/health/src/serve.rs` connects the diagnostic inputs and the health publishers.
