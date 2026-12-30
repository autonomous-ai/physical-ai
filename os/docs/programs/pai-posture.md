# `pai-posture`: reports the lamp’s own posture

## What it owns

It turns the raw angles of the joints into one fact, `body/posture`: where the lamp's own body is.

- **The stand:** folded, rising, standing or folding, since when, and how far up (0 to 100).
- **The aim:** the base's turn and the head's tilt, measured from home.
- **Whether it moves,** and whether a hand left it where it is.
- **Silence when it does not know.** Without the folded and standing poses, or with a joint reading older than 1 s, it says nothing.

## What it never does

- It does not move or fold the lamp. That is `pai-body`, which owns the servos.
- It does not choose how high to stand. `pai-act` keeps what was asked, and what a person asked (`body/stand_asked`); `pai-body` holds it; this program only repeats a person's.
- It does not feel a hand. `pai-body` does, and says so on `body/hand`.
- It does not choose where to look. That is `pai-attention`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `body/hand` | – | `pai-body` |
| `body/joint_states` | – | `pai-body` |
| `body/limits` | – | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/stand_asked` | – | `pai-act` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `body/posture` | kept | `pai-act`, `pai-mind`, `pai-name`, `pai-stop`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/posture/src/main.rs`](../../../os/crates/posture/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-posture.service`
- **Tests:** beside the code and in `os/crates/posture/tests/program.rs`, `os/crates/posture/tests/replay.rs`
- From `os/` run `cargo test --locked -p pai-posture --lib`.
- **Scenes that check a topic it writes:** `posture`, `seam-stand-fold`, `slide-sleeps`

<!-- /facts -->

## Rules to go

None. The audit of 24 Dec 2026 read 13 fixed rules here and would keep them all: safety, a reflex, signal processing or plumbing.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-posture
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap body/posture        # at least once a second; leave this running
pai-bus --root BUS pub body/stand_asked latest '{"share":60}' --type pai_msgs/StandAsked
```

After the second command, `asked` in `body/posture` shows a share of 60. This alone need not make the lamp rise.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py posture`. The lamp stands and is asked "are you standing?". It checks that `body/posture`, and then `world/state`, said `standing` before the answer. It needs no key: the model is scripted.

## Start reading here

- `os/crates/posture/src/lib.rs`: the whole detector. Read the notes at the top, then `State::next` (how one stand becomes another) and `Posture::take` (when it speaks).
- `os/crates/posture/src/main.rs`: the topics in and out, and the clock.
- `os/crates/posture/src/tests.rs`: each change of stand as a small case.
- `os/crates/posture/tests/replay.rs`: a recording taken through the detector.

It has no long page. The message is described in [brain-v3-contract.md](../brain-v3-contract.md).
