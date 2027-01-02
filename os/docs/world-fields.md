# `world/state`, field by field

<!-- made by os/tools/program-pages/world_fields.py from the types and world-fields.tsv, not by hand -->

`world/state` is the one place that tells what is so on the lamp, for our programs and for developers' ones. `pai-world` alone writes it. It puts together what the senses and the programs say, and judges nothing. How each field is worked out stands in [world.md](world.md); who still goes round it in [inputs.md](inputs.md).

**What is so comes from here. What somebody may, must or must stop, and the answer to one's own question, comes straight from whoever has the say.** So a stop, a touch, the slide and a mute are here to be known of, and nobody acts by them from here.

**A field that is missing is not a no.** Its source may be silent. Today a 0 or a false can mean that as well.

**Who gets it:** *programs* are those that listen over the bridge, by `FIELDS_STAY_ON_THE_LAMP` in `pai-msgs` and the bridge's own list (`talk_lines.rs`); *skills* are those on the lamp, by `WorldView::for_skills`. *In part* is a field of which something inside stays. In each part the fields that programs get come first.

`me/…` and `room/…` are parts said as messages of their own, `world/part/<name>`, only when they change. `parts` in `world/state` says which of each is so now, and a reader takes them by `PartsHeld` ([0.600](contract/0.600.md)).

*Changes an hour:* counted on one lamp at a desk, on 31 December 2026 from 13:30 to 14:30, and only a first idea of how it is elsewhere. – is a field that hour didn't have.

| Part | What it holds | Fields today |
|---|---|---|
| `me` | who the lamp is | 7 |
| `can` | what it is able to do | 1 |
| `known` | whom it knows | 7 |
| `today` | the day, its timers and its work | 8 |
| `room` | what it knows of its place | 3 |
| `happened` | what came to pass, each thing once and with its number | 9 |
| `apps` | what developers' programs tell | not yet |
| `now` | what is so at this moment | 155 |

## `me`: who the lamp is

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `zone` | The time zone it is in | `setup/zone` | – | yes | yes |
| `me/character` | How somebody wrote that they would like it to be | `setup/character` | – | no | no |
| `me/energy` | How lively it is, 1 to 5, and whether its owner chose that | `character/energy` | – | no | no |
| `me/language` | Its owner's language | `setup/language` | – | no | no |
| `me/voice` | The voice it speaks in | `setup/voice` | – | no | no |
| `me/zone` | The time zone a person gave it | `setup/zone` | – | no | no |
| `me/place` | The area it stands in, by a person's word | `setup/place` | – | no | no |

## `can`: what it is able to do

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `can/skills` | Each skill by its author's words: what it does, when, whether by itself, and what it takes | `skills/brief`, asked whenever `skills/changed` says so | – | no | no |

## `known`: whom it knows

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `known/name` | What a person is called | `memory/people/<person>` | – | no | no |
| `known/owner` | Whether the lamp is theirs | `memory/people/<person>` | – | no | no |
| `known/may_have_set_up` | Whether they may be the one who set it up | `memory/people/<person>` | – | no | no |
| `known/about` | What it knows of them | `memory/people/<person>` | – | no | no |
| `known/week` | Their last week with it, in short | `memory/people/<person>` | – | no | no |
| `known/last` | What was last said with them | `memory/people/<person>` | – | no | no |
| `known/asked` | What they asked of it for later on | `memory/people/<person>` | – | no | no |

## `today`: the day, its timers and its work

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `self.timers` | The timers and reminders to come | `schedule/next` | 1 | no | no |
| `self.tasks` | The work begun since the start: how it stands, who asked for it | `tasks/progress` | – | no | no |
| `self.tasks_from` | Whose numbers the work's are, and which run of the tasks part said so | `tasks/progress` | – | no | no |
| `today/day` | Which day it is, by the lamp's own clock | `memory/today` | – | no | no |
| `today/text` | What it wrote down of the day | `memory/today` | – | no | no |
| `today/asked` | What the room asked of it for later on | `memory/today` | – | no | no |
| `today/days` | The days before, each with its date | `memory/week` | – | no | no |
| `today/earlier` | With none of the days before: the newest day it wrote down before them, however long ago | `memory/week` | – | no | no |

