# The world state (`pai-world`, `world/state`)

Step 2 of the core loop (#9152, #9154): the lamp's senses, merged into one
snapshot of the moment that the other parts read, instead of each part
putting the room together on its own. pai-world decides nothing and moves
nothing. The product unit starts it after setup.
Its paired room and task check on lamp-dbda is scheduled for 14 December
2026, 10:30–12:00 GMT+7 (#10173).

```
 humans/faces/tracked ─┐
 humans/familiar ──────┤
 room/presence ────────┤
 name/heard ───────────┤
 hearing/line, call/verdict, voice/state, voice/line, voice/said, voice/playout
 gate/muted, voice/privacy ─► pai-world ──► world/state  (on change, and once a second)
 tasks/status ─────────┤                         │
 schedule/due ─────────┤                         ├─► the Policy (step 3, its own switch)
 humans/gestures ──────┤                         │
 ears/sudden ──────────┤                         │
 ears/classes ─────────┘                         └─► the voice's "what I know now" (its own switch)
```

## What it says

`world/state` is a `WorldState` (`crates/msgs/src/world.rs`), kept as the
topic's latest value, said at once when the moment changes and once a
second, each value good for 3 s.

| Field | What it is | From |
|---|---|---|
| `people_in_view` | Faces in view now | `humans/faces/tracked`, fresh within 5 s |
| `known_in_view` | Of them, a person the eyes recognise, as a count: 0 or 1, never who, and never more than the faces in view. A face list with nobody in it forgets the recognition: the next face counts once the eyes recognise it | `humans/familiar`, fresh within 5 s |
| `facing_lamp` | Faces that look at the lamp: by their eyes where those were read, else by the head | the faces' `looking`, else `facing` |
| `someone_talking` | A person's line heard within the last 2 s, or the ears' speech score at 0.6 or more in a window without the lamp's own voice | `hearing/line`, `ears/classes` |
| `talking_to` | `lamp` when the newest line somebody said aloud was for the lamp; `each_other` when it wasn't and two or more people are in view; `unknown` otherwise, and 30 s after it was judged. A typed line and a computer's tell nothing of the room | `hearing/line`, and its settled `call/verdict` |
| `voices_recent` | 0 with no line said aloud in 60 s, 1 with one | `hearing/line` |
| `lamp_last_spoke_ms_ago` | How long ago the lamp's newest words ended; 0 while the voice says it speaks (a state said within 3 s). Absent until it has spoken | `voice/playout`, `voice/state` leaving `speaking`, a reply's `voice/line` |
| `lamp_last_spoke_kind` | `answer` (a reply to a request), `reminder` (a line with no request within 60 s of a due reminder), `greeting` (never since the voice's hello on `voice/arrival` went, #2825: no program says `voice/arrival`, and pai-world no longer reads it, 21 Dec 2026), `other` | `voice/line`, `schedule/due` |
| `conversation_open` | The lamp listens to a line it knows to be its own, thinks of an answer or speaks (as the voice said within 3 s), the window open, a call let out within its 15 s carry, or somebody is saying a line of that talk: one that began while it was open, or in which the lamp was called. Such a line keeps it open until `call/verdict` says whom it was for (contract 0.318). Any other line, a television's too, opens nothing | `voice/state`, `name/heard`, `hearing/turn`, `call/verdict` |
| `window_left_ms` | What is left of the voice's 20 s window after the lamp's newest words, as pai-voice runs it under `PAI_SIMPLE_CALL`: after answers and after its own reminders alike (the product owner, #9133). 20,000 while the lamp speaks, 0 when shut. A voice gone or begun again takes its window with it | as `lamp_last_spoke_ms_ago` |
| `tasks_running` | Agent tasks working, starting or installing | `tasks/status` |
| `privacy` | The microphone slide: `open`, `closed`, or `unknown` when not read within the last second or read with a fault. Only a reading the voice's own reader would take counts (`MicrophonePrivacy::from_message` on this boot's clock): an unsound lease, another boot's, or one whose message and lease disagree is refused. Never guessed open | `voice/privacy` |
| `muted` | A person's mute as the gate has it, apart from the slide, as said within its 3 s; not said, not muted | `gate/muted` |
| `quiet_hours` | Inside the owner's quiet hours from the app (off by default: never), in the lamp's own zone | `pai_local_time::quiet_hours`, `--zone system` |
| `room` | `busy` once 3 lines not for the lamp fall within 60 s (2 in a room known to be quiet), until 60 s after the last of them, or after the first line for the lamp since. `quiet` then, and after 5 minutes with none. `unknown` before. A line said over the lamp's own words goes on with a busy room's talk and makes none | the same two |
| `at_ms`, `seq` | When the snapshot was made (the lamp's monotonic clock, ms) and its number since pai-world began | |

## When a sense stops

Each state is only as good as its topic says it is (#9161):

- `voice/state` is said on each change and once a second: a state not said
  for 3 s is not known. A voice last said to be speaking spoke until then,
  so the window counts down from there and `lamp_last_spoke_ms_ago` grows.
- When the bus says `voice/state`'s publisher is gone (`SourceGone`), or a
  new publisher's first state shows the voice began again, the window goes
  with the voice: a voice begun again keeps none, and only its own words
  open one.
- `room` is judged by `pai-world` itself (`talk.rs`), and it keeps no file: after a start it
  is `unknown` until people have talked, or 5 minutes have gone by without that.
- `room/presence` and `gate/muted` last 3 s, faces and a recognition 5 s:
  older, they are not known.
- `tasks/status` keeps its last value: it is said when it changes.

## What it never says

`world/state` is counts and states only, but for `happened`, which has what was said (Brain v3, below). A heard or said line's words are read for their
time and their request number and dropped; no field of `WorldState` is text,
so no words, names, face ids or pictures can be in it. A test feeds canary
words through every input and checks none reaches the snapshot
(`crates/world/src/tests.rs`).

## Whose a face is

`people[].face` is their very face, `{n, ids}` (contract 0.270): a number no other face ever gets, and the passing ids it has had since the eyes began. `track` and `ids` go on by the time alone for whoever comes just after one was lost; this never does, so what is written down of a person goes by it.

`people[].person` is memory's id for a person (contract 0.159), the one `memory/people/<person>` is told by.
Who somebody is goes on no topic, so `pai-world` asks the eyes for it: one call kept waiting on their private
service `eyes/known`, on a thread of its own, answered as soon as it changes ([eyes.md](eyes.md#who-is-known-asked-10152)).

- **Put to a face, never guessed.** The answer names the face the eyes matched, and the id goes on the person whose
  `ids` hold that face, whoever is nearest. With no such face in view, or none in the answer, nobody has one.
- **Not known** is a person with no `person`: a visitor, a face not matched yet, a doubt of the eyes', or eyes that don't
  answer. Eyes that stop answering know nobody from that moment.
- **No name.** The eyes give `pai-world` none, and it keeps none.
- **It stays on the lamp** (`FIELDS_STAY_ON_THE_LAMP`), no skill is given it (`WorldView::for_skills`), and
  `pai-mind` and `pai-thought` don't tell their models it.
- **Who said a line** `pai-world` finds itself, since the hearing can't know a face (`speaker.rs`, contracts 0.324 and [0.354](contract/0.354.md)): by how well each near face's lips fit the sound (`lips` on `humans/faces/tracked`), put together over the seconds that are mostly this line's, whenever they were read. The best said it, when it fits well enough and clearly better than anybody else in view. Nobody in view did when no lips fit it at all. Otherwise it isn't known: also when somebody in view wasn't read, for it may have been them. It is `face` and `who` on the line's `heard` entry in `happened`, and `person` there, by that `face`; `who` is absent once they have left. One who comes as somebody leaves is taken for them so that a head that turned is no news, but never gets their words by that guess. A line with no face, or
  one whose face the eyes don't know, has none: nobody can tell who said it, whoever else is in view.
- **Everybody they know has one,** up to four near faces, while the eyes' prints run on the NPU. Without it only the nearest known person has an id. Only the nearest is held through a look away; the others have an id while their faces match ([eyes.md](eyes.md#who-is-there)).

A replay of a recording leaves it out of the comparison, as it isn't on the topics recorded.

## Brain v3: what it adds (first/brain-v3 only)

On the Brain v3 branch (`docs/brain-v3-contract.md`), `world/state` adds these fields after the ones above. A field is left out while it is not known, so a reader of today's `WorldState` reads the message as before. The types are `pai_msgs`' (`WorldView`, `crates/msgs/src/brain_world.rs`).

| Field | What it is | From |
|---|---|---|
| `here` | `{someone, since_us, nobody_since_us, heard_us, unseen_since_us, last_sign_us}`: whether someone is at the lamp, seen or heard saying something to it, and since when. The two are put together here (contract 0.324): the eyes say whom they see, and a line that was said aloud to the lamp by somebody they didn't see saying it shows somebody for 20 s, and on while a sure body is in view and the eyes see nobody else, for 10 minutes at most. Whoever was seen saying it, or was in view so that it isn't known, is the eyes' to follow, and is gone as they leave. `heard_us` is when somebody the eyes didn't see last did so, for as long as that holds them here: they are there beside whoever is in view. Held 60 s past the 20 s that presence itself holds (`STAY_US`): a face lost while the person looks down or the head turns is not a leaving, and `since_us` stays when they came. A touch, a hand or its name called starts the 60 s again. `nobody_since_us`, with someone here, is the last sign of anyone before they came: of the one who left, or a hand or a call since (contract 0.271); absent when that isn't known: nobody left since `pai-world` began, or the eyes had stopped looking in between. `unseen_since_us`, with nobody in view, is when the eyes last saw somebody, told from their first word of it on: a look away is told so too. `last_sign_us`, with nobody in view and nobody heard who may still be there, is the last sign of anybody. `someone` still holds the stay then, so whoever has to know that the desk is empty goes by this (contract 0.324). Left out when presence was not said within 3 s: with the eyes shut nobody can be said to be away | `room/presence`, `hearing/line`, `call/verdict`, `humans/bodies/tracked` |
| `turn` | `{state, since_us}`: where the line a person is saying is (`speaking`, `pausing`, `resumed`), said within 0.5 s. Left out with no line open | `hearing/turn` |
| `self.doing[]` | `{who, what, since_us, asked_by}`: the voice `listening`, `thinking` or `speaking`; the act of the library's under way, by its name, from its first piece to its end, with `asked_by` when a person asked for it (contract 0.227); and with none, the gesture the body is playing for an ask. A move cut short is over by the body's own `robot/outcome`: `body/gesture` says it only as `dropped`, as it does an ask never begun | `voice/state`, `act/progress`, `body/gesture`, `robot/outcome` |
| `self.passed[]` | The newest 8 asks that never began (`dropped`), oldest first, as `self.last[]` has them (contract 0.115). Apart, so that however many asks are passed over, none takes the place of something the lamp did | `act/progress`; `robot/outcome` for a skill's run, work and an app's tool (contract 0.229) |
| `self.last[]` | The newest 8 outcomes of acts that began, oldest first: `{ask, cause, act, outcome, why, by, by_ask}`; `by` and `by_ask` name who cut it or came before it and which ask of theirs, when its outcome says (contract 0.115). An act of the library's is one entry, by its own end: what its script asked for, whose `cause` is the act's id, is left out here, of `self.passed[]`, of `happened` and of the `outcome` events (contract 0.197). A skill can check that something it owed was said from the stored state as well as from the event (contract 0.1) | `act/progress`; `robot/outcome` for a skill's run, work and an app's tool (contract 0.229); `act/turns` |
| `self.posture` | `{stand, share, since_us, asked, by_hand}`, when said within 3 s: `since_us` is when the stand became what it is (host monotonic), `asked` the stand a person asked (`{share, at_unix_ms}`) or null, `by_hand` whether a hand left it where it is (contract 0.82) | `body/posture` |
| `self.hand` | `{pushed, since_us}`: whether a hand pushes the body, and since when it has been so on this clock (contract 0.10). Taken from the body alone; null once the body has said nothing for 1 s | `body/hand` |
| `self.motors` | `{motors: [{name, temperature_c, was_c}], folds_at_c}`: how the lamp's motors are (`body/motors`, contract 0.144), each beside what it read when the lamp last stood up or folded (`was_c`, null until pai-world has seen it do so), and the reading at which the body sits down by itself. Taken from the body alone; null once the body has said nothing for 3 s |
| `self.light` | `{on, colour, level, pattern, whose, skill, ask, since_us, drawn}` (contract 0.115), when said within 3 s: the light the lamp shows at rest. `whose` is `person` (their own light), `lamp` (its own, asked through `pai-act`), `mood`, `skill` (`skill` names it), `computer`, `app` or `part`, read from the asker's name here and nowhere else. `ask` is the id of the ask it came of, when it had one. `since_us` is when it became this light for this asker, or when the person asked for their own (host monotonic); absent for a light of theirs kept from before the lamp started. `drawn` is whether the ring shows it: `false` while a talk's face or the mute light is over it, up to 3 s late, since the ring then says nothing | `light/show`, from `pai-light` alone; `light/drawn`; `light/state` for the light kept from before |
| `self.timers` | `{items[], more}`: the timers and reminders still to come, the soonest first, each with its `id`, whose it is and when it is due (contract 0.189), when said within 3 s. Empty when none is set. It stays on the lamp, given to no skill | `schedule/next` |
| `self.tasks` | `[{id, status, waits_for, line_us, cause, person, goal, note}]`: the work started since the lamp's start, open or ended, how each piece stands, who asked for it, what for, and its own last word (contract 0.184), as `pai-tasks` last said it. Null until it has, empty when there is none. It stays on the lamp, given to no skill, and the talk isn't told it yet | `tasks/progress` |
| `self.meeting` | `{began_ms, ended_ms, seen_ms, face_ms, petted_ms, called_ms, updating}`: what a new lamp has met since it was set up, each the time it came true (contract 0.212). Told until all four are met and no first update is owed, then left out; never on a lamp set up before it was told | `setup/meeting` |
| `self.sign_in` | `{stands, id, since_us, in_app, why}`: how far signing a person's computer in has come, and since when (contract 0.235), as `pai-tasks` last said it: `starting`, `code`, `asking`, `answered`, `done` or `failed`. Null when there is none. Never its code or the account. It stays on the lamp, given to no skill, and the talk is told it in words | `tasks/sign_in` |
| `self.mood` | What the lamp feels, as `pai-expression` has it (contract 0.175): `{energy, warmth, breath: {phase, pace, at_us}, felt}`, for 2.5 s after it was last said. `felt` is there only while it holds. It stays on the lamp, and a skill is given it only with the face-expressions yes (`Mood::for_skills`) | `expression/state` |
| `self.health` | A short code: `ok`, or the level and the worst part (`warn:body`). Never the message's words. Said within 15 s | `robot/health` |
| `self.waiting[]` | `{kind, since_us}`: each impulse held, as its kind and skill (`owed:reminders`), while `skills/impulses` is renewed (3 s); and `answer` while the voice thinks | `skills/impulses`, `voice/state` |
| `people[]` | Everybody whose face shows someone by the eyes' own bar, 0.70 sure or a tenth of the picture tall in one look at least (contract 0.247, the bar `room/presence` has). At most 4, nearest (tallest face) first: `{track, ids, face, person, known, familiar, near, facing, speaking, here_s, away_s}`. `ids` (contract 0.139) are the eyes' passing ids their face has had, newest last, of the last 16 faces held: a reader that has an id, as `hearing/line`'s `face`, finds whose it was, wherever they stand by then; an id in no list is a face no longer held, which doesn't make it another person's. `person` (contract 0.159) is memory's id for them, `p-…`, while the eyes know whose this face is: see "Whose a face is" below. It goes by the eyes alone: a face that only came back in a lost one's place has its `track` and not its `person`, until the eyes know the face itself. `track` is the eyes' passing id for the face, made a code, kept across a new track the eyes say follows it, also when looks between missed the face, and across a face lost and found within 60 s of the same stay: the one new face in view is taken for the one lost last, alone or beside others. Two new at once, or two lost in the same look, are new, as it may be either's. That holds until the eyes know the one: then the other new face is the other one lost in that look, if it came within the same 60 s; with a third new, or a third lost, it stays open. The eyes' word undoes it: known as somebody else than the one lost, a face is told as itself, since it came. So does the lost one's own face when it is back beside it: two faces in one look are two people, never one `track`. So does the eyes' print: a face it says was here before (`again`, contract 0.267) has the `track` it had then, however long it was away, unless that one is in view, the eyes know the face by name, or that `track` was itself only guessed by the time. A face whose print is nobody's who was here keeps the number it was given by the time: the eyes say nothing of it. Somebody the eyes know again (`person`) has the `track` they had before, however long they were away and whoever came or went in the same look (contract 0.243): `here_s` goes on when that was less than 60 s, and counts from their return after that. When the eyes start again, who sat there alone is still the same one, under the new id alone. `known` and `familiar` are the nearest person's only (the eyes recognise the person at the lamp). No field says what a person is doing (contract 0.5): see below. `near` is a face at least 0.14 of the picture's height, the voice's own bar for someone come to sit. `speaking` is the eyes' read of the mouth; when the mouth was not judged, it is true while a person is heard and only one face is in view. `here_s` counts from when the face came into view. `away_s` (contract 0.245) is how long somebody the eyes know had been out of view before this stay; absent when that isn't known. Gone with the faces after 5 s `people[].facing` goes by their eyes where those were read (`looking`), else by the head, as `facing_lamp` does. | `humans/faces/tracked`, `humans/familiar`, `voice/heard`, `ears/classes` |
| `hold[]` | `{scope, why}` for each scope `gate/hold` holds, while it is renewed (3 s) | `gate/hold` |
| `touch` | `{kind, ms_ago}`: the newest touch, only with touch controls on. It stays however long ago it was (contract 0.115): the picture never forgets one, it only grows older | `controls/touch` |
| `heard` | `{laughed_ms_ago, spoke_ms_ago, called_ms_ago, music_playing_s, music_style_guess_best_first}`. `spoke_ms_ago` (contract 0.90): how long ago a person's words were last heard, said to the lamp or not, however long the quiet; a line with no words in it (the room's noise) doesn't count, nor the lamp's own voice heard back, and it is absent until someone has spoken since `pai-world` began. `called_ms_ago` (contract 0.115): the same for the last time it heard its name. `laughed_ms_ago`: a laugh in the room for 60 s after the last one. A laugh is a laughter score over 0.05 (the laugh-glance skill's bar) in a window the lamp didn't speak into: never one `pai-ears` marks as the lamp's own, and one it marks not known only while the voice's fresh state isn't speaking and its words ended at least 0.5 s before the window. `music_playing_s` (contract 0.102): for how many whole seconds music has been playing, only while it plays and from ten seconds in, so a ringtone is not told. Music is a music score over 0.6 (the music-sway skill's bar) in the same windows: the lamp's own sound, a recording it was asked to play among it, never begins music and never ends the room's. It ends after 5 s without it, or when the ears have said no scores for 3 s (a mute, the slide). `music_style_guess_best_first` comes with it once the ears have an order: `classical`, `hip_hop`, `jazz` and `rock`, the one it sounds most like first. An order, not a sureness, and there is one for music that is none of the four too (sound-events.md). A hint beside the words and the frames, never alone | `hearing/line`, `ears/classes` |
| `news` | One short line of what changed in the last 30 s (contract 0.90), oldest first, each kind once with its age, the newest 4 at most: `someone turned to you 4 s ago, someone laughed just now`. In `pai-world`'s own words, made from the kinds of `world/events`: never a word a person said, never a name. The lamp's own acts aren't in it, nor talk begun, paused or over (`turn` and `spoke_ms_ago` say that) nor its health. Absent when nothing changed | `world/events`' own changes |
| `seen` | `{raised_hand_ms_ago, face_ms_ago, face_at, light}`. `light{dark, since_us, before_us}` (contract 0.301): whether what the eyes see is dark, by their own word (`eyes/light`), when it turned so, and when it had turned the other way before that; absent while they don't look, and each time absent when they didn't see it turn, as after the camera was shut. A state, never an event: a film turns it every few seconds. `face_ms_ago` (contract 0.115): how long ago a face was last in view, 0 while one is, however long ago; absent until one has been seen since `pai-world` began. `face_at{x, y}`: where in the picture the nearest face was last, 0 to 1 from the top left, once none is in view, so the lamp can tell which way they went. `raised_hand_ms_ago`: a hand raised to the lamp by someone near, for 60 s after the eyes last said one. They say it once, when it has been held about 1.25 s, and not again while they follow it, so a hand still up grows old too. Its age alone: where the hand was and how sure the eyes were are dropped. Only on a lamp that has the hand models (eyes.md, "Gestures") | `humans/gestures`, `humans/faces/tracked` |
| `watching_s` | For how many whole seconds `pai-world` has been watching (contract 0.115). An age that is absent hasn't happened in that time: soon after a start that is not "never" | its own start |
| `zone` | The time zone the lamp is in (`Asia/Ho_Chi_Minh`), once a person has given one (contract 0.190). Absent before, since the image's own zone says nothing of where the lamp is | `setup/zone` |
| `air` | `{feel, co2_ppm}`, when said within 15 s | `air/state` |
| `focus` | `{track, why, line?}`: who the lamp attends to, the eyes' passing face id (never a name) and why (`called`, `heard`, `speaking`, `facing` or `arrived`), and the line they say now, when the lamp hears one of theirs (it stays on the lamp), when said within 3 s; left out when nobody is the focus (`attention-focus.md`) | `attention/focus` |

`world/state` is still sent at once on a change and once a second, and with each event. Since contract 0.149 no change waits: pai-world sleeps until a message comes on one of its topics, and looks again without one only as often as the bus asks of a reader (`Bus::looks_every`, 200 ms), which is when something that is over by the clock alone is told. A message has it read only the topics where one waits (`pai_bus::ready_or`); all of them are looked at as often as that same `looks_every`. A change to `touch.ms_ago`, `heard`'s and `seen`'s ages, `news` or a person's `here_s` alone does not count as a change; each look of the eyes does (what `news` tells comes with its event). Each view is checked by `WorldView::check` before it is sent.

**What a person is doing** (contract 0.5, the vision owner's rule on #10529). pai-world is the one new reader of `humans/doing_now`, named with its reason in the guard `crates/msgs/tests/doing_now_stays_home.rs`. It reads `consent/state` too, taken from `pai-setup-settings.service` alone (`ConsentState::WRITERS`).
- **Nothing of it is in `world/state` or `world/events`.** A reading is taken only while the owner's seen-activity yes holds (said yes within 3 s), and lasts 15 s at most. When the yes lapses (a no, or no word for 3 s) the reading is dropped at once, and a yes said again does not bring it back.
- **The kind goes on `world/doing`** (`pai_msgs::WorldDoing`), kept, for `pai-mind` alone: `{track, kind, sure, since_s}`. `track` is the nearest face's, `kind` the eyes' kind as a code, `sure` 0 to 1, and `since_s` how long that kind has held. It is said at once on a change and each second while it holds, and cleared at once (`kind` `none`, no track) when the reading runs out or the yes lapses. It stays on the lamp (`STAYS_ON_THE_LAMP`), and no skill reads it (pai-skills' `NEVER_READ`).

**What the programs that act need: `signals`** (`pai_msgs::WorldSignals`, contract 0.149; `signals.rs`), so that they read `world/state` and no sense of their own. pai-world passes each on as it was said and works nothing out. What its writer would no longer say is left out, by the time the writer's own contract gives.

| `signals.` | What it is | From |
|---|---|---|
| `faces` | `{at_us, age_ms, faces[]}`: the eyes' newest look as they said it, one with nobody in it too, without the faces that show nobody by the eyes' own bar (contract 0.247) | `humans/faces/tracked` |
| `body` | `{at_us, score, keypoints}`: the surest body in view. It names nobody: the eyes don't match a body to a face | `humans/bodies/tracked` |
| `turn` | the line being said, and the newest one once it ended, until the voice goes or begins again: its id, state and, at its end, whether it had words | `hearing/turn` |
| `line` | the line being said, with its words so far, so that the mind can begin on it (contract 0.158). With `who` and `face` once one face's lips in view fit it (contracts 0.324 and 0.354). Gone once its final words are there: those are in `happened`, and only they count | `hearing/line`, not final; `humans/faces/tracked` |
| `name` | `{began_us, at_us, sure}`: the lamp's name, from its first sign. `sure` once it was the name; a near miss stays unsure | `name/rising`, `name/heard` |
| `nearly_name` | `{began_us, at_us}`: something like its name, from its first sign, whatever it became (contract 0.259). Never a call | `name/nearing` |
| `verdict` | the newest word on a line, an early one too | `call/verdict`, from `pai-mind` alone |
| `stop` | `{id, by, said_us, at_us}`: the newest stop asked for, `said` or `touch`. It ends what was asked before `said_us`, and nothing asked after: when the press began, or, for one said, when its line ended, or when it was heard in a line still open; never when its line began. What to do about it is `pai-gate`'s, which takes each `id` once | `call/verdict`, `controls/state` |
| `stop_heard` | `{at_us, score, ago_ms, word}`: the stop model's newest hearing | `stop/heard`, from `pai-stop` alone |
| `slide` | `open`, `closed`, `fault` (wired, and can't be read) or `not_wired`; absent when the controls say nothing of it | `controls/state` |
| `touch`, `press` | the newest touch and the newest press, as they are | `controls/touch`, `controls/gesture` |
| `held` | `[{source, name, contact_id, began_us}]`: where a hand is on the lamp now | `controls/touch_state` |
| `sudden`, `due` | the newest sudden sound; the reminder that is due | `ears/sudden`, `schedule/due` |
| `mute` | who muted the lamp, and why | `gate/muted` |
| `camera` | whether the camera may be open now: false unless the gate says so | `gate/senses`, from `pai-gate` alone |
| `own_light` | the light a person set, also while a feeling or a skill has the ring | `light/command` |
| `sits_since_us` | since when the body sits at rest the way it sits now; absent while it is folded, moving or held | `body/now` |
| `desk` | `{state, since_us, sitting_since_us, sat_until_us, first_today, last_seen, seen_more, posture}`: what the person at the lamp's face shows (`leaning_in`, `head_down`, `at_desk`, `away`) and since when; and since when they have sat there, a look away under 2 minutes forgiven, absent while nobody sits (contract 0.170). The eyes begin it again when somebody else sits down. `sat_until_us` (contract 0.314): when anybody was last seen sitting there before this sitting, and while nobody sits, when anybody was. `first_today`: whether nobody had sat there today before them, by the lamp's own zone; absent when `pai-world` began only today and has seen nobody before them, since then it can't know. `last_seen{since_us, drank_us, ate_us, break_us}`: when they were last seen doing each, each absent when it wasn't seen since `since_us`, from when `pai-seen` has looked; within a sitting too it begins anew, as when they stand up for a moment. The whole is absent without the owner's yes to seen activity, until a picture was read in that count, after a forget, and once `pai-seen` says nothing for 90 s. `seen_more{yawned_us, stretched_us, celebrated_us, work{what, last_us, for_s}}` and `posture{window_s, bad_share, region}` (contract 0.317): the same way, a yawn, a stretch, celebrating, the kind of work at the desk, and how they have sat lately. No lamp says these two yet: both switches of `pai-seen` are off | `room/activity`, `humans/doing`, `humans/doing_more`, `humans/posture`, `consent/state` |
| `stood_up` | somebody stood up and left: how long they had sat, and the side of the picture they left by; for 5 s | `room/stood_up` |
| `pat` | `{contact_id, began_us, resting}`: a hand is patting the head now; absent once it is let go | `controls/pet` |
| `mind` | `{at_us, thinking, why, since_us, attends, aware, saw, felt, withheld}`: whether the mind can think, what it attends to and what it noticed (0.162), passed on as it said it (contract 0.152), times on its own clock. Once it has said nothing for 3 s, `why` is `gone`; also when it hasn't spoken since pai-world began. Absent only for the first 3 s of pai-world, until the mind has spoken: not known yet. What it noticed goes with a forget | `mind/state` |
| `talk` | `{line, since_us, said, withheld}`: the person's line the lamp answers now, since when, and the answer so far (contract 0.162): the one the talk says that it is at, else the one `voice/now` names, each within its 3 s. `said` is `talk/state`'s when that is about the same line, else empty, and empty once memory forgot something since it began. Each new word is a new moment | `voice/now`, `talk/state` |
| `looking` | `[{line, since_us}]`: the lines something is looked up on the web for, and since when (contract 0.315), from the look's start until the talk has told what came or let go of it, also while the lamp answers nobody. No words | `talk/state` |

`signals`, `happened` and `memory` stay on the lamp, and `pai-skills` takes them out of `world/state` before a skill sees it. No model is told `signals` as a whole: the mind names each field it takes. A message is never longer than the bus takes: the oldest entries of `happened` go first.

**What happened, with the words: `happened`** (`pai_msgs::WorldHappened`, contract 0.149; `happened.rs`). A `said` whose words no record may have (`mind/decision`'s `withheld`) says so as `withheld`, and whoever keeps the list leaves them out (contract 0.235). One list in `world/state`, so that no program has to put the moment together from the senses' own topics. An entry is a line heard (`heard`), `pai-mind`'s word on it (`judged`), what the lamp said (`said`), what an act came to (`outcome`), or a change in the room as `world/events` has it. What is about somebody's face has `face{n, away_s}` (contract 0.284), written once: `n` is that very face's number, as in `people[].face.n`, since `ref` may be the first id of somebody who has another by now; `away_s`, with `known`, is how long they had been away. `at_us` is when it was over, and `since_us` when it began: a line's first word; for an act, when it was asked for. So a line that began between an act's two times came over it, and the act was cut there if its `outcome` is `cut`. For words, the time to their first sound is between the two as well: a line that began then came before the lamp was heard, and is no interruption.

- **Each once, in order, numbered.** `n` only grows, also across a restart, so a reader keeps the last one it took. What one look read is put in the order of its times. A line said again is told once, and a say that was done is told by its words alone.
- **Cut off, when and by whom** (contract 0.234): from the cut on as an `outcome` with `by`, `why` and `heard`, how much of it was played. The words come from the voice later; their `said` then takes its place, with the same in `ended` and the time of the cut.
- **A line never waits for its judgment,** since `pai-mind` may be waiting for the stream to read that line.
- **How a line was spoken isn't in it:** `talking`, `talking_over`, `paused` and `faced_line` stay on `world/events`. `heard.faced` says that someone was turned to the lamp.
- **A line whose words are not known** says so: `heard.words_unknown`, when speech to text failed on it (contract 0.165). With neither that nor `words`, it was a sound with no word in it.
- **A forget** (`memory/forgot`, `memory/forgot_one`) takes out all that was said before it, and an answer that comes later to a line from before. What was done stays.
- **Which forget it knows of:** `forgot_us` (contract 0.238), when memory told the newest one, by the time in that message. A `pai-world` begun since then says when it began. The list then has nothing said by that time. Whoever keeps what was made of the list keeps this beside it.
- **It is short:** the newest 64 entries, or 32 KiB of words. It is in memory alone: a restart keeps no entry, and its numbers begin from the lamp's clock, past all given before.
- **It stays on the lamp,** no skill reads it, and no word of it is in the journal or a diagnostic. A line of self-harm keeps its mark, `care`, and so does the answer to it.

**What changed: `world/events`.** An event topic, `{kind, at_us, ref, since_us}`: one event each time something in the picture changes. `at_us` is when it is told, and `since_us` when it began to be so (contract 0.115): `left` is told about 80 s after the last sign of anyone (a face, a voice, a touch, its name), and `since_us` is that sign; a face's change has held a while before it is told, and `since_us` is when it was first read. Ten of them make the stream (`pai-thought`) step at once: `arrived`, `left`, `face_came`, `facing`, `touch`, `called`, `laughed`, `faced_line`, `hand_raised` and `sudden_sound` (`WorldEventKind::starts_a_step`, #12464). The rest wait for its next step, `task_ended` too, since the talker says a task's news at once: one line heard brings `talking`, `paused`, `conversation` and their ends, and a step on each would leave no rhythm in a room full of talk.

| About | `kind` | `ref` |
|---|---|---|
| Someone | `arrived`, `left` (nobody shown for `here`'s 60 s) | none |
| A face | `face_came`, `face_gone`, `known` (the eyes recognise them: each person, once a stay, contract 0.245), `facing`, `facing_away`, `near`, `moved_back` | its track |
| Talk | `talking`, `talking_over`, `conversation`, `conversation_over`, `paused`, `called` (it heard its name: one each time, also in a conversation) | none |
| A line | `faced_line`: a line is over (`hearing/line`, final), and it says itself that someone was turned to the lamp as it was said (`faced`, 0.141): the voice reads it from the eyes' looks, from 1 s before the line began to its end. Their eyes say it where those were read (`looking`), else their head (`facing`). A face whose mouth the eyes saw still doesn't count, and a mouth not read does. It doesn't say the line was for the lamp: that is `pai-mind`'s | the line's id |
| A hand | `touch`; `hand_on`, `hand_off` (a hand began to push the body, or let go, against a reading said within 1 s; after a silence only a push is told); `hand_raised` (someone near raised a hand to the lamp, after none for 3 s: both hands up are one) | none |
| The room | `room_quiet`, `room_busy`, `air` (its `feel`), `laughed` (a laugh began, after none for 3 s), `sudden_sound` (a short sound rose out of the quiet, a knock or something dropped, after none for 3 s; from `ears/sudden`. Never one the ears call long, such as a voice beginning, nor one while a gesture of the lamp's own plays, which may be its motors) | none |
| Tasks | `task_began`, `task_ended` | none |
| The lamp | `muted`, `unmuted`, `slide_shut`, `slide_open`, `quiet_hours`, `quiet_hours_over`, `health` | none |
| An act's end | `outcome` | the ask's id |

- **pai-world weighs nothing.** It tells every change it knows and never says whether now is a good moment: the stream judges that. Until 23 Dec 2026 `world/state` had a field `open` (`settled`, `busy`, ...) that a hand-written rule here worked out. It is gone; `here` and `turn` are the facts it hid.
- **A face out of view is told gone late.** While `here` says someone, a face is `face_gone` after 60 s, not 2, or when they leave, whoever else is in view: a face found again within that time is taken for the same person's, so looking down at the desk and up again brings no event.
- **What is no change:** a number that drifts (the mood, the CO2, a time), what the lamp itself is doing (its own words open the window, but `conversation` waits for a person's part in it: a call, or a line of theirs), how things stood when pai-world began, and a fact becoming known or unknown.
- **A flicker is no change.** A face's fact is told once it has held 0.5 s (at once with an arrival, which it is part of), a face gone after 2 s, the air and the health after 5 s (`crates/world/src/changes.rs`). The rest are told at once.
- **The state goes first.** `world/state` is said just before its event, so a reader the event wakes finds the change in the kept state, and a lost event costs nothing.
- **`outcome` and `task_began` are the lamp's own** (`WorldEventKind::is_the_lamps_own`); `task_ended` is news, since its result came. A thought begun at once on one could act again and never stop, so it belongs in the next moment.

**`robot/outcome` before the actors send it.** pai-world builds it from what the actors publish today, and no actor changes. It publishes the result under the bus name `world_outcomes`:

- **Whose clock:** `pai-body` and `pai-air` stamp by the time since they started, so `body/gesture`, `body/hand`, `body/motors` and `air/state` are timed as they come (`read.rs`). The others are timed by their stamps, the machine's clock.
- `body/gesture`: no outcome since `pai-body` sends its own (#11816), for every gesture and move, refused ones included. `body/gesture` only says what the body is playing for an ask (`self.doing`): `over`, or a drop that ended it after it began (`ended: ...`), ends it. A refused second ask of the same clip leaves it playing. The body's own rest moves (`idle`, `tilt_left`, `tilt_right`, `look_up`, `dip`, `settle`), when `pai-body` reports them as `did` or `cut` with no cause, are its idle life: they stay out of `self.last` and `world/events`, or they would fill the last eight within a minute.
- The voice: a reply starts at its first `voice/said` piece and ends with its `voice/line`, as `did`, or as `cut` if the line was cut. The ask is `voice-<request>`. `voice/said` alone cannot tell a cut. Any other line ends when `voice/state` leaves `speaking` or when the next line begins. A line whose `voice/line` names an `ask` (a Brain v3 ask the voice took, #11909) gets no outcome here: the voice tells its own, so it is counted once. The line before it still ends as it begins. It takes no decision of the mind's as its cause: the voice's outcome carries the ask's own, and `voice/line` can't say whose a claimed line is. A voice that stops or restarts makes everything it had begun `failed`, with `voice_gone`. A reply whose line never comes within 60 s is dropped with no outcome, because how it went is not known.
- `actions/done`: every act of pai-actions gives an outcome. The doors of the voice and the tasks, and the body's for a mood or a gaze, give one only when they refuse (`dropped`) or fail (`failed`): when they accept an ask, their own topic says how it went. The body reports its own gestures and moves, and a busy refusal of one. A malformed move (`bad_request`) never reaches the body's choice of a gesture, so it and a failure at the body door are still reported here.

An ask's id comes from the time of the message that started it (`body-<at_us>`, `voice-line-<at_us>`), so replaying a recording gives the same ids. A reply's `cause` is the id of the `mind/decision` for the line it answers: the reply's `voice/line` names that line in `answers` (contract 0.124), and the decision in `cause_id` or `also`. A line of the voice's own (`own`) and a fixed line have none. Every other outcome has `cause` = `null`, because today's messages carry no cause. pai-world takes in `robot/outcome` from every other actor and ignores the messages it sent itself. When an actor starts sending its own outcomes, its part of the builder is deleted.

**`hearing/turn` and `hearing/line` are the voice's** (`crates/voice/src/hearing.rs`, on a thread of `pai-voice`'s own, under the bus name `voice`). They were this program's bridge until the voice said them itself (Brain v3, `brain-v3.md`); pai-world now only reads them. The voice makes them from what it already tells:

- **The turn** comes from `voice/activity` (whether the person is speaking in the voice's listening turn, said every 100 ms on every lamp). A line opens at the first speech (`speaking`), pauses when speech stops (`pausing`) and starts again (`resumed`). It ends (`ended`) when the voice goes to thinking or speaking (`voice/state`; resting is no end, because a line with no call sign is said resting while it is heard), when the words are heard whole (`voice/heard` with `finished`, for the line's request), when the voice's activity stops for 1 s, or when a new request begins. While a line is open its turn is said every 100 ms, and once more as it ends. Its `since_us` is when that state began, and its `request` is the voice's number for the line, by which the voice hands it to `pai-mind` under the same id.
- **The line** is said as it opens, not final, with what called it as far as that is known then: the name heard within 5 s before it (`name`), or a touch within 10 s before it (`touch`). It's said again, still not final, the moment the name or a touch comes while it is open, so a reader turns to the caller at once. When it is over, it's said final with the voice's verdict on its request (`voice/turn`): `answered` is a line said to the lamp, with why (the name, a touch, else `window`); `held_back`, or no verdict within 3 s, is a line not said to the lamp. A verdict that comes before the words waits 0.5 s for them.
- **Who says it** (`who`) is the person the eyes saw saying the line, never just the one face in view (the contract). The voice reads the eyes' faces (`humans/faces/tracked`) and, by its own rule for who spoke a line (`speaking_faces.rs`, a face read speaking in at least half the looks through it), places the open line on the one face seen speaking it, numbered as this program numbers `world/state`'s `people` (nearest first, at most four). No face, or more than one, places it on nobody. A placement that comes, moves or is taken back while the line is open is said at once, not final, so `pai-memory` recalls ahead of the turn; the final line keeps the last one. `pai-mind` reads the same `who` there.
- **What was said, and how it sounded:** every line heard while the lamp is awake is said, to the lamp or not, and the final one carries `words` (from `voice/heard`) and `sound` (how long, and its loudest over the room's quiet by `ears/level`), for `pai-thought`. What gets answered isn't decided here. The lamp's own words heard back are left out (`own_echo.rs`), and words whose line was never open are a line of their own.
- **A mute and the privacy slide stop it:** when `gate/muted` says muted, or the voice's lease (`voice/privacy`) is closed, silent for 2 s or, on a lamp whose privacy route is on, not yet said, the open line ends, the lines still waiting are said with no words, and nothing more is said until the microphones are open. Words that come later for a line from before the mute are dropped.
- This program never reads the words. Line ids are this process's start tag and a count (`<tag>-line-<n>`), so they're new after a restart.
- The name and the touch are read from `name/heard` and `controls/touch` (a touch with touch controls off is not a call).

pai-world reads the voice's `hearing/turn`, which the world view's `turn` shows, and of `hearing/line` only its id, whether it is over, whether it had words and whether it was `faced`, for `faced_line`. What was said goes to `happened` alone.

## Running it

The product unit `deploy/product/pai-world.service` runs
`pai-world --zone system --bus-root /run/pai-bus` as `pai`, in
`pai-parts.slice` at `Nice=10`, after setup's marker, with no writable
path but the bus. To stop publication, stop or mask the unit.

It publishes as `lamp_world` and reads every topic as `world`, names the
bus takes (`[a-z][a-z0-9_]{0,31}`; a test holds every name it uses to that
rule, #9161). It says how it is on `diagnostics` once a second, as the part
`world` (pai-health takes a part silent for 5 s as stale): messages
received, ones it could not read, reads that failed, slide readings the
voice's own check refused (`refused`), and slide readings read after their
lease ran out (`late`), all since it started. It is at `warn` when a message
could not be read, a read failed or a slide reading was refused since the
report before. Of the slide's readings waiting at one look, only the newest
is taken: each is whole. On SIGTERM or SIGINT (systemd's stop) it says that
it stops on purpose (`state` = `stopping`), so that pai-health forgets it
rather than counting it as failed, and exits with success.

Check it on a lamp with `pai-bus tap world/state`.
