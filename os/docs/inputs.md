# What each program takes in beside `world/state`

<!-- made by os/tools/program-pages/inputs.py from the code and inputs.tsv, not by hand -->

`world/state` is what the lamp knows of now, and `happened` in it is what came to pass, each thing once and with its number ([world.md](world.md)). A program is to take from there what is so. This page has, by the code, who still goes round it. A topic is **taken twice** when `pai-world` reads it too, and it isn't the program's own word alone. That alone doesn't say that all of it is in `world/state`: what is still missing there stands beside it.

A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of [`inputs.tsv`](../../os/tools/program-pages/inputs.tsv) whose topic isn't read any more. Whoever does need one more says there why.

| Program | Topics it reads | Reads the world | Taken twice, to be mended | Only as the way back | Taken twice on purpose |
|---|---|---|---|---|---|
| `pai-thought` | 18 | yes | 2 | 0 | 10 |
| `pai-light` | 25 | yes | 1 | 0 | 12 |
| `pai-mind` | 52 | yes | 0 | 15 | 22 |
| `pai-control` | 37 | yes | 0 | 2 | 22 |
| `pai-skills` | 37 | yes | 0 | 4 | 18 |
| `pai-act` | 33 | yes | 0 | 0 | 20 |
| `pai-cloud` | 21 | yes | 0 | 2 | 11 |
| `pai-selftest` | 15 | – | 0 | 0 | 11 |
| `pai-body` | 19 | yes | 0 | 0 | 10 |
| `pai-gate` | 14 | – | 0 | 0 | 10 |
| `pai-name` | 12 | – | 0 | 0 | 8 |
| `pai-speak` | 11 | yes | 0 | 0 | 8 |
| `pai-stop` | 10 | – | 0 | 0 | 8 |
| `pai-expression` | 18 | yes | 0 | 0 | 7 |
| `pai-hear` | 13 | yes | 0 | 1 | 6 |
| `pai-eyes` | 11 | yes | 0 | 0 | 6 |
| `pai-seen` | 9 | yes | 0 | 0 | 6 |
| `pai-tasks` | 7 | yes | 0 | 0 | 5 |
| `pai-ears` | 5 | – | 0 | 0 | 4 |
| `pai-setup` | 7 | yes | 0 | 0 | 4 |
| `pai-controls` | 3 | – | 0 | 0 | 3 |
| `pai-posture` | 5 | – | 0 | 0 | 3 |
| `pai-keeper` | 2 | – | 0 | 0 | 2 |
| `pai-learn` | 2 | yes | 0 | 0 | 1 |
| `pai-npu` | 3 | – | 0 | 0 | 1 |
| `pai-same-voice` | 1 | – | 0 | 0 | 1 |
| `pai-schedule` | 1 | – | 0 | 0 | 1 |
| `pai-sound` | 6 | – | 0 | 0 | 1 |
| `pai-air` | 1 | – | 0 | 0 | 0 |
| `pai-attention` | 1 | yes | 0 | 0 | 0 |
| `pai-bus` | 1 | – | 0 | 0 | 0 |
| `pai-health` | 4 | – | 0 | 0 | 0 |
| `pai-memory` | 2 | yes | 0 | 0 | 0 |
| **all** |  |  | **3** | **24** | **221** |

Not looked at, as they have no crate of their own name: `pai-body-worker`, `pai-apps-manage`, `lamp-update`, `pai-bridge`.

## Taken twice, to be mended

| What becomes of it | Program | Topics |
|---|---|---|
| whether the lamp sleeps, out of `signals.now.asleep`: held beside it, its own topic decides until the journal has it asleep and awake (Echo, Light) | `pai-light` | `expression/state` |
| a fact, out of `signals.now`: it goes as soon as it has been held on a lamp whose `pai-tasks` is on (Brain Loop) | `pai-thought` | `act/holds/tasks` |
| what it has learned of somebody: the world has 2 KB of the page (Brain Loop) | `pai-thought` | `memory/people/<person>` |

## The way back: the world comes first, and this only while it is silent or late