## `room`: what it knows of its place

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `room/n` | This part's number: it rises when something in it changes | pai-world | – | no | no |
| `room/places` | The directions it has looked in, and when | `look/at` | – | no | no |
| `room/things` | The things its looks have found new, gone, moved or changed. A model said so, and it may be wrong | `look/found` | – | no | no |

## `happened`: what came to pass, each thing once and with its number

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `happened.task_faces` | Which face said the line that gave it work | `tasks/progress` | – | no | no |
| `happened.task_voices` | Which voice said the line that gave it work | `tasks/progress` | – | no | no |
| `happened.picture` | When the newest picture was taken. Never the picture | `humans/faces/tracked` | 8,532 | no | no |
| `happened.n` | The number of the last entry | pai-world | 2,004 | no | no |
| `happened.entries` | What happened, each thing once, with its number and its words | `hearing/line` `call/verdict` `voice/line` `act/progress` | 2,217 | no | no |
| `happened.taken_back` | The numbers of entries that were told and aren't so any more | pai-world | – | no | no |
| `happened.unheard` | What it was to say and nobody heard to its end. No part of what happened | `voice/line` `act/progress` | – | no | no |
| `happened.forgot_us` | The newest forget this list knows of | `memory/forgot` `memory/forgot_one` | 1 | no | no |
| `happened.forgot_mark` | Memory's own mark of the newest forget, by which a new start knows that it may go on | `memory/pages` | – | no | no |

## `now`: what is so at this moment

