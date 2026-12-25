# `pai-voice`: hears and speaks: the microphone, the turn, the words, speech, the speaker

## What it owns

- **Microphone 2 and the speaker.** It takes the lamp's own voice out of the
  sound, and it alone gives each piece of sound its permit to play.
- **The turn.** When a person starts and stops talking, and when their voice
  over the lamp's stops the lamp.
- **The words, both ways.** Speech to text for every line, and text to speech
  for every answer. It says each line on `hearing/line`.
- **The speaker's volume and mute** ([volume.md](../volume.md)), which `pai-act`
  alone asks it to change. It keeps both when the power goes, and the night's
  limits on volume and light with them.
- **The microphone's lease and the camera's permit**, `voice/privacy` and
  `voice/camera_permit`. `pai-ears` and `pai-eyes` open nothing without them.
- **No longer the answer.** On a lamp it hands each line to `pai-mind` and speaks
  what comes back. Much older code that thought for itself is still in the crate.

## What it never does

- It does not say if a line was for the lamp. `pai-mind` does, and the voice
  waits for its verdict (`os/crates/voice/src/settled.rs`).
- It does not write the answer (`pai-mind`), or choose to speak first
  (`pai-thought`).
- It does not listen for the name or for "stop" in the sound. `pai-name` and
  `pai-stop` do, on the microphone 2 sound it shares.
- It does not choose the ring's light (`pai-light`). For now it still draws it.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `account/state` | – | `pai-cloud` |
| `act/library` | – | `pai-act` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `air/state` | – | `pai-air` |
| `apps/context` | – | `pai-control` |
| `apps/help` | – | `pai-control` |
| `apps/said` | – | – |
| `apps/took` | – | `pai-control` |
| `apps/triggers` | – | `pai-control` |
| `attachments/arrived` | – | `pai-cloud` |
| `body/joint_states` | – | `pai-body` |
| `body/limits` | – | `pai-body` |
| `body/unplug_state` | – | `pai-body` |
| `brain/events` | – | `pai-tasks` |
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
| `hearing/turn` | kept | – |
| `humans/faces/tracked` | – | `pai-eyes` |
| `humans/familiar` | – | `pai-eyes` |
| `light/show` | kept | `pai-light` |
| `memory/forgot` | – | `pai-memory` |
| `mic1/audio` | – | `pai-ears` |
| `name/heard` | – | `pai-name` |
| `name/near` | – | `pai-name` |
| `name/rising` | – | `pai-name` |
| `name/step` | – | `pai-name` |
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
| `tasks/status` | – | `pai-tasks` |
| `update/status` | – | – |
| `voice/activity` | – | – |
| `voice/mute` | – | – |
| `voice/privacy` | – | – |
| `voice/say` | – | by the design, not seen in the code: `pai-gate` |
| `voice/sound` | – | – |
| `voice/state` | – | – |

