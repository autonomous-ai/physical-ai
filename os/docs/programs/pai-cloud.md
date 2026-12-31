# `pai-cloud`: connects the lamp to its account through the broker

## What it owns

It reads account and broker configuration, forwards selected lamp reports and routes incoming chat, device and account requests to local handlers. It also serves the day-usage query and publishes relay proximity.

## What it never does

The broker connection stays off until enabled. Each requested device action goes to its local owner.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `air/state` | – | `pai-air` |
| `board/state` | – | `pai-health` |
| `call/verdict` | kept | `pai-mind` |
| `chat/out` | – | – |
| `devices/ask` | – | – |
| `gate/muted` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `light/state` | – | `pai-light` |
| `messages/out` | – | `pai-skills` |
| `mind/decision` | event | `pai-mind` |
| `reports/request` | – | `pai-act` |
| `robot/health` | – | `pai-health` |
| `robot/online` | – | `pai-health` |
| `robot/selftest` | – | `pai-selftest` |
| `setup/language` | – | `pai-setup` |
| `setup/meeting` | – | `pai-setup` |
| `speaker/played` | – | `pai-sound` |
| `update/status` | – | `lamp-update` |
| `voice/state` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `account/state` | – | `pai-world` |
| `agent/step` | – | `pai-bridge`, `pai-control`, `pai-world` |
| `attachments/arrived` | – | `pai-world` |
| `character/energy` | – | `pai-world` |
| `chat/in` | – | `pai-world` |
| `devices/answer` | – | `pai-world` |
| `relay/near` | kept | `pai-hear`, `pai-mind`, `pai-speak`, `pai-world` |
| `reports/state` | – | `pai-act`, `pai-world` |
| `update/check` | – | `lamp-update`, `pai-world` |
| `update/engine_install` | – | `lamp-update`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `cloud/day_used` | `pai-skills` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `eyes/photo` | `pai-eyes` |
| `eyes/who` | `pai-eyes` |
| `gate/mute` | `pai-gate` |
| `memory/forget` | `pai-memory` |
| `mind/hear` | `pai-mind` |
| `schedule/call` | `pai-schedule` |
| `skills/catalog` | `pai-skills` |
| `skills/state` | `pai-skills` |
| `tasks/app_engine_default` | `pai-tasks` |
| `tasks/app_engine_default_state` | `pai-tasks` |
| `volume/call` | `pai-sound` |

## Its code and tests

- Start in [`os/crates/cloud/src/main.rs`](../../../os/crates/cloud/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-cloud.service`
- **Tests:** beside the code and in `os/crates/cloud/tests`
- From `os/` run `cargo test --locked -p pai-cloud --lib onboarding_page::`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the package tests to check local routing with test messages.

## Start reading here

`os/crates/cloud/src/main.rs` selects the broker and local connections. `os/crates/cloud/src/relay_near.rs` reports nearby relays.
