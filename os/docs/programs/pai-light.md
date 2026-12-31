# `pai-light`: chooses and draws the light on the ring

## What it owns

It decides which light the ring shows while the lamp rests, and says it on `light/show`.

- **The person's own light** (`light/command`), as last asked.
- **Every light asked for a short time** (`light/request`): one for each asker, 30 s at most unless it is renewed, and which of them wins.
- **How each ask ended:** one end on `act/progress` for each request with an `id`, and `light/outranked` to an asker whose light is hidden.

**It draws the ring** (`--draws`): the lamp's own light, the speaking face, the red breath of the privacy slide and the asleep face. It keeps the person's light across a restart, and at each start the ring opens like an eye.

## What it never does

- Only the instance with `--draws` drives the ring.
- It does not decide whether the lamp may hear. It shows what `pai-gate` says.
- It does not choose a colour for a feeling or an idea. `pai-expression`, `pai-skills` and `pai-thought` (through `pai-act`) ask for one.
- It does not give the lamp's minds their turn on the light. That is `pai-act`.
- It does not understand "make it blue". `pai-mind` turns that into the `light` tool's call.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/unplug_request` | – | `pai-skills` |
| `body/unplug_state` | – | `pai-body` |
| `controls/pet` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `expression/state` | kept | `pai-expression` |
| `expression/unplug_state` | – | `pai-expression` |
| `gate/hold` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-hear` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `light/command` | kept | `pai-bridge`, `pai-light` |
| `light/drawn` | – | `pai-light` |
| `light/reached` | – | `pai-light` |
| `light/request` | event | `pai-act` |
| `light/show` | kept | `pai-light` |
| `light/state` | – | `pai-light` |
| `light/test` | – | `pai-selftest` |
| `output/caps` | – | `pai-sound` |
| `robot/online` | – | `pai-health` |
| `speaker/played` | – | `pai-sound` |
| `update/status` | – | `lamp-update` |
| `voice/now` | – | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/light` | – | `pai-act`, `pai-world` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `light/command` | kept | `pai-light`, `pai-selftest`, `pai-world` |
| `light/drawn` | – | `pai-light`, `pai-selftest`, `pai-world` |
| `light/outranked` | – | `pai-skills`, `pai-world` |
| `light/reached` | – | `pai-light`, `pai-skills`, `pai-world` |
| `light/show` | kept | `pai-act`, `pai-light`, `pai-skills`, `pai-world` |
| `light/sign` | – | `pai-world` |
| `light/state` | – | `lamp-update`, `pai-act`, `pai-bridge`, `pai-cloud`, `pai-light`, `pai-selftest`, `pai-skills`, `pai-world` |
| `ring/unplug_state` | – | `pai-skills`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `light/call` | `pai-act` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/light/src/main.rs`](../../../os/crates/light/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-light.service`
- **Tests:** beside the code and in `os/crates/light/tests/answer.rs`, `os/crates/light/tests/full_log.rs`, `os/crates/light/tests/one_breath.rs`, `os/crates/light/tests/program.rs`
- From `os/` run `cargo test --locked -p pai-light --lib`.
- **Scenes that check a topic it writes:** `act-two-marks`, `door-phone`, `door-said`, `light-at-its-lowest`, `living-heard`, `skill-light-out`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `thought-tools`, `warning-talked-into`

<!-- /facts -->

## Rules to go

None. The audit of 24 Dec 2026 read 13 fixed rules here and would keep them all: safety, a reflex, signal processing or plumbing.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-light
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap light/show          # at least once a second; leave this running
pai-bus --root BUS pub light/command latest '{"on":true,"colour":"blue","level":3}' --type pai_msgs/Light
```

After the second command, `person` in `light/show` is that blue light.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-step`. Someone arrives and the stream asks for a warm light and a look. It checks that `light/show` carries that request, and that it has one end on `act/progress`. It needs no key: the models are scripted.

## Start reading here

- `os/crates/light/src/requests.rs`: the heart: who holds a request, who wins, and how each ends. Read the notes at the top, then `standing` and `take`.
- `os/crates/light/src/asks.rs`: one look at the topics: what is read, and what is said.
- `os/crates/light/src/ring.rs`: what the ring is told, and which face shows while the lamp may not hear.
- `os/crates/light/src/main.rs`: the loop. `os/crates/light/src/scene.rs`: the virtual lamp's clock.
- `os/crates/light/tests/program.rs`: the program run on a real bus.
- The long page: [light.md](../light.md).
