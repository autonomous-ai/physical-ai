# `pai-air`: measures the air in the room

## What it owns

It reads one sensor in the base every 5 s and says what it read on `air/state`:
dust, carbon dioxide, humidity, and the temperature inside the base (not the
room's). It owns:

- **a true reading:** each value's checksum is checked, and a value that the
  sensor does not know yet is left out;
- **no sensor or a broken one:** a lamp with none fitted is looked at again only
  every 10 minutes, and is not a fault. It reads back its own last `air/state` at
  the start, to know that a sensor was there before.

## What it never does

- It does not say that the air is bad, or suggest a window. The stuffy air skill
  in `pai-skills` does.
- It does not keep the picture of now. `pai-world` does.
- It does not send readings to the app. `pai-cloud` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `air/state` | – | `pai-air` |

From the hardware: the air sensor.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `air/state` | – | `pai-air`, `pai-cloud`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/air/src/main.rs`](../../../os/crates/air/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-air.service`
- **Tests:** beside the code
- From `os/` run `cargo test --locked -p pai-air`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

None marked yet: the audit of 24 Dec 2026 didn't read this program.

Look at these first. This is a reading of the code, not a ruling:

- The word beside the number, `feel`: under 800 ppm of carbon dioxide is "fresh",
  under 1,200 "fine", under 2,000 "stuffy", and "very stuffy" from there. It has
  no constant. It is `AirFeel::of_co2` in `os/crates/msgs/src/air.rs`, not in this
  crate. The number itself is said too, so a model could judge.

## Run it alone

The program needs Linux and the lamp's sensor. **No `pai-sim run` flag starts
it.**

- **On a lamp:** `pai-air once` prints the sensor's name and one reading, and
  does not touch the bus.
- **With no sensor:** the tests above. They use recorded bytes and a pretend
  sensor and clock.
- **To try who listens,** with a virtual lamp running in `DIR`:

```sh
pai-sim air pm2_5=41 co2_ppm=1350 DIR
pai-bus --root DIR/bus tap air/state
```

`pai-sim` says the air in this program's place. (If `XDG_RUNTIME_DIR` is set, the
bus is there, not in `DIR`.)

**Scene:** none is about the air.

## Start reading here

- `os/crates/air/src/watch.rs`: the loop, and no sensor against a broken one.
- `os/crates/air/src/lib.rs`: the sensor's commands, its checksum, and bytes into
  a reading.
- `os/crates/msgs/src/air.rs`: the message, and `feel`.
- `os/crates/air/src/main.rs`: the options, the wire and the bus.
- `os/crates/air/src/clock.rs`: `limit-clock`, which slows the sensor's wire at
  start. It is a unit of its own.

Long page: [air.md](../air.md).
