# The bus's list: every topic and every ask

Made from the code by `os/tools/program-pages/pages.py`, not by hand: 190 topics, 83 asks. How the bus works is in
[bus.md](bus.md), and what one program reads and writes is on [its own page](programs/README.md).

- **What it is** is the first sentence of the type's own words in `os/crates/msgs`; the whole of them is there, and each
  type's fields are in [msgs.md](msgs.md).
- **Kind:** `latest` is kept, so a reader that comes later gets the newest value; `event` is not.
- **Said every** is the longest its writer goes without saying it. A dash: on a change alone, or its type doesn't say.
- **Good for** is how long a value holds. A dash: until the next, or its type doesn't say.
- A dash under a program means that the scan finds none in the product, not that there can be none: an end for programs of other people, for a
  mode that is off, or one that is left over ([no-orphans](../tools/no-orphans/README.md) keeps the reasons).
- A topic whose name is put together as the program runs, such as `world/part/<name>`, may be missing here, and so may one
  end of a topic that a program reaches through a name it is given.

## Topics

| Topic | What it is | Kind | Said every | Good for | Written by | Read by |
|---|---|---|---|---|---|---|
| `account/state` | What `pai-cloud` knows of the lamp's login | latest | 5 s | 15 s | `pai-cloud` | `pai-world` |
| `act/holds/act` | The asks `pai-act` itself has and hasn't told the end of (`act/holds/<part>`), kept while the part is gone | – | – | – | `pai-act` | `pai-act` |
| `act/holds/body` | The same of `pai-body` | – | – | – | `pai-body` | `pai-act` |
| `act/holds/light` | The same of `pai-light` | – | – | – | `pai-light` | `pai-act` |
| `act/holds/mind` | The same of `pai-mind` | – | – | – | `pai-mind` | `pai-act` |
| `act/holds/schedule` | The same of `pai-schedule` | – | – | – | `pai-schedule` | `pai-act` |
| `act/holds/skills` | The same of `pai-skills` | – | – | – | `pai-skills` | `pai-act` |
| `act/holds/sound` | The same of `pai-sound` | – | – | – | `pai-sound` | `pai-act` |
| `act/holds/speak` | The same of `pai-speak` | – | – | – | `pai-speak` | `pai-act` |
| `act/holds/tasks` | The same of `pai-tasks` | – | – | – | `pai-tasks` | `pai-act`, `pai-mind`, `pai-world` |
| `act/library` | Every act the lamp can do (`act/library`, contract 0.197), as the files of its library say | latest | – | – | `pai-act` | `pai-control`, `pai-expression`, `pai-mind`, `pai-thought` |
| `act/now` | What holds each device now and what waits for it (`act/now`; stage 1, seam 1), from `pai-act` alone: on a change, and once a second | latest | 1 s | 3 s | `pai-act` | `pai-act`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-stop`, `pai-world` |
| `act/progress` | How one act goes: that it waits, its start, or its end | event | – | – | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `act/request` | One act the lamp's mind wants done (`act/request`): the shared action layer's one way in | event | – | – | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` | `pai-act`, `pai-body`, `pai-controls`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world` |
| `act/turns` | What became of one asked act (`act/turns`), for the Stream screen and the live watch: ids and codes, never words | event | – | – | `pai-act` | `pai-world` |
| `agent/step` | One step of an agent's job (`agent/step`) | event | – | – | `pai-cloud`, `pai-skills`, `pai-tasks` | `pai-bridge`, `pai-control` |
| `air/state` | What the air sensor read last (`air/state`) | latest | 5 s | – | `pai-air` | `pai-air`, `pai-cloud`, `pai-world` |
| `apps/call` | A call the model made, as checked by the voice (`apps/call`): `call` is the voice's own id for it, unique and never reused (the app's idempotency key), `name` the tool's own name and `args` its checked arguments | event | – | – | `pai-mind` | `pai-control` |
| `apps/called` | An app's answer to a call, or the lamp's word for why there is none (`apps/called`, from pai-control, once a call): exactly one of `result`, a JSON object, and `error`, one plain line | event | – | – | `pai-control` | `pai-mind` |
| `apps/context` | An installed app's live context line, checked and tidied at the door, for the voice to tell during the app's session (`apps/context`, pai-control to the voice; `apps.context`, #7415) | event | – | – | `pai-control` | – |
| `apps/help` | The help of the apps installed now, the newest kept (`apps/help`) | latest | 10 s | 30 s | `pai-control` | `pai-mind` |
| `apps/installed` | Every installed app, started or not, the newest kept (`apps/installed`) | latest | 10 s | 30 s | `pai-control` | – |
| `apps/took` | The app took the line (`apps/took`, from pai-control; `turn` as `apps/trigger` had it): it speaks for itself, so `pai-mind` says nothing more to that line | event | – | – | `pai-control` | `pai-mind` |
| `apps/tools` | The tools of the apps running now, each with a session open, the newest kept (`apps/tools`, from pai-control) | latest | 5 s | 30 s | `pai-control` | `pai-control`, `pai-mind` |
| `apps/trigger` | A person's line handed to a running app (`apps/trigger`, from `pai-mind`): `turn` is the start's own number, always higher than the one before, `trigger` the manifest's phrase it is started by, and `phrase` the same words | event | – | – | `pai-mind` | `pai-control` |
| `apps/triggers` | The triggers of the apps running now, the newest kept (`apps/triggers`) | latest | 10 s | 30 s | `pai-control` | `pai-mind` |
| `attachments/arrived` | Where an attachment from the app is and what it is | event | – | 120 s | `pai-cloud` | – |
| `attention/focus` | Whom the lamp attends to, and why | – | – | – | `pai-attention` | `pai-world` |
| `board/heat` | The board's heat now | latest | 5 s | 15 s | `pai-health` | `lamp-update`, `pai-npu`, `pai-seen` |
| `board/state` | The computer the lamp runs on (`board/state`): the numbers, for programs and plots | latest | 5 s | 15 s | `pai-health` | `pai-cloud`, `pai-control`, `pai-health`, `pai-name` |
| `body/gaze_command` | Where the head is to aim | – | – | – | `pai-attention` | `pai-body`, `pai-thought`, `pai-world` |
| `body/gesture` | A gesture of the body's began, ended or was dropped (`body/gesture`), said where pai-body's journal says `gesture NAME`, `gesture over` and `gesture NAME dropped: ...` | event | – | – | `pai-body` | `pai-world` |
| `body/hand` | Whether a hand is pushing the lamp now (`body/hand`), as the body feels it: a head or base joint that met resistance and is held where it gave way, for as long as it is held | latest | – | – | `pai-body` | `pai-control`, `pai-controls`, `pai-posture`, `pai-selftest`, `pai-skills`, `pai-world` |
| `body/joint_states` | The measured state of every joint (`body/joint_states`) alongside the most recent position requested for each joint | latest | 0.1 s | – | `pai-body` | `pai-control`, `pai-expression`, `pai-eyes`, `pai-posture`, `pai-selftest`, `pai-setup`, `pai-world` |
| `body/lease` | Whether a paired computer holds the body (`body/lease`, contract 0.59), written by `pai-body` alone from the lease `pai-control` takes by its socket (`docs/body.md`, the lease): on change, and once a second | latest | 1 s | 3 s | `pai-body` | `pai-act`, `pai-mind`, `pai-stop`, `pai-world` |
| `body/limits` | What the body may do, joint by joint (`body/limits`): its bounds, the poses it keeps, and the caps on how it moves | latest | 10 s | – | `pai-body` | `pai-control`, `pai-posture`, `pai-skills` |
| `body/mood_command` | A mood for the body's resting pose, from a few named senders; no program of the product sends one | – | – | – | – | `pai-body` |
| `body/motors` | How the body's motors are (`body/motors`, contract 0.144), written by `pai-body` alone, once a second: readings, and no word for them | latest | 1 s | 3 s | `pai-body` | `pai-world` |
| `body/now` | What the body's head and arm really play now (`body/now`; stage 1, seam 1), written by `pai-body` alone: on change, and once a second | latest | 1 s | 3 s | `pai-body` | `pai-act`, `pai-mind`, `pai-name`, `pai-posture`, `pai-skills`, `pai-stop`, `pai-world` |
| `body/posture` | Where the lamp's own body is (`body/posture`), from the joints' raw angles and the body's folded and standing poses | latest | 1 s | 3 s | `pai-posture` | `pai-mind`, `pai-name`, `pai-stop`, `pai-world` |
| `body/request` | The pose the body is asked to hold | – | – | – | `pai-act` | `pai-body` |
| `body/stand_asked` | The stand last asked for (`body/stand_asked`, #4135), by voice or an app: a share of the lamp's own factory stand in percent, 1 to 100 (the stand as made), as pai-body's `--stand-share` | latest | – | – | `pai-act` | `pai-act`, `pai-body`, `pai-posture` |
| `body/unplug_cancel` | Getting ready to be unplugged is called off | – | – | – | `pai-skills` | `pai-body`, `pai-expression`, `pai-skills` |
| `body/unplug_request` | The body is asked to get ready to be unplugged | – | – | – | `pai-skills` | `pai-body`, `pai-expression`, `pai-light`, `pai-skills` |
| `body/unplug_state` | How far the body has come in getting ready to be unplugged | – | – | – | `pai-body` | `pai-body`, `pai-expression`, `pai-light`, `pai-skills` |
| `call/open` | That a line begun now is for the lamp without its name, as somebody has just touched it (`call/open`, contract 0.435) | latest | 1 s | 3 s | `pai-mind` | `pai-gate`, `pai-world` |
| `call/pause` | Whether somebody who paused in a line still open has finished (`call/pause`), by their words so far: the answer to `hearing/line`'s `until_us` | event | – | – | `pai-mind` | `pai-hear`, `pai-speak` |
| `call/verdict` | Whether a line was meant for the lamp (`call/verdict`), decided before its words are known: by the lamp's name heard in its sound, a tap on the head, or the conversation's window; or, with none of these, by the stream, which has read the words: that waits for its step | latest | – | – | `pai-mind` | `pai-act`, `pai-body`, `pai-cloud`, `pai-control`, `pai-gate`, `pai-hear`, `pai-name`, `pai-speak`, `pai-tasks`, `pai-thought`, `pai-world` |
| `camera/image` | Where the camera's newest picture is (`camera/image`) | latest | 0.5 s | – | `pai-eyes` | `pai-bridge`, `pai-control`, `pai-npu`, `pai-seen` |
| `character/energy` | The level kept now | latest | 5 s | – | `pai-cloud` | `pai-world` |
| `chat/in` | A text the person sent (`chat/in`) | event | – | – | `pai-cloud` | – |
| `chat/out` | A piece of what the lamp sends back (`chat/out`) | event | – | – | – | `pai-cloud` |
| `clock/local` | The lamp's own time of day, for a skill's trigger | – | – | – | – | `pai-skills` |
| `consent/state` | Every consent the lamp keeps, as its one writer reads the consent folder now (`consent/state`) | latest | 1 s | 3 s | `pai-setup` | `pai-control`, `pai-ears`, `pai-eyes`, `pai-mind`, `pai-seen`, `pai-skills`, `pai-world` |
| `control/skills_waiting` | The skills that wanted to start by themselves, wait for their owner's yes, and whose owner hasn't been asked (`control/skills_waiting`): names alone | latest | – | – | `pai-control` | `pai-control`, `pai-mind` |
| `controls/gesture` | Source edge duration is separate from publication time | event | – | – | `pai-controls` | `pai-control`, `pai-world` |
| `controls/pet` | A hand stroking the head, once over it or to and fro (#3997, Part of #4133): its own type on its own topic, `controls/pet`, so no reader of `controls/touch` or `controls/touch_state` sees a new meaning | event | – | – | `pai-controls` | `pai-control`, `pai-light`, `pai-world` |
| `controls/state` | The button, the slide and whether the touch pads answer, now | latest | 0.1 s | 0.3 s | `pai-controls` | `pai-gate`, `pai-selftest`, `pai-world` |
| `controls/touch` | A touch on the head or the strip, and which gesture it was | event | – | – | `pai-controls` | `pai-control`, `pai-gate`, `pai-mind`, `pai-setup`, `pai-world` |
| `controls/touch_ended` | A contact told on `controls/touch` is over (contract 0.572): when, and what it was | event | – | – | `pai-controls` | `pai-world` |
| `controls/touch_state` | Where a hand is on the lamp now | latest | 0.1 s | – | `pai-controls` | `pai-body`, `pai-light`, `pai-selftest`, `pai-world` |
| `devices/answer` | The cloud's answer about one of the owner's devices | event | – | 30 s | `pai-cloud` | – |
| `devices/ask` | One question or command, by the id its answer comes back under | event | – | 10 s | – | `pai-cloud` |
| `diagnostics` | One part's health (`diagnostics`): ROS's `diagnostic_msgs/DiagnosticStatus` without `hardware_id`, of which one lamp has one | event | 1 s | – | `pai-air`, `pai-attention`, `pai-body`, `pai-controls`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-health`, `pai-hear`, `pai-keeper`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-name`, `pai-posture`, `pai-same-voice`, `pai-schedule`, `pai-seen`, `pai-settings`, `pai-sound`, `pai-speak`, `pai-stop`, `pai-surround`, `pai-tasks`, `pai-thought`, `pai-world` | `pai-health`, `pai-selftest` |
| `ears/classes` | How much the room's sound is like speech, music or laughter, and whether it is the lamp's own | latest | 0.5 s | 1.5 s | `pai-ears` | `pai-control`, `pai-world` |
| `ears/level` | How loud the room is at the lamp now (`ears/level`): the last 100 ms of the room microphone against the room's own quiet, in dBFS | latest | 0.1 s | – | `pai-ears` | `pai-hear` |
| `ears/sudden` | A sound that rose suddenly out of the room's quiet (`ears/sudden`): a knock, a clap, something dropped, a door, or a voice beginning close by | event | – | – | `pai-ears` | `pai-world` |
| `expression/body` | Small offsets to the body's pose, or a look, asked by what the lamp feels | – | – | – | `pai-expression`, `pai-selftest` | `pai-body`, `pai-selftest` |
| `expression/rest_request` | A skill's bounded intent, never an actuator command or microphone permit | event | 1 s | – | `pai-skills` | `pai-expression` |
| `expression/rest_state` | Current planning receipt | latest | 0.2 s | 0.5 s | `pai-expression` | `pai-skills` |
| `expression/state` | What the lamp feels, and the small behaviours planned for it | – | – | – | `pai-expression` | `pai-light`, `pai-seen`, `pai-skills`, `pai-world` |
| `expression/unplug_state` | `pai-expression`'s word that it is still, before the lamp is unplugged | – | – | – | `pai-expression` | `pai-light`, `pai-skills` |
| `eyes/light` | The mean luma of the eyes' picture (BT.601, 0 black to 255 white) | latest | 1 s | 3 s | `pai-eyes` | `pai-world` |
| `eyes/near` | The near face's height as a share of the picture's, 0 to 1 | latest | 0.6 s | 1.5 s | `pai-eyes` | – |
| `gate/hold` | What every actor and the choice must hold (`gate/hold`), written by `pai-gate` | latest | 1 s | 3 s | `pai-gate` | `pai-act`, `pai-body`, `pai-bridge`, `pai-gate`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-world` |
| `gate/may_say` | What the lamp may say now (`gate/may_say`, contract 0.367), written by `pai-gate` | latest | – | – | `pai-gate` | `pai-act`, `pai-gate`, `pai-mind`, `pai-speak`, `pai-world` |
| `gate/muted` | Whether the lamp is muted or asleep, by whom and why | – | – | – | `pai-gate` | `lamp-update`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-controls`, `pai-gate`, `pai-selftest`, `pai-skills`, `pai-world` |
| `gate/senses` | Whether the senses may take anything in (`gate/senses`) | latest | 0.5 s | 1.5 s | `pai-gate` | `lamp-update`, `pai-cloud`, `pai-control`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-hear`, `pai-learn`, `pai-light`, `pai-mind`, `pai-npu`, `pai-same-voice`, `pai-seen`, `pai-skills`, `pai-sound`, `pai-thought`, `pai-world` |
| `hearing/heard` | Up to which moment `pai-hear` has decided about what it hears (`hearing/heard`, contract 0.338): what sounded before then belongs to a line that has begun, or to none | latest | 0.1 s | 1 s | `pai-hear` | `pai-gate`, `pai-mind`, `pai-world` |
| `hearing/line` | A heard line (`hearing/line`): every one heard while the lamp is awake, said to it or not | event | – | – | `pai-hear`, `pai-mind` | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-name`, `pai-skills`, `pai-thought`, `pai-world` |
| `hearing/turn` | The turn (`hearing/turn`): where the line a person is saying is, so the body can nod at a pause and stop at a cut-in | latest | – | 0.5 s | `pai-hear` | `pai-bridge`, `pai-eyes`, `pai-gate`, `pai-light`, `pai-mind`, `pai-speak`, `pai-world` |
| `hearing/word` | What stands in the sound a stop word was heard in (`hearing/word`, contract 0.356) | event | – | – | `pai-hear` | `pai-mind`, `pai-world` |
| `humans/bodies/tracked` | One run's bodies: at most one with MoveNet SinglePose, none when the run found no person | latest | – | 1 s | `pai-eyes` | `pai-eyes`, `pai-world` |
| `humans/doing` | The sitting's timers: how long the person has not been seen drinking, eating or taking a break, and the last thing seen | latest | 30 s | 90 s | `pai-seen` | `pai-world` |
| `humans/doing_more` | The sitting's other timers (#6543): how long the person has not been seen tired or at desk work, the desk work last seen, and how often tiredness, a drink, eating and celebrating were newly seen | latest | 30 s | 90 s | `pai-seen` | `pai-world` |
| `humans/doing_now` | One read of what the person at the desk is doing | latest | 5 s | 15 s | `pai-eyes` | `pai-world` |
| `humans/doing_seen` | One activity newly seen: an event, once each time, for Policy and logs | event | – | 5 s | `pai-seen` | – |
| `humans/faces/tracked` | The faces in view now (`humans/faces/tracked`) | latest | – | – | `pai-eyes` | `pai-control`, `pai-light`, `pai-seen`, `pai-selftest`, `pai-skills`, `pai-world` |
| `humans/familiar` | The remembered person the eyes recognise at the lamp now, as a level, or `None`: nobody near, someone not remembered, or not recognised | latest | 2 s | 5 s | `pai-eyes` | `pai-world` |
| `humans/gestures` | A gesture seen (`humans/gestures`): a person near the lamp raised a hand | event | – | – | `pai-eyes` | `pai-world` |
| `humans/hands/tracked` | A hand in view (`humans/hands/tracked`, #4375's follow a hand): the palm's centre from the picture's left and top and its width, each a share of the picture's width or height, whether the hand is open, and how sure the tracker is | event | – | – | `pai-eyes` | `pai-control` |
| `humans/hands/wanted` | Whether anyone wants a hand looked for (`humans/hands/wanted`): pai-control says `true` while a computer's `look` at `hand` stands, `false` when it ends | latest | – | – | `pai-control` | `pai-eyes` |
| `humans/posture` | How the person has sat over the current window: the time it stands for, the share of its samples read as bad, and the region that was most often bad | latest | 30 s | 90 s | `pai-seen` | `pai-world` |
| `light/command` | The light a person set | – | – | – | `pai-bridge`, `pai-light` | `pai-light`, `pai-selftest`, `pai-world` |
| `light/drawn` | The light the ring really drew | – | – | – | `pai-light` | `pai-light`, `pai-selftest`, `pai-world` |
| `light/outranked` | A light asked for on `light/request` that the ring holds but does not show, because another request or the person's own light is over it (`light/outranked`): said when the ring takes it so, when a request shown loses its place, when what is over it changes, and again after each renewal while it stays hidden, so its asker is told it lost (#940) | event | – | – | `pai-light` | `pai-skills` |
| `light/reached` | A light asked for on `light/request` that the ring has shown at rest long enough to have eased in (`light/reached`): said then, and again after each renewal while it is shown, so its asker can wait for it (a skill's look over a page it lit, #1146) | event | – | – | `pai-light` | `pai-light`, `pai-skills` |
| `light/request` | A light asked for that lapses (`light/request`): a skill's glow, or anything else that must not leave the person's own light changed | event | – | – | `pai-act` | `pai-light` |
| `light/show` | What the ring of light shows at rest (`light/show`), as `pai-light` settled it from `light/command` and every `light/request`: the person's own light, and the one light asked for that is shown over it, while its claim holds | latest | – | – | `pai-light` | `pai-act`, `pai-light`, `pai-skills`, `pai-world` |
| `light/sign` | What the ring shows over the light, why and since when (`light/sign`): said by the program that draws, after the ring took the frame, as it changes and once a second | latest | – | – | `pai-light` | `pai-world` |
| `light/state` | The person's own light as the ring has taken it, whatever is shown over it | – | – | – | `pai-light` | `lamp-update`, `pai-act`, `pai-bridge`, `pai-cloud`, `pai-light`, `pai-selftest`, `pai-skills`, `pai-world` |
| `light/test` | A self-test's colour, 2 s at most | – | – | – | `pai-selftest` | `pai-light` |
| `logs` | The programs' own log lines, for `pai-bus logs` | – | – | – | – | `pai-bus` |
| `look/at` | One look of the lamp's own that has its answer (`look/at`): where it looked, and the look's own line on a thing | event | – | – | `pai-thought` | `pai-world` |
| `look/found` | One find of a look, once, as it is made (`look/found`, contract 0.584) | event | – | – | `pai-thought` | `pai-world` |
| `memory/ahead` | Whether memory holds a recall for the line now open (`memory/ahead`, contract 0.5): kept, from `pai-memory`, for `pai-mind` | latest | 1 s | – | `pai-memory` | `pai-mind`, `pai-thought` |
| `memory/forgot` | Memory has forgotten everything it kept under a person, asked by the app or by voice (`memory/forgot`), so every other part lets its own go too | event | – | – | `pai-memory` | `pai-mind`, `pai-seen`, `pai-tasks`, `pai-thought`, `pai-world` |
| `memory/forgot_one` | Memory was asked to forget one thing (`forget_about`, contract 0.105) and is done (`memory/forgot_one`, contract 0.108), whether or not it held any of it, so a part that keeps what it saw checks it too | event | – | – | `pai-memory` | `pai-mind`, `pai-tasks`, `pai-thought`, `pai-world` |
| `memory/pages` | Which of memory's pages changed (`memory/pages`) | latest | – | – | `pai-memory` | `pai-mind`, `pai-thought`, `pai-world` |
| `memory/people/<person>` | What is known of one person, on a topic of their own | – | – | – | `pai-memory` | `pai-thought`, `pai-world` |
| `memory/rules` | What the people at the lamp asked of it from then on, as facts for its skills, which read no words (`memory/rules`, contract 0.263) | latest | – | – | `pai-memory` | `pai-expression`, `pai-memory`, `pai-thought` |
| `memory/today` | Today's page, and what the room asked of the lamp | latest | – | – | `pai-memory` | `pai-world` |
| `memory/week` | The lamp's own pages of the `WEEK_DAYS` before today that have one, oldest first | latest | – | – | `pai-memory` | `pai-world` |
| `messages/out` | A short text the lamp sends unasked, for the person's phone (`messages/out`): a skill's news while they are away, as guard mode's "Someone was at your desk at 14:31, for about 2 minutes." (`docs/guard-mode.md`) | event | – | 600 s | `pai-skills` | `pai-cloud` |
| `mic1/audio` | The sound of the plain microphone in the base, 20 ms at a time; off in the product | – | – | – | `pai-ears` | `pai-control`, `pai-ears`, `pai-sound` |
| `mic2/audio` | The sound of microphone 2 with the lamp's own voice taken out, 20 ms at a time | – | – | – | `pai-sound` | `pai-eyes`, `pai-hear`, `pai-name`, `pai-selftest` |
| `mic2/over_voice` | The same 20 ms, with a person over the lamp's voice kept, and more of that voice | – | – | – | `pai-sound` | `pai-hear`, `pai-name`, `pai-stop` |
| `mic2/sleep_audio` | Microphone 2 of a sleeping lamp, for its name alone | – | – | – | `pai-sound` | `pai-name` |
| `mind/decision` | What the mind decided (`mind/decision`): names and closed settings, no words | event | – | – | `pai-mind` | `pai-act`, `pai-cloud`, `pai-control`, `pai-speak`, `pai-thought`, `pai-world` |
| `mind/state` | What the mind says back to the world (`mind/state`, contract 0.152): whether it can think, what it attends to when nothing asks for its head, and what it noticed (0.162) | latest | – | – | `pai-thought` | `pai-thought`, `pai-world` |
| `name/heard` | Something like the lamp's name was heard in what its microphone hears (`name/heard`): "Hey Lamp" or "Lamp ơi", as a sound, by a part that listens for nothing else, and how sure that part is | event | – | – | `pai-name` | `pai-act`, `pai-control`, `pai-gate`, `pai-hear`, `pai-mind`, `pai-world` |
| `output/caps` | The one complete Actions snapshot, including an empty list after release | latest | 1 s | 3 s | `pai-sound` | `pai-light`, `pai-mind`, `pai-sound` |
| `policy/decisions` | One thing the policy decided (`policy/decisions`): what the question was about, what was chosen, how likely the policy held it to be right, and what each judgement behind it was | event | – | – | `pai-act` | – |
| `relay/near` | The near addresses: none is the relay's own | latest | 10 s | 30 s | `pai-cloud` | `pai-hear`, `pai-mind`, `pai-speak` |
| `reports/request` | A part on the lamp asks for reports to stop (`reports/request`): the voice, when the person says "stop sending reports" | event | – | – | `pai-act` | `pai-cloud` |
| `reports/state` | Whether reports are being sent now (`reports/state`), as `pai-cloud` holds it: the switch on, the person's yes, and how many wait to go; and how and when the newest choice was made, so a stop from a held line is never one nobody can find (#1880, the first builder on #1722, 18:44) | latest | 5 s | 15 s | `pai-cloud` | `pai-act`, `pai-control`, `pai-mind` |
| `ring/unplug_state` | The ring's word that it is ready, before the lamp is unplugged | – | – | – | `pai-light` | `pai-skills` |
| `robot/health` | How the whole lamp is (`robot/health`): every part's newest report put together in one snapshot | latest | 5 s | 15 s | `pai-health` | `lamp-update`, `pai-cloud`, `pai-health`, `pai-keeper`, `pai-selftest`, `pai-skills`, `pai-world` |
| `robot/online` | Whether the lamp reaches the internet | latest | 1 s | – | `pai-health` | `pai-act`, `pai-cloud`, `pai-light`, `pai-mind`, `pai-world` |
| `robot/pause` | Whether the lamp is paused (`robot/pause`), as the keeper was last told (`docs/keeper.md`, "Named states and the pause") | latest | – | – | `pai-keeper` | `pai-body`, `pai-control`, `pai-expression`, `pai-mind`, `pai-skills`, `pai-world` |
| `robot/selftest` | One whole run (`robot/selftest`) | latest | – | – | `pai-selftest` | `pai-body`, `pai-cloud`, `pai-health` |
| `robot/shutdown_request` | "Turn the lamp off", on `ShutdownRequest::TOPIC` | event | – | – | `pai-controls` | `pai-setup` |
| `room/activity` | What the person at the lamp is doing, said by the eyes | latest | 1 s | 3 s | `pai-eyes` | `pai-seen`, `pai-skills`, `pai-world` |
| `room/presence` | Someone at the lamp, or nobody for how long, as the eyes judge it | latest | 1 s | 3 s | `pai-eyes` | `pai-seen`, `pai-skills`, `pai-world` |
| `room/state` | What the room is like now (`room/state`) | latest | – | – | – | `pai-bridge` |
| `room/stood_up` | The person at the desk stood up and left: the face rose and grew smaller, then was lost | event | – | 5 s | `pai-eyes` | `pai-control`, `pai-seen`, `pai-skills`, `pai-world` |
| `schedule/due` | The oldest actionable notice from the Schedule owner's persistent queue | latest | 1 s | 3 s | `pai-schedule` | `pai-act`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-world` |
| `schedule/next` | Timers, reminders and skills still to come, the soonest first | latest | 1 s | 3 s | `pai-schedule` | `pai-world` |
| `seen/opt_in` | Whether the owner's opt-in to seen activity stands, as `pai-seen` holds it: the kept yes (or, with `PAI_NOTICING_BY_DEFAULT`, no answer yet), not taken back, and not undone by a forget since | latest | 1 s | 3 s | `pai-seen` | `pai-eyes` |
| `selftest/speaker` | What the voice made of one request | latest | – | – | `pai-sound` | `pai-selftest` |
| `selftest/speaker/request` | A request for the speaker check | event | – | 10 s | `pai-selftest` | `pai-sound` |
| `setup/character` | The character a person wished for | latest | – | – | `pai-setup` | `pai-mind`, `pai-world` |
| `setup/language` | The owner's language as setup keeps it | latest | – | – | `pai-setup` | `pai-act`, `pai-cloud`, `pai-control`, `pai-hear`, `pai-mind`, `pai-skills`, `pai-world` |
| `setup/meeting` | What the lamp has met since it was set up | latest | – | – | `pai-setup` | `pai-cloud`, `pai-world` |
| `setup/place` | The area the lamp stands in, by a person's word | latest | – | – | `pai-setup` | `pai-mind`, `pai-world` |
| `setup/voice` | The voice the lamp speaks in | latest | – | – | `pai-setup` | `pai-act`, `pai-control`, `pai-mind`, `pai-world` |
| `setup/zone` | The time zone a person gave the lamp | latest | – | – | `pai-setup` | `pai-world` |
| `skills/changed` | Whether the skills on the lamp changed (`skills/changed`): one was added, changed, removed, or turned on or off, so what `skills/brief` answers did | latest | – | – | `pai-skills` | `pai-schedule`, `pai-thought`, `pai-world` |
| `skills/events` | One stage of a skill's run | event | – | – | `pai-skills` | `pai-mind`, `pai-stop` |
| `skills/folder` | The skills folder and what it holds (`skills/folder`, #10709): said by its writers, the manage helper after each install or remove and lamp-update after a round, so `pai-skills` and the voice learn the folder, and that it changed, from the bus | latest | – | – | `lamp-update` | `lamp-update`, `pai-skills` |
| `skills/holds` | `pai-skills`' long held triggers and the nudges' limits kept across a short restart of it (`skills/holds`, #10709; before, `holds.json` in its runtime folder): the kept value is `pai_skills::holds`' own record, `{"version", "boot", "written_us", "holds", "limits"}`, read back by `pai-skills` at its start on the same boot and by the voice for a skill's snooze, rest and last run | latest | – | – | `pai-skills` | `pai-skills` |
| `skills/push_kept` | The skill push `pai-control` keeps for the manage helper (`skills/push_kept`, #10709): the folder its `push.json` and `package.tar` are in, and the package's SHA-256, said once both are written, before the helper is asked to install it | latest | – | – | `pai-control` | `pai-cloud`, `pai-skills` |
| `skills/tasks` | What became of a skill's `do.task` run and of its answer (#7873): pai-tasks says when it began a run, on which engine, and how it ended; pai-skills says when a skill's answer (its agent's, or a read's) waits for its gate and why, then whether it was told or dropped | event | – | – | `pai-skills`, `pai-tasks` | – |
| `skills/tools` | Where `pai-skills` keeps its tool catalog for the voice (`skills/tools`, #10709): the path of its `tools.json`, never the file, which may be larger than the bus's 60,000-byte cap (the voice reads up to 65,536 bytes of it) | latest | – | – | `pai-skills` | – |
| `speaker/audio` | A computer's sound for the lamp's speaker | – | – | – | `pai-control` | – |
| `speaker/play` | The header of a block of the lamp's sound to play (`speaker/play`): `Audio::SPEAKER_SAMPLE_RATE` (24 kHz), one channel, signed 16 bits, low byte first | – | – | – | `pai-speak` | `pai-sound` |
| `speaker/played` | What of an ask was heard, and when (`speaker/played`): about every 20 ms while it sounds, and as it ends | – | – | – | `pai-sound` | `pai-cloud`, `pai-ears`, `pai-expression`, `pai-hear`, `pai-light`, `pai-mind`, `pai-name`, `pai-speak`, `pai-stop`, `pai-world` |
| `speaker/state` | A passive observation, never a request to change the mixer | latest | 1 s | 3 s | `pai-sound` | `pai-sound` |
| `speaker/volume` | The speaker's volume as the person and every caller see it (`speaker/volume`): `volume` is 0 to 100 of what the lamp allows (its ceiling), as the app's slider and pai-control's `volume` op set it, and `muted` is a volume of nothing | latest | – | – | `pai-sound` | `pai-control`, `pai-mind`, `pai-world` |
| `speaker1/play` | The voice's sound, for a simulator to play | – | – | – | `pai-sound` | – |
| `stop/heard` | "Stop", "wait" or "hold on" was heard in what the microphone hears (`stop/heard`, #828): by `pai-stop`, the stop model (`stop.onnx`) as its own sense (contract 0.50) | event | – | – | `pai-stop` | `pai-gate`, `pai-hear`, `pai-mind`, `pai-world` |
| `stop/looked` | What `pai-stop`'s model makes of a hint of a stop word over the lamp's own voice, a part of a second later | event | – | – | `pai-stop` | – |
| `stop/settled` | Up to where `pai-mind` knows what every stop word heard was (`stop/settled`, contract 0.338): a stop, a "wait", or neither | latest | – | – | `pai-mind` | `pai-gate` |
| `talk/state` | What the talk says back to the world (`talk/state`, contract 0.162): the last line it answered, and its answer as far as it is written | latest | – | – | `pai-mind` | `pai-mind`, `pai-world` |
| `tasks/engines` | The lamp's own engines' health and readiness and the engine choice (`tasks/engines`, #10724 step 1): the lamp's default agent now and, for each engine with a session in pai-tasks, whether it is ready, why not and since when | latest | – | – | `pai-tasks` | `pai-mind` |
| `tasks/progress` | The work started since the lamp's start, open or ended, as far as the tasks part keeps it (contract 0.184), and work from before it that whoever asked aloud is still owed (contract 0.261) | latest | – | – | `pai-tasks` | `pai-act`, `pai-control`, `pai-mind`, `pai-thought`, `pai-world` |
| `tasks/request` | A skill on the robot, asked for by either mind (`tasks/request`, contract 0.217): `pai-tasks` starts it at once, with no offer before it | event | – | – | `pai-mind`, `pai-thought` | `pai-tasks` |
| `tasks/sign_in` | Signing a person's computer in, as far as it has come | latest | – | – | `pai-tasks` | `pai-thought`, `pai-world` |
| `tasks/status` | Every task the tasks part is watching, as last read (`pai-tasks serve --progress`) | latest | – | – | `pai-tasks` | `lamp-update`, `pai-control`, `pai-mind`, `pai-world` |
| `thought/step` | One step of the stream (`thought/step`) | event | – | – | `pai-thought` | – |
| `update/check` | The app's Check for update (`update/check`, #4153): pai-cloud asks `lamp-update serve` for its next round now instead of after its wait | event | – | – | `pai-cloud` | `lamp-update` |
| `update/engine_install` | The app's install of a missing agent (`update/engine_install`, #6240): pai-cloud asks `lamp-update serve` to install `engine` at its next round, past the install's own quiet-stretch and clock windows; the round's other rules and the install's own floors, freeze and privacy stop stay | event | – | – | `pai-cloud` | `lamp-update` |
| `update/status` | What lamp-update is doing and last did (`update/status`, #2194), for the app's Lamp 2 page through pai-cloud | latest | 60 s | 180 s | `lamp-update` | `pai-cloud`, `pai-eyes`, `pai-light`, `pai-world` |
| `voice/care` | The line with a place to turn that the voice says to somebody who may mean to harm themselves (#7689), and whether it says it now (contract 0.186) | latest | – | – | – | `pai-body`, `pai-mind`, `pai-world` |
| `voice/heard` | What the lamp heard, as text for apps: `pai-bridge` makes it for them from `hearing/line` | – | – | – | – | `pai-bridge`, `pai-skills` |
| `voice/line` | A line the lamp says (`voice/line`, #4209): once, when it begins to play (a reply: when it has played to its end or been cut) | event | – | – | `pai-speak` | `lamp-update`, `pai-act`, `pai-bridge`, `pai-control`, `pai-name`, `pai-setup`, `pai-stop`, `pai-world` |
| `voice/now` | Which line of a person's the voice is answering now (contract 0.120), kept, so one lost is made good within a second | latest | – | – | `pai-speak` | `pai-act`, `pai-bridge`, `pai-expression`, `pai-hear`, `pai-light`, `pai-mind`, `pai-world` |
| `voice/phrase` | A marked phrase plays at `at_us`, or, with `ended`, no more of `of`'s phrases will | event | – | – | `pai-speak` | `pai-act` |
| `voice/playout` | When a piece of speech sounded and how loud; the old voice said it, and nobody does now | – | – | – | – | `pai-expression` |
| `voice/progress` | How far the old voice was in its speech; nobody says it now | – | – | – | – | `pai-expression` |
| `voice/said` | What the lamp said, as text for apps: `pai-bridge` makes it for them from `voice/line` | – | – | – | – | `pai-bridge` |
| `voice/saying` | A piece of what `pai-speak` says, most often a sentence, with its words and where they lie in the ask's sound (contract 0.292) | event | – | – | `pai-speak` | `pai-mind`, `pai-name`, `pai-stop`, `pai-world` |
| `voice/sentence` | A piece of the lamp's own words, most often a sentence, and where its sound lies in the sound of the answer it is part of (contract 0.236) | event | – | – | – | `pai-name` |
| `voice/sound` | Which sound a piece of speech belonged to; the old voice said it, and nobody does now | – | – | – | – | `pai-expression` |
| `voice/state` | What the voice is doing now (`voice/state`) | latest | 1 s | – | `pai-speak` | `lamp-update`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-keeper`, `pai-light`, `pai-mind`, `pai-name`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-world` |
| `voice/timing` | The old voice's turns and edges; nobody says it now | – | – | – | – | `pai-expression` |
| `world/doing` | What the person at the lamp is doing (`world/doing`, contract 0.5, the vision owner's rule on #10529): the kind the eyes read on `humans/doing_now`, passed on by `pai-world` for `pai-mind` and `pai-thought` alone | latest | 1 s | 3 s | `pai-world` | `pai-mind`, `pai-thought` |
| `world/events` | Something that happened, or a change in the picture (`world/events`) | event | – | – | `pai-world` | `pai-setup`, `pai-thought` |
| `world/missed` | One thing that was said on its own topic and that `pai-world` can't have read there, as it was gone | event | – | – | `pai-act`, `pai-hear`, `pai-speak`, `pai-thought` | `pai-world` |
| `world/state` | The moment, as one snapshot (`world/state`) | latest | 1 s | 3 s | `pai-world` | `lamp-update`, `pai-act`, `pai-attention`, `pai-body`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-expression`, `pai-eyes`, `pai-hear`, `pai-learn`, `pai-light`, `pai-memory`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-speak`, `pai-tasks`, `pai-thought`, `pai-world` |

## Asks

One program asks, one answers, within a time limit ([services](bus.md#services)).

| Service | Answered by | Asked by |
|---|---|---|
| `act/ask` | `pai-act` | `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-schedule`, `pai-skills`, `pai-tasks` |
| `body/move` | `pai-body` | `pai-act` |
| `camera/glimpse` | `pai-eyes` | `pai-control`, `pai-mind`, `pai-thought` |
| `camera/reauthorize` | `pai-eyes` | `pai-eyes` |
| `cloud/day_used` | `pai-cloud` | `pai-skills` |
| `control/skill_yes` | `pai-control` | `pai-mind` |
| `ears/somebody` | `pai-ears` | `pai-hear` |
| `expression/feel` | `pai-expression` | `pai-act` |
| `eyes/known` | `pai-eyes` | `pai-skills`, `pai-world` |
| `eyes/photo` | `pai-eyes` | `pai-cloud` |
| `eyes/who` | `pai-eyes` | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-memory`, `pai-mind`, `pai-skills` |
| `gate/ask_stop` | `pai-gate` | `pai-mind` |
| `gate/mute` | `pai-gate` | `pai-cloud`, `pai-control`, `pai-controls`, `pai-mind` |
| `hearing/its_name` | `pai-hear` | `pai-name` |
| `hearing/open` | `pai-hear` | `pai-control` |
| `light/call` | `pai-light` | `pai-act` |
| `memory/forget` | `pai-memory` | `pai-cloud`, `pai-control`, `pai-mind`, `pai-thought` |
| `memory/night` | `pai-memory` | `pai-learn` |
| `memory/note` | `pai-memory` | `pai-act` |
| `memory/page` | `pai-memory` | `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/person` | `pai-memory` | `pai-skills` |
| `memory/recall` | `pai-memory` | `pai-control`, `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/record` | `pai-memory` | `pai-act`, `pai-mind`, `pai-thought` |
| `memory/remember` | `pai-memory` | `pai-learn`, `pai-mind`, `pai-thought` |
| `memory/routines` | `pai-memory` | `pai-tasks` |
| `mind/hear` | `pai-mind` | `pai-cloud` |
| `mind/moment` | `pai-mind` | `pai-act` |
| `npu/activity` | `pai-npu` | `pai-eyes` |
| `npu/app` | `pai-npu` | `pai-control`, `pai-npu` |
| `npu/asd` | `pai-npu` | `pai-eyes` |
| `npu/body` | `pai-npu` | `pai-eyes` |
| `npu/look` | `pai-npu` | `pai-eyes` |
| `schedule/call` | `pai-schedule` | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-schedule`, `pai-skills`, `pai-tasks` |
| `search/ask` | `pai-search` | `pai-control`, `pai-mind`, `pai-thought` |
| `services/change` | `pai-services` | `pai-control` |
| `services/linked` | `pai-services` | `pai-control`, `pai-mind`, `pai-thought` |
| `services/read` | `pai-services` | `pai-control` |
| `skills/brief` | `pai-skills` | `pai-mind`, `pai-schedule`, `pai-thought`, `pai-world` |
| `skills/call` | `pai-skills` | – |
| `skills/catalog` | `pai-skills` | `pai-cloud` |
| `skills/open` | `pai-skills` | `pai-tasks` |
| `skills/run` | `pai-skills` | `pai-act` |
| `skills/state` | `pai-skills` | `pai-cloud` |
| `skills/turn` | `pai-skills` | `pai-act` |
| `speak/say` | `pai-speak` | `pai-act`, `pai-mind` |
| `tasks/ack_speech` | `pai-tasks` | – |
| `tasks/answer` | `pai-tasks` | – |
| `tasks/answer_ask` | `pai-tasks` | `pai-act` |
| `tasks/app_engine_default` | `pai-tasks` | `pai-cloud` |
| `tasks/app_engine_default_state` | `pai-tasks` | `lamp-update`, `pai-cloud` |
| `tasks/ask_person` | `pai-tasks` | `pai-control` |
| `tasks/asked` | `pai-tasks` | `pai-control` |
| `tasks/cancel` | `pai-tasks` | – |
| `tasks/claim_speech` | `pai-tasks` | – |
| `tasks/forget_sessions` | `pai-tasks` | `pai-mind` |
| `tasks/get_observation` | `pai-tasks` | `pai-mind` |
| `tasks/get_progress` | `pai-tasks` | – |
| `tasks/get_task` | `pai-tasks` | `pai-act` |
| `tasks/list` | `pai-tasks` | – |
| `tasks/observe` | `pai-tasks` | – |
| `tasks/prepare` | `pai-tasks` | – |
| `tasks/read` | `pai-tasks` | `pai-mind` |
| `tasks/remote_default` | `pai-tasks` | `pai-act` |
| `tasks/remote_default_clear` | `pai-tasks` | `pai-act` |
| `tasks/run` | `pai-tasks` | – |
| `tasks/session` | `pai-tasks` | – |
| `tasks/sign_in_confirm` | `pai-tasks` | `pai-act` |
| `tasks/sign_in_start` | `pai-tasks` | `pai-act` |
| `tasks/sign_in_state` | `pai-tasks` | `pai-act` |
| `tasks/status` | `pai-tasks` | `pai-act`, `pai-control` |
| `tasks/stop` | `pai-tasks` | `pai-act` |
| `tasks/targets` | `pai-tasks` | `pai-act`, `pai-control`, `pai-mind` |
| `tasks/tasks_now` | `pai-tasks` | `pai-act` |
| `tasks/told` | `pai-tasks` | – |
| `tasks/work` | `pai-tasks` | – |
| `tasks/work_list` | `pai-tasks` | – |
| `tasks/work_told` | `pai-tasks` | `pai-mind` |
| `thought/forget` | `pai-thought` | `pai-memory` |
| `thought/found` | `pai-thought` | `pai-mind` |
| `voice/set` | `pai-setup` | `pai-act` |
| `voices/whose` | `pai-same-voice` | `pai-hear` |
| `volume/call` | `pai-sound` | `pai-act`, `pai-cloud`, `pai-skills` |
| `world/ask` | `pai-world` | – |