From the hardware: microphone 2.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-world` |
| `apps/said` | – | no program |
| `apps/trigger` | – | `pai-control` |
| `chat/out` | – | `pai-cloud` |
| `consent/state` | – | `pai-mind`, `pai-skills`, `pai-world` |
| `devices/ask` | – | `pai-cloud` |
| `hearing/line` | event | `pai-memory`, `pai-mind`, `pai-thought`, `pai-world` |
| `hearing/turn` | kept | `pai-body`, `pai-mind`, `pai-world` |
| `light/reached` | – | `pai-light`, `pai-skills` |
| `memory/rules` | – | `pai-skills` |
| `mic1/audio` | – | `pai-control`, `pai-ears`, `pai-name` |
| `mic2/audio` | – | `pai-eyes`, `pai-name`, `pai-selftest` |
| `mic2/over_voice` | – | `pai-stop` |
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `room/state` | – | `pai-body`, `pai-skills`, `pai-world` |
| `selftest/speaker` | – | `pai-selftest` |
| `speaker1/play` | – | no program |
| `voice/activity` | – | `pai-eyes` |
| `voice/camera_permit` | – | `pai-eyes`, `pai-thought`, `pai-world` |
| `voice/care` | – | `pai-mind` |
| `voice/decision` | – | `pai-peek` |
| `voice/exchange` | – | `pai-peek` |
| `voice/heard` | – | `pai-body`, `pai-control`, `pai-eyes`, `pai-peek`, `pai-setup`, `pai-skills`, `pai-world` |
| `voice/level` (not yet) | kept | not yet: `pai-light` |
| `voice/line` | – | `pai-act`, `pai-control`, `pai-mind`, `pai-name`, `pai-peek`, `pai-stop`, `pai-thought`, `pai-world` |
| `voice/link` | – | `pai-mind` |
| `voice/mute` | – | `pai-body`, `pai-cloud`, `pai-control`, `pai-gate`, `pai-selftest`, `pai-skills`, `pai-world` |
| `voice/now` | – | `pai-act`, `pai-mind` |
| `voice/phrase` | event | `pai-act` |
| `voice/playout` | – | `pai-expression`, `pai-name`, `pai-stop`, `pai-world` |
| `voice/privacy` | – | `pai-cloud`, `pai-control`, `pai-ears`, `pai-expression`, `pai-npu`, `pai-seen`, `pai-skills`, `pai-world` |
| `voice/progress` | kept | `pai-expression`; not yet: `pai-light` |
| `voice/said` | – | `pai-body`, `pai-name`, `pai-peek`, `pai-setup`, `pai-stop`, `pai-world` |
| `voice/sentence` | event | `pai-name`, `pai-stop` |
| `voice/sound` | – | `pai-expression` |
| `voice/state` | – | `pai-body`, `pai-control`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-mind`, `pai-peek`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-world` |
| `voice/stt` | – | no program |
| `voice/timing` | – | `pai-expression` |
| `voice/turn` | – | `pai-cloud`, `pai-eyes`, `pai-mind`, `pai-peek`, `pai-world` |
| `voice/turn_record` | – | `pai-control` |
| `voice/turn_time` | – | `pai-cloud` |

To the hardware: the speaker.

## Asks

| It answers | Asked by |
|---|---|
| `voice/say` | `pai-body`, `pai-cloud`, `pai-mind`, `pai-seen`, `pai-skills` |
| `voice/set` | `pai-act` |
| `voice/talk` | no program |

| It asks | Answered by |
|---|---|
| `eyes/who` | `pai-eyes` |
| `gate/mute` (the design's; not seen in the code) | by the design, not seen in the code: `pai-gate` |
| `memory/recall` (the design's; not seen in the code) | `pai-memory` |
| `mind/hear` | `pai-mind` |
| `schedule/call` | `pai-schedule` |
| `search/ask` | `pai-search` |
| `skills/call` | `pai-skills` |
| `tasks/forget_sessions` | `pai-tasks` |
| `voice/talk` | – |

## Its code and tests

- **Code:** `os/crates/voice`
- **On a lamp:** `os/deploy/product/pai-voice.service`
- **Tests:** beside the code and in `os/crates/voice/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-voice`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `asked-while-writing`, `company-answered`, `company-unanswered`, `cut-by-sound`, `cut-then-go-on`, `first-joke`, `first-rest`, `first-two-talking`, `first-unnamed`, `idle-shift`, `living-heard`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `reminder-asked`, `repeat-focus`, `repeat-long`, `seam-asked-stop`, `seam-looks-line`, `seam-need-focus`, `seam-offer-yes`, `seam-record`, `seam-same-ask`, `seam-sight-age`, `seam-stand-fold`, `seam-stop-waits`, `seam-wish-left`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `task`, `task-stop`, `thought-busy`, `thought-feeling-acts`, `thought-hey`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-reply`, `thought-said`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 608 fixed rules here and marked 236 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| Its own second verdict on whether a line is for the lamp (`simple_verdict`, `simple_called`) | `pai-mind`'s verdict alone. On a lamp a line already waits for it (0.114), also while `pai-mind` is down, so the copy decides nothing there and can go |
| "Hey Lamp" found in the written words (`HEY_GREETINGS`) | `pai-name`, once it hears these |
| The name alone gets a look and no answer (`NAME_LOOKS_HELD`) | The stream decides what to do when called: a look, or a short word |
| Waits before it may speak: 45 s, 60 s after a talk (`HOLD_AFTER_TALK_US`), 15 s of quiet (`QUIET_US`), with some skills let past by name (`exact_answers`) | The voice's turn, given by `pai-act`. What stays: never start over a person's line or its own sound |
| One hum for a head tap in 30 s (`RARE_US`) | The voice's turn, given by `pai-act` |
| When a kept answer may still be said (`take_answer`) | The voice's turn, given by `pai-act` |

## Run it alone

It needs a microphone, a speaker and a key. On the virtual lamp the browser is
the microphone and the speaker. From `os/`:

```sh
cargo build --release --locked -p pai-sim -p pai-bus -p pai-body -p pai-control -p pai-skills \
  -p pai-voice -p pai-controls -p pai-gate -p pai-mind -p pai-world \
  --features pai-voice/sim-paths,pai-bus/sim-paths,pai-sim/sim-paths
mkdir -p -m 700 ~/.lampsim
target/release/pai-sim run ~/.lampsim/voice --page --real-voice=second --brain
```

- **The key:** the team's relay key (`pai-sim keys set relay`; `pai-sim
  voice-keys` says what is set). With your own keys the voice keeps its old chat
  and does not use `pai-mind`. With no key, a stand-in voice runs instead.
- **Without `pai-mind` beside it, no line is answered:** it judges each one.
- **With none of these:** the tests above; `cargo test --locked -p pai-voice say::`
  runs one part.
- **Scene:** none runs this program; the stand-in voice speaks in all of them.
  `python3 os/tools/brain-v3-acceptance/run-scene.py first-stop` shows what the
  other programs expect of the voice when a person says stop.

## Start reading here

The crate is about 800,000 lines with its tests. These hold its structure:

- `os/crates/voice/src/main.rs`: the commands. `serve` is the parent; it starts
  the same program again as `worker ROLE` for the sound, the speaker and the rest.
- `os/crates/voice/src/coordinator.rs`: the centre. Start at `run_serve`: one
  loop holds the turn, the permits and the playing.
- `os/crates/voice/src/second_provider.rs` and its folder: one line's way from
  sound to words to answer to speech. `second_provider/agent_line.rs` takes
  `pai-mind`'s talk for the line.
- `os/crates/voice/src/hearing.rs`, `say.rs` and `bus_out.rs`: what it says on the
  bus, and how others ask it to speak.
- Leave for later: `remember.rs`, `made_skill.rs`, `agent_tasks.rs`,
  `onboarding.rs`. They are large and older than `pai-mind`.

Long pages: [second-voice.md](../second-voice.md),
[live-runtime.md](../live-runtime.md), [mind.md](../mind.md),
[brain-v3.md](../brain-v3.md).
