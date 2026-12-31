# `pai-selftest`: checks the parts of one lamp and saves the result

## What it owns

It reads device reports and asks for test output, including a light test and a speaker check. It writes a report under `/var/lib/pai/selftest/`, publishes `robot/selftest` and prints a line for each part.

## What it never does

It does not continuously supervise the parts. [Health](pai-health.md) follows their reports between checks.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `body/hand` | – | `pai-body` |
| `body/joint_states` | – | `pai-body` |
| `controls/state` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `diagnostics` | – | `pai-air`, `pai-attention`, `pai-body`, `pai-controls`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-health`, `pai-hear`, `pai-keeper`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-name`, `pai-posture`, `pai-same-voice`, `pai-schedule`, `pai-seen`, `pai-settings`, `pai-sound`, `pai-speak`, `pai-stop`, `pai-surround`, `pai-tasks`, `pai-thought`, `pai-world` |
| `expression/body` | – | `pai-expression`, `pai-selftest` |
| `gate/muted` | kept | `pai-gate` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `light/command` | kept | `pai-bridge`, `pai-light` |
| `light/drawn` | – | `pai-light` |
| `light/state` | – | `pai-light` |
| `mic2/audio` | – | `pai-sound` |
| `robot/health` | – | `pai-health` |
| `selftest/speaker` | – | `pai-sound` |
| `voice/state` | – | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `expression/body` | – | `pai-body`, `pai-selftest`, `pai-world` |
| `light/test` | – | `pai-light`, `pai-world` |
| `robot/selftest` | – | `pai-body`, `pai-cloud`, `pai-health`, `pai-world` |
| `selftest/speaker/request` | – | `pai-sound`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/selftest/src/main.rs`](../../../os/crates/selftest/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-selftest.service`
- **Tests:** beside the code and in `os/crates/selftest/tests/robots.rs`
- From `os/` run `cargo test --locked -p pai-selftest --lib`.
- **Scenes that check a topic it writes:** `thought-feelings`

<!-- /facts -->

## Run it alone

Run the package tests. A full device check can make the lamp move, light up and sound.

## Start reading here

`os/crates/selftest/src/head.rs` connects the head checks to the bus.
