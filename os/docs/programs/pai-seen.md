# `pai-seen`: turns permitted camera observations into activity reports

## What it owns

It follows opt-in, sensor permission and room state. While the owner's yes stands and the gate is open, it sends small pictures of the desk to the perception service, when that is configured, and publishes the activity, posture and sightings that come back.

## What it never does

Camera frames cannot pass a closed gate. Without the account connection it drops the copies. It keeps no picture, and it says nothing aloud: neither that it looks nor that it stopped.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | `pai-health` |
| `camera/image` | – | `pai-eyes` |
| `consent/state` | – | `pai-setup` |
| `expression/state` | kept | `pai-expression` |
| `gate/senses` | kept | `pai-gate` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `memory/forgot` | – | `pai-memory` |
| `room/activity` | – | `pai-eyes` |
| `room/presence` | – | `pai-eyes` |
| `room/stood_up` | – | `pai-eyes` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `humans/doing` | – | `pai-world` |
| `humans/doing_more` | – | `pai-world` |
| `humans/doing_seen` | – | – |
| `humans/posture` | – | `pai-world` |
| `seen/opt_in` | – | `pai-eyes` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/seen/src/main.rs`](../../../os/crates/seen/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-seen.service`
- **Tests:** beside the code and in `os/crates/seen/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-seen --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests for the gate, bursts and activity state.

## Start reading here

`os/crates/seen/src/gate.rs` checks whether a frame may be used.
