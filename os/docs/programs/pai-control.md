# `pai-control`: connects paired programs to local lamp functions

## What it owns

It accepts programming requests over its listener and local administration socket, reads the corresponding bus state and returns responses or streams. It also handles app events, publishes pending skill requests and answers `control/skill_yes`.

## What it never does

Pairing does not make the control process the owner of a motor or camera. The device programs perform those operations.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/library` | – | `pai-act` |
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `agent/step` | – | `pai-cloud`, `pai-skills`, `pai-tasks` |
| `apps/call` | – | `pai-mind` |
| `apps/tools` | – | `pai-control` |
| `apps/trigger` | – | `pai-mind` |
| `body/joint_states` | – | `pai-body` |
| `camera/image` | – | `pai-eyes` |
| `control/skills_waiting` | kept | `pai-control` |
| `gate/muted` | kept | `pai-gate` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `mic1/audio` | – | `pai-ears` |
| `mind/decision` | event | `pai-mind` |
| `setup/language` | – | `pai-setup` |
| `tasks/progress` | kept | `pai-tasks` |
| `tasks/status` | – | `pai-tasks` |
| `voice/line` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `apps/called` | – | `pai-mind`, `pai-world` |
| `apps/context` | – | `pai-world` |
| `apps/help` | – | `pai-mind`, `pai-world` |
| `apps/installed` | – | `pai-world` |
| `apps/took` | – | `pai-mind`, `pai-world` |
| `apps/tools` | – | `pai-control`, `pai-mind`, `pai-world` |
| `apps/triggers` | – | `pai-mind`, `pai-world` |
| `control/skills_waiting` | kept | `pai-control`, `pai-mind`, `pai-world` |
| `humans/hands/wanted` | – | `pai-eyes`, `pai-world` |
| `skills/push_kept` | – | `pai-skills`, `pai-world` |
| `speaker/audio` | – | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `control/skill_yes` | `pai-mind` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `camera/glimpse` | `pai-eyes` |
| `gate/mute` | `pai-gate` |
| `hearing/open` | `pai-hear` |
| `memory/forget` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `npu/app` | `pai-npu` |
| `schedule/call` | `pai-schedule` |
| `search/ask` | `pai-search` |
| `services/change` | `pai-services` |
| `services/linked` | `pai-services` |
| `services/read` | `pai-services` |
| `tasks/ask_person` | `pai-tasks` |
| `tasks/asked` | `pai-tasks` |
| `tasks/status` | `pai-tasks` |
| `tasks/targets` | `pai-tasks` |

## Its code and tests

- Start in [`os/crates/control/src/main.rs`](../../../os/crates/control/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-control.service`
- **Tests:** beside the code and in `os/crates/control/tests`
- From `os/` run `cargo test --locked -p pai-control --lib agent_tasks::`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests to check the protocol and request routing.

## Start reading here

`os/crates/control/src/main.rs` describes the listeners and their scope. `os/crates/control/src/agent_tasks.rs` connects the task services.
