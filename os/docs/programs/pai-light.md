# `pai-light`: drives the ring of light

## What it owns

It decides which light the ring shows while the lamp rests, and says it on `light/show`.

- **The person's own light** (`light/command`), as last asked.
- **Every light asked for a short time** (`light/request`): one for each asker, 30 s at most unless it is renewed, and which of them wins.
- **How each ask ended:** one `robot/outcome` for each request with an `id`, and `light/outranked` to an asker whose light is hidden.

**It draws the ring** (`--draws`): the lamp's own light, the speaking face, the red breath of the privacy slide and the asleep face. It keeps the person's light across a restart, and at each start the ring opens like an eye. The old voice did this before; the two never run together.

## What it never does

- It does not draw beside `pai-voice`: the ring has one writer.
- It does not decide whether the lamp may hear. It shows what `pai-gate` says.
- It does not choose a colour for a feeling or an idea. `pai-expression`, `pai-skills` and `pai-thought` (through `pai-act`) ask for one.
- It does not give the lamp's minds their turn on the light. That is `pai-act`.
- It does not understand "make it blue". `pai-mind` turns that into the `light` tool's call.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `gate/hold` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate`, `pai-hear` |
| `hearing/turn` | kept | by the design, not seen in the code: `pai-voice` |
| `light/command` | kept | – |
| `light/drawn` | – | – |
| `light/reached` | – | by the design, not seen in the code: `pai-voice` |
| `light/request` | event | `pai-act`; by the design, not seen in the code: `pai-bridge` |
| `light/state` | – | – |
| `robot/online` | – | – |
| `speaker/played` | – | `pai-hear`, `pai-sound` |
| `voice/level` (not yet) | kept | not yet: `pai-voice` |
| `voice/progress` (not yet) | kept | by the design, not seen in the code: `pai-voice` |
| `voice/state` | – | `pai-speak`; by the design, not seen in the code: `pai-voice` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `light/command` | kept | `pai-selftest`, `pai-world` |
| `light/outranked` | – | `pai-skills` |
| `light/show` | kept | `pai-act`, `pai-world`; by the design, not seen in the code: `pai-voice` |
| `robot/outcome` | event | not yet: `pai-mind` |

## Asks

| It answers | Asked by |
|---|---|
| `light/call` | `pai-act` |

## Its code and tests

- **Code:** `os/crates/light`
- **On a lamp:** `os/deploy/product/pai-light.service`
- **Tests:** beside the code and in `os/crates/light/tests/full_log.rs`, `os/crates/light/tests/one_breath.rs`, `os/crates/light/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-light`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `go-on-after-wait`, `idle-shift`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `slide-job`, `slide-sleeps`, `task`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `told-to-sleep`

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

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-step`. Someone arrives and the stream asks for a warm light and a look. It checks that `light/show` carries that request, and that it ends with one `robot/outcome`. It needs no key: the models are scripted.

## Start reading here

- `os/crates/light/src/requests.rs`: the heart: who holds a request, who wins, and how each ends. Read the notes at the top, then `standing` and `take`.
- `os/crates/light/src/asks.rs`: one look at the topics: what is read, and what is said.
- `os/crates/light/src/ring.rs`: what the ring is told, and which face shows while the lamp may not hear.
- `os/crates/light/src/main.rs`: the loop. `os/crates/light/src/scene.rs`: the virtual lamp's clock.
- `os/crates/light/tests/program.rs`: the program run on a real bus.
- The long page: [light.md](../light.md).