| Field | What it is | Who says it | Changes an hour | Programs | Skills |
|---|---|---|---|---|---|
| `people_in_view` | Faces in view now | `humans/faces/tracked` | 684 | yes | yes |
| `known_in_view` | Of them, how many the eyes recognise: 0 or 1, never who | `humans/familiar` `humans/faces/tracked` | 1 | yes | yes |
| `facing_lamp` | Faces in view turned to the lamp | `humans/faces/tracked` | 494 | yes | yes |
| `someone_talking` | A person's line is being heard now, or ended within the last 2 s | `hearing/line` `ears/classes` | 795 | yes | yes |
| `talking_to` | `lamp`, `each_other` or `unknown`: whom the newest line was for | `hearing/line` `call/verdict` `humans/faces/tracked` `room/presence` | 124 | yes | yes |
| `voices_recent` | 1 if somebody said a line aloud in the last 60 s, else 0 | `hearing/line` | 18 | yes | yes |
| `lamp_last_spoke_ms_ago` | How long ago the lamp's newest words ended | `speaker/played` `voice/line` `voice/state` | each message | yes | yes |
| `lamp_last_spoke_kind` | What its last words were: an answer, a reminder, something else | `voice/line` | 3 | in part | yes |
| `conversation_open` | A turn is under way, the 20 s window after the lamp's words is open, or a call was let out within its 15 s carry | `voice/state` `hearing/turn` `call/verdict` | 27 | yes | yes |
| `window_left_ms` | What is left of the 20 s in which it listens on after its own words | `voice/state` `speaker/played` | 683 | yes | yes |
| `tasks_running` | Agent tasks working, starting or installing now | `tasks/status` | 1 | yes | yes |
| `privacy` | The slide: `open`, `closed`, or `unknown` | `gate/senses` | 1 | yes | yes |
| `muted` | Asleep or muted | `gate/muted` | 1 | yes | yes |
| `quiet_hours` | Inside the owner's quiet hours | the owner's quiet hours in the app | 1 | yes | yes |
| `room` | `quiet`, `busy` or `unknown`: whether people talk who don't mean the lamp | `hearing/line` `call/verdict` | 12 | yes | yes |
| `at_ms` | When this was put together | pai-world | each message | yes | yes |
| `seq` | The number of this message since `pai-world` began | pai-world | each message | yes | yes |
| `people` | Who is in view, four at most: how sure, how they sit, whether they look here | `humans/faces/tracked` `humans/familiar` `hearing/line` | 2,623 | in part | in part |
| `here.someone` | Whether somebody is at the lamp. Not whether the room is empty | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 11 | yes | yes |
| `here.since_us` | Since when that has been so | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 11 | yes | yes |
| `here.nobody_since_us` | While somebody is here: since when nobody had been before they came | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 10 | yes | yes |
| `here.unwatched` | Somebody is here, and the eyes can't look | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | – | yes | yes |
| `here.heard_us` | They are here by their voice alone: when it was last heard | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 4 | yes | yes |
| `here.felt_us` | They are here by a hand alone: when it was last felt | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | – | yes | yes |
| `here.looked_us` | They are here by the lamp's own look alone: when that was | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | – | yes | yes |
| `here.unseen_since_us` | Nobody in view: since when | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 180 | yes | yes |
| `here.last_sign_us` | Nobody in view: the last sign of somebody | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 180 | yes | yes |
| `here.last_heard_us` | Nobody in view: when somebody was last heard | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 176 | yes | yes |
| `here.seen_empty` | The eyes have looked at the place, and nobody is there | `room/presence` `hearing/line` `call/verdict` `controls/touch` `controls/touch_state` `controls/pet` `humans/bodies/tracked` | 6 | yes | yes |
| `turn.state` | Somebody says a line: `speaking`, `pausing`, `resumed`, `goes_on` | `hearing/turn` | 2,961 | yes | yes |
| `turn.since_us` | Since when | `hearing/turn` | 2,965 | yes | yes |
| `turn.of_a_talk` | The line is part of a talk with the lamp | `hearing/turn` | 39 | yes | yes |
| `turn.talk_without_it` | A talk with the lamp is open without this line, too | `hearing/turn` | 41 | yes | yes |
| `self.doing` | The acts under way | `voice/state` `act/progress` `body/gesture` | 350 | yes | yes |
| `self.last` | Its last 8 acts and how each ended | `act/progress` `act/turns` | 247 | yes | yes |
| `self.passed` | The last 8 asks that never began, each with why | `act/progress` | 302 | yes | yes |
| `self.mood` | How it feels | `expression/state` | 58 | in part | yes |
| `self.health` | Its health, as a short code (`ok`, `hot`) | `robot/health` | 14 | yes | yes |
| `self.condition` | Whether all of it works, or a part has failed | `robot/health` | – | yes | yes |
| `self.failed_since_us` | Since when the last part that failed hasn't worked | `robot/health` | – | yes | yes |
| `self.posture` | How it stands, since when, and whether somebody asked for it | `body/posture` | 7,940 | yes | yes |
| `self.waiting` | What it has yet to say or do | `voice/state` | 17 | yes | yes |
| `self.hand` | Whether a hand pushes the body, and since when | `body/hand` | 12 | yes | yes |
| `self.motors` | How warm its motors are | `body/motors` | 1,359 | yes | yes |
| `self.light` | The light it shows, and whose it is | `light/show` `light/drawn` `light/state` | 175 | in part | yes |
| `self.light_for` | Whom that light burns for: somebody or nobody | `light/show` `light/state` `room/presence` | – | yes | yes |
| `self.meeting` | What a new lamp hasn't met yet | `setup/meeting` | – | yes | yes |
| `self.ready` | It hears, knows its name, understands and speaks | `gate/senses` `hearing/heard` `hearing/turn` `talk/state` `voice/state` | 10 | yes | yes |
| `self.ready_us` | When it was ready for the first time since its ears were last opened, on this boot's clock | `gate/senses` | 1 | yes | yes |
| `self.first_start` | What is true now during setup's first meeting | `gate/senses` `hearing/heard` `hearing/turn` `update/status` | – | yes | yes |
| `self.signed_out_since_us` | Since when the lamp's own account has been signed out | `account/state` | – | yes | no |
| `touch.kind` | The newest touch: which kind | `controls/touch` `controls/pet` `controls/gesture` | – | yes | yes |
| `touch.ms_ago` | How long ago | `controls/touch` `controls/pet` `controls/gesture` | – | yes | yes |
| `touch.source` | Where | `controls/touch` `controls/pet` `controls/gesture` | – | yes | yes |
| `touch.patted` | The hand went to and fro over the head | `controls/touch` `controls/pet` `controls/gesture` | – | yes | yes |
| `air.feel` | How the air feels, in a word | `air/state` | 712 | yes | yes |
| `air.co2_ppm` | CO2 | `air/state` | 712 | yes | yes |
| `air.pm2_5_ug_m3` | Fine dust | `air/state` | 712 | yes | yes |
| `air.dust` | How much dust, in a word | `air/state` | 712 | yes | yes |
| `air.pm2_5_times_dust_mark` | How many times the mark for dust | `air/state` | 712 | yes | yes |
| `air.inside_warm_lamp_base_celsius` | The warmth inside the lamp's own base, not the room's | `air/state` | 712 | yes | yes |
| `air.inside_warm_lamp_base_humidity_percent` | The humidity inside the lamp's own base, not the room's | `air/state` | 712 | yes | yes |
| `air.since_us` | Since when it has felt so | `air/state` | 712 | yes | yes |
| `air.stuffy_since_us` | Since when it has been stuffy | `air/state` | 712 | yes | yes |
| `air.dusty_since_us` | Since when it has been dusty | `air/state` | 712 | yes | yes |
| `air_unavailable` | Why there is no reading of the air | `air/state` | – | yes | yes |
| `hold` | What keeps it still now: a stop, a hand, being asked to wait | `gate/hold` | 4 | yes | yes |
| `focus` | What it attends to | `attention/focus` | 376 | in part | in part |
| `heard.laughed_ms_ago` | How long ago somebody laughed | `hearing/line` `ears/classes` | 1,968 | yes | yes |
| `heard.music_playing_s` | For how many seconds music has been playing | `hearing/line` `ears/classes` | – | yes | yes |
| `heard.music_stopped_ms_ago` | How long ago music stopped | `hearing/line` `ears/classes` | – | yes | yes |
| `heard.music_style_guess_best_first` | What kind of music it may be | `hearing/line` `ears/classes` | – | yes | yes |
| `heard.called_ms_ago` | How long ago it last heard its name | `hearing/line` `ears/classes` | each message | yes | yes |
| `seen.raised_hand_ms_ago` | How long ago somebody raised a hand | `humans/gestures` `humans/faces/tracked` | – | yes | yes |
| `seen.face_ms_ago` | How long ago a face was last in view | `humans/gestures` `humans/faces/tracked` | each message | yes | yes |
| `seen.face_at` | Where in the picture that was | `humans/gestures` `humans/faces/tracked` | 587 | yes | yes |
| `seen.light` | Whether what it sees is dark | `humans/gestures` `humans/faces/tracked` | 3 | yes | yes |
| `news` | What changed lately, in one line of `pai-world`'s own words | pai-world, from what changed | 3,838 | yes | yes |
| `watching_s` | For how many seconds the eyes have looked without a stop | `room/presence` | 3,600 | yes | yes |
| `unknown` | The names of the fields here whose 0, false or absence only stands in | every source above | – | yes | yes |
| `self.unwell` | Each part that isn't well, the worst first | `robot/health` | 71 | no | no |
| `self.sign` | The sign the ring shows over that light now, by the word of the program that draws it | `light/sign` | 72 | no | no |
| `self.sign_in` | How far signing in a person's computer has come | `tasks/sign_in` | – | no | no |
| `heard.spoke_ms_ago` | How long ago somebody last spoke, to the lamp or not | `hearing/line` `ears/classes` | each message | no | yes |
| `heard.said_to_it_ms_ago` | How long ago somebody last said something to the lamp | `hearing/line` `ears/classes` | – | no | yes |
| `heard.talks_us` | Since when somebody has a part in the talk that is open | `hearing/line` `ears/classes` | – | no | yes |
| `signals.now.silent` | Which topics nobody says any more. What comes from one of them is unknown, and no "no" | pai-world, by the bus's own word | – | no | no |
| `signals.now.online` | Whether the lamp reaches the internet | `robot/online` | – | no | no |
| `signals.now.eyes_run` | Which start of the eyes the faces' passing numbers belong to | `humans/faces/tracked` | – | no | no |
| `signals.now.paused` | Whether it is paused | `robot/pause` | – | no | no |
| `signals.now.acts` | What has the head, the voice and the skills, and what waits for them | `act/now` | – | no | no |
| `signals.now.tasks_hold` | What the lamp's work has asked for and holds | `act/holds/tasks` | – | no | no |
| `signals.now.agents` | How the lamp's agents were last found: what runs, what is done, and what nobody could read | `tasks/status` | – | no | no |
| `signals.now.skills` | Which skills are off, rest, wait for the camera or have run, by name | `skills/brief`, asked whenever `skills/changed` says so | – | no | no |
| `signals.now.volume` | How loud it is set | `speaker/volume` | – | no | no |
| `signals.now.lease` | Who has the body | `body/lease` | – | no | no |
| `signals.now.body` | What the body does at this moment, whole | `body/now` | – | no | no |
| `signals.now.may_say` | What the lamp may say. Absent is nothing at all. Whoever speaks asks the gate itself | `gate/may_say` | – | no | no |
| `signals.now.care` | The voice's care line and its hold | `voice/care` | – | no | no |
| `signals.now.saying` | The newest pieces of what it says aloud. One of a private read has no words here | `voice/saying` | – | no | no |
| `signals.now.words` | The newest readings of a sound that may have been a stop | `hearing/word` | – | no | no |
| `signals.now.head_sent` | Where the head was last sent, and when | `body/gaze_command` | – | no | no |
| `signals.now.light_kept` | The light a person set last, whoever has the ring now | `light/state` | – | no | no |
| `signals.now.light_drawn` | What the ring itself shows, also under a computer's light or a sign | `light/drawn` | – | no | no |
| `signals.now.most_light_asked_ms` | When somebody last asked for the most light | `light/show` | – | no | no |
| `signals.now.meeting` | What a new lamp has met and hasn't, whole, also once all of it is met | `setup/meeting` | – | no | no |
| `signals.now.air` | The reading of the air, whole | `air/state` | – | no | no |
| `signals.now.asleep` | Whether it is asleep | `expression/state` | – | no | no |
| `signals.now.picture` | When the newest picture was taken and where to ask for it. Never the picture | pai-world, by the eyes' word | – | no | no |
| `signals.now.room` | Which part of the room it looked at last, and when | `look/at` | – | no | no |
| `signals.now.head` | Whether the camera's aim turns, and since when | `body/joint_states` | – | no | no |
| `signals.now.arm` | Whether the arm moves so that somebody sees it, and since when | `body/joint_states` | – | no | no |
| `signals.listening` | Whether it can make out sounds in the room now | `gate/senses` | 9 | no | no |
| `signals.faces` | The eyes' newest look, one with nobody in it too | `humans/faces/tracked` | 8,664 | no | no |
| `signals.body` | The surest body in view | `humans/bodies/tracked` | 6,670 | no | no |
| `signals.turn` | The line being said, and the newest one once it ended | `hearing/turn` | 4,019 | no | no |
| `signals.line` | The line being said, with its words so far, so that the mind can begin on it | `hearing/line` | 3,378 | no | no |
| `signals.steps` | Each step of what the hearing and the voice said, for whoever has to miss none | `hearing/line` `hearing/turn` `hearing/heard` `voice/state` | – | no | no |
| `signals.name` | The newest time it heard its name, and how sure | `name/heard` | 143 | no | no |
| `signals.verdict` | `pai-mind`'s newest word on a line, an early one too | `call/verdict` | 1,178 | no | no |
| `signals.open` | A line begun now is for the lamp without its name | `call/open` | – | no | no |
| `signals.stop` | Somebody asked it to stop | `act/request` | – | no | no |
| `signals.told_to_wait` | The lamp was told to wait, and nobody has spoken to it or touched it since | `gate/hold` | – | no | no |
| `signals.stop_heard` | `pai-stop`'s newest hearing | `stop/heard` | 4 | no | no |
| `signals.slide` | Absent while the controls say nothing of a slide | `controls/state` | 1 | no | no |
| `signals.touch` | The newest touch, whole | `controls/touch` | – | no | no |
| `signals.press` | The newest press of a button | `controls/gesture` | – | no | no |
| `signals.held` | Where a hand is on the lamp now | `controls/touch_state` | – | no | no |
| `signals.head` | Whether a hand is on its head, also when none is | `controls/touch_state` | 1 | no | no |
| `signals.sudden` | The newest bang | `ears/sudden` | 7 | no | no |
| `signals.due` | The reminder that is due | `schedule/due` | – | no | no |
| `signals.told` | Spoken deliveries from schedule/due, oldest first | `schedule/due` | – | no | no |
| `signals.mute` | Who muted it, and until when | `gate/muted` | 1 | no | no |
| `signals.camera` | The camera may be open now | `gate/senses` | 1 | no | no |
| `signals.eyes_shut` | The reason for no view, when known | `gate/senses` | – | no | no |
| `signals.own_light` | The light a person set (`light/command`), also while a feeling or a skill has the ring | `light/command` | 1 | no | no |
| `signals.sits_since_us` | Since when the body sits at rest the way it sits now | `body/now` | 203 | no | no |
| `signals.arm_seat` | Why the arm was laid down, and how it can rise again | `body/now` | – | no | no |
| `signals.desk` | What the face of whoever is at the lamp shows | `room/activity` | 73 | no | no |
| `signals.stood_up` | Somebody stood up and left just now, and by which side of the picture (`room/stood_up`) | `room/stood_up` | 6 | no | no |
| `signals.pat` | A hand is patting the head now (`controls/pet`) | `controls/pet` | – | no | no |
| `signals.mind` | What the mind last said of itself, whole | `mind/state` | 3,860 | no | no |
| `signals.talk` | The line of a person's the lamp answers now | `talk/state` | 23 | no | no |
| `signals.looking` | What the talk looks up on the web for somebody | `talk/state` | – | no | no |
| `signals.in_need_us` | Somebody here is in need, since when | `talk/state` | – | no | no |
| `signals.rang` | The last complete scheduled call, on this boot's clock | `schedule/due` | – | no | no |
| `signals.stirred_us` | When the eyes or a hand last showed somebody stir | `humans/posture` `controls/touch_state` | 92 | no | no |
| `signals.gone` | Whose face has gone out of view, the newest first, four at most | `humans/faces/tracked` | 626 | no | no |
| `signals.waits_for` | What the talk waits for from somebody | `talk/state` | 8 | no | no |
| `signals.keeps` | The answers of which the talk keeps the rest | `talk/state` | – | no | no |
| `signals.voice` | The answer it is at: whether it is still owed, stands still, and how much of it was heard | `voice/now` | – | no | no |
| `signals.schedule` | Whether the schedule runs, how many wait in it, and which skill is due | `schedule/due` | – | no | no |
| `parts.run_us` | When this pai-world began: begun anew it counts from 1 again | pai-world | – | no | no |
| `parts.forgot_us` | The newest forget it knows of | pai-world | – | no | no |
| `parts.n` | The number of each part as it is now. Whoever holds another one asks for it | pai-world | – | no | no |