| What comes first | Program | Topics |
|---|---|---|
| by `signals.now`, and by this only while the world has no word of it: `by_the_world.rs` (Welcome) | `pai-cloud` | `air/state` |
| by `signals.now`, and by this only while the world has no word of it, never "never set up" by its silence: `by_the_world.rs` (Welcome) | `pai-cloud` | `setup/meeting` |
| by the part `me`, and by this only until the world has said it: `language.rs`, `tools.rs` (Welcome) | `pai-control` | `setup/language` |
| by the part `me`, and by this only until the world has said it: `tools.rs` (Welcome) | `pai-control` | `setup/voice` |
| by the part `me`, and by this only until the world has said it: `ear.rs` (Hearing) | `pai-hear` | `setup/language` |
| the judge goes by `signals.steps` and `signals.now`, and by this only while the world is silent or late (Builder 4, the PM) | `pai-mind` | `body/lease` `body/now` `hearing/heard` `voice/state` |
| the judge goes by `signals.now`, and by this only while the world is silent or late: `call/run.rs` opens it, `call/hears.rs` reads it (Builder 4, the PM) | `pai-mind` | `hearing/word` |
| the judge, `call/hears.rs`, and the talk, `bus_door.rs`, go by `signals.now`, and by this only while the world is silent (Builder 4, the PM) | `pai-mind` | `robot/online` |
| the talk goes by the world, and by this only once it has been silent for 3 s, else no timer would be told (Builder 4, the PM) | `pai-mind` | `schedule/due` `tasks/progress` |
| the talk goes by the part `me`, and by this only until the world has said it (Builder 4, the PM) | `pai-mind` | `setup/character` `setup/language` `setup/place` `setup/voice` |
| the talk goes by `signals.now`, and by this only while the world has none (Builder 4, the PM) | `pai-mind` | `speaker/volume` `tasks/status` |
| the talk goes by `signals.voice`, and by this only while the world has none, else a long answer would be broken off (Builder 4, the PM) | `pai-mind` | `voice/now` |
| when they asked for the most light: by `signals.now`, and by this only while the world is silent: `limits.rs` (Mood 2) | `pai-skills` | `light/show` |
| what the lamp can't move or hasn't got: by the world, and by this only where it's silent or doesn't know: `main.rs`, `lib.rs` (Mood 2) | `pai-skills` | `robot/health` |
| whether a wake-up call is due: by the world, and by this only while it is silent: `limits.rs` (Mood 2) | `pai-skills` | `schedule/due` |
| by the part `me`, and by this only until the world has said it: `main.rs` (Mood 2) | `pai-skills` | `setup/language` |

## Taken twice on purpose

