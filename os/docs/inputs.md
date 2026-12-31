# What each program takes in beside `world/state`

<!-- made by os/tools/program-pages/inputs.py from the code and inputs.tsv, not by hand -->

`world/state` is what the lamp knows of now, and `happened` in it is what came to pass, each thing once and with its number ([world.md](world.md)). A program is to take from there what is so. This page has, by the code, who still goes round it. A topic is **taken twice** when `pai-world` reads it too, and it isn't the program's own word alone. That alone doesn't say that all of it is in `world/state`: what is still missing there stands beside it.

A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of [`inputs.tsv`](../../os/tools/program-pages/inputs.tsv) whose topic isn't read any more. Whoever does need one more says there why.

| Program | Topics it reads | Reads the world | Taken twice, to be mended | Taken twice on purpose |
|---|---|---|---|---|
| `pai-mind` | 48 | yes | 14 | 8 |
| `pai-thought` | 26 | yes | 8 | 3 |
| `pai-skills` | 34 | yes | 7 | 10 |
| `pai-cloud` | 21 | – | 7 | 5 |
| `pai-control` | 38 | yes | 5 | 16 |
| `pai-act` | 34 | yes | 5 | 10 |
| `pai-seen` | 10 | yes | 5 | 2 |
| `pai-light` | 25 | yes | 3 | 9 |
| `pai-eyes` | 10 | yes | 3 | 1 |
| `pai-memory` | 2 | yes | 1 | 0 |
| `pai-selftest` | 15 | – | 0 | 10 |
| `pai-gate` | 14 | – | 0 | 9 |
| `pai-name` | 13 | – | 0 | 7 |
| `pai-body` | 19 | yes | 0 | 6 |
| `pai-hear` | 13 | yes | 0 | 6 |
| `pai-speak` | 10 | yes | 0 | 6 |
| `pai-tasks` | 7 | yes | 0 | 5 |
| `pai-expression` | 15 | yes | 0 | 4 |
| `pai-stop` | 9 | – | 0 | 4 |
| `pai-controls` | 3 | – | 0 | 3 |
| `pai-ears` | 4 | – | 0 | 3 |
| `pai-setup` | 7 | yes | 0 | 3 |
| `pai-keeper` | 2 | – | 0 | 2 |
| `pai-posture` | 5 | – | 0 | 2 |
| `pai-learn` | 2 | yes | 0 | 1 |
| `pai-npu` | 3 | – | 0 | 1 |
| `pai-same-voice` | 1 | – | 0 | 1 |
| `pai-sound` | 6 | – | 0 | 1 |
| `pai-air` | 1 | – | 0 | 0 |
| `pai-attention` | 1 | yes | 0 | 0 |
| `pai-bus` | 1 | – | 0 | 0 |
| `pai-health` | 4 | – | 0 | 0 |
| `pai-schedule` | 1 | – | 0 | 0 |
| **all** |  |  | **58** | **138** |

Not looked at, as they have no crate of their own name: `pai-body-worker`, `pai-apps-manage`, `lamp-update`, `pai-bridge`.

## Taken twice, to be mended

| What becomes of it | Program | Topics |
|---|---|---|
| a fact: to be taken from `world/state` | `pai-act` | `body/posture` `light/show` `light/state` `voice/line` |
|  | `pai-cloud` | `call/verdict` |
|  | `pai-eyes` | `hearing/turn` `update/status` `voice/state` |
|  | `pai-light` | `expression/state` `humans/faces/tracked` `update/status` |
|  | `pai-mind` | `act/request` `body/posture` `call/verdict` `hearing/heard` `hearing/line` `hearing/turn` `schedule/due` `speaker/played` `talk/state` `tasks/progress` `voice/line` `voice/now` `voice/state` |
|  | `pai-seen` | `expression/state` `humans/faces/tracked` `room/activity` `room/presence` `room/stood_up` |
|  | `pai-skills` | `humans/faces/tracked` `light/show` `light/state` `robot/health` `schedule/due` `voice/state` |
|  | `pai-thought` | `act/request` `call/verdict` `hearing/line` `tasks/progress` `tasks/sign_in` `voice/line` |
| a fact; `world/state` has no place for it yet | `pai-act` | `mind/decision` |
|  | `pai-thought` | `mind/decision` |
| a fact for the app's "try it" page, out of `happened`; `answer_times`, which measures the way itself, stays (Welcome) | `pai-cloud` | `act/progress` |
| a fact the app shows; `world/state` says less than it needs (Welcome) | `pai-cloud` | `air/state` `gate/muted` `light/state` `robot/health` `setup/meeting` |
| a fact that is shown (Welcome) | `pai-control` | `air/state` `humans/faces/tracked` `light/drawn` `light/state` `voice/state` |
| a line has begun, and by whom: `signals.line` has it whole (Hearing builds it, if memory-builder says yes) | `pai-memory` | `hearing/line` |
| a fact in `world/state`, and an answer for whoever asked for the act: which of the two is still to be said | `pai-mind` | `act/progress` |
|  | `pai-thought` | `act/progress` |
| the words for skills that listen are a fact, out of `happened`; that somebody speaks, and whether a private thing may be read aloud, stays straight (Mood 2) | `pai-skills` | `hearing/line` |

