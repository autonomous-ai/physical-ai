# `pai-world`: combines observations into a current view of the room

## What it owns

The one shared picture of now. It joins what every sense and actor says into `world/state`, so that no other program has to put the room together for itself.

- **What is so now:** who is in view, whether someone is here and since when, talk, the room, the air, touch, and the lamp itself.
- **What changed:** one `world/events` message for each change, once the change has held long enough not to be a flicker.
- **What the person is doing,** on `world/doing`, for `pai-mind` and `pai-thought` alone, and for no model.
- **What the senses said,** in `signals`: the newest of each, as it was said, for the programs that move or stop the lamp by it. It stays on the lamp too.
- **What happened,** in `world/state`'s `happened`: one numbered list of what was heard, what the lamp said, what its acts came to and what changed in the room, which stays on the lamp.

Only `happened` and `signals` hold words: `signals` has the line somebody is saying and the lamp's answer so far. Everywhere else it says times, counts and states only. No name and no picture is in any of it. The docs say it "decides nothing". It never says whether now is a good moment, but a few fields are small judgments made with timers (see "Rules to go").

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
| `act/holds/tasks` | – | `pai-tasks` |
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `act/turns` | event | `pai-act` |
| `air/state` | – | `pai-air` |
| `attention/focus` | kept | `pai-attention` |
| `body/gaze_command` | kept | `pai-attention` |
| `body/gesture` | – | `pai-body` |
| `body/hand` | – | `pai-body` |
| `body/joint_states` | – | `pai-body` |
| `body/lease` | kept | `pai-body` |
| `body/motors` | – | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `call/open` | kept | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `character/energy` | – | `pai-cloud` |
| `consent/state` | – | `pai-setup` |
| `controls/gesture` | – | `pai-controls` |
| `controls/pet` | – | `pai-controls` |
| `controls/state` | – | `pai-controls` |
| `controls/touch` | – | `pai-controls` |
| `controls/touch_ended` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `ears/classes` | – | `pai-ears` |
| `ears/sudden` | – | `pai-ears` |
| `expression/state` | kept | `pai-expression` |
| `eyes/light` | – | `pai-eyes` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/heard` | kept | `pai-hear` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `hearing/turn` | kept | `pai-hear` |
| `hearing/word` | event | `pai-hear` |
| `humans/bodies/tracked` | – | `pai-eyes` |
| `humans/doing` | – | `pai-seen` |
| `humans/doing_more` | – | `pai-seen` |
| `humans/doing_now` | – | `pai-eyes` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `humans/familiar` | – | `pai-eyes` |
| `humans/gestures` | – | `pai-eyes` |
| `humans/posture` | – | `pai-seen` |
| `light/command` | kept | `pai-bridge`, `pai-light` |
| `light/drawn` | – | `pai-light` |
| `light/show` | kept | `pai-light` |
| `light/sign` | – | `pai-light` |
| `light/state` | – | `pai-light` |
| `look/at` | event | `pai-thought` |
| `look/found` | event | `pai-thought` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `memory/pages` | kept | `pai-memory` |
| `memory/today` | kept | `pai-memory` |
| `memory/week` | kept | `pai-memory` |
| `mind/decision` | event | `pai-mind` |
| `mind/moment` | – | – |
| `mind/state` | kept | `pai-thought` |
| `name/heard` | – | `pai-name` |
| `name/rising` | – | – |
| `robot/health` | – | `pai-health` |
| `robot/online` | – | `pai-health` |
| `robot/pause` | – | `pai-keeper` |
| `room/activity` | – | `pai-eyes` |
| `room/presence` | – | `pai-eyes` |
| `room/stood_up` | – | `pai-eyes` |
| `schedule/due` | – | `pai-schedule` |
| `schedule/next` | – | `pai-schedule` |
| `setup/character` | – | `pai-setup` |
| `setup/language` | – | `pai-setup` |
| `setup/meeting` | – | `pai-setup` |
| `setup/place` | – | `pai-setup` |
| `setup/voice` | – | `pai-setup` |
| `setup/zone` | – | `pai-setup` |
| `skills/changed` | kept | `pai-skills` |
| `skills/impulses` | kept | – |
| `speaker/played` | – | `pai-sound` |
| `speaker/volume` | – | `pai-sound` |
| `stop/heard` | event | `pai-stop` |
| `talk/state` | kept | `pai-mind` |
| `tasks/progress` | kept | `pai-tasks` |
| `tasks/sign_in` | kept | `pai-tasks` |
| `tasks/status` | – | `pai-tasks` |
| `update/status` | – | `lamp-update` |
| `voice/care` | – | – |
| `voice/line` | – | `pai-speak` |
| `voice/now` | – | `pai-speak` |
| `voice/say` | – | – |
| `voice/saying` | event | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/missed` | event | `pai-act`, `pai-hear`, `pai-speak`, `pai-thought` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `world/doing` | kept | `pai-mind`, `pai-thought`, `pai-world` |
| `world/events` | event | `pai-setup`, `pai-thought`, `pai-world` |
| `world/state` | kept | `lamp-update`, `pai-act`, `pai-attention`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-expression`, `pai-eyes`, `pai-hear`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-speak`, `pai-tasks`, `pai-thought`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `world/ask` | – |

| It asks | Answered by |
|---|---|
| `eyes/known` | `pai-eyes` |
| `skills/brief` | `pai-skills` |

## Its code and tests

- Start in [`os/crates/world/src/main.rs`](../../../os/crates/world/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-world.service`
- **Tests:** beside the code and in `os/crates/world/tests/full_log.rs`, `os/crates/world/tests/program.rs`
- From `os/` run `cargo test --locked -p pai-world --lib`.
- **Scenes that check a topic it writes:** `act-dance-wait`, `door-phone`, `first-arrival`, `first-faced`, `first-hold-wait`, `first-minute`, `first-minute-there`, `first-two-talking`, `first-unnamed`, `light-at-its-lowest`, `once-away`, `once-back`, `once-music`, `posture`, `seam-record`, `seam-stand-fold`, `sleep-muted`, `task`, `task-fails`, `task-long-company`, `thought-laugh`, `thought-pale`, `thought-welcome`, `thought-wish-stands`, `two-both-lost`, `two-first-goes`, `two-one-goes`, `two-second-calls`, `two-talk-one-calls`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 41 fixed rules here and marked 22 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| Someone out of sight still counts as here for 60 s (`STAY_US`) | `pai-eyes` stops losing a seated person. The picture says "last seen N s ago" |
| A second arrival within 10 s isn't told (`ARRIVED_US`) | It is told, with its age |
| Its own copies of the conversation's 20 s (`WINDOW_US`) and a call's 15 s (`CALL_CARRIES_US`) | `pai-mind`'s verdict, and how long ago the lamp was called and spoke |
| "Someone is talking" for 2 s after a line or a speech score of 0.6 (`TALKING_US`, `SPEECH_SCORE`) | `pai-ears` owns that bar. This program gives the age |
| Who people are talking to (`talking_to`) goes by `pai-mind`'s newest verdict for 30 s (`VERDICT_US`) | `pai-mind`'s verdict, with its age |
| Only the nearest face can be `known` (`people`) | `person`, beside it, which is there for each face the eyes know |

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
- `os/crates/world/src/under_way.rs`: what the lamp is doing now. Then the long page, [world.md](../world.md).
