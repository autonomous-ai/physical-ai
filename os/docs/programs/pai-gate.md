# `pai-gate`: controls permission to sense, speak and stop

## What it owns

The hard stops: what the lamp must not do now, whatever any model wants. It can only close things.

- **`gate/senses`:** may the lamp listen and look? Shut until the controls say the privacy slide is open, or that this lamp has none. Shut while the slide is closed or can't be read, and while a person has muted the lamp. Said twice a second, good for 1.5 s; a gate that is stopped says shut first.
- **A person's stop,** asked once on `act/request`, from a line `pai-mind` judged a stop, from a press of the button, or from a hand on the head while the lamp speaks or does what somebody asked of it. A hand on it at rest is only a hand. Also from a stop heard in the sound while `pai-mind` is away, since nobody can then say that it was none. A "wait" is asked the same way and holds nothing afterwards: `gate/hold` says that the lamp was told to wait, until somebody speaks to it or touches it.
- **`gate/may_say`:** what may the lamp say? All of it awake. Only what a person set to sound at its time, and a warning, once put to sleep, and also awake while a fault keeps its senses shut: it couldn't hear an answer. Nothing while muted or behind a closed slide ([0.367](../contract/0.367.md)). Begun again, it says nothing of it until it knows.
- **`gate/hold`:** what the others must hold back. Everything for three seconds after a stop. Its moves alone, from the moment `pai-stop` hears what may be a stop until `pai-mind` says what it was. What it says goes on until then: most such sounds are its own words (contract 0.403).
- **The mute record.** The gate restores the person’s choice from disk at startup and publishes `gate/muted`. Until migration finishes, it also checks the old voice record. An unreadable record keeps the lamp muted.

## A lamp that was put to sleep

Sleep is a person's mute that its name, a press of the button or a hand kept on its head ends. The gate keeps it on disk like any other, so it holds through a restart, an update and a reboot.

**It ends with the power; a mute stays.** While it runs the gate has a mark in its folder with this boot's name (`runs-in`), and takes it away when it is stopped. Found at the start from another boot, nobody stopped it: the plug was pulled, or the whole lamp hung and was reset. Turned off by the button or by a word, the shutdown has the gate's own program end the sleep (`pai-gate --turned-off`, [shutdown.md](../shutdown.md)), as only the plug turns the lamp on again. So nobody finds the lamp awake in the morning because it updated in the night.

A plain mute hears no name, nor does a sleep on a lamp that a paired computer has muted beside it; the button lifts both.

- **Its ears open for a moment** at a sound like its name, sure to 0.6 or more (`name/heard`). `gate/senses` then says `open` with why `like_its_name`, and nothing shows it. A short touch opens them too, with why `touched`, for as long as `call/open` says; by itself it doesn't wake the lamp.
- **They stay open for one line,** the one that sound was in, until it's known whom it was for, and shut again without a word if it was for nobody. With no line begun they shut once `pai-hear` has listened past that sound.
- **What wakes it by its name:** the settled `call/verdict` on that line, or an earlier one with `name_read` (contract 0.562): its name stands written there as a call, and they still speak, as beside a television. Never the early one that comes from the sound alone. Until its name is written, `pai-hear` tells nobody a word of the line. Where the line had no word at all, a sound of 0.9 or more is enough: that was "Lamp?". Not where the ear can tell that it was no greeting (contract 0.570). So it is when no ear is there to listen.
- **What wakes it by hand** is asked by `pai-controls` on `gate/mute`: a short press of the button, or a hand kept on the head for a second.
- **A closed slide is more than a sleep:** nothing opens its ears, its name neither, and nothing sounds, not what was set either. As it opens the lamp is awake, also one that had been put to sleep before: that sleep became the slide's as it closed. A plain mute stays.
- **"Stop" or "wait" said to it asleep** doesn't wake it.
- **Meanwhile** `gate/may_say` lets it answer whoever is speaking to it, and the camera stays shut until it's awake.

How often that works is counted on a real lamp, not here: the board's row `pai-gate`. Two marks trade against each other in it: a lower 0.6 opens the ears to more calls and to more of a film.

## What it never does

