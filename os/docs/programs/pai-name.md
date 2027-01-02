# `pai-name`: detects the lamp’s name in microphone audio

## What it owns

It hears "Hey Lamp" and "Lamp ơi" in the sound itself, before there are any
words. It owns:

- **the score:** how sure the name model is, many times a second;
- **what is one hearing:** a run of scores is one call. It is told on
  `name/heard` from its first sign, while the word is still being said, again
  each time it is surer, and once when it is over.

The product unit sets the detector’s `--least` score. Readers use the reported
confidence to decide how the light, head or conversation should respond.

It keeps no sound: a fraction of a second, then only numbers.

## What it never does

- It does not decide that the lamp was called. `pai-mind` does, from this score
  and other facts.
- It does not turn the head. `pai-attention` asks for that and `pai-body` moves.
- It does not tell the lamp's own words. It knows from the voice what the lamp
  says and when each word sounds, as `pai-stop` does, so a "Lamp" of its own is
  told on none of its topics.
- It does not hear "stop". `pai-stop` does, with its own model and this crate's
  code.
- It does not open the microphone. `pai-sound` does, and shares the sound.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | `pai-health` |
| `board/state` | – | `pai-health` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `call/verdict` | kept | `pai-mind` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `mic2/audio` | – | `pai-sound` |
| `mic2/over_voice` | – | `pai-sound` |
| `mic2/sleep_audio` | – | `pai-sound` |
| `speaker/played` | – | `pai-sound` |
| `voice/line` | – | `pai-speak` |
| `voice/saying` | event | `pai-speak` |
| `voice/sentence` | event | – |
| `voice/state` | – | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `name/heard` | – | `pai-act`, `pai-control`, `pai-gate`, `pai-hear`, `pai-mind`, `pai-world` |

## Services and actions

No fixed bus service or action provided.

| It asks | Answered by |
|---|---|
| `hearing/its_name` | `pai-hear` |

## Its code and tests

- Start in [`os/crates/name/src/main.rs`](../../../os/crates/name/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-name.service`
- **Tests:** beside the code and in `os/crates/name/tests`
- From `os/` run `cargo test --locked -p pai-name`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 28 fixed rules here and marked 4 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| If its model fails once on real sound, it stops listening but goes on running (`run`) | It exits, and its unit starts it again |
| The journal prints switches that no longer exist, as "off" (`run`) | Nothing. They go |

## Run it alone

It needs a microphone and its models. `pai-sim` starts it only together with
`pai-ears`. From `os/`:

```sh
cargo build --release --locked -p pai-sim -p pai-bus -p pai-body -p pai-control -p pai-ears -p pai-name
mkdir -p -m 700 ~/.lampsim
env -u XDG_RUNTIME_DIR target/release/pai-sim run ~/.lampsim/name --page
```

Open the page it prints, allow the microphone and say "Hey Lamp". In place of
`--page`, `--microphone` uses this computer's own microphone and needs `ffmpeg`.
The models are fetched once, so the first start needs the network. No key. Watch:

```sh
target/release/pai-bus --root ~/.lampsim/name/bus tap name/heard
```

- **With models and a sound file, no microphone:** `pai-name check MODELS_DIR
  FILE...` prints the scores and touches no bus.
- **With none of these:** the tests above. Those that need the models are
  skipped.
- **Scene:** `python3 os/tools/brain-v3-acceptance/run-scene.py first-hey` shows
  what the others do with the name. It does not run this program: `pai-sim` says
  `name/heard` in its place.

## Start reading here

- `os/crates/name/src/main.rs`: the options, the loop, and what is said on the bus.
- `os/crates/name/src/said.rs`: how scores become one hearing. Short, and the
  heart of it.
- `os/crates/name/src/hear.rs`: the three models, from sound to score.
- `os/crates/name/src/embed.rs`: how several time steps share the work.
- `os/crates/name/examples/name_replay.rs`: scores recordings at several bars.

Long pages: [name.md](../name.md), and [train-call.md](../train-call.md) for
training the model.