## Taken twice on purpose

| Why it stays | Program | Topics |
|---|---|---|
| the answer to its own asks, and it needs every one of them | `pai-act` | `act/progress` |
|  | `pai-skills` | `act/progress` |
|  | `pai-tasks` | `act/progress` |
| an order: it is asked to do it | `pai-act` | `act/request` |
|  | `pai-body` | `act/request` |
|  | `pai-controls` | `act/request` |
|  | `pai-light` | `act/request` |
|  | `pai-skills` | `act/request` |
|  | `pai-speak` | `act/request` |
| it answers at once, and has to while `pai-world` begins anew (Peter-actor) | `pai-act` | `body/now` `call/verdict` `voice/now` |
|  | `pai-body` | `call/verdict` `controls/touch_state` `voice/state` |
|  | `pai-expression` | `speaker/played` `voice/now` `voice/state` |
|  | `pai-light` | `controls/pet` `controls/touch_state` `hearing/turn` `speaker/played` `voice/now` `voice/state` |
| a permission: it comes from whoever has the say, and runs out by itself | `pai-act` | `gate/hold` |
|  | `pai-body` | `gate/hold` `gate/muted` |
|  | `pai-cloud` | `gate/senses` |
|  | `pai-control` | `gate/muted` `gate/senses` |
|  | `pai-controls` | `gate/muted` |
|  | `pai-ears` | `gate/senses` |
|  | `pai-expression` | `gate/senses` |
|  | `pai-eyes` | `gate/senses` |
|  | `pai-hear` | `gate/senses` |
|  | `pai-learn` | `gate/senses` |
|  | `pai-light` | `gate/hold` `gate/senses` |
|  | `pai-mind` | `consent/state` `gate/hold` `gate/senses` |
|  | `pai-npu` | `gate/senses` |
|  | `pai-same-voice` | `gate/senses` |
|  | `pai-seen` | `gate/senses` |
|  | `pai-skills` | `consent/state` `gate/hold` `gate/muted` `gate/senses` |
|  | `pai-sound` | `gate/senses` |
|  | `pai-speak` | `gate/hold` |
|  | `pai-thought` | `gate/senses` |
| it serves the lamp when its mind is gone, and needs more than `world/state` says (Peter-actor) | `pai-act` | `hearing/line` `schedule/due` `tasks/progress` |
| a reflex: a stop, a touch and its name have to work while `pai-world` hangs or begins anew | `pai-act` | `name/heard` |
|  | `pai-control` | `controls/touch` `name/heard` |
|  | `pai-gate` | `controls/touch` `name/heard` `stop/heard` |
|  | `pai-hear` | `name/heard` `stop/heard` |
|  | `pai-mind` | `controls/touch` `name/heard` `stop/heard` |
| it measures how long an answer took, by the stamps of the sources: through the world it would measure the world (Welcome) | `pai-cloud` | `hearing/line` `mind/decision` `speaker/played` |
| the app's update page has to work while `pai-world` itself is being replaced (Welcome) | `pai-cloud` | `update/status` |
| the answer to its own question: a computer's turn and act, and what it may be told (Welcome) | `pai-control` | `act/progress` `hearing/line` `mind/decision` `tasks/status` `voice/line` |
| a promise to developers: `control.md` gives it to a computer as an event, and a hand takes the arm from it at once (Welcome; the PM has still to say) | `pai-control` | `body/hand` `call/verdict` `controls/gesture` `controls/pet` `ears/classes` `room/stood_up` |
| a permission: whether a computer's agent may still act, and for whom (Welcome) | `pai-control` | `tasks/progress` |
| the world gets its facts from it: round the world it would be a circle | `pai-controls` | `body/hand` |
|  | `pai-gate` | `call/open` `call/verdict` `controls/state` `hearing/heard` `hearing/turn` `voice/state` |
|  | `pai-posture` | `body/hand` `body/now` |
| whether the sound just now was its own: it is held against the sound as it comes (Hearing) | `pai-ears` | `speaker/played` `voice/state` |
| the order of a talk, in tenths of a second, in front of the world | `pai-hear` | `call/verdict` `speaker/played` `voice/now` |
|  | `pai-name` | `body/now` `body/posture` `call/verdict` `hearing/line` `speaker/played` `voice/line` `voice/state` |
|  | `pai-speak` | `call/verdict` `hearing/turn` `mind/decision` `speaker/played` |
|  | `pai-stop` | `body/now` `body/posture` `voice/line` `voice/state` |
| it tests or sets up the part itself: through the world it would test the world | `pai-keeper` | `robot/health` `voice/state` |
|  | `pai-selftest` | `body/hand` `controls/state` `controls/touch_state` `gate/muted` `humans/faces/tracked` `light/command` `light/drawn` `light/state` `robot/health` `voice/state` |
|  | `pai-setup` | `controls/touch` |
| an order: a forget waits for nobody, and isn't lost with `pai-world` | `pai-mind` | `memory/forgot` `memory/forgot_one` |
|  | `pai-seen` | `memory/forgot` |
|  | `pai-tasks` | `memory/forgot` `memory/forgot_one` |
|  | `pai-thought` | `memory/forgot` `memory/forgot_one` |
| whether it is quiet enough to begin a program anew: it has to work while programs are being replaced (Hearing; the PM has still to say) | `pai-setup` | `voice/line` `voice/state` |
| a reflex: a hand ends a skill's move at once (Mood 2) | `pai-skills` | `body/hand` |
| which Expression or body it talks to, by the sender and its start: a copy can't say that (Mood 2) | `pai-skills` | `body/now` `expression/state` |
| a promise to developers: told from `world/state` already, by its old name (Mood 2) | `pai-skills` | `room/presence` |
| a permission: whether this line is a person's yes to signing in, from its one writer (Hearing) | `pai-tasks` | `call/verdict` |
| an order: a skill that is due is handed over (Hearing) | `pai-tasks` | `schedule/due` |

