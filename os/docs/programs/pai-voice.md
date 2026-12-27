# `pai-voice`: hears and speaks: the microphone, the turn, the words, speech, the speaker

## What it owns

Nothing on a lamp of Brain v3: this is the old voice, one program that heard and spoke, and no such lamp runs it any more. **A new builder needn't read this page or its code.**

- **What took its place:** [`pai-sound`](pai-sound.md) (the loudspeaker, microphone 2 and the volume), [`pai-hear`](pai-hear.md) (sound into words) and [`pai-speak`](pai-speak.md) (words into sound).
- **Its thinking** is `pai-mind`'s. Its mute and the leave for the microphones and the camera are `pai-gate`'s, and the drawing of the ring is `pai-light`'s.
- **Why it can't run beside them:** the units of the three each say `Conflicts=pai-voice.service`. The product has no unit for it any more. An install that finds the old one on a lamp stops it, disables it, and removes it with `/opt/pai/voice` (`RETIRED` in `os/crates/update/src/install.rs`).
- **What is left of it:** its settings in `/etc/pai/voice`, which `pai-hear`, `pai-speak` and `pai-mind` read, and the name of the group its successors run in, `pai-voice.slice`.

The tables below are made from its code, which is still in the repository. Where they name it beside one of the three, on a lamp it is that one.

## What it never does

- It does not start on a lamp of Brain v3, and nothing there waits for it.
- It is not in the virtual lamp either: `--real-voice=second` starts `pai-sound`, `pai-speak` and `pai-hear`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `account/state` | – | `pai-cloud` |
| `act/library` | – | `pai-act` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `air/state` | – | `pai-air` |
| `apps/context` | – | `pai-control` |
| `apps/said` | – | – |
| `attachments/arrived` | – | `pai-cloud` |
| `body/limits` | – | `pai-body` |
| `body/unplug_state` | – | `pai-body` |
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `chat/in` | – | `pai-cloud` |
| `controls/gesture` | – | `pai-controls` |
| `controls/state` | – | `pai-controls` |
| `controls/touch` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `devices/answer` | – | `pai-cloud` |
| `ears/level` | – | `pai-ears` |
| `expression/state` | kept | `pai-expression` |
| `eyes/near` | – | `pai-eyes` |
| `gate/hold` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-hear` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `humans/familiar` | – | `pai-eyes` |
| `light/show` | kept | `pai-light` |
| `memory/forgot` | – | `pai-memory` |
| `mic1/audio` | – | `pai-ears` |
| `name/heard` | – | `pai-name` |
| `name/rising` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-name` |
| `robot/health` | – | – |
| `robot/online` | – | – |
| `room/activity` | – | `pai-eyes` |
| `room/state` | – | – |
| `schedule/due` | – | `pai-schedule` |
| `selftest/speaker/request` | – | `pai-selftest` |
| `setup/language` | – | `pai-setup` |
| `setup/voice` | – | `pai-setup` |
| `skills/folder` | – | – |
| `skills/holds` | – | `pai-skills` |
| `skills/tools` | – | `pai-skills` |
| `speaker/audio` | – | `pai-control` |
| `stop/heard` | event | `pai-stop` |
| `tasks/status` | – | `pai-control`, `pai-tasks` |
| `update/status` | – | – |
| `voice/activity` | – | – |
| `voice/mute` | – | – |
| `voice/privacy` | – | – |
| `voice/say` | – | by the design, not seen in the code: `pai-gate` |
| `voice/state` | – | `pai-speak` |

