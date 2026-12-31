# `lamp-update`: checks and installs releases for the lamp’s channel

## What it owns

It compares the installed version with the release manifest, checks whether the lamp can update, stages the selected release and publishes progress on `update/status`. Requests can also ask for an engine installation.

## What it never does

The check command reports the proposed change without installing it.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | `pai-health` |
| `gate/muted` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `light/state` | – | `pai-light` |
| `robot/health` | – | `pai-health` |
| `skills/folder` | – | `lamp-update` |
| `tasks/status` | – | `pai-tasks` |
| `update/check` | – | `pai-cloud` |
| `update/engine_install` | – | `pai-cloud` |
| `voice/line` | – | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `skills/folder` | – | `lamp-update`, `pai-skills`, `pai-world` |
| `update/status` | – | `pai-cloud`, `pai-eyes`, `pai-light`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

| It asks | Answered by |
|---|---|
| `tasks/app_engine_default_state` | `pai-tasks` |

## Its code and tests

- Start in [`os/crates/update/src/main.rs`](../../../os/crates/update/src/main.rs).
- **On a lamp:** `os/deploy/product/lamp-update.service`
- **Tests:** beside the code and in `os/crates/update/tests`
- From `os/` run `cargo test --locked -p pai-update --bin lamp-update`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the update package tests above. The installed executable is called `lamp-update`.

## Start reading here

`os/crates/update/src/main.rs` separates a check, one update round and the repeating service.