| Why it stays | Program | Topics |
|---|---|---|
| it may, must or must stop, or answers at once: named, and not hurried (Peter-actor) | `pai-act` | `act/holds/tasks` `body/lease` `robot/online` |
|  | `pai-body` | `act/now` `body/gaze_command` `robot/pause` `voice/care` |
|  | `pai-expression` | `act/now` `body/joint_states` `robot/pause` |
|  | `pai-light` | `robot/online` |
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
|  | `pai-control` | `consent/state` `gate/muted` `gate/senses` |
|  | `pai-controls` | `gate/muted` |
|  | `pai-ears` | `consent/state` `gate/senses` |
|  | `pai-expression` | `gate/senses` |
|  | `pai-eyes` | `consent/state` `gate/senses` |
|  | `pai-hear` | `gate/senses` |
|  | `pai-learn` | `gate/senses` |
|  | `pai-light` | `gate/hold` `gate/senses` |
|  | `pai-mind` | `consent/state` `gate/hold` `gate/senses` |
|  | `pai-npu` | `gate/senses` |
|  | `pai-same-voice` | `gate/senses` |
|  | `pai-seen` | `consent/state` `gate/senses` |
|  | `pai-skills` | `consent/state` `gate/hold` `gate/muted` `gate/senses` |
|  | `pai-sound` | `gate/senses` |
|  | `pai-speak` | `gate/hold` |
|  | `pai-thought` | `gate/senses` |
| a permission: what may be said comes from the gate itself, at the moment it is said | `pai-act` | `gate/may_say` |
|  | `pai-mind` | `gate/may_say` |
|  | `pai-speak` | `gate/may_say` |
| it serves the lamp when its mind is gone, and needs more than `world/state` says (Peter-actor) | `pai-act` | `hearing/line` `schedule/due` `tasks/progress` |
| written into the day's record alone, and nothing is decided by it: the record has to go on while `pai-world` is away (Peter-actor, the PM) | `pai-act` | `light/show` `voice/line` |
| a permission: before it dims it asks the ring itself whether the light is on; right behind somebody's "off" an older word would put it back on (Peter-actor) | `pai-act` | `light/state` |
| the order of a talk, in tenths of a second; and what is told to the world can't come from it (Stage, Peter-actor) | `pai-act` | `mind/decision` |
| a reflex: a stop, a touch and its name have to work while `pai-world` hangs or begins anew | `pai-act` | `name/heard` |
|  | `pai-control` | `controls/touch` `name/heard` |
|  | `pai-gate` | `controls/touch` `name/heard` `stop/heard` |
|  | `pai-hear` | `name/heard` `stop/heard` |
|  | `pai-mind` | `controls/touch` `name/heard` `stop/heard` |
| the answer to its own change, when its keeper doesn't answer (Peter-actor, the PM) | `pai-act` | `setup/language` |
| the answer to its own change: whether it was kept after all, when its keeper doesn't answer (Peter-actor) | `pai-act` | `setup/voice` |
| the times of its answers alone: it measures the way itself (Welcome) | `pai-cloud` | `act/progress` |
| the app mutes and unmutes and looks right after, and the slide in the same answer is the gate's too (Welcome) | `pai-cloud` | `gate/muted` |
| it measures how long an answer took, by the stamps of the sources: through the world it would measure the world (Welcome) | `pai-cloud` | `hearing/line` `mind/decision` `speaker/played` |
| the app builds its next change on it, and the "try" page asks whether it changed since it was opened: that needs the ring's own word, in its order (Welcome) | `pai-cloud` | `light/state` |
| the app's health page and the reports of a trouble have to work when `pai-world` is the part that isn't well (Builder 3) | `pai-cloud` | `robot/health` |
| for the reports of a trouble alone, which have to work when `pai-world` is the part that isn't well (Builder 3) | `pai-cloud` | `robot/online` |
| the answer to its own change: the app reads back at once what it has just set (Welcome, Light) | `pai-cloud` | `setup/language` |
| the app's update page has to work while `pai-world` itself is being replaced (Welcome) | `pai-cloud` | `update/status` |
| the answer to its own ask: that `pai-act` is there, and still has the act a computer waits for (Touch, Welcome) | `pai-control` | `act/now` |
| the answer to its own question: a computer's turn and act, and what it may be told (Welcome) | `pai-control` | `act/progress` `hearing/line` `mind/decision` `tasks/status` `voice/line` |
| a promise to developers: `control.md` gives it to a computer as an event, and a hand takes the arm from it at once (Welcome; the PM has still to say) | `pai-control` | `body/hand` `call/verdict` `controls/gesture` `controls/pet` `ears/classes` `room/stood_up` |
| a measure the world hasn't: each joint in degrees, a promise to developers (Touch, Welcome) | `pai-control` | `body/joint_states` |
| a lock: it shuts a computer's microphone as a second person comes, or nobody looks (Welcome) | `pai-control` | `humans/faces/tracked` |
| a stop: it takes the body from a computer at once (Touch, Welcome) | `pai-control` | `robot/pause` |
| whoever changes it is answered with the new level, and mustn't be told the one before as they ask right after (Welcome) | `pai-control` | `speaker/volume` |
| a permission: whether a computer's agent may still act, and for whom (Welcome) | `pai-control` | `tasks/progress` |
| the world gets its facts from it: round the world it would be a circle | `pai-controls` | `body/hand` |
|  | `pai-gate` | `act/now` `call/open` `call/verdict` `controls/state` `hearing/heard` `hearing/turn` `voice/state` |
|  | `pai-posture` | `body/hand` `body/joint_states` `body/now` |
| whether the sound just now was its own: it is held against the sound as it comes (Hearing) | `pai-ears` | `speaker/played` `voice/state` |
| a stream and no fact of now: held against the time of each picture (Look-up, Hearing) | `pai-eyes` | `body/joint_states` |
| held against each picture and sound as it comes: the world makes who is speaking from what it says (laptop team, Look-up) | `pai-eyes` | `hearing/turn` `voice/state` |
| the updater's word, which has to hold in the middle of an update (laptop team) | `pai-eyes` | `update/status` |
| the order of a talk, in tenths of a second, in front of the world | `pai-hear` | `call/verdict` `speaker/played` `voice/now` |
|  | `pai-name` | `body/now` `body/posture` `call/verdict` `hearing/line` `speaker/played` `voice/line` `voice/saying` `voice/state` |
|  | `pai-speak` | `call/verdict` `hearing/turn` `mind/decision` `speaker/played` |
|  | `pai-stop` | `act/now` `body/lease` `body/now` `body/posture` `speaker/played` `voice/line` `voice/saying` `voice/state` |
| it tests or sets up the part itself: through the world it would test the world | `pai-keeper` | `robot/health` `voice/state` |
|  | `pai-selftest` | `body/hand` `body/joint_states` `controls/state` `controls/touch_state` `gate/muted` `humans/faces/tracked` `light/command` `light/drawn` `light/state` `robot/health` `voice/state` |
|  | `pai-setup` | `body/joint_states` `controls/touch` |
| which way the ring's eye looks, ten times a second: the world is said once a second, and an eye that follows by the second jumps (Echo, Light) | `pai-light` | `humans/faces/tracked` |
| the slower breath while a new build comes: the word of whoever does it, for this one sign (Echo, Light) | `pai-light` | `update/status` |
| the answer to its own asks: whether they were taken, and how they ended (the PM) | `pai-mind` | `act/holds/tasks` `act/progress` |
| the answer to its own ask, whether it is there, as the world may not have one just sent; for what others asked, the way back while the world is silent (Builder 4, the PM) | `pai-mind` | `act/now` |
| a stop: a person's, from the gate itself | `pai-mind` | `act/request` |
| the end of its own act: the pose it asked for, before it takes the picture (Builder 4) | `pai-mind` | `body/posture` |
| straight, for words that say somebody may harm themselves: nothing may hold them up; and the way back of the judge, which goes by `signals.steps`, while the world is silent or late (Builder 4, the PM) | `pai-mind` | `hearing/line` |
| a permission: may it act yet, or has somebody begun to speak since; a late answer is an act over their "no" (Builder 4, the PM). The judge goes by `signals.steps` | `pai-mind` | `hearing/turn` |
| an order: a forget waits for nobody, and isn't lost with `pai-world` | `pai-mind` | `memory/forgot` `memory/forgot_one` |
|  | `pai-seen` | `memory/forgot` |
|  | `pai-tasks` | `memory/forgot` `memory/forgot_one` |
|  | `pai-thought` | `memory/forgot` `memory/forgot_one` |
| right behind a change of its own memory is asked itself: the world has it up to 0.28 s later; else by the parts, and memory only while the world can't say; of whoever speaks memory first, till the world has been held against it (Builder 4) | `pai-mind` | `memory/pages` |
| a stop: the keeper's, before a typed line is answered (Builder 4) | `pai-mind` | `robot/pause` |
| which of its own words sounded in just this stretch of sound: worked out by the samples played (Builder 3) | `pai-mind` | `speaker/played` `voice/saying` |
| its own last word from before it began anew, to go on where the talk stood | `pai-mind` | `talk/state` |
| what is said to somebody in need comes straight (the PM) | `pai-mind` | `voice/care` |
| a bell and a sign of life: without it no skill starts by the clock; the set times stand in no part of the world (tests-9674) | `pai-schedule` | `skills/changed` |
| it shuts the way of the pictures at once: whether they may be looked at (laptop team, Look-up) | `pai-seen` | `expression/state` `room/presence` |
| it needs each face with where it is, and `world/state` leaves out those that show nobody (laptop team) | `pai-seen` | `humans/faces/tracked` |
| whether it is quiet enough to begin a program anew: it has to work while programs are being replaced (Hearing; the PM has still to say) | `pai-setup` | `voice/line` `voice/state` |
| whether it is still the same `pai-act` that was asked, by its start (Mood 2) | `pai-skills` | `act/now` |
| a reflex: a hand ends a skill's move at once (Mood 2) | `pai-skills` | `body/hand` |
| which Expression or body it talks to, by the sender and its start: a copy can't say that (Mood 2) | `pai-skills` | `body/now` `expression/state` |
| a promise to developers: the words for skills that name `voice/heard`; its other two uses are a stop and a permission (Mood 2) | `pai-skills` | `hearing/line` |
| a permission: one face alone, before something private is read aloud; the world leaves out a face the eyes aren't sure of, and that may be somebody else (Mood 2) | `pai-skills` | `humans/faces/tracked` |
| a skill's glow is built on it: right behind somebody's "off" the ring's own word is the newest (Mood 2, Rooms A) | `pai-skills` | `light/state` |
| a stop: it ends a move and forbids reading aloud (Mood 2) | `pai-skills` | `robot/pause` |
| a promise to developers: a skill with a `[rest]` in its file hears by it that somebody noticed it; the feature is the promise, and the world can tell it as well (Mood 2) | `pai-skills` | `room/activity` `room/stood_up` |
| a promise to developers: told from `world/state` already, by its old name (Mood 2) | `pai-skills` | `room/presence` |
| it ends an act, and the night's rest too: the voice's own word (Mood 2) | `pai-skills` | `voice/state` |
| whether `pai-act` is there at all, by its own word | `pai-speak` | `act/now` |
| a permission: whether this line is a person's yes to signing in, from its one writer (Hearing) | `pai-tasks` | `call/verdict` |
| an order: a skill that is due is handed over (Hearing) | `pai-tasks` | `schedule/due` |
| the answer to its own ask (Moves, Brain Loop) | `pai-thought` | `act/progress` `mind/decision` |
| a stop: a person's, from the gate itself (Moves, Brain Loop) | `pai-thought` | `act/request` |
| where the head was sent: the world says the same target again once a second, and a wait would end up to a second later (Brain Loop, the PM) | `pai-thought` | `body/gaze_command` |
| its mark tells of a forget that was missed, and its numbers when to ask memory anew for what only memory may give: a permission (Brain Loop, Stage) | `pai-thought` | `memory/pages` |
| its own last word from before it began anew: the last number it was told (Moves, Brain Loop) | `pai-thought` | `mind/state` |
| that `pai-skills` began anew: what it had under way gets no end then, and the world doesn't say so (Brain Loop) | `pai-thought` | `skills/changed` |

## Not in `world/state`: what the thinking and the talk take beside it

| What it is | Program | Topics |
|---|---|---|
| what the lamp can do: the list stays with whoever keeps it | `pai-mind` | `act/library` `apps/called` `apps/help` `apps/took` `apps/tools` `apps/triggers` `control/skills_waiting` `skills/events` |
|  | `pai-thought` | `act/library` |
| what the lamp remembers: the pages stay with `pai-memory` | `pai-mind` | `memory/ahead` |
| what the lamp can do, for `can`: its owner has still to say | `pai-mind` | `output/caps` `tasks/engines` |
| a permission: where something secret is sent to comes from `pai-cloud` itself (the PM) | `pai-mind` | `relay/near` |
| a yes of its owner, whether reports may be sent: it comes from whoever has the say | `pai-mind` | `reports/state` |
| when to look at a face: a measure four times a second that nobody is told of; the world is said once a second (Moves, Light) | `pai-thought` | `humans/faces/mouth` |
| a person's own rule, not to start at noises: it comes from whoever has the say | `pai-thought` | `memory/rules` |
