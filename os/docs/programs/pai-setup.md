# `pai-setup`: takes the lamp through first boot and configuration

## What it owns

The setup service reads local configuration and setup requests. Companion modes load credentials, persist choices, publish language, voice, place and consent, and watch for a reset. Separate units invoke the same executable.

## What it never does

The stored voice preference is a choice of voice. [Speech](pai-speak.md) makes the sound.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `body/joint_states` | – | `pai-body` |
| `controls/touch` | – | `pai-controls` |
| `robot/shutdown_request` | – | `pai-controls` |
| `voice/line` | – | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/events` | event | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `consent/state` | – | `pai-control`, `pai-ears`, `pai-eyes`, `pai-mind`, `pai-seen`, `pai-skills`, `pai-world` |
| `setup/character` | – | `pai-mind`, `pai-world` |
| `setup/language` | – | `pai-act`, `pai-cloud`, `pai-control`, `pai-hear`, `pai-mind`, `pai-skills`, `pai-world` |
| `setup/meeting` | – | `pai-cloud`, `pai-world` |
| `setup/place` | – | `pai-mind`, `pai-world` |
| `setup/voice` | – | `pai-act`, `pai-control`, `pai-mind`, `pai-world` |
| `setup/zone` | – | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `voice/set` | `pai-act` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/setup/src/main.rs`](../../../os/crates/setup/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-setup.service`
- **Tests:** beside the code and in `os/crates/setup/tests`
- From `os/` run `cargo test --locked -p pai-setup --lib`.
- **Scenes that check a topic it writes:** `first-minute`, `new-lamp`, `new-lamp-restarted`, `see-unwatched`

<!-- /facts -->

## Run it alone

Use the package tests. They exercise setup without resetting a lamp.

## Start reading here

`os/crates/setup/src/serve.rs` runs setup. `os/crates/setup/src/change.rs` applies later choices.