From the hardware: microphone 2.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `apps/said` | – | no program |
| `chat/out` | – | `pai-cloud` |
| `devices/ask` | – | `pai-cloud` |
| `hearing/line` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-memory`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `hearing/turn` | kept | `pai-light`, `pai-mind`, `pai-speak`, `pai-world` |
| `light/reached` | – | `pai-light`, `pai-skills` |
| `memory/rules` (the design's; not seen in the code) | – | no program |
| `mic1/audio` | – | `pai-control`, `pai-ears`, `pai-name`, `pai-sound` |
| `mic2/audio` | – | `pai-eyes`, `pai-hear`, `pai-name`, `pai-selftest` |
| `mic2/over_voice` | – | `pai-hear`, `pai-name`, `pai-stop` |
| `room/state` | – | no program |
| `selftest/speaker` | – | `pai-selftest` |
| `speaker1/play` | – | no program |
| `voice/activity` | – | no program |
| `voice/camera_permit` | – | no program |
| `voice/care` | – | `pai-body`, `pai-mind` |
| `voice/decision` | – | no program |
| `voice/exchange` | – | no program |
| `voice/heard` | – | `pai-skills` |
| `voice/level` (not yet) | kept | not yet: `pai-light` |
| `voice/line` | – | `pai-act`, `pai-control`, `pai-mind`, `pai-name`, `pai-setup`, `pai-stop`, `pai-thought`, `pai-world` |
| `voice/link` | – | no program |
| `voice/mute` | – | no program |
| `voice/now` | – | `pai-act`, `pai-expression`, `pai-light`, `pai-mind`, `pai-seen`, `pai-world` |
| `voice/phrase` | event | `pai-act` |
| `voice/playout` | – | `pai-expression`, `pai-name`, `pai-stop`, `pai-world` |
| `voice/privacy` | – | no program |
| `voice/progress` | kept | `pai-expression`; not yet: `pai-light` |
| `voice/said` | – | `pai-name`, `pai-stop` |
| `voice/sentence` | event | `pai-name`, `pai-stop`; by the design, not seen in the code: `pai-mind` |
| `voice/sound` | – | `pai-expression` |
| `voice/state` | – | `pai-body`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-light`, `pai-mind`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-world` |
| `voice/stt` | – | no program |
| `voice/timing` | – | `pai-expression` |
| `voice/turn` | – | no program |
| `voice/turn_record` | – | `pai-control` |

To the hardware: the speaker.

## Asks

| It answers | Asked by |
|---|---|
| `voice/say` | by the design, not seen in the code: `pai-body`, `pai-mind`, `pai-skills` |
| `voice/talk` | no program |

| It asks | Answered by |
|---|---|
| `eyes/who` | `pai-eyes` |
| `memory/recall` (the design's; not seen in the code) | `pai-memory` |
| `mind/hear` | `pai-mind` |
| `schedule/call` | `pai-schedule` |
| `search/ask` (the design's; not seen in the code) | `pai-search` |
| `skills/call` | `pai-skills` |
| `tasks/forget_sessions` | `pai-tasks` |
| `voice/talk` | – |

## Its code and tests

- **Code:** `os/crates/voice`
- **On a lamp:** `os/crates/voice/pai-voice.service`
- **Tests:** beside the code and in `os/crates/voice/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-voice`
- **Scenes that check a topic it writes:** `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `asked-from-then-on`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `due-no-model`, `first-faced`, `first-hold-new-wish`, `first-hold-silent`, `first-hold-stop`, `first-hold-wait`, `first-joke`, `first-minute`, `first-pause`, `first-stop`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `light-at-its-lowest`, `living-heard`, `night-rest`, `reminder-asked`, `repeat-focus`, `repeat-long`, `seam-answer-waits`, `seam-need-focus`, `seam-record`, `seam-same-ask`, `seam-stop-waits`, `seam-tap-stop`, `seam-wish-left`, `see-says`, `see-unwatched`, `sleeps-and-rings`, `split-stop`, `story-due`, `task-long-talk`, `thought-busy`, `thought-gave-way`, `thought-hey`, `thought-lets-go`, `thought-looks-alone`, `thought-reply`, `thought-said`, `thought-waited`, `thought-welcome`, `words-of-harm`, `yours-later`

<!-- /facts -->

## Rules to go

They go with the program. The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 608 fixed rules here and marked 236 to go. Its waits before it may speak (`HOLD_AFTER_TALK_US`, `QUIET_US`) are not in `pai-speak`, where the voice's turn is given by `pai-act`.

## Run it alone

Nothing starts it any more, neither `alone.sh` nor `pai-sim` nor a scene. Its tests still run, from `os/`; the second command runs one part:

```sh
cargo test --locked -p pai-voice
cargo test --locked -p pai-voice say::
```

## Start reading here

Read the pages of `pai-sound`, `pai-hear` and `pai-speak` instead. Only if you look for how something was done before (the crate is about 480,000 lines with its tests):

- `os/crates/voice/src/main.rs`: the commands. `serve` is the parent; it starts the same program again as `worker ROLE` for the sound, the speaker and the rest.
- `os/crates/voice/src/coordinator.rs`: the centre. Start at `run_serve`.
- `os/crates/voice/src/second_provider.rs` and its folder: one line's way from sound to words to answer to speech.
- `os/crates/voice/src/hearing.rs`, `os/crates/voice/src/say.rs` and `os/crates/voice/src/bus_out.rs`: what it said on the bus, and how others asked it to speak.

The long page of what replaced it is [hear-and-speak.md](../hear-and-speak.md).