- It does not hear a stop or judge one. `pai-stop` hears the sound, `pai-mind` judges the words.
- It does not read the slide or the buttons. That is `pai-controls`.
- It does not hear its name or read a line. `pai-name` says how sure the sound was, `pai-hear` reads, `pai-mind` judges.
- It does not end a move or a sentence itself. `pai-body`, `pai-speak`, `pai-skills` and `pai-act` each do, when they read the stop.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `call/open` | kept | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `controls/state` | – | `pai-controls` |
| `controls/touch` | – | `pai-controls` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `hearing/heard` | kept | `pai-hear` |
| `hearing/turn` | kept | `pai-hear` |
| `name/heard` | – | `pai-name` |
| `stop/heard` | event | `pai-stop` |
| `stop/settled` | kept | `pai-mind` |
| `voice/state` | – | `pai-speak` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-controls`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `gate/hold` | kept | `pai-act`, `pai-body`, `pai-bridge`, `pai-gate`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-world` |
| `gate/may_say` | kept | `pai-act`, `pai-gate`, `pai-mind`, `pai-speak`, `pai-world` |
| `gate/muted` | kept | `lamp-update`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-controls`, `pai-gate`, `pai-selftest`, `pai-skills`, `pai-world` |
| `gate/senses` | kept | `lamp-update`, `pai-cloud`, `pai-control`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-hear`, `pai-learn`, `pai-light`, `pai-mind`, `pai-npu`, `pai-same-voice`, `pai-seen`, `pai-skills`, `pai-sound`, `pai-thought`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `gate/ask_stop` | `pai-mind` |
| `gate/mute` | `pai-cloud`, `pai-control`, `pai-controls`, `pai-mind` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/gate/src/main.rs`](../../../os/crates/gate/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-gate.service`
- **Tests:** beside the code and in `os/crates/gate/tests/full_log.rs`, `os/crates/gate/tests/program.rs`, `os/crates/gate/tests/who_tells_the_slide.rs`
- From `os/` run `cargo test --locked -p pai-gate --lib`.
- **Scenes that check a topic it writes:** `act-dance-wait`, `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `asleep-called-off`, `door-phone`, `door-said`, `first-hold-new-wish`, `first-joke`, `first-two-talking`, `go-on-after-wait`, `held-at-the-last`, `idle-shift`, `light-at-its-lowest`, `living-heard`, `news-on-the-phone`, `night-rest`, `seam-answer-waits`, `seam-asked-stop`, `seam-looks-line`, `seam-record`, `seam-same-ask`, `seam-wish-left`, `see-unwatched`, `sleeps-and-rings`, `slide-sleeps`, `thought-acts-first`, `thought-feeling-acts`, `thought-hello-waits`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-no-room`, `thought-theirs-first`, `thought-tools`, `thought-waited`, `thought-welcome`, `told-to-sleep`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 13 fixed rules here and marked 2 to go. Both are gone. After a stop everything the lamp would start itself was held until someone spoke to it; now the stream is told of the stop, and decides (0.283). After 5 failures in 10 min it stayed down; now its unit starts it again for as long as it takes.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-gate
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap gate/senses     # shut, why `unknown`: no controls run here. Leave this running
pai-bus --root BUS pub controls/state latest '{"stamp":{"clock_id":"hand","at_us":1,"sequence":1},"session_id":"hand","enabled":true,"ready":false,"fault":"missing","buttons":[],"head_active":false,"base_ready":false,"base_tier":"none","event_sequence":0,"rejected_inputs":0,"no_privacy_slide":true}' --type pai_msgs/ControlsState
```

The second command says "this lamp has no slide", as `pai-controls` would. The senses should open, why `no_slide`. On Linux outside the virtual lamp's container, the gate takes this topic only from `pai-controls`, so there the senses stay shut. `pai-bus --root BUS latest gate/hold` shows what is held: nothing, until a stop.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py first-hold-stop`: a sound that may be a stop holds the body, then the word makes it a stop. It needs no key: the models are scripted.

## Start reading here

- `os/crates/gate/src/lib.rs`: all of the judging, with no bus. The notes at the top are the best summary; then `senses` and `hold`.
- `os/crates/gate/src/mute.rs`: the kept mute. A record that can't be read counts as a mute.
- `os/crates/gate/src/main.rs`: the topics in and out, and the loop.
- `os/crates/gate/src/tests.rs`: each rule as a small case.
- It has no long page. Its messages are in [the contract](../brain-v3-contract.md), its place in [brain-v3.md](../brain-v3.md).