## Not in `world/state`: what the thinking and the talk take beside it

| What it is | Program | Topics |
|---|---|---|
| what is so now, and not in `world/state` yet | `pai-mind` | `act/holds/tasks` `act/now` `body/lease` `hearing/word` `relay/near` `robot/online` `robot/pause` `voice/care` `voice/saying` |
|  | `pai-thought` | `act/holds/tasks` `act/now` `body/gaze_command` `body/joint_states` |
| what the lamp can do: the list stays with whoever keeps it | `pai-mind` | `act/library` `apps/called` `apps/help` `apps/took` `apps/tools` `apps/triggers` `control/skills_waiting` `skills/changed` `skills/events` |
| a permission: it comes from whoever has the say | `pai-mind` | `gate/may_say` |
| what the lamp remembers: the pages stay with `pai-memory` | `pai-mind` | `memory/ahead` `memory/pages` `memory/people/<person>` `memory/today` `memory/week` |
|  | `pai-thought` | `memory/ahead` `memory/pages` `memory/people/<person>` `memory/week` |
| what is so now: `world/state` says nothing yet of whether the lamp is online | `pai-thought` | `robot/online` |
| what the lamp is, as it was set up | `pai-thought` | `setup/character` `setup/language` |
| what the lamp can do: the list stays with `pai-skills` | `pai-thought` | `skills/changed` |
