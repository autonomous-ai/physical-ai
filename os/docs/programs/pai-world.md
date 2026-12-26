# `pai-world`: the world view

## What it owns

The one shared picture of now. It joins what every sense and actor says into `world/state`, so that no other program has to put the room together for itself.

- **What is so now:** who is in view, whether someone is here and since when, talk, the room, the air, touch, and the lamp itself.
- **What changed:** one `world/events` message for each change, once the change has held long enough not to be a flicker.
- **What the person is doing,** on `world/doing`, for `pai-mind` alone.
- **What the senses said,** in `signals`: the newest of each, as it was said, for the programs that move or stop the lamp by it. It stays on the lamp too.
- **What happened,** in `world/state`'s `happened`: one numbered list of what was heard, what the lamp said, what its acts came to and what changed in the room, which stays on the lamp.
- **A bridge, for now:** it writes `robot/outcome` for the voice's lines and some command receipts, until each actor writes its own.

Everywhere but in `happened` it says times, counts and states only: never a word someone said. No name and no picture is on either. The docs say it "decides nothing". It never says whether now is a good moment, but a few fields are small judgments made with timers (see "Rules to go").

## What it never does

- It does not decide whether to speak or act now. That is `pai-thought` and `pai-mind`.
- It does not judge whether a line was meant for the lamp. That is `pai-mind`.
- It does not see or recognise faces (`pai-eyes`), or choose which face the lamp attends to (`pai-attention`).
- It does not remember past days. That is `pai-memory`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `account/state` | – | `pai-cloud` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-sound`, `pai-speak`, `pai-voice` |
| `act/turns` | event | `pai-act` |
| `actions/done` | – | – |
| `air/state` | – | `pai-air` |
| `attention/focus` | kept | `pai-attention` |
| `body/gesture` | – | `pai-body` |
| `body/hand` | – | `pai-body` |
| `body/motors` | – | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `call/verdict` | kept | `pai-hear`, `pai-mind` |
| `consent/state` | – | `pai-setup` |
| `controls/gesture` | – | `pai-controls` |
| `controls/pet` | – | `pai-controls` |
| `controls/state` | – | `pai-controls` |
| `controls/touch` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `ears/classes` | – | `pai-ears` |
| `ears/sudden` | – | `pai-ears` |
| `expression/state` | kept | `pai-expression` |
| `eyes/light` | – | `pai-eyes` |
| `gate/hold` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate`, `pai-hear` |
| `hearing/line` | event | `pai-hear`, `pai-mind`, `pai-voice` |
| `hearing/turn` | kept | `pai-voice` |
| `humans/bodies/tracked` | – | `pai-eyes` |
| `humans/doing` | – | `pai-seen` |
| `humans/doing_more` | – | `pai-seen` |
| `humans/doing_now` | – | `pai-eyes` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `humans/familiar` | – | `pai-eyes` |
| `humans/gestures` | – | `pai-eyes` |
| `humans/posture` | – | `pai-seen` |
| `light/command` | kept | `pai-light` |
| `light/drawn` | – | – |
| `light/show` | kept | `pai-light` |
| `light/state` | – | – |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `mind/decision` | event | `pai-mind` |
| `mind/moment` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-skills` |
| `mind/state` | kept | `pai-thought` |
| `mind/turn` (the design's; not seen in the code) | event | by the design, not seen in the code: `pai-mind` |
| `name/heard` | – | `pai-name` |
| `name/rising` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-name` |
| `robot/health` | – | – |
| `robot/outcome` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks`, `pai-voice` |
| `room/activity` | – | `pai-eyes` |
| `room/presence` | – | `pai-eyes` |
| `room/stood_up` | – | `pai-eyes` |
| `schedule/due` | – | `pai-schedule` |
| `schedule/next` | – | `pai-schedule` |
| `setup/meeting` | – | `pai-setup` |
| `setup/zone` | – | `pai-setup` |
| `skills/impulses` | kept | `pai-skills` |
| `speaker/played` | – | `pai-hear`, `pai-sound` |
| `stop/heard` | event | `pai-hear`, `pai-stop` |
| `talk/state` | kept | `pai-mind` |
| `tasks/progress` | kept | `pai-tasks` |
| `tasks/sign_in` | kept | `pai-tasks` |
| `tasks/status` | – | `pai-control`, `pai-tasks` |
| `voice/line` | – | `pai-speak`, `pai-voice` |
| `voice/now` | – | `pai-speak`, `pai-voice` |
| `voice/playout` | – | `pai-voice` |
| `voice/said` | – | `pai-voice` |
| `voice/say` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-gate` |
| `voice/state` | – | `pai-speak`, `pai-voice` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought` |
| `world/doing` | kept | `pai-mind` |
| `world/events` | event | `pai-setup`, `pai-thought`; not yet: `pai-skills` |
| `world/state` | kept | `pai-act`, `pai-attention`, `pai-body`, `pai-expression`, `pai-eyes`, `pai-hear`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-setup`, `pai-skills`, `pai-tasks`, `pai-thought` |

## Its code and tests

- **Code:** `os/crates/world`
- **On a lamp:** `os/deploy/product/pai-world.service`
- **Tests:** beside the code and in `os/crates/world/tests/full_log.rs`, `os/crates/world/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-world`
- **Scenes that check a topic it writes:** `act-dance-wait`, `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-arrival`, `first-faced`, `first-hold-wait`, `first-joke`, `first-rest`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `idle-shift`, `mind-both-know`, `model-gone`, `posture`, `power-gone`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `sleep-muted`, `slide-job`, `slide-sleeps`, `task`, `task-fails`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-laugh`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `told-to-sleep`, `unplug-asks`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 41 fixed rules here and marked 22 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| Someone out of sight still counts as here for 60 s (`STAY_US`) | `pai-eyes` stops losing a seated person. The picture says "last seen N s ago" |
| A second arrival within 10 s isn't told (`ARRIVED_US`) | It is told, with its age |
| Its own copies of the conversation's 20 s (`WINDOW_US`) and a call's 15 s (`CALL_CARRIES_US`) | `pai-mind`'s verdict, and how long ago the lamp was called and spoke |
| "Someone is talking" for 2 s after a line or a speech score of 0.6 (`TALKING_US`, `SPEECH_SCORE`) | `pai-ears` owns that bar. This program gives the age |
| Who a line was meant for is guessed from the voice's verdict and the faces in view (`VERDICT_US`) | `pai-mind`'s verdict, with its age |
| Only the nearest face can be "known" (`people`) | `pai-eyes` says who, for each face |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-world
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS latest world/state      # the picture now: one stand-in person in view
pai-bus --root BUS tap world/events        # leave this running
pai-sim touch tap LAMP                     # in a third terminal: a `touch` event comes
```

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py first-arrival`. A person arrives at a folded lamp. It checks the arrival event, the light, the posture in `world/state` and the head's turn. It needs no key: the models are scripted.

## Start reading here

- `os/crates/world/src/read.rs`: every topic it reads, and how each message is taken.
- `os/crates/world/src/lib.rs`: `World`, what is kept from the senses, and the older half of the picture (`snapshot`).
- `os/crates/world/src/view.rs`: the newer half: here, people, self, heard, seen, news.
- `os/crates/world/src/changes.rs`: when a difference becomes a `world/events` message.
- `os/crates/world/src/outcome.rs`: the `robot/outcome` bridge. Then the long page, [world.md](../world.md).
