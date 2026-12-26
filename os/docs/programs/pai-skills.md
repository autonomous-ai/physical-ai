# `pai-skills`: habits: an impulse, then a run

## What it owns

It keeps the lamp's skills, and knows how each one is done.

- **The skill folders:** it loads each `skill.toml` with its `SKILL.md`, and looks for changes every 2 s.
- **When a skill's moment holds:** its trigger, its cooldown, its budget for the day and its rest.
- **The run:** each step in order, through the body, the light, the settings and the voice, and how it ended.

A skill's trigger starts nothing by itself. The stream (`pai-thought`) asks its model whether a skill fits the moment, from the skill's own sentence, and asks for it through `skills/run`. A reminder the person set, a warning and the lamp's own sleep can start on their own. Switching on a skill with [its own time](../skill-format.md#a-pages-own-time) also asks for it to run. The enabled list gives that time to `pai-schedule`, and `pai-tasks` takes it when it comes due. The table in `brain-v3.md` still says a trigger asks `pai-choice`; the code no longer does.

## What it never does

- It doesn't pick the moment for the lamp's own ideas: `pai-thought` does, and `pai-act` carries it out.
- It doesn't keep the reminders: `pai-schedule` does, and says when one is due.
- It doesn't move a servo or draw the ring: `pai-body` and `pai-light` do.
- It doesn't do long work with an agent: `pai-tasks` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-sound`, `pai-speak`, `pai-voice` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/hand` | – | `pai-body` |
| `body/limits` | – | `pai-body` |
| `body/unplug_cancel` | – | – |
| `body/unplug_request` | – | – |
| `body/unplug_state` | – | `pai-body` |
| `clock/local` | – | – |
| `consent/state` | – | `pai-setup` |
| `controls/pet` | – | `pai-controls` |
| `controls/state` | – | `pai-controls` |
| `ears/classes` | – | `pai-ears` |
| `expression/rest_state` | – | `pai-expression` |
| `expression/state` | kept | `pai-expression` |
| `expression/unplug_state` | – | `pai-expression` |
| `gate/hold` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate`, `pai-hear` |
| `hearing/line` | event | `pai-hear`, `pai-mind`, `pai-voice` |
| `humans/faces/tracked` | – | `pai-eyes` |
| `light/outranked` | – | `pai-light` |
| `light/reached` | – | `pai-voice` |
| `light/state` | – | – |
| `mind/decision` | event | `pai-mind` |
| `ring/unplug_state` | – | – |
| `robot/health` | – | – |
| `robot/outcome` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-sound`, `pai-speak`, `pai-tasks`, `pai-voice`, `pai-world` |
| `robot/pause` | – | – |
| `room/activity` | – | `pai-eyes` |
| `room/presence` | – | `pai-eyes` |
| `room/stood_up` | – | `pai-eyes` |
| `schedule/due` (the design's; not seen in the code) | – | `pai-schedule` |
| `setup/language` | – | `pai-setup` |
| `skills/folder` | – | – |
| `skills/holds` | – | – |
| `skills/push_kept` | – | `pai-control` |
| `voice/heard` | – | `pai-voice` |
| `voice/say` (the design's; not seen in the code) | – | by the design, not seen in the code: `pai-gate` |
| `voice/state` | – | `pai-speak`, `pai-voice` |
| `world/events` (not yet) | event | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `agent/step` | – | `pai-control` |
| `body/unplug_cancel` | – | `pai-body` |
| `body/unplug_request` | – | `pai-body`, `pai-expression` |
| `expression/rest_request` | – | `pai-expression` |
| `messages/out` | – | `pai-cloud` |
| `mind/moment` (the design's; not seen in the code) | – | `pai-mind`; by the design, not seen in the code: `pai-world` |
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-thought`, `pai-world` |
| `skills/changed` | kept | `pai-mind`, `pai-schedule`, `pai-thought` |
| `skills/events` | – | `pai-mind`, `pai-stop` |
| `skills/holds` | – | `pai-voice` |
| `skills/impulses` | kept | `pai-mind`, `pai-world` |
| `skills/tasks` | – | no program |
| `skills/tools` | – | `pai-voice` |

## Asks

| It answers | Asked by |
|---|---|
| `skills/brief` | `pai-mind`, `pai-schedule`, `pai-thought` |
| `skills/call` | `pai-voice` |
| `skills/catalog` | `pai-cloud` |
| `skills/open` | `pai-tasks` |
| `skills/run` | `pai-act` |
| `skills/state` | `pai-cloud` |
| `skills/turn` | `pai-act` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `body/move` (not yet) | `pai-body` |
| `cloud/day_used` | `pai-cloud` |
| `eyes/who` | `pai-eyes` |
| `memory/person` | `pai-memory` |
| `schedule/call` | `pai-schedule` |
| `voice/say` (the design's; not seen in the code) | `pai-voice` |
| `volume/call` | – |

## Its code and tests

- **Code:** `os/crates/skills`
- **On a lamp:** `os/deploy/product/pai-skills.service`
- **Tests:** beside the code and in `os/crates/skills/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-skills`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `go-on-after-wait`, `idle-shift`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `slide-job`, `slide-sleeps`, `task`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `told-to-sleep`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 419 fixed rules here and marked 193 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| No skill starts for 60 s after a talk (`AFTER_TALK_US`) | The stream decides when a remark fits, and `pai-act` gives the turn |
| Runs an hour and a day are capped, for each skill and each group (`PER_HOUR_AT_MOST`, `most_a_day`, `per_day`, `gap`, `apart`) | The stream sees what it already said today and when, and decides |
| No skill starts in its quiet hours (`quiet`) | The stream knows the time and that people sleep |
| Words the voice hasn't begun in 30 s are dropped (`SAY_EXPIRES_MS`) | They wait in `pai-act`, and the stream sees their age |
| A read that came due waits an hour for its gate, then is skipped for the day (`WAIT`) | The stream decides whether it is still worth saying |

## Run it alone

    os/tools/program-pages/alone.sh pai-skills

It builds the program and runs it beside `pai-sim`, the virtual lamp, with the developer kit, until Ctrl-C. It needs Rust. It starts with no skills, so give it one, from the repo's root:

    cp -R skills/smoky-air ~/.lampsim/skills/skills/

In another terminal, listen:

    ~/.lampsim/skills/alone/pai-bus --root ~/.lampsim/skills/bus tap skills/events

Then give it clean air, wait 10 s, and give it smoke. The skill waits for 30 s of smoke before it begins:

    ~/.lampsim/skills/alone/pai-sim air pm2_5=5 ~/.lampsim/skills
    ~/.lampsim/skills/alone/pai-sim air pm2_5=200 ~/.lampsim/skills

The best acceptance scene is a skill the stream picks:

    python3 os/tools/brain-v3-acceptance/run-scene.py thought-welcome

## Start reading here

- `skills/smoky-air/skill.toml`: one whole skill, with comments that say why. Read it before any code.
- `os/crates/skills/src/main.rs`: `dispatch` first (what is offered, what starts alone), then `start` and `perform` (a run and its steps).
- `os/crates/skills/src/lib.rs`: `Trigger` and `Engine`, which say when a skill's moment holds. Very long: search for those two names.
- `os/crates/skills/src/impulses.rs`: `keeps_own_clock` and `direct`, the skills that start alone. The notes at its top describe the older path.
- The long pages: [skills.md](../skills.md) and [skill-format.md](../skill-format.md).
