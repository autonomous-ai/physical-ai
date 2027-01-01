# `pai-bridge`: exposes the developer kit’s live bus and viewer

## What it owns

It serves Mirror over HTTP and speaks the Foxglove WebSocket protocol. Subscribing reads a selected bus topic. Client publications go back to the bus and service requests go to the corresponding socket. These names depend on the client. The fixed feeds include the lamp’s state, talk and gestures.

The names served to the laptop are a separate interface. For example, the laptop still calls `voice/say`. When the old voice socket is absent, the bridge routes the words through `act/ask`. The internal speech action is `speak/say`. Other client calls include `body/gaze`, `skills/call`, `apps/list` and `eyes/who`. See [the request handlers](../../../sdk/bridge/src/services.rs) for the mapping to local calls.

## What it never does

The viewer’s `camera/jpeg` is a derived channel. Reading the source frame requires the kit and camera permissions.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `agent/step` | – | `pai-cloud`, `pai-skills`, `pai-tasks` |
| `camera/image` | – | `pai-eyes` |
| `gate/hold` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-hear` |
| `light/state` | – | `pai-light` |
| `room/state` | – | – |
| `voice/heard` | – | – |
| `voice/line` | – | `pai-speak` |
| `voice/now` | – | `pai-speak` |
| `voice/said` | – | – |
| `voice/state` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `light/command` | kept | `pai-light`, `pai-selftest`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `eyes/who` | `pai-eyes` |

## Its code and tests

- Start in [`sdk/bridge/src/main.rs`](../../../sdk/bridge/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-bridge.service`
- **Tests:** beside the code and in `sdk/bridge/tests/bridge.rs`, `sdk/bridge/tests/full_log.rs`, `sdk/bridge/tests/reference_examples.rs`, `sdk/bridge/tests/world_names.rs`
- From `os/` run `cargo test --locked -p lamp-bridge --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the bridge package tests. Check a subscription and the camera gate with the test bus.

## Start reading here

`sdk/bridge/src/lib.rs` describes the channel types, service forwarding and viewer.
