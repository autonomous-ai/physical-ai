# The message types

> The updater `lamp-update` keeps its original program name, paths and settings.

`pai-msgs` (`crates/msgs`) is what the first topics of [the bus](bus.md)
carry: one Rust structure for each, in one crate, so that a publisher and its
subscribers share a definition and not two copies of one. It is a library
and nothing else: no process, no socket, no clock, with one exception:
`ConsentFollow` holds `consent/state` on a thread of its own, subscribed on
the bus and timed by its clocks ("The consent contract" below), for the
part that starts it.

## The rule

- One type per topic. Its publisher declares it, a subscriber names the one
  it expects, and the bus refuses a second publisher or a subscriber that
  names another ([bus.md](bus.md), "Declaring a topic"). The bus compares
  names. It does not look inside a payload.
- The types are here and nowhere else. A crate that publishes or subscribes
  depends on this one and does not write its own copy of a message.
  `Log` and `LogLevel` are the deliberate transport-metadata exception:
  their single canonical definition is in `pai_bus::logging` and re-exported
  here, so `pai-bus logs` uses the exact type without a `msgs -> bus -> msgs`
  dependency cycle.
- JSON. Each type is a small flat structure sent as one JSON object, with
  SI units following the usual robotics convention, angles in
  radians, times in seconds.
- A field this version does not know is ignored, so that a newer publisher
  does not break an older subscriber. The bus checks the type name
  without requiring identical field lists. The bounded local
  required-face protocol below is deliberately stricter and rejects unknown
  fields; it is not a bus topic.
- A field that may be absent is an `Option`, left out when there is nothing
  to say. Every other field has to be there.
- Keep existing wire field names and meanings, including `Option` fields.
  Renaming or repurposing one is not an additive change: a missing `Option`
  can decode as `None` and silently lose its old meaning. Add independently
  ignorable metadata without replacing existing fields.
- A value of an enumerated field that this version does not know is an error
  for that message: a state is not guessed.
- Reading the JSON checks a message's shape. Its sense, a light's colour and
  level or the lengths of a joint state's lists, is checked by the type's
  `check()`, which the reader asks for.

Each type has `TYPE`, the name the bus compares (`pai_msgs/JointState`),
`VERSION`, `TOPIC` or `TOPICS`, and `declaration()`, which its publisher
hands to `Bus::publisher_declared`. `first_topics()` keeps the original
seventeen topics; `expression_topics()` lists the optional Expression
contracts separately, and `controls_topics()` lists the optional Controls
contracts, `keeper_topics()` the keeper's pause, `memory_topics()` the
memory's typed rules, and `presence_topics()` whether anyone is at
the lamp (`room/presence`), and `heat_topics()` how hot the board is
(`board/heat`). Touch, Schedule, Ears and privacy have separate
additive catalogues. `logging_topics()` adds the optional operational log
stream, `action_done_topics()` the content-free direct-call receipts
([actions-done.md](actions-done.md)), and `output_caps_topics()` the Actions-owned output restrictions.
`declaration_of()` recognizes the catalogues it chains without changing
`first_topics()`. Some
types are in no catalogue, so `declaration_of()` does not know their topics:
`AirState`, `SelfTest`, `SpeakerCheckRequest`, `SpeakerCheck`, `RoomSound`,
`SuddenSound`, `Addressed`, `UpdateStatus`, `UpdateCheck` and
`EngineInstallAsk`; their
publishers declare them with their own `declaration()`.

## The types

| Type | Topic | Kind | Period | What it says |
|---|---|---|---|---|
| `ActionDone` | `actions/done` | event | none | A direct socket's terminal reply or Body intake: fixed server/caller class, operation, outcome/reason, elapsed microseconds and a server-assigned request count. No content, names or client IDs; not proof of physical completion. Optional, at most 512 bytes ([contract](actions-done.md)) |
| `ActionDoneV2` / `ActionObservation` | `actions/done` | event | none | V1 receipts retain their shape. A distinct `record=observation` contains fixed owner evidence under `v2`, with a pre-queue observation sequence and observation time. Only Actions owns mixer effects, Controls owns physical inputs, and Voice owns playback-context/stop observations. Same wire declaration and 512-byte limit; old readers safely refuse the new record shape ([contract](actions-done.md#v2-owner-observations-and-coverage)) |
| `ActionCoverage` | `actions/coverage` | event | none | Optional v2 capability and closed-prefix counters for one observation publisher boot, including loss, rejection, unknown source intervals and the quiet tail. A closing checkpoint is not an exposure denominator. At most 768 bytes ([contract](actions-done.md#v2-owner-observations-and-coverage)) |
| `Audio` | `mic1/audio`, `mic2/audio` | event | 20 ms | A block's header: sample rate, channels, sample format, the block's count. The samples follow it in the payload as they are (`Audio::block`), under the encoding `json+pcm` |
| `Audio` | `mic2/over_voice` | event | 20 ms | Microphone 2 at the same moment as `mic2/audio`, block for block, cleaned so that a person who speaks while the lamp does is kept. More of the lamp's own voice stays in it. For `pai-stop`, which listens for a word it knows; who asks whether anybody speaks at all reads `mic2/audio` |
| `MicrophoneSound` | `mic2/audio`, as `pai-sound` writes it | event | 20 ms | The `Audio` header and `own`: whether what is left in the block is the lamp's own voice. Yes, no, or absent when that isn't known, as while the lamp is silent. A reader of `Audio` reads it as before |
| `Audio` | `mic2/sleep_audio` | event | 20 ms | Microphone 2 of a lamp put to sleep, from `pai-sound` to `pai-name` alone, for its name (0.521). With another listener there nothing is said. |
| `Audio` | `speaker/audio` | event | 100 ms | A computer's sound for the lamp's speaker (`speaker.stream`, control.md "The speaker"): the same header and `json+pcm` payload as a microphone's block, 24 kHz mono S16LE, in blocks of 10 to 100 ms. pai-control publishes it with `--speaker on`, which no unit sets; **nobody reads it in Brain v3**, the old voice did while it held that computer's open stream |
| `SpeakerPlay` | `speaker/play` | event | 100 ms | The lamp's own sound on its way to the speaker (contract 0.252): a header `{of, from, last, drop}`, a line end, then 24 kHz mono S16LE, at most 100 ms, as `json+pcm`. `of` is the ask, `from` how many of its samples came before. `drop` comes with no sound: what is in hand of `of` isn't played, without an `of` nothing is. Only `pai-speak` writes it, only `pai-sound` reads it ([hear-and-speak.md](hear-and-speak.md)). Not built yet |
| `SpeakerPlayed` | `speaker/played` | event | 20 / 200 ms | What of an ask was heard (contract 0.252): `of`, its samples `from` to `to`, when they sounded (`start_us`, `end_us`), how loud (`level`, 0 to 1), and once it is over `ended`: `whole`, `dropped` or `failed`. Only `pai-sound` writes it. Not built yet |
| `ImageRef` | `camera/image` | latest | 500 ms | The absolute path of the newest frame's file, its width, height and encoding, and when it was captured. Published by the eyes whenever their bus is on (`PAI_BUS=on`, every product lamp; no switch of its own since 11 Dec, #9416): while the camera is open, every frame the camera makes at its one rate of 25 a second, each good for 2 s; the file is `/run/pai-eyes-image/camera.jpg`, the camera's own JPEG (`jpeg`), mode 0640 for the `pai` group, replaced whole by the next frame and removed when the camera closes ([eyes.md](eyes.md), "The camera stream") |
| `BodyLimits` | `body/limits` | latest | 10 s | What the body may do, joint by joint, in its servos' counts (4,096 a turn): each joint's `name` (as `JointState`'s), `min` and `max`, `home` (where it was found at start, the frame a computer's degrees count from), and the arm's `folded` and `stand` poses on a lamp that may stand; `speed` (counts/s) and `acceleration` (counts/s²) of the head and base; the `force` cap of 1,000; `heat_stop` (°C); `stands`; and `app_reach` (true only when a computer's hold takes the app's reach: the app's reach with the reach map read and holding, #9088; the shoulder's, the elbow's and the pitch's `min`/`max` are then that reach around the stand; left out when false). Said once the body has found where it is, and every 10 s; nothing here can be raised from outside the body (control.md, `get` `body`) |
| `JointState` | `body/joint_states` | latest | 100 ms | ROS's `sensor_msgs/JointState`: `name`, `position` (rad), `velocity` (rad/s), and `effort`, which here is the share of its full strength each servo reports (0 to 1) and not ROS's newton metres. And `commanded` (rad), which ROS's has not |
| `Faces` | `humans/faces/tracked` | latest | none | A list of faces: a passing id, a box in fractions of the picture as in ROS4HRI, confidence, yaw if it was estimated, whether it faces the lamp if that was judged, and with `PAI_EYES_SPEAKING=on` whether its mouth is speaking (`speaking`: `state` yes/no/unknown, a `score`, and `from`, `corners` or `mesh` with `--mouth-model`, whose scale the score is on, or `heard` with the eyes' `PAI_EYES_SPEAKING_SPAN=on` (the one near face while a line is heard: a guess, not a read of the mouth; #9157); `from` absent from eyes before #1470; and `lips`, how well the lips fit the sound in this face's newest second read, `fit` (higher when they fit) and `end_us`, whatever `state` says, absent when none was read in the last minute: contract [0.354](contract/0.354.md)), absent otherwise; with the eyes' `PAI_FACE_KNOWN_HOLD=on` and `PAI_FACE_REFOUND=on`, `follows`, the lost passing id a new face is taken to be (#4885), absent otherwise and ignored by older readers; `again` beside `faces` (`{"f7":"f3"}`): the faces of this look that were here before under another passing id, by the eyes' print of them, with no name in it (contract 0.267), absent when empty and ignored by older readers; `unlike` beside it (`{"f7":["f3"]}`): those who were here before and whom this face is plainly not, by all the prints read of both (contract 0.504), on the lamp alone, absent when empty: a face in neither, the eyes couldn't tell; `looking` for the largest face with the eyes' `PAI_EYES_NPU` `,mesh` and `,gaze` both (whether its eyes look toward the lamp: the median of its gaze's angles from the camera over the last second, `true` at 16 degrees or less, `false` above, absent with too few looks or unread; a face that stops being the largest keeps it for up to that second; #10529); in legacy messages, `pitch` (radians, 0 level, positive tipped down as ROS has it; π/2 when the marks could not be read, a lost pitch that never counts as facing; absent when not measured) (#7442), absent otherwise and ignored by older readers. Skills see `pitch`, `looking` and `lips` only while the face-expressions yes is kept (`Faces::for_skills`, [skills.md](skills.md)): a skill can send what it reads off the lamp. Beside `faces`, `age_ms` (`FacesAged`): how long before this was said the picture was taken, in milliseconds, absent when not known |
| `HandTrack` | `humans/hands/tracked` | event | none | A hand in view: the palm's centre from the picture's left and top and its width (shares of the picture, 0 to 1), whether it is open, and the tracker's confidence; never the picture or its keypoints. One a look while a hand is wanted and seen; none otherwise, and pai-control counts a hand gone after a second without one |
| `HandsWanted` | `humans/hands/wanted` | latest | none | Whether anyone wants a hand looked for: `true` while a paired computer's `look` at `hand` stands, `false` when it ends. While it is true the eyes also look for a hand with no face near, in the whole picture, and say `humans/hands/tracked`; with a near face they look for hands in any case (`humans/gestures`) |
| `HumanGesture` | `humans/gestures` | event | none | A gesture seen: a person near the lamp raised a hand. `kind` (`raised_hand`; `thumbs_up`, `index_up` (a finger raised, not a point at something) and `wave` are in the type for what comes later and not said yet); `x` and `y`, the hand's centre as shares of the picture from its left and top; `size`, the palm's length as a share of its width; `confidence`, 0 to 1; `from`, `hand` (`body` for the wave to come). One when the gesture is first held long enough, never repeated while it is held. Never the picture, the keypoints or who it is. pai-eyes, from its hands on the NPU (eyes.md, "Gestures") |
| `HumanFamiliar` | `humans/familiar` | latest | 2 s, good for 5 s | How familiar the remembered person at the lamp is: `level` `new`, `regular` or `close`, or `null` for nobody near, someone not remembered or not recognised. No name. Said only while `seen/opt_in` says yes (#1670, [eyes.md](eyes.md)) |
| `SeenOptIn` | `seen/opt_in` | latest | 1 s, and at once on a change; good for 3 s | Whether the owner's opt-in to seen activity stands as `pai-seen` holds it (#6543, [seen.md](seen.md#the-opt-in-on-the-bus)): `on`, yes or no, with no name, time or word; no fresh value is no. The eyes count visits and say `humans/familiar` only while it says yes, and stop at once on a no (#1670). It is a gate, so its writer is checked: the eyes take it only from `pai-seen.service` as `pai` (`SeenOptIn::WRITERS`, [bus.md](bus.md#writers-checked)), never from the kept file. Until #10152's topic rule moved it here, a file `pai-seen` kept for the eyes' unit at start (`eyes-visits.env`). `seen_opt_in_topics()` lists it |
| `HumanSeems` | `humans/seems` | latest | 2 s, good for 5 s | Said by nothing since 24 Dec 2026, when the eyes' read was taken out ([eyes.md](eyes.md)). How the near face seems: `kind` `positive`, `negative` or `unsure`, and a `confidence` from 0 to 1. `from`: `fer_plus`, `blendshapes` or `expression` (the expression model on the NPU beside Blendshape V2), the reader that said it; without it, `fer_plus` (the one reader before it). `mood` (optional): `happy`, `sad`, `stressed`, `tired`, `focused` or `none`, said by the product's readers, with the expression read the mood the sitting's last seconds of reads name together (the eyes' `friend`, `none` until three reads); `kind` stays the read's own, happy `positive` and sad or stressed `negative`, tired, focused and none `unsure`. Stays on the lamp (`STAYS_ON_THE_LAMP`). With both readers on, a consumer that wants one takes the stream, not `latest`, and splits by `from`. No name, print or picture. Nothing reads it since `pai-mood` went (#1671, [eyes.md](eyes.md)) |
| `HumanDoingNow` | `humans/doing_now` | latest | 5 s while a face is in view, good for 15 s | What the person at the desk is doing now, as the lamp's own eyes read it (#10529, [eyes.md](eyes.md), "The activity read"): `doing`, `working`, `reading`, `eating`, `drinking`, `on_a_call`, `resting` or `none` (something else, or not sure), and `confidence`, 0 to 1 (the named kind's share of the seven, for `none` under the 0.35 line the largest share, or with the call cue the share of the last 20 s read speaking; `check` keeps it from 0 to 1). From Perception Encoder Core B16 (Apache-2.0) on the NPU and a linear head in pai-eyes, over the last 4 pictures; with `PAI_BUS=on` and `PAI_EYES_NPU`'s `,activity`, only while the seen-activity yes holds and a face is in view; nothing said without pai-npu's answer. Stays on the lamp (`STAYS_ON_THE_LAMP`); no skill reads it (`NEVER_READ`); nothing on the lamp reads it yet. No name, face or picture. `doing_now_topics()` lists it |
| `HumanDoing` | `humans/doing` | latest | 30 s while someone sits, each good for 90 s | What the person at the desk was last seen doing this sitting, from pictures sent to be labelled (#6543, cloud perception): `drank_s_ago`, `ate_s_ago`, `break_s_ago`, whole seconds since a drink, eating or a stretch was seen (with `PAI_SEEN_BREAK_IS_STANDING=on`, `break_s_ago` is since their return from a stand-up, and `last` is never `break`; seen.md); `last`, `drinking`, `eating`, `break` or `none` (nothing seen yet); `confidence`, 0 to 1, of the read behind `last` (0 with `none`). The three timers are always said: with nothing seen (or no frames going out), each counts from the desk arrival, so it is the sitting's length and a skill's `[[while]]` `above` on it still holds, as on the clock alone. Read a timer as "not seen doing it for at least this long". `seen` `{looked_s, watched_s, drank, ate, break}` (`watched_s`: of those seconds, how many its eyes were on them) (contract 0.314): which of the three were seen, so which count from a sighting, and for how long it has looked; absent until a picture was read since the count began, which is again after a stand-up. Only this sitting: begun again on `room/stood_up`. Never a raw label, a count or a name. Producer: `pai-seen` (`lamp_seen`), coming with #6543 phases 2 and 3; nothing publishes it yet. `doing_topics()` lists it |
| `DoingSeen` | `humans/doing_seen` | event | none | One activity newly seen (#6543): `what` (`drinking`, `eating` or `break`, never `none`) and its `confidence`, 0 to 1. Said once for each, for Policy and logs. It lasts 5 s (`DoingSeen::LASTS`, `expires_ms`), as `room/stood_up`. Producer: `pai-seen`, coming with #6543 phases 2 and 3. `doing_topics()` lists it |
| `HumanDoingMore` | `humans/doing_more` | latest | 30 s while someone sits, and at once when a burst's answer raises a count (#7401), each good for 90 s | The sitting's other timers (#6543), a topic of its own so a skill given `humans/doing` never receives them: `tired_s_ago` (a yawn, or a stretch of an arm or a leg, which still counts as a break on `humans/doing`), `tired_seen` (how many times tiredness was newly seen this sitting), `yawn_seen` with `yawn_s_ago` and `stretch_seen` with `stretch_s_ago` (#8123: a yawn and a stretch of an arm or a leg apart, each counted as `tired_seen` is; a burst that newly saw both counts only the surer; read as 0 when absent, from an older `pai-seen`), `drank_seen` and `ate_seen` (how many drinks and how much eating were newly seen this sitting: the sightings `humans/doing_seen` says, 0 before any), `desk_work_s_ago` with `desk_work`, a coarse kind (`computer`, `phone`, `reading`, `writing`, or `none` before any; never the raw label), `desk_s` (this sitting's desk-work time in seconds: the time between two bursts in a row that both saw desk work, each gap counted up to the burst period, 60 s, so a missed burst never counts a long gap; a burst without desk work ends the run; 0 before any; read as 0 when absent, from an older `pai-seen`), and `celebrate_seen` (how many times celebrating, clapping or applauding was newly seen this sitting, counted as `tired_seen` is, #7401; 0 before any; read as 0 when absent, from an older `pai-seen`, whose `celebrate_s_ago` is passed over). Each count is of a move newly seen: one seen in two bursts in a row that answered is one. Every field always said, each timer counting from the desk arrival until its kind is seen. None of them sets `HumanDoing`'s `last` or says `humans/doing_seen`; laughing, crying and singing are never said. A skill reads it only by naming it, the `seen_more` use the owner agrees to ([cloud.md](cloud.md)). Producer: `pai-seen`, only with `PAI_SEEN_MORE_DOINGS=on` (off, the topic is not declared); read by Tired glow and the four seen reactions (skills.md). `doing_topics()` lists it |
| `HumanPosture` | `humans/posture` | latest | 30 s while someone sits and the window holds at least 2 samples, each good for 90 s | How the person at the desk has sat over the current window (#6543): `window_s`, the time the window stands for, in every value said, at most 3600 (pai-seen's: the oldest kept sample's age plus 30 s, at most 60), `bad_share`, the share of its samples read as bad, 0 to 1, and `region`, the one most often bad: `neck`, `trunk`, `upper_arm`, `lower_arm` or `general` (bad by the overall RULA risk, `risk_level` 2 or more, with no one region high (the neck's subscore 3 or more, any other's 4 or more), or no bad sample yet; `none` until the owner's call of 27 Nov on #8377, read as nothing wrong, and still read as `general` by a typed reader so a value said before it keeps its meaning, never written; two paths are left uncovered across an update, each for at most one 90 s life of a value: a skill's predicates compare the raw text, so a kept `none` matches no region rule until the next value 30 s on, and an older typed reader refuses a new `general`; `wrist` is left out: the server fixes it at 1). Not said while the window holds fewer than 2 samples (frames not going out: the opt-in off, the slide shut, the server busy, no body found, the sitting just begun, a privacy or sleep wipe), so the topic runs out and a skill with `unknown = "holds_stale"` runs as it did; a `bad_share` of 0 is said only over at least 2 samples. pai-seen's window is its newest two samples, a check every 30 s, so it says `window_s` 60, a full minute (the owner, #8377). Never a picture or a keypoint. Producer: `pai-seen`, coming with #6543 phases 2 and 3. `doing_topics()` lists it |
| `Speech` | `voice/heard`, `voice/said` | event | none | What the lamp heard or said, as text for apps. In Software V3 `pai-bridge` derives these events from `hearing/line` and `voice/line`. Match a reply to a request by number when available. The bridge withholds words marked for care or harm and their replies. |
| `VoiceState` | `voice/state` | latest | 1 s | Resting, listening, thinking or speaking, `remark` while the words that sound answer nobody, and `holds` while something it has begun to say isn't over and doesn't sound: it is never resting then |
| `VoiceLink` | `voice/link` | latest | 1 s | Software V2 provider link. Ready, or unavailable with one of seven kinds of reason |
| `Online` | `robot/online` | latest | 1 s | `online` true, false or absent (nobody knows), `from` the part whose link said so, `down_for_s` while offline |
| `RelayNear` | `relay/near` | latest | 10 s / 30 s | Which of the relay's services have a nearer address now (contract 0.309): `read_us` (when the relay said so), and `chat`, `speech`, `listening`, each an `https` address, left out at the relay's own. From `pai-cloud` alone (`RelayNear::WRITERS`), as the relay's key goes there. No skill may read it (`pai-skills` `NEVER_READ`) |
| `RoomState` | `room/state` | latest | none | Unknown, quiet or busy; and `another_voice`, only where the second worker's one-face rule tracks it (`PAI_PERSON_SCOPE_ONE_FACE=on`): `false` when the conversation has shown no other person, `true` when it has, absent when nothing tracks it. The voice's reply scope needs it present and `false` |
| `VoiceTurn` | `voice/turn` | event | none | A turn's request and its verdict, `answered` or `held_back` as not said to the lamp (#1155). **Said and read by nobody in Brain v3:** `call/verdict` tells whether a line was the lamp's. It was the old voice's, and the policy's hello read it with `--hello-quiet to-the-lamp` ([policy.md](policy.md#the-quiet-counts-talk-to-the-lamp-1155)). `turn_topics()` lists it |
| `VoiceDecision` | `voice/decision` | event | none | What the lamp decided on a turn (#7267): `answered` with the functions it called (`tools`, names only, in name order, at most 8, each at most 40 bytes of lowercase letters, digits and `_`), `handed` with the task's number, the engine it goes to (always named, 1..32 lowercase letters, digits or `_`) and its `stage` (`prepared`, `started`, `declined`), `held_back`, or `error` with a short code name (`error`, at most 40 bytes of lowercase letters, digits and `_`). On any kind, `first_reply_ms` (words heard to the answer's first audio) and `host_request` (the earlier request this line steers or joins), when known. A request may have more than one: the latest per request wins, and a turn that handed work over ends as that hand-over (its tools and time added), never `answered`. Names and numbers only, never words, so always published with the bus. Said by the second voice; read by nobody. `turn_topics()` lists it |
| `VoiceExchange` | `voice/exchange` | event | none | A turn's exchange with the second voice's model (#9211), once the turn ends, for a turn the lamp answered or that failed on its way (never one held back or declined): `request`; `calls`, each tool called in the order called (at most 16, `EXCHANGE_MOST_CALLS`), its `name` (1..40 bytes of lowercase letters, digits and `_`) and, in the words copy only, its `args` and `result`; the stages as the session's `answer_stages` has them, `words_ms`, `cue_ms`, `chat_first_ms`, `first_answer_audio_ms`, each when known; and, in the words copy only, `sent` (round 1's person's line as sent to the model) and `reply` (the model's whole reply). Each piece of words is `{text, cut}`, at most 2,048 bytes (`EXCHANGE_MOST_BYTES`), cut on a whole character, `cut: true` when it was. On the bus it never carries words (`without_words()`). No skill may read it (`pai-skills` `NEVER_READ`). `turn_topics()` lists it |
| `VoiceRemarked` | `voice/remarked` | event | none | The request number of a held remark. No longer published (Brain v3: no reader). |
| `SaidLine` | `voice/line` | event | none | A line the lamp says, once, as it begins to play (a reply: once it has played out, `cut` when it was talked over or stopped, so its `text` is what the model wrote, not all of what was said; a recording `pai-setup` asks for, the two Wi-Fi lines, has `source: recording` and no `own`): its `text`, `by` (`lamp`, `computer` for a paired computer's word-for-word `say`, `skill`), `source` (`reply`, `exact`, `cached`, `recording`), the `app` that had it said (the computer's name or the skill's) and the `request` it answers. Nobody says `scope` now: absent means "not known", not that somebody else was there. The lamp's own words and the words it was made to say, never a person's (`voice/heard`). `cut` means the line may not have been said in full: a reply told cut can still have played whole when the playback had gaps, and its `text` is what the model wrote, so words the person never heard can reach a reader. `by` and `app` are what the asking process claimed on the say socket: a reader must not take them as proof of who asked (pai-control checks the id it sends against the pairing, and only tells a computer its own lines). `ask`, when present, is the Brain v3 ask the line says (`voice/say`'s call id, asked with a claim, contract 0.4): the voice ends that ask with its own end on `act/progress`, so pai-world's bridge tells none for the line (#11909). `own` (contract 0.124) names one of the voice's own lines, whose words no model and no skill gave: `turn_lost`, `offline`, `back_online`, `service_down`, `call_answered`, `no_words`, `stopped`, `make_let_go`, `reminder`, `care` (a line beside the answer it follows, with an empty `text`), `sleep`, `back`; a name this build doesn't know is read as `other`. `answers` is the id of the heard line it was said to, as in `voice/now`, on any reply too; absent when it answers none. The voice says it with `PAI_BUS=on`; read by pai-control for `lamp.said` to a computer holding the `speech` grant ([control.md](control.md)). A private read from a linked account keeps its ask ID and has empty `text`. `withheld` (contract 0.606, lamp only, absent otherwise): why no record and no list may have its words, as the mind said it with the piece |
| `VoiceCare` | `voice/care` | latest | 1 s | **Said by nobody in Brain v3:** `pai-mind` says that line itself, from its own copy (`crates/care`). It was the old voice's line with a place to turn, for words that may mean somebody might harm themselves: `line`, for the lamp's region and language; `follows`, it is said by itself right after the next answer; `said`, it said it a moment ago; `still`, the lamp keeps still for somebody (0.277); and `at_us`, when it was so. No words of a person's ([brain-v3-contract.md](brain-v3-contract.md), 0.186) |
| `VoiceNow` | `voice/now` | latest | 1 s / 3 s | Said by `pai-speak`: which line of a person's is being answered now: `answers`, the line's id on `hearing/line` (a note's, as `mind/hear` had it), or null, and `at_us`, when it was so. From when the line is settled as said to the lamp, before its answer is asked, until that answer is over or cut, or none comes. `owed` while there is none of it yet (contract 0.386). `silent` while it stands still as somebody speaks, and `heard`, how many of its characters were heard by then (contract 0.405). No words ([brain-v3-contract.md](brain-v3-contract.md), 0.120) |
| `VoicePhrase` | `voice/phrase` | event | none | When a marked phrase of the lamp's words starts to play, or that those words have ended: `of` (the line answered), then `mark` (the phrase's id, as `voice/say` gave it) or `ended` (`done`, `cut`), never both, and `at_us`, the speaker's time, told at most 250 ms ahead. No words. The voice says it with `PAI_BUS=on`, only for words with a mark; `pai-act` is to read it ([brain-v3-contract.md](brain-v3-contract.md)) |
| `VoiceSaying` | `voice/saying` | event | none | For automatic account reads, `private_read: true` limits the words to local echo detection. The call judge discards them before storing or quoting the piece. Absent otherwise. A piece of what `pai-speak` says, most often a sentence, and where it lies in the ask's sound: `of` (the ask), `at` (the characters of its words before it), `words`, and the samples `from` and `to`, as `speaker/played` counts them; `to` once all its sound has come. Said before any of it is heard. Said again with the same `at` and a new `from` when its sentence is begun once more, as somebody spoke in the middle of it (contract 0.476). Read by `pai-stop` and `pai-name`. It stays on the lamp ([brain-v3-contract.md](brain-v3-contract.md), 0.286) |
| `VoiceSentence` | `voice/sentence` | event | none | Where a piece of the lamp's words, most often a sentence, lies in its answer's sound: `request`, `at` (the characters of the answer's words before it) and `characters` (its own), `from_ms`, and `to_ms` once all its sound has come. No words. The voice says it with `PAI_BUS=on`; read by `pai-stop` and `pai-name` ([brain-v3-contract.md](brain-v3-contract.md), 0.236) |
| `VoiceTone` | `voice/tone` | event | none | A line's request, its arousal (calm -1 to lively +1) and how sure, from its prosody against the person's baseline, and its words' valence (down -1 to glad +1) when a word says it. Retained for compatibility. The voice no longer publishes it. `tone_topics()` lists it |
| `RoomPresence` | `room/presence` | latest | 1 s, each good for 3 s | Whether anyone is at the lamp (#1677, [presence.md](presence.md)): `someone`, a face seen within 20 s (`RoomPresence::SOMEONE_WITHIN_S`), held so a reader that acts on a leaving stays calm through a glance away, or a sure body in view holding them since; but once the eyes' body runs have looked and found nobody (`away::Away::body_run`), nobody sooner, by what showed someone last (`away::Away::seen_empty_ends`): 3.5 s after a face with no sure body seen after it, 5 s after a sure body seen after the face, and only at 20 s after a body that held them alone for 3 s or in a dark picture; and a reader that acts on a leaving takes nobody only once `nobody_s` is 20 or more after someone (`HeldPresence` in Rust); `someone_now`, the same within 5 s only (`RoomPresence::NOW_WITHIN_S`), whether someone is there now (the presence goal's reading; never true while `someone` is false; absent from an older eyes'); and `nobody_s`, how long nobody has been there in whole seconds (0 while someone is), from the last face or body holding them or from when the eyes began looking; and `by`, while someone is, what last showed it (`face`; `voice` from an older eyes' alone; absent otherwise). It is sight alone: who said something to the lamp from out of its picture is in `world/state`'s `here` (contract 0.324). A face counts only when the detector is at least 0.70 sure of it or it is at least 0.10 of the picture tall by its own height, before the picture's edge cuts it (`away::face_counts`). Said by the eyes with `PAI_PRESENCE=on`, once a second while they look and at once when `someone` or `someone_now` changes; nothing while they are not looking, so no fresh value is not known, never nobody. Read through `HeldPresence` (20 s) by pai-skills (Light out when you leave, Who was here, made skills, Keep watch), pai-seen and pai-world, as said by pai-body's fold and peek ([presence.md](presence.md); Messages, #1673, reads none). `presence_topics()` lists it. `seen_empty` (contract 0.390), with nobody there: the place was looked at for 20 s and no body is in it; left out when that isn't known |
| `WorldState` | `world/state` | latest | 1 s, each good for 3 s | One snapshot of the moment from pai-world ([world.md](world.md), #9154): `people_in_view`, `known_in_view` (a count, never who, never more than `people_in_view`) and `facing_lamp`; `someone_talking`, `talking_to` (`lamp`, `each_other` or `unknown`) and `voices_recent` (0, 1 or 2); `lamp_last_spoke_ms_ago` and `lamp_last_spoke_kind` (`answer`, `reminder`, `greeting` or `other`), both absent until it has spoken; `conversation_open` and `window_left_ms` (the voice's 20 s window, after answers and after its own reminders); `tasks_running`; `privacy` (`open`, `closed` or `unknown`, never guessed open); `muted`; `quiet_hours`; `room`; `at_ms` and `seq`. Counts and states only: no field is text |
| `RoomActivity` | `room/activity` | latest | 1 s, each good for 3 s | What the face at the desk shows, against the person's own sitting (#1678, [eyes.md](eyes.md#what-the-person-at-the-desk-is-doing-pai_activityon-1678)): `state` (`away`, `at_desk`, `leaning_in`, `head_down`; `leaning_back` and `sitting_low` were dropped after lamp-75c9's sitting), `for_s`, how long it has held, `sitting_s`, the sitting's length (0 while away), and `baseline`, whether the sitting's first two minutes are in (without it only `away` or `at_desk`). `yawns`, this sitting's yawns, added 2026-10-27, optional and left out at 0 (#3709; always 0 now: the eyes no longer count yawns, `PAI_EYES_YAWN` was deleted). `left_by` (`left`, `right`; contract 0.372), while `away`: the side they left by, when the eyes saw them stand up and go and no face has sat there since. Said by the eyes with `PAI_ACTIVITY=on`; nothing while they are not looking. Read by Stretch break. `activity_topics()` lists it |
| `StoodUp` | `room/stood_up` | event | none | Someone at the desk stood up and left (#1678): `sitting_s`, the sitting they left, and `side` (`left` or `right`, the side of the picture they were last seen at; added 2026-10-20, optional, left out near the middle). It lasts 5 s (`StoodUp::LASTS`, `expires_ms`), so a reader that keeps the newest value lets it go and the next departure starts anew. Said once by the eyes with `PAI_ACTIVITY=on`. For a reader that watches them go (#1669). `activity_topics()` lists it |
| `Light` | `light/command`, `light/state`, `light/test`, `light/drawn` | latest | 1 s | `Light::TOPICS` names the first two; `light/test` is the self-test's (`pai_selftest::ring::TEST_TOPIC`) and `light/drawn` the ring's drawn light. On or off, one of ten colours by name, a level from 1 to 5; `Light::TINTS` is each colour as the ring draws it, which `pai-cloud` also tells the app ([cloud.md](cloud.md)) |
| `Diagnostic` | `diagnostics` | event | 1 s | Health level: ok, warn, error or stale, a name, a message, a few keys and values |
| `Health` | `robot/health` | latest | 5 s, means nothing after 15 s | How the whole lamp is: the worst level, one sentence, every part that has reported with its level, message and age, worst first, and the parts that are expected and never reported |
| `BoardState` | `board/state` | latest | 5 s, means nothing after 15 s | The computer's numbers: each temperature by sensor (°C), load per processor, memory in use and disk free as fractions, uptime, and the Wi-Fi signal and whether the clock is set if they could be asked |
| `BoardHeat` | `board/heat` | latest | 5 s, means nothing after 15 s | How hot the board is for the work that can wait (#7879, [health.md](health.md#the-boards-heat)): `level` (`ok`, `warm` or `hot`, with hysteresis), `zone` (the hotter processor zone), its temperature `c` and `trip_c`, where that zone's board slows itself down (its second passive trip point, or 90). Said by pai-health from each reading of the board, always, as data; no part reads it yet. A reader with none, one run out or one that fails `check()` takes the board for ok. `heat_topics()` lists it, apart from the first topics |
| `NameHeard` | `name/heard` | event | none | Something like the lamp's name was heard in what its microphone hears (contract 0.342): `hearing`, which one it is, `score`, how sure `pai-name` is, from 0 to 1, how many milliseconds before this was sent the sound was that it is so sure of, `rising` while it is still being said, and `greeted`, whether it was a greeting with the name, where the listener can tell (0.570). One hearing is told from its first sign, again each time it is surer, and once more when it is over, with 0 if a closer look has turned it down (0.570). A sign, never proof: who reads it decides what is sure enough ([name.md](name.md)) |
| `StopHeard` | `stop/heard` | event | none | A stop word heard in what the microphone hears, by `pai-stop` alone (`WRITERS`): `score` when it reached the bar, 0 to 1, `ago_ms`, how long before this was sent, `word_us` (0.338), when that was on the sound's own clock, which names the word, `word` (`stop` or `pause`), absent when the listener can't tell which, and `over` (0.308: `words`, `move`, what the lamp was at as it was heard; absent: neither). Read by `pai-gate`, which holds the motors by it, and `pai-mind`. A sign, never proof ([stop-word.md](stop-word.md)) |
| `StopLooked` | `stop/looked` | event | none | What the stop model makes of a hint over the lamp's own voice, looked at twice (0.551), by `pai-stop` alone (`WRITERS`), once for each score of 0.3 and more: `word_us`, when the hint came, on the sound's own clock; `heard`, how sure the model is of a word in the second before it, in `mic2/over_voice`; `alone`, the same without what the speaker was given; each 0 to 1. `sure()` is both together. `stop/heard` of the same word comes with it or up to a second later, or never. What the sound tells, no verdict: "stopped" sounds nearly the same. In the record alone for now, read by nobody |
| `ShutdownRequest` | `robot/shutdown_request` | event | none, lasting 2 s | Turn the lamp off (#3697): `stamp` (the asker's boot clock), `source` (`button` from `controls`, the only one: the app asks through setup's change helper) and `reason`. Only `pai-setup watch-reset` acts on it, with `PAI_SHUTDOWN=on`, through `ShutdownRequest::accept`: from its source's own publisher, this boot's clock, under 2 s old ([shutdown.md](shutdown.md#the-request)). `shutdown_topics()` lists it |
| `Pause` | `robot/pause` | latest | none | Whether the lamp is paused, as `pai-keeper pause` or `resume` last said; kept until the next, read with `latest` by each part that honours it ([keeper.md](keeper.md), "Named states and the pause") |
| `StandAsked` | `body/stand_asked` | latest | none | The stand last asked for, by voice or an app, or by a `stand` asked of `pai-act`: `share`, 1 to 100 percent of the lamp's own stand (`StandAsked::check`), and `person`, the one a person asked for (contract 0.222: 100 while nobody did; absent, `share` is theirs); kept until the next or until the bus is made again at power-up. The newest ask wins, whoever sent it: an app's height is no hold (#4135). While an app holds the body through `pai-control`, or its own move through `pai-bridge` plays, the height stays as it is, and the newest ask is taken once that ends. A hold ends when the app lets go or stops renewing it, at "stop", at a hand on the head, and when the lamp is paused, private or asleep, among others. Read by pai-body with the asked stand in place of `--stand-share` ([body.md](body.md), "A stand asked by voice"). `body_topics()` lists it |
| `UpdateStatus` | `update/status` | latest | every 60 s, lasting 180 s | What lamp-update is doing and last did: the running build, `now` (`idle`, `checking`, `fetching`, `switching`, `watching`, `restoring`) and the last round's outcome by name, build and time, with no reason text; for a round that refused, failed, rolled back, was unreachable or found no quiet moment, a fixed name for where it stopped (`reason`, `UpdateResult::REASONS`: the phase it was in, or `models`), for a refused, unreachable or no-quiet-moment round, `detail`, a fixed name for what stopped it (`UpdateResult::DETAILS`, [updates.md](updates.md#why-a-round-was-refused)), and when the round began (`started_at_unix_ms`); `reason` and `started_at_unix_ms` are both absent for a round that ended before its first phase and for a value read back from the records at start; while a round runs, `round` (`UpdateRound`, #5473): when the round and its current phase began, and the build it goes to once read (`target`), absent when `idle`; `engines` (#6240): the lamp's agents by name (`hermes`, and `openclaw` while its install record is there), each an `EngineInstall` (`state` one of `EngineInstall::STATES`, `version` with `installed`, `reason` with `failed`, one of `EngineInstall::REASONS`, `at_unix_ms` the install record's), absent with the switch off; `refused` (`UpdateRefused`, #6266): the newest refused build newer than the one running, `{sequence, reason, at_unix_ms}`, `reason` one of `UpdateRefused::REASONS` (`cut_short`, `held`, `part_unwell`, `other`) and never the text, absent when none is; `hardware` (`Hardware`, #12846): `{hat, body, hat_from, sound_cards?}`, fixed words only, passed on by pai-cloud and read by no decision ([updates.md](updates.md#the-lamps-hardware)), absent from a lamp-update that does not say it; said at each phase by a round that acts, read by pai-cloud for the app (#2194, [cloud.md](cloud.md)) |
| `UpdateCheck` | `update/check` | event | none | The app's Check for update (#4153, [cloud.md](cloud.md)): `{}`, or `{"retry": SEQUENCE}` when the owner retries a refused build (#6266): `serve` drops that refusal (if it is one) before the round. Said once by pai-cloud for each `update.check` it takes, at most once a minute (`UpdateCheck::AGAIN_AFTER`); read by `lamp-update serve --apply on` between rounds, whose next round then starts at once with all its own rules. A check that came during a round is dropped, and `serve` too takes at most one a minute. Nothing is kept, so a lamp-update that starts later reads no old one; an older lamp-update never subscribes ([updates.md](updates.md)) |
| `EngineInstallAsk` | `update/engine_install` | event | none | The app's install of a missing agent (#6240, [cloud.md](cloud.md), "The lamp's agents"): `{"engine": "hermes"}`. Said once by pai-cloud for each `engines.install` it takes (with the agent `not_installed` or `failed` in `update/status`), at most once a minute (`EngineInstallAsk::AGAIN_AFTER`); read by `lamp-update serve --apply on` beside `update/check`: a tap for Hermes, on and missing or failed, ends the wait between rounds and lets the next round start its install past the quiet stretch and clock windows; any other is dropped with a journal line. Nothing is kept, so a lamp-update that starts later reads no old one |
| `AirState` | `air/state` | latest | 5 s | The air at the lamp's sensor, from pai-air ([air.md](air.md)): particles under 1, 2.5, 4 and 10 µm (µg/m³), humidity and temperature inside the base (warmed by the lamp, not the room's), fine dust by PM2.5 (`dust` and `pm2_5_times_dust_mark`), carbon dioxide (ppm) and stuffiness by CO₂ alone (`feel`) |
| `SelfTest` | `robot/selftest` | latest | none | The self-test's newest run, kept until the next ([selftest.md](selftest.md)) |
| `SpeakerCheckRequest` | `selftest/speaker/request` | event | none, lasting 10 s | pai-selftest asks `pai-sound` for its speaker check: an `id` the answer repeats and the `occasion`, `factory` or `on_demand` ([speaker-check.md](speaker-check.md)) |
| `SpeakerCheck` | `selftest/speaker` | latest | none | The voice's answer: what its microphone made of the lamp's own last speaking turn; nothing is played ([speaker-check.md](speaker-check.md)) |
| `Hand` | `body/hand` | latest | 1 s | Whether a hand is pushing the lamp now, as the body feels it (`pushed`), and when that push began on the body's own clock (`since_us`, 0 when not pushed); `wanted`, left out otherwise: the body can't get into its place by itself and waits for a hand; said with every step pai-body passes on the bus, every 80 ms ([body.md](body.md), "A hand on the bus") |
| `BodyGesture` | `body/gesture` | event | none | What became of one of the body's gestures: its `name` (the clip's, the body's own `idle` and shifts included) and `state`, `began`, `over` (played out, replaced, or the run stopped) or `dropped` (asked and dropped before it began, the anti-tip rule's refusal and #1239's `busy` and `held by a hand` included, or ended as it played: for a higher ask, for the arm's own way up or down, or let go because a joint could not keep up, so no `over` follows). Said by pai-body with `PAI_BUS=on` where its journal says the same ([body.md](body.md), "On the bus"). Under `pai-body --arbitration on` (#940), a drop or an end also carries optional `source` (whose it was), `why` (the journal's reason) and `by` (who holds the body instead, a skill or the conversation that named itself), each left out when not known, so the message is unchanged without the switch. A move refused as it was read (`dropped`, why `dropped: a move this body cannot play: …`, #8999) also carries optional `mark`, its datagram's FNV-1a hash as 16 hex digits (`pai_body::moves::mark`), with or without the switch, so pai-control knows which of its sends it was. Read-only. `body_topics()` lists it |
| `VoiceMute` | `voice/mute`, `gate/muted` | latest | 1 s, each good for 3 s | Whether the voice's software mute is on (`muted`), and why: `reason: "sleep"` when a hold (the head's, the button's or the base's, #9036) or a spoken "go to sleep" put the lamp to sleep, absent for the restart guard's or an older build's mute (#711). Only while muted, `muted_by` (#4332) says who or what muted it: `sleep`, `button` (a mute with no reason an older build's hold left; since #9036 a hold is a `sleep`), `restart_guard` (kept for older readers; no voice says it since #9961, as no start restores the guard's mute) or `unreadable` (a record read as muted because the voice couldn't trust it); `pai-cloud`'s `mic.get` passes it on. It's a field, not new `reason`s: a `reason` an older reader doesn't know fails its parse, a field it doesn't know is skipped, and a voice before it says none. `control: true`, only while muted, when a paired computer holds a mute through pai-control (`listen.set false`), alone (then with no `muted_by`: an older reader reads the mute as it always was) or beside the person's; for the same reason a field and not a `muted_by` value, which an older reader would refuse. Said by the voice with `PAI_HEAD_TOUCH=on` and `--controls-mute`, when it changes and every second; Expression's `--head-touch` sleeps from it. `mute_topics()` lists it. Not the physical slide. **`gate/muted`** is the same said by `pai-gate`: the mute as it stands, asked on `gate/mute` or followed from `voice/mute`, and what every other reader goes by. Older voices may send `hears_name: true` only while asleep. The current voice omits it (false). |
| `LightRequest` | `light/request` | event | none | A light asked for that lapses (#940, [skills.md](skills.md)): a `claim` (`source`, a part or `skill:<name>`; `priority`, one of `idle`, `skill`, `conversation`, `safety`, `person`, in the order they give way; the asker's `clock_id` and `until_us`, at most 30 s ahead, renewed by asking again) and the `light`, and an optional `pattern` (#940 item 3: `kind` `breathe`, `candle`, `pulse` or the lamp's own `circle` (contract 0.264); `period_ms`, 4–12 s for a breath, 1–4 s for a candle's wander, 3–6 s for a pulse's way around, 1–2 s for a circle's; `low`, a breath's floor from 1 to under the light's level, which is the top, unused by a candle, which dips at most a fifth under its level and only at level 3 and up, and by a pulse, which rises over it, at level 2 and up; none for a light that is off), and an optional `fade_ms` (#1677: 1 to 60 s, how slowly the ring rests into the light, as a light going out when nobody is there fades; none, its own quick ease). The ring shows the highest-priority request that holds, the newest claim of equal priority (a renewal keeps its place), and the person's lasting `light/command` once none does, with `PAI_LIGHT_REQUESTS=on` ([ring-choreography.md](ring-choreography.md), "The lamp's own light"). `arbitration_topics()` lists it; optional `pixels`, the ring's 32 pixels as `[red, green, blue]` 0–255, which the ring draws at rest as given under its channel ceiling in place of `light`'s colour, with no pattern (a paired computer's `light` with `rgb` or `pixels`, [control.md](control.md)). A reader without them shows `light`; optional `id` and `cause` (contract 0.23): an ask with an `id` ends with one end on `act/progress`, and a renewal keeps it. The ring doesn't tell those yet |
| `LightShow` | `light/show` | latest | 1 s, good for 3 s | What the ring shows at rest, as `pai-light` settled it ([light.md](light.md)): `person`, the person's own light, with `person_at_ms`, when they asked for it (both absent while nobody has asked since the lamp started), and `request`, the one `LightRequest` shown over it while its claim holds, with `taken_at_us`, when it was last taken. Past its 3 s a request in it is shown no longer (contract 0.28) |
| `LightOutranked` | `light/outranked` | event | none | A light asked for on `light/request` that the ring holds but doesn't show: its `source` (the hidden request's `claim.source`) and `by`, the `claim.source` shown over it or `person` for the person's own light (#940). Said when it is taken hidden, when it loses its place and when what is over it changes, and again after each renewal while it stays hidden. The asker keeps its claim, which is shown by itself once what is over it lapses; nothing is said for what hides every request alike (the privacy switch, a turn's face, a self-test) ([ring-choreography.md](ring-choreography.md), "The lamp's own light"). `arbitration_topics()` lists it |
| `RingMark` | `light/mark` | event | none | A computer seeing or hearing through the lamp (pai-control's camera or its microphone): a `claim` (its asker as `source`, the boot's clock, `until_us` at most 3 s ahead), `kind` (`camera` or `microphone`) and `blink` for a snapshot. The ring draws one small steady red dot over whatever it shows, a turn's face included, until the claim lapses ([control.md](control.md), "The camera"). `arbitration_topics()` lists it |
| `RingMarkDrawn` | `light/mark_drawn` | event | none | The ring drew an asker's mark: its `source` (as the mark's claim named it), the boot's `clock_id` and `at_us`, said for each asker whose mark was in a frame the ring showed, at most every 250 ms each. The kit's bridge and `pai-seen` send a frame only within 1 s of one for their mark; `pai-control` does not read it ([control.md](control.md), "The camera"). `arbitration_topics()` lists it |
| `LightSign` | `light/sign` | latest | 1 s, good for 3 s | What the ring shows over the light, told by the program that draws once the ring took the frame: `what`, the reason, by whoever chose to show it; `since_us`; `looks`, how it was drawn; and `of`, the ask it came of. All absent: the ring shows the light itself ([contract/0.487.md](contract/0.487.md)). `arbitration_topics()` lists it |
| `LightReached` | `light/reached` | event | none | A light asked for on `light/request` that the ring has shown on resting frames for 350 ms, said then and again after each renewal while it is shown: its `source` (the request's `claim.source`) and the `light` (#1146). Nothing is said inside a turn, whose face never shows the lamp's light, nor for a light never shown that long ([ring-choreography.md](ring-choreography.md), "The lamp's own light"). `arbitration_topics()` lists it |
| `Rules` | `memory/rules` | latest | none | What the people at the lamp asked of it from then on, as a count (contract [0.263](contract/0.263.md)): `rules`, how many of the room's wishes hold. `person` is always `everyone`. In `quiet`, `quiet_mornings`, `hello`, `news` (`Unprompted`) and `keep_light_on`, which stay for released programs, `false`, null or absent means "not known", not that nobody asked: what was asked is told to the talk and the stream in its words, and to no program. `no_start` (contract [0.502](contract/0.502.md)): somebody's wish that it doesn't start at noises holds, whoever's it is; the start's head and ring and the thinking go by it. Said by `pai-memory` at its start and whenever a wish is kept, taken back, forgotten or ends; kept until the next. Never a wish's words |
| `ServiceCall` | `memory/forget_calls` | event | none | One completed request on the restricted forget socket. Monotonic `started_us`, `duration_us` through the reply write attempt, and `result` (0 success, 1 refusal, 2 storage error, 3 reply write failed). No request or reply data. |
| `MemoryForgot` | `memory/forgot` | event | none | Memory has forgotten everything it kept under a person, asked by the app or by voice: the person's id only, or none for every person ([memory.md](memory.md#forgets-told-on-the-bus-memoryforgot)). Said by memory with `--bus-root`, after the asker's answer; read by the second route for conversation summaries. `check()` takes memory's own ids only (`p-…`, its `r-…` twin, `everyone`), never another slug, which could be a name. `memory_topics()` lists it |
| `MemoryForgotOne` | `memory/forgot_one` | event | none | Memory was asked to forget one thing (`forget_about`) and is done, found or not (0.108, 0.493). Empty or the opaque `{forgot}` mark, never the subject. The thinking keeps unrelated descriptions on a verified private handoff. The talk lets go of the earlier conversation. `memory_topics()` lists it |
| `MemoryPages` | `memory/pages` | latest | 1 s / none | How often each of memory's pages was written since memory started (contract 0.115): `run`, `pages` (`person`, `yesterday`, `today`, `place`, `self`, `learned`, `moments`, and `asked`, what was asked of the lamp from then on (0.263): whole numbers), `forgot`, a mark that is another one after each forget and the same after a restart, and `at_us`, when one last changed. Never a word or a name. Said by memory with `--bus-root` on a change and each second; `pai-thought` asks `memory/page` again when one it holds moved |
| `MemoryToday` | `memory/today` | latest | none / none | Today's page and what the room asked of the lamp (contract 0.150): `day` (`YYYY-MM-DD`), `text`, at most 8 KiB, its newest lines when longer, `asked`, each `{id, text}`, and `forgot`, the newest forget's mark, as `MemoryPages` has it. Said by memory on a change; on the lamp only |
| `MemoryWeek` | `memory/week` | latest | none / none | The lamp's own pages of the seven days before today that have one (contract 0.150): `days`, each `{day, text}`, oldest first, at most 8 KiB together, and `forgot`, the newest forget's mark. Said by memory on a change; on the lamp only |
| `MemoryOfPerson` | `memory/people/<person>` | latest | none / none | What is known of one person (contract 0.150): `name` when memory has it, `about`, at most 60 lines and 2 KiB, `week` (`from`, `to`, `text`), `asked`, and `forgot`, the newest forget's mark. Since contract 0.245 also `owner`, and `last`, at most 6 of the newest lines between them and the lamp, each with `left` when they left there what the lamp had asked in it (0.527). Said by memory on a change, emptied by a forget; on the lamp only |
| `SkillsChanged` | `skills/changed` | latest | 1 s / none | The skills on the lamp changed: one was added, changed, removed, or turned on or off (contract 0.115): `run`, `n` and `at_us`. Never which. Said by `pai-skills` on a change and each second; `pai-thought` asks for the list again, and `pai-mind` lets go the briefs it kept |
| `SkillsWaiting` | `control/skills_waiting` | latest | none / none | The skills that wanted to start by themselves and wait for their owner's yes, whose owner hasn't heard the question yet (contract 0.385): `skills: [{skill, sha256}]`, the files each has now. Kept by `pai-control`; read by `pai-mind`, which asks. It stays on the lamp |
| `Decision` | `policy/decisions` | event | none | What became of each request to act, one for each request's turn: `about` is `impulse` and `choice` is `go`, `wait` or `dropped`, with the fields of `ImpulseDecision` beside them. The older decisions, `attention`, `progress` and `hello`, don't come any more, nor what only they had: `request`, `task`, `arrival`, `ask`, `proposal` and the model's `answers`. Not what was heard |

The kind and the period are the table of first topics in [bus.md](bus.md)
read as declarations. A stream is `event` and a latched topic `latest`. "How
often" is the period, and where that table gives two rates the slower is
declared, because a period is a promise. "With each look", "with each thing
said" and "when it changes" promise none. No lifespan is declared: the table
has none. A topic that promises no period and can be silent for longer than
the bus's lease needs its publisher to call `alive()`.

`policy/decisions`, `robot/health`, `board/state` and `name/heard` were
added after that table was written and are not in it: this table is where
they are listed. `robot/pause` is not one of the first topics either:
`keeper_topics()` lists it, and `declaration_of()` recognizes it. Nor is
`memory/rules`, `memory/forget_calls`, `memory/forgot` or `memory/forgot_one`: `memory_topics()` lists them; nor `memory/pages` or `skills/changed`, which `changed_topics()` lists; nor `stop/heard`, which `stop_topics()` lists; nor `stop/looked`, which `stop_looked_topics()` lists; nor `mic2/sleep_audio`, which `sleep_audio_topics()` lists; nor `speaker/audio`, `speaker/play` and `speaker/played`, which `speaker_audio_topics()` lists.
`first_topics()` has them with the others. `robot/health` and
`board/state` are the only first topics with a lifespan: a kept report of
how things are must not outlive whoever wrote it. Many later topics declare
one too, each in its row.

`Level::rank()` orders the four levels for a reader: ok, stale, warn,
error. A part never says of itself that it is stale; whoever writes
`robot/health` says it of a part not heard from.

## Optional operational logs

`Log` and `LogLevel` are re-exported from their single definition in
`pai_bus::logging`. `logging_topics()` registers `logs` as
`pai_msgs/Log`, version 1, event, with no period or lifespan. The existing
seventeen-topic `first_topics()` catalogue is unchanged.

`Log` carries `part`, `level`, `code`, `message`, `attempt` and
`created_unix_ms`. The part follows the bus source-name rule; code is
`[a-z][a-z0-9_.-]{0,63}`; message is at most 512 UTF-8 bytes. Levels are
`debug`, `info`, `warn`, `error`, `fatal`, in increasing order. These are
operational severities, not the `Level` used by `Diagnostic`.
`attempt` is a positive admission-attempt count belonging to that logger
instance, including attempts rejected before publication. `created_unix_ms`
is admission wall time, not the bus's publication wall time. Unknown fields
are ignored; required fields and known enum values remain mandatory.

`Log::check()` checks the payload. `Log::from_message()` additionally requires
the exact topic/type, event kind, JSON encoding, payload at most 4 KiB, and a
part matching the header source. The logger is opt-in and the message contains
no automatic runtime instrumentation. See [logging](logging.md) for use,
bounded admission, terminal rendering, privacy and persistence limitations.

## Optional expression contracts

Expression's additive types live in `src/expression.rs` and are re-exported
at the crate root. Their new topics do not change any existing type:

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `VoiceTiming` | `voice/timing` | latest | 100 / 500 ms | Explicit voice session/turn/readiness and scheduled/terminal edges |
| `PersonActivity` | `voice/activity` | latest | 100 / 300 ms | Actual admitted human speech or pause, with session and turn |
| `VoicePlayout` | `voice/playout` | event | 20 / 200 ms | Committed speaker interval and its level, with cancellation identity |
| `VoiceProgress` | `voice/progress` | latest | 100 / 500 ms | Optional complete timing heartbeat with a positive audio generation and explicit resumable hold, and, for the ring of light (`RingTurn`, contract 0.23), the optional `face` it shows, `offline`, `hidden`, `tapped` and a gesture's `accent` ([brain-v3-contract.md](brain-v3-contract.md), "What the ring of light shows") |
| `VoiceSound` | `voice/sound` | event | 20 / 200 ms | Optional committed playout interval belonging to one matching audio generation |
| `VoiceLevel` | `voice/level` | latest | 20 / 250 ms | How loud the voice in play is, 0 to 255, for the ring of light's face alone (contract 0.23): the person's while listened to, the lamp's own while it speaks. Only while a face shows, and never with the microphone muted. Stays on the lamp, and no skill reads it. Nothing says it yet |
| `ExpressionBody` | `expression/body` | latest | 20 / 200 ms | Relative radian offsets, hold or a normalized calibrated-owner gaze request |
| `ExpressionLight` | `expression/light` | latest | 20 / 200 ms | No longer published (Brain v3: no program read it); `pai-expression` still plans it. Face and brightness multiplier preserving the lasting `Light` setting |
| `ExpressionState` | `expression/state` | latest | 200 / 500 ms | Planned behaviors, shadow/enabled status, missing facts and warnings, and `mood` (`Mood`), what the lamp feels: `{energy, warmth, breath, felt}` ([mood.md](mood.md)). `mood.felt` never reaches a client: the bridge takes it out of every state it sends (#1671) |
| `ExpressionRestRequest` | `expression/rest_request` | event | 1,000 / 500 ms | Skills' leased rest, wake or cancel intent, bound to the host clock, publisher, Expression session and episode |
| `ExpressionRestState` | `expression/rest_state` | latest | 200 / 500 ms | Expression's correlated planning receipt: idle, resting, waking, completed, cancelled or refused, a refusal with its optional `reason` (at most 160 bytes, absent otherwise) |
| `ExpressionSleepClaim` | `expression/sleep_claim` | latest | 60,000 / 180,000 ms | Said and read by no program since Mood says when the lamp sleeps ([alive.md](alive.md#one-sleep-rule)); to be taken out |

`ClockStamp` identifies the host boot and shared `CLOCK_MONOTONIC` time in
microseconds. It is distinct from the bus header's private `at_us`.
`ExpressionLease` identifies both the planner and Voice sessions, request,
turn, increasing sequence and an apply/expiry interval of at most 200 ms.
`valid_at()` checks the stateless clock/expiry part of the consumer gate;
the actuator owner must also fence prior sessions/turns/sequences and enforce
privacy and safety. The optional `resumable_voice` catalogue setting chooses
the complete `VoiceProgress`/`VoiceSound` pair instead of
`VoiceTiming`/`VoicePlayout`; mixing the two cannot refresh a held turn or
restore its old sound. `PersonActivity` remains shared. The wrappers flatten
the existing timing/playout fields into their JSON object, adding required
`audio_generation` and, for progress, `held`. A hold advances the generation
after the owner discards old sound and unpublished observations; resumption
keeps that generation. Terminal retirement and freshness still take priority.
New generation messages require First's Voice publisher integration; this
task changes no hardware owner. See
[Expression](expression.md) for exact integration and evidence limits.

The rest contracts are included in `expression_topics()`. Admission or lease
extension requires an original observation fresh within 500 ms, and a lease
is at most three seconds. A stale, unexpired same-episode Rest renewal may
be discarded while the prior lease and receipt stay unchanged; it adds no
time. A new receipt is not a renewal of its request. A completed
receipt reports planning completion, not physical movement. The rest
request, receipt, nested echoed request and clock stamps follow the common
additive-field rule above. Unknown `op` or `phase` values are refused;
required identities, clocks and lease bounds are still checked. See
[Bedtime and Morning](bedtime-morning.md) for the default-off switches and
owner cancellation rules.

## Optional output restrictions

`output_caps_topics()` adds one complete Actions snapshot:

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `OutputCaps` | `output/caps` | latest | 1,000 / 3,000 ms | Actions session, persisted revision and up to eight source-owned light/volume ceilings |

The snapshot, nested `OutputCap` entries and clock stamp accept additive
fields. Required fields, scalar bounds, identities, duplicate sources,
envelope identity and freshness remain checked. Snapshot freshness controls
admission, not a restriction's lifetime: a missing heartbeat cannot release
an accepted ceiling. Unknown wall time retains restrictions; a newer valid
complete snapshot may explicitly release them. A ceiling grants no output
authority and combines with other ceilings by minimum. Actions' private
`caps_put`, `caps_remove` and `caps_get` socket commands retain their separate
strict schemas, including rejection of unknown fields and operations. See
[Bedtime and Morning](bedtime-morning.md) for clock and consumer limits.

## Optional controls contracts

Controls' additive types live in `src/controls.rs` and are re-exported at the
crate root. They do not change the original topic catalogue:

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `ControlGesture` | `controls/gesture` | event | none / 500 ms | Original release time, duration, source and gesture, with an explicit Stop, SoftwareMute or Pet intent and shadow/enabled status |
| `ControlsState` | `controls/state` | latest | 100 / 300 ms | Input freshness/fault, button holds, head/base status and independently retained latest Stop and SoftwareMute requests (the hold's wire name; since #9036 the voice takes it as sleep) |

Both use `ClockStamp` for shared host monotonic time and boot identity, plus a
Controls process `session_id`. A gesture's sequence identifies the same request
on both topics; renewing state preserves that request's original stamp instead
of refreshing it. The retained fields cannot hide a Stop behind later petting.
`ready` reports fresh input observations, not Voice readiness or applied mute.

`ControlGesture::fresh_at()` checks shape, enabled status, clock and the 500 ms
publication-age limit; Stop also expires 500 ms after its original release.
The owner must additionally fence publisher/session changes, deduplicate
requests, and apply its own privacy and safety rules. `SoftwareMute` requests
a lasting software inhibit; neither Stop nor any gesture permits reopening.
An owner that accepts it retains the inhibit independently of message expiry
or Controls restart. Physical capture permission stays with Voice. These are typed
handoff contracts; see [Controls](controls.md) for the consumer obligations and
[service privacy](service-privacy.md) for the existing physical authority.

### Selected physical privacy observation (#755)

With `PAI_PRIVACY_CONTROLS=on`, `ControlsState.privacy` contains a
`PrivacySwitch`: its original acquisition `ClockStamp`, GPIO reader session,
optional `muted` level and optional fault. A known level has no fault; an
unknown level has a fault. Its independent freshness limit is 50 ms, even
though the containing state has a 300 ms transport lifespan. Publication of
another heartbeat does not change the acquisition stamp. Hand-input `ready`
and `enabled` do not grant or suppress this physical observation. Selected
Controls normally publishes every 20 ms and immediately on a level or fault
transition; the existing 100 ms topic declaration is unchanged.

Absent/off omits the field from serialized state. Older messages without it
still deserialize; a selected Voice treats absence as unknown and denies
capture. With `PAI_PRIVACY_CONTROLS=no-slide` Controls reads no slide and
says so instead: `no_privacy_slide: true`, left out when false, never beside
`privacy` (`check()` refuses both). [Privacy switch](privacy-switch.md) describes wiring, authority and
the coordinated opt-in across Controls, Voice and Ears.

## Optional microphone permission contract (#755)

The following two declarations describe the Software V2 microphone and
camera permissions. In Software V3 the camera gate is `gate/senses` from
`pai-gate`. See [Writers checked](bus.md#writers-checked).

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `MicrophonePrivacy` | `voice/privacy` | latest | 10 / 50 ms | Voice controller identity, microphone generation, original physical acquisition, expiry, capture permission and known/unknown physical mute |
| `CameraPermit` | `voice/camera_permit` | latest | 500 ms / 1.5 s | The earlier worker sent `allowed` every 0.5 s while the microphone was permitted and revoked it at once when permission ended. |

Version 1 of `pai_msgs/MicrophonePrivacy` carries a publication `ClockStamp`,
16-character hexadecimal Bus `session_id`, 32-character hexadecimal
`controller_boot`, positive `microphone_generation`, `observed_us`,
`expires_at_us`, `permitted`, optional `physical_muted`, and `no_slide`, left
out when false. Unknown physical state uses `observed_us = 0` and cannot permit
capture, except that a `no_slide` lease (a lamp with no slide) may permit with
`physical_muted` unknown: its `observed_us` is the Controls publication, held
to the same rules as a switch reading, and it never has a physical level. A known sample's expiry
cannot exceed acquisition plus 50 ms. Permission also expires with the
controller snapshot; a fresh publication cannot extend either source.

`check()` validates shape and timestamp relationships. `from_message()` also
checks the exact topic/type/kind/encoding/source, Bus boot and sequence,
publication stamp, wall-clock envelope age, monotonic clock and current expiry.
Consumers additionally fence ordering, loss, retired sessions and generation
changes. Ears discards buffered PCM and destroys its handle before crossing a
capture era. The muted ring requires denied microphone and camera authority
plus fresh physical LOW; a software mute alone is not a physical indication.
These are software permission contracts, not evidence of electrical power
removal or measured handle-close/visible-light latency.

### The consent contract (`consent/state`)

`consent_topics()` declares one topic. Only `pai-setup-settings.service` run as root
writes it, and every reader takes it from nobody else
(`ConsentState::WRITERS`, [bus.md](bus.md), "Writers checked"), through
`ConsentFollow` ([onboarding.md](onboarding.md), "The yeses on the bus").

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `ConsentState` | `consent/state` | latest | 1 s / 3 s | The lamp's yeses, as their one always-running writer reads the consent folder: `face_expressions`, `room_sounds` and `seen_activity`, each a `Consent` with `allowed` (exactly `pai_msgs::consent::allowed`'s answer, its writer's `PAI_NOTICING_BY_DEFAULT` with it), and, left out when false or unknown, `no` (a kept `"no"`), `by` (who kept it: `app`, `voice`, or `default` for a missing file read as on; at most 32 bytes), `at_unix_s` and `gone` (no file at all). `Consent::kept` gives a reader the `Kept` its file gave, the default's yes only for no file. Said at once on a change (three times, 10 ms apart) and every second. A reader takes it only from `pai-setup-settings.service` run as root, never from the kept file, and fails closed: no message, one past its lifespan (from its monotonic stamp, never past 3 s), or one that does not read as a checked `ConsentState` is no to every yes |
| `VoiceSetRequest` | `voice/set/request` (private service `voice/set`) | event | none / none | A person asked for one of the settings `pai-setup settings` keeps (contract [0.167](contract/0.167.md)): `pai-act` alone asks, `{line, name, value}`, the name `watching_desk`, `language` or `voice` |
| `VoiceSetReply` | `voice/set/reply` | event | none / none | What it is once kept: `{value, was?, changed, note?}`, `changed` false when it was so already, `note` what else the person will notice. Refused with a short code when it was not kept: `not_kept`, `not_confirmed` (kept, and not said on the bus), `they_use_a_voice_of_their_own_changed_in_the_app` |
| `ServicesLinkedRequest` | `services/linked/request` (private service `services/linked`) | event | none / none | Which accounts are linked (contract [0.191](contract/0.191.md)), asked by `pai-mind` for a person's line, by `pai-control` for an agent's work (0.207) and by `pai-thought` for a skill's moment ([0.326](contract/0.326.md)): `{line}` |
| `ServicesLinkedReply` | `services/linked/reply` | event | none / none | `{linked: [{name, ended?, cant_read?, cant_write?}]}` from `pai-services`: each service once, by the name a person says, `ended` when it has to be linked again, `cant_read` and `cant_write` where the way they signed in doesn't allow it (contract [0.383](contract/0.383.md)). No address and no key. Refused `not_the_owner` when nobody can tell that it is their owner who asks |
| `ServicesReadRequest` | `services/read/request` (private service `services/read`) | event | none / none | One read in a linked account, asked by `pai-control` for an agent whose skill names it (contract [0.311](contract/0.311.md)): `{line, args, lamps_own?}`, the line its work was asked for in, `args` with `service`, `what` and what that read takes, and whether the skill came with the lamp, which may read a mail whole (contract [0.328](contract/0.328.md)) |
| `ServicesReadReply` | `services/read/reply` | event | none / none | `{result}`, what the account holds, or `{why}`, why nothing was read, in words a person can be told. One of the two |
| `ServicesChangeRequest` | `services/change/request` (private service `services/change`) | event | none / none | One change in a linked account, asked by `pai-control` for an agent whose skill may write there (contract [0.328](contract/0.328.md)): `{line, args, agreed}`. Without `agreed` nothing is changed. `agreed` is the `would` of the reply before, which the person said yes to |
| `ServicesChangeReply` | `services/change/reply` | event | none / none | `{would}`, what a yes would do: `read_back`, all of it in words, its `account` and the addresses it `goes_to`. Or `{done}`, what the service said of it. Or `{why}`, why it isn't done, with `unsure` when it may be all the same. One of the three |

Version 1 refuses a `Consent` that is both allowed and a kept no, a kept no
with no file, and an empty or over-long `by` (`check()`). `ConsentFollow`
holds the newest good message on a thread of its own: `allowed(key)` is one
atomic read, `state()` the message while it lasts; an older message never
replaces a newer one, and one that can't be read closes every yes at once,
and one said before it does not open them again (two stamps on two clocks
are ordered by when each was said here; the voice stamps every message on
this boot's monotonic clock). A subscription that hears nothing for 3 s
(`ConsentFollow::SILENT_FIRST`: the voice says the topic once a second) is
taken for lost, since a socket gone from under it says nothing, and is made
again with the same sender check; while the topic stays silent each next
silence is twice as long, at most 30 s (`SILENT_MOST`), and each says one
line, `pai-bus: consent/state heard nothing for N s: subscribed to again`.

### Opt-in touch contracts (Task 33)

| Type | Topic | Kind | Period / lifespan | What it says |
|---|---|---|---|---|
| `TouchEvent` | `controls/touch` | event | none / 500 ms | A touch gesture on the head or the strip, from `pai-controls --touch` |
| `TouchState` | `controls/touch_state` | latest | 100 ms / 300 ms | Each touch source's state now, and its events kept |
| `HeadPet` | `controls/pet` | event | none / 500 ms | A hand that strokes the head, once over it or to and fro (#3997, [0.615](contract/0.615.md)) |
| `TouchEnded` | `controls/touch_ended` | event | none / none | A contact told on `controls/touch` is over: from when till when, and what it was, once for each (contract 0.572) |

`touch_topics()` declares `controls/touch` (`TouchEvent`, event, 500 ms
transport lifespan) and `controls/touch_state` (`TouchState`, latest,
100 ms declared period/300 ms lifespan), and `controls/pet` (`HeadPet` v1,
event, 500 ms lifespan; #3997), and `controls/touch_ended` (`TouchEnded` v1, event, no lifespan;
contract 0.572). `declaration_of` recognizes all four;
`first_topics()` and the existing `controls_topics()` inventories are unchanged.
A pet is its own type on its own topic, not a `TouchGesture` value, because
older readers refuse an unknown gesture and would then refuse the whole
retained `controls/touch_state`. `HeadPet` ignores additional fields; its
check holds `began_us <= petted_us <= observed_us <= stamp.at_us`, at least one
swap, `swaps_per_second` from 0 to 25, and `ended` only with `resting`
([controls.md](controls.md), "A pet"). Only `pai-controls`, on a
lamp with head pads, declares and publishes it.
Only the explicit `pai-controls --touch` path publishes them: a change at
once, what only grows while a hand stays at most every 20 ms, events, and
every 100 ms otherwise ([controls.md](controls.md)). `TouchEvent`,
`TouchSourceState` and `TouchState` ignore additional JSON fields, including
fields in nested sources and retained events. The known fields keep their
required types and semantic checks; unknown source, gesture and intent values
are refused. An extra field such as `permit` supplies no authority and is not
written back. Physical privacy evidence keeps its separate strict contract.

This reader tolerance must ship before a later publisher adds fields, as the
[one-build-apart rule](updates.md#what-parts-say-to-each-other-one-build-apart)
requires. It cannot make older deployed readers accept an extended message.
The existing touch JSON output, topic declarations and old controls shapes
are unchanged; an added field must not change the meaning of an existing
action or replace a required check.

Source/session/contact identity, original acquisition and contact times,
raw working-source masks, filtered event geometry, normalized strip position/travel/
speed and conditional speaking/quiet/asleep intents are carried separately.
Sleep and Wake are explicit alternatives, never a toggle. The owner binds
lifecycle state at contact begin and checks original/current source age under
100 ms before application. A 500 ms bus envelope does not renew that limit.
Primary Stop/SoftwareMute and reset-only FactoryReset do not depend on being
awake. No payload grants capture or confirms physical output.

For the strip, state masks contain only the configured working electrodes;
raw acquisitions/recordings retain all twelve hardware bits. Sparse ordered
sets preserve the full twelve-slot coordinates while skipping known excluded
pads for contact topology. An excluded-only sample never prolongs a hold.

The receiver's restart/fault/contact and per-source consumed-sequence fences,
the legacy primary sidecar's single-consumer requirement, provenance and
on-lamp qualification are in [Controls](controls.md#touch-and-slides-task-33).
Physical application, privacy closure, noise margins and response latency have
not been shown on a lamp by this builder.

## Optional Schedule contract

Schedule's additive types live in `crates/msgs/src/schedule.rs` and are
re-exported at the crate root. `schedule_topics()` and `declaration_of()`
discover the topic; `first_topics()` remains the original seventeen topics.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `ScheduleDue` | `schedule/due` | latest | 1 / 3 s | Counts and, while enabled and ready, the identity and timing of the first pending speech, the first pending skill and of all that the talk is to do itself (`yours`, contract 0.382; not in `pending`). `missed_skill` signals a missed page time. On the lamp alone, `oldest.words` identifies the spoken timer or reminder and `told` lists acknowledged deliveries ([0.430](contract/0.430.md)). |
| `ScheduleNext` | `schedule/next` | latest | 1 / 3 s | Up to 16 upcoming timers, reminders and skills in order, plus the number of later items in `more`. Each has `id`, `kind` (`timer`, `reminder` or `skill`), `text` (the skill name for work), `person` (memory's id; absent is everyone's), `set_unix_ms`, `due_unix_ms`, `due_local`, `again` and `yours` (the talk does it itself then, contract 0.382). It stays on the lamp (contract 0.189) |

`ScheduleDue` is version 1 of `pai_msgs/ScheduleDue`. It carries a
`ClockStamp`, a persistent `store_id` of exactly 32 lowercase hexadecimal
characters, a `revision`, `enabled`, `ready`, `pending`,
`waiting_for_clock`, and optional `oldest`. The two counts are each from 0
through 128 and together cannot exceed 128. `oldest` is present exactly when
`pending > 0`, `enabled` and `ready` are all true. An unavailable or shadow
publisher may keep its counts visible but cannot advertise a notice.
`ready` describes Schedule's ability to serve due work, not Voice readiness.

A `ScheduleNotice` contains positive `id` and `delivery` numbers,
`due_unix_ms` from 0 through 253402300799999 (the last millisecond of
9999-12-31 UTC), a `late` flag, and optional `late_by_ms`. The latter is an
unsigned millisecond count when lateness is currently known; its absence
does not mean zero. No text or instructions are carried on this topic.
Unknown additive fields are ignored; required fields, numeric types and
the checks above are enforced. `check()` validates structure, including
the existing `ClockStamp` identifier contract. It does not read a clock,
establish current boot/freshness, or deduplicate deliveries.

Schedule owns the persistent queue. It advertises the same delivery token
until an explicit durable socket acknowledgement, cancellation or snooze
changes that occurrence; another heartbeat does not mean another delivery.
The bus's one latest file is neither the durable queue nor permission to
speak. A consumer must validate current host boot, stamp, publisher identity
and ordering, refuse an expired or superseded offer, then retrieve the exact
`store_id`/`id`/`delivery` from Schedule's private socket before speech.
Only confirmed completion may be acknowledged. Voice still owns admission,
privacy, interruption and the final speaker check; First wires that path.
See [the bus contract](bus.md#optional-schedule-topic-third-2026-10-14).

## Optional speaker observation and private audio receipts (#1685)

`crates/msgs/src/speaker_state.rs` defines the optional bus type below.
`speaker_state_topics()` and `declaration_of()` find it; `first_topics()` is
unchanged. Actions publishes it only with exact `PAI_REQUESTED_AUDIO=on`.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `SpeakerState` | `speaker/state` | latest | 1 / 3 s | The volume service in `pai-sound` reports host `stamp`, publisher `session_id`, monotonic `mute_generation`, optional `volume_raw` (0–100) and logical/observed `muted`; unavailable volume grants no output |
| `SpeakerVolume` | `speaker/volume` | latest | on change | The speaker's volume as everyone sees it: `volume` 0–100 of the lamp's allowed range, `muted` exactly at 0. The volume service in [`pai-sound`](../crates/sound/src/volume.rs) publishes it at start and after each change it makes for the voice, the app or a paired computer; pai-control's `volume.changed` is made from it ([control.md](control.md))

The bus envelope must identify `actions`, `pai_msgs/SpeakerState`, JSON and
Latest with a three-second expiry. The payload's publisher session, sequence
and monotonic timestamp must match the envelope; consumers also check host
boot, freshness and generation/sequence continuity. Actions advances the
generation before handling an explicit mute's mixer I/O. Later unmute does
not restore an old generation. Additive fields are tolerated as for other
bus messages; required fields and known values remain checked. This is an
observation, not permission to change volume or proof of physical silence.

`crates/msgs/src/requested_audio.rs` instead defines strict private socket
receipts: `RequestedAudioContext`, `RequestedAudioOffer`,
`RequestedAudioOperation` and `RequestedAudioLease`. They have no bus topic.
They reject unknown fields and unknown operation/phase/outcome enum values.
Voice supplies the context outside model arguments; Skills binds its offer
to checked asset bytes, definition generation and original monotonic
deadlines. See [requested audio](requested-audio.md) for all fields, the
500 ms lease, final output checks and bounded revocation semantics.

## Adding one

1. Write the structure in `crates/msgs/src/lib.rs` with `Serialize` and
   `Deserialize`: flat, no generics, each field's unit in its comment, and
   without `deny_unknown_fields`.
2. Give it `TYPE` (`pai_msgs/` and its name), `VERSION` 1, `TOPIC` and
   `declaration()`, and add it to the appropriate topic catalogue and
   `declaration_of()` lookup.
3. Test that it is written as the JSON intended, reads back, ignores an
   unknown field and refuses a missing one. Add its row to the test of
   declarations, to the table above and to the first topics in bus.md.

Changing one: an optional field can be added with nothing else. A new
required field, a new enumerated value, a changed unit or meaning is a new
`VERSION`, which the bus shows and does not check. Under a new name it is
another type, and a topic's declaration file has to be removed before the
topic can be published as that.

## Not shown

**Software V2 test record.** The following measurements describe the
original publishers. For Software V3 see [the voice path](voice-path.md).

The original type tests run on a development Mac (x86_64): 15 of the types
and one that declares the seventeen topics on a real bus and sends six of
the types through it. The example in the crate's documentation is
compiled, not run. On lamp-4ace five of the types travel: the voice
publishes `Speech`, `VoiceState` and `RoomState`
(`crates/voice/src/bus_out.rs`), the eyes `Faces`
(`crates/eyes/src/bus_out.rs`), and the policy reads all four and
publishes `Decision` ([policy.md](policy.md)). The body publishes
`JointState` and its own `Diagnostic` (`crates/body/src/bus_out.rs`). The
actions program asks for a `Light` and the voice's ring worker says the
one it shows (`crates/ring-loop/src/ring_light.rs`). The health program
publishes `Health`, `BoardState`, `BoardHeat` and the board's own `Diagnostic`
([health.md](health.md)). The ears publish `Audio` on `mic1/audio`
(`crates/ears/src/pcm.rs`) and the voice on `mic2/audio`, with `VoiceLink`
on `voice/link` (`crates/voice/src/bus_out.rs`). The eyes publish
`ImageRef` on `camera/image` whenever their bus is on, as it is on every
product lamp (`crates/eyes/src/camera_image.rs`, #9416).
`VoiceLink`'s seven reasons group the voice program's
fault categories and have not been agreed with its owner. Which way a face's
yaw is positive is written down and no detector has been held to it.

Eight additional Expression contract tests passed on Third's x86_64 Mac:
declarations and compatibility, required identities, clock/schedule bounds,
terminal states, finite offsets, normalized gaze, light settings and lease
expiry. Those initial host tests did not qualify hardware; First's later
legacy-contract integration is recorded in [Expression](expression.md).
The added resumable progress/sound contracts have no lamp qualification.
Their six new contract tests passed on the same development Mac, together
with all 44 message tests including the doctest and the 2,353-test dependent
gate. The source-copy run also passed all 44. Commands and skipped inherited
cases are in the [task 18 evidence](verification/expression-rest-host-20261014/results.json).

The Controls rows describe the source contract, not a measured deployment or a
test result. No Controls publisher/consumer integration, GPIO/I2C behavior or
physical stop/mute latency has been established by this documentation review.

## The tasks contract

Added by the second builder on 2026-10-15 (#732). The type lives in
`src/tasks.rs` and is re-exported at the crate root; `tasks_topics()` and
`declaration_of()` find its topic, and `first_topics()` is unchanged.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `TasksRequest` | `tasks/request` | event | none / none | A skill either mind asks for, or without `skill` work for the agent, from the talk alone and for a line (contract 0.217): `id` (the work's number), `at_us`, `from` (`talk` or `thought`), `skill`, `on` (where the work is to be done, only when they said so), `words`, and only with the person's line it was asked in: `cause` (that line's id), `line_us` (when it ended), `person` (memory's id of who asked) and `tell` (they asked to be told as it ends, contract 0.363). It says a person's words, so it stays on the lamp. Optional [handover](contract/0.424.md) fields are `said`, `before` (`they` and `you`), `because`, `wishes`, `speaks` and `then`. Optional [`for_person`](contract/0.428.md) identifies the listener for a result the lamp chose to give |
| `TasksProgress` | `tasks/progress` | latest | none / none | The work started since the lamp's start, open or ended (contract 0.184): the store, `since_us` (when this `pai-tasks` began, 0.217), and for each its number (`id`), `status` (`started`, `done`, `failed`, `unsure`: nobody can tell whether it began, 0.281, `stopped`), `waits_for` (`person`; `turn`, asked for and not handed over yet, 0.217; or absent), `line_us` (when the line that asked for it ended, on the bus's clock; with no line, when it was started, or for a skill when it was asked for), `ask` (the `tasks/request` that started it), `on` (where it is done: `robot`, `office`, or a computer as `status` names it), `cause` (that line's id) and `person` (memory's id of who asked), both absent when not known, `goal` (what it is for, in the words it was started with) and `note` (its own last word: what it asks while it waits, what came of it once done or failed), each at most 300 characters, and `untold` (that word's number while who asked aloud has not been told it, 0 for work that never began; contract 0.261), and `tell` (they asked to be told as it ends, contract 0.363), `asks` (the number of the question its agent waits with, 0.312) and optional `then` (answer delivery, 0.424). A forget clears `person`, `goal`, `note`, `then` and `untold`. It stays on the lamp. Optional [`for_person`](contract/0.428.md) identifies the listener for a result the lamp chose to give |
| `TasksRead` | `tasks/read` | service | none / none | The whole words of one piece of work (contract 0.184), for `pai-mind.service` alone: asked with `store_id` and `id`, answered with `goal` and `note` as `tasks/progress` has their beginning, by the same rules, so with neither once they were forgotten; and `cut` when the agent wrote more than `pai-tasks` keeps of an answer (16 KiB). It says a person's words, so it stays on the lamp |
| `TaskSignIn` | `tasks/sign_in` | latest | none / none | How far signing a person's computer in has come (contract 0.235): `stands` (`none`, `starting`, `code`, `asking`, `answered`, `done`, `failed`), the sign-in's `id`, `since_us` (when it came to stand so, on the bus's clock), `in_app` when it was started in the app, and `why` it failed, as a code. Never its code, its link or the account. It stays on the lamp |
| `TaskStatus` | `tasks/status` | latest | none / none | How each piece of work handed over is going ([tasks.md](tasks.md#progress-on-the-bus-serve---progress-732)): the store, the run of the tasks part that counted the changes (counts begin again at each run), and for each task its engine, `AgentState`, seconds at it, when last active, when read, how many times its progress line changed, whether it changed at this read, the share of it that is new, and the `Sign`s new in it and seen in it; and the tasks watched whose progress has not been read yet (`unread`, added 2026-10-15, left out when none); and the tasks let go because their agent settled, for two minutes after, with that state (`settled`, `TaskSettled`, added 2026-10-16 for Task news, #1021, left out when none). Never the agent's words |
| `TaskEngines` | `tasks/engines` | latest | none / none | The lamp's own engines' health and readiness and the engine choice (#10724 step 1, [tasks.md](tasks.md#brain-data-on-the-bus-10724-steps-1-2)): `default`, the lamp's default agent as last read (absent until one is read), and for each engine with a direct session in `pai-tasks` (at most 8, `TASK_ENGINES_MOST`, each once) its `engine`, `ready`, and when not ready `why` (`EngineNotReady`: `not_ready`, `refused`, `lost`, `timed_out`, `busy`, `resetting`, `other`) and `since_unix_ms`. Published by `pai-tasks serve --progress` at start and on each change. Names from fixed lists and numbers only. No skill may read it (`pai-skills` `NEVER_READ`). `tasks_topics()` lists it |
| `AgentStep` | `agent/step` | event | none / none | One step of an agent's job, said once done by whoever did it (contract 0.340): `what` (`handed`, `doing`, `asked_leave`, `skill_start`, `skill_call`, `model_call`, `stopped`, `ended`), `engine` (`openclaw`, `hermes`, `codex`, `claude`, `harness` for an agent on a computer, or by the caller's unit `tasks`, `other`; absent where it can't be told, as at a model's call), `agent` (the job's id at its agent, absent likewise), `task` and `store_id` (the work it belongs to, as `tasks/status` names it: both or neither; absent for a job that is no task), `name` (by `what`: what the job is for, the tool, why it was stopped, the way to the model; at most 40 bytes of `A-Za-z0-9_.:-`, left out when anything else), `outcome` (a code), `bytes_in`, `bytes_out`, `ms` (an end's: since the hand-over), `at_unix_ms`. Never a word handed over or answered, a tool's arguments or result, or the command that asked for leave. Said by `pai-tasks serve`, `pai-skills` and `pai-cloud`, read by Robot Monitor. No skill may read it (`pai-skills` `NEVER_READ`) |

Published by `pai-tasks serve --progress` only: at start, after each
read, when a task joins or leaves the watch, and when one joins or leaves
`settled`, which at the end of its two minutes is published with nothing
else happening; its
publisher says once a second that it is alive. `check()` holds the store to
32 lowercase hexadecimal characters, the run to a positive number, at most
16 tasks listed once each in
order of their numbers, a positive task number, an engine of 1 to 32
lowercase letters, digits or underscores, times within years 1970 to 9999,
`new_share` from 0 to 1, signs listed once each in order with every new
sign also seen, and no `changed` without a change counted. `AgentState`
and `Sign` are enumerations: a value this version does not know refuses
the message. A state Harness adds later is written `unknown` by its
publisher, and a new sign is a new `VERSION`.

## The arrival contract

Added by the second builder on 2026-10-15 (#752), in `src/arrival.rs`;
`arrival_topics()` and `declaration_of()` find its topic, and
`first_topics()` is unchanged.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `VoiceArrival` | `voice/arrival` | event | none / none | A hello is due and held for the policy: published by nobody now, by the old voice until #2825 removed its hello; the policy puts a skill's hello ask as one ([speaking-first.md](speaking-first.md#asking-the-policy-752)): the arrival's number, minutes away, seconds there, seconds of quiet, minutes since the last hello if any. No picture, no face, no identity |
| `TurnRecord` | `voice/turn_record` | retired | none | Historical word-free turn diagnostics. No current writer. |
| `TurnAccounting` | `voice/turn_accounting` | retired | none | Historical counters for turn records. No current writer or journal entry. |

Published by nobody since #2825 (by the old voice with `PAI_HELLO_ASKS_POLICY=on` until its own hello was removed); the policy still puts a skill's hello ask as one. `check()`
asks only for a positive number. `Decision` has the optional `arrival` the
policy's `hello` decision names it by; it is left out of every other
decision, so their bytes are as they were (a test).

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `AddonProposal` | `addon/proposal` | event | none / none | A partner's add-on suggests what the lamp might do ([addons.md](addons.md)): the proposal's number (`pai-skills`' monotonic clock in µs), the add-on's name and version as `pai-skills` loaded them, the act (`say`, `light`, `move`, `mood`, `note`), why (a fixed list), how sure (0 to 1), how long it holds (1 to 30 s), and the one part its act names: a light, a gesture, a mood nudge (±0.1 at most, 10 min at most), or a note of at most 300 bytes from the add-on's folder. Written by `pai-skills` alone, with `PAI_ADDONS=on`. Never an order. No program writes or reads it since `pai-addons` was removed (Brain v3, 20 Dec 2026); the type stays |
| `AddonDecision` | `addon/decision` | event | none / none | The add-ons' judge on one proposal ([addons.md](addons.md), #2530): the proposal's number, the add-on, its act, `kept` or `dropped`, `by` `rule` (or `jev` for a say, later), and why in at most 200 bytes. No words of the proposal's note. No program writes or reads it since `pai-addons` was removed (Brain v3, 20 Dec 2026); the type stays |
| `AddonAsk` | `addon/ask` | event | none / none | An add-on's say past the judge's rules, put to the policy (#2530 part 2, [addons.md](addons.md)): the proposal's number, the add-on, its `why` and how `sure` it said it was. No words: the note stays with the judge. Answered by a `Decision` with `about` `addon` naming the proposal. Only `pai-addons` writes it. No program writes or reads it since `pai-addons` was removed (Brain v3, 20 Dec 2026); the type stays |
| `MoodNudge` | `mood/nudge` | event | none / none | A kept add-on's mood for `pai-mood` (#2530): a clock stamp, the add-on, energy within ±0.1, warmth from 0 to 0.1, and `until_us` at most 10 minutes after the stamp. Written only by `pai-addons` and read only by `pai-mood`; both ends removed on Brain v3 (20 Dec 2026), so no program uses it now |
| `Goals` | `goals/state` | latest | none / none | The person's goals, kept and published by the policy with `--gate-by-rule` (the core loop, #9152, [policy.md](policy.md)): the quiet hours and focus windows (minutes after local midnight; one ending before it begins runs past midnight), the nudge budget an hour and a day (1 and 6 unless changed), who set them last (`person`, `app`, `agent` or `default`) and when. Times and counts only. With `--gate-by-rule` the moment question obeys them.. No program writes or reads it since `pai-policy` was removed (20 Dec 2026); the type stays |
| `GoalSet` | `goals/set` | event | none / none | A change to the goals asked of the policy (#9152): `set` or `clear` of `quiet_hours`, `focus` (a window; clearing without one clears all) or `nudge_budget` (`per_hour` and `per_day`, the day's at least the hour's), and who asks (`person`, `app` or `agent`). One that fails its check is refused and the goals stay. No program writes or reads it since `pai-policy` was removed (20 Dec 2026); the type stays |
| `SkillAsk` | `skills/ask` | event | none / none | A skill asks the policy whether the lamp may do something it would start itself (#939, [policy.md](policy.md)): the ask's number (the asker's monotonic clock in µs, positive), the skill's name, the act (`hello`, `news`, `reminder` (added 2026-10-16), `unprompted`), the person if known, and for a hello its minutes away and seconds there. No words, no picture, no face |

`check()` asks for a positive number, a skill's name (1 to 64 lowercase
letters, digits, hyphens), a known act, a person as `p-` and 16 hex digits
if given, and a hello's minutes and seconds. `Decision` has the optional
`ask` the policy's answer names it by, left out of every other decision.
Added by the second builder on 2026-10-16 (#939), in `src/skill_ask.rs`;
`skill_ask_topics()` and `declaration_of()` find its topic.

## The ears' contracts

The ears' types live in `src/ears.rs` and are re-exported at the crate root
([ears.md](ears.md)). Like the controls', they do not change the original
topic catalogue. Neither carries any sound.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `RoomSound` | `ears/level` | latest | 100 ms / none | The room microphone's last 100 ms in dBFS, the room's quiet (none for the first two seconds), whether the lamp's own voice is in it |
| `SuddenSound` | `ears/sudden` | event | none / none | A sound that rose suddenly out of the quiet: its loudest 20 ms, the quiet, how long it stayed loud in 300 ms, whether that was short, how long ago it began |
| `SoundClasses` | `ears/classes` | latest | 500 ms / 1,500 ms | Unavailable with no scores, or multi-label speech/music/laughter scores with original window times, completion, capture epoch, model id and own-voice evidence, in music the likeliest of four styles in order (`styles`), and the likeliest kinds of sound of all the model knows, at most 5, surest first, each `{name, score}` (`kinds`, contract 0.251); Ears publishes it only with `PAI_PRIVACY_CONTROLS=on`, or `no-slide` with the person's stored yes (#1669, sound-events.md); with `PAI_EARS_BODY_SOUNDS=on` the scores also carry `cough`, `throat_clear`, `sneeze`, `sniff` and `wheeze` (#7685; left out of the message when 0, so off it is byte for byte as before) |
| `Somebody` | `ears/somebody/reply` (private service `ears/somebody`) | event | none / none | How sure the sound model is that a person speaks in the sound `pai-hear` attached, 0 to 1, in the second in which it is surest (contract 0.306); absent when it cannot say. The sound is kept nowhere |
| `BodySound` | `ears/body` | event | none / none | Reserved. No product publisher. |
| `LampDid` | `robot/did` | event | none / none | No longer said (Brain v3: `pai-skills` tells each run on `act/progress`); `pai-skills` still builds it for each run, and maps it to its outcome. One outward action the lamp took, with its reason: who decided (the part and the skill or rule), what (spoke, moved, lit, started a task), a short fact in plain words as the reason (at most 120 characters; what the lamp measured or decided, never a word a person said), when and how it went (done, refused, cut); local, no history of it is kept (#7757) |
| `AppTriggers` | `apps/triggers` | latest | 10 s / 30 s | The spoken triggers of the apps running now (each manifest's `triggers`, at most 8 an app); written by pai-control, read by `pai-mind`; local, no audio (#7415 piece 6, [apps.md](apps.md)) |
| `AppTrigger` | `apps/trigger` | event | none / none | A person's line handed to a running app by one of its triggers: `turn` is the start's own number, always higher than the one before, with its `line` as `hearing/line` names it, the `app`, its `trigger`, the same words again as `phrase`, and the time; from `pai-mind`, when what they said asks for it, to pai-control (#7415 piece 6, 0.303) |
| `AppTook` | `apps/took` | event | none / none | The app took that line (`turn`, `app`): it speaks for itself, and `pai-mind` says nothing more to it; from pai-control (#7415 piece 6, 0.303) |
| `AppTools` | `apps/tools` | latest | 5 s / 30 s | The tools of the apps running now, each with a session open: the app's name, title, session start and its checked tools (at most 8, the Store's checks: name, plain-words description, schema subset, `outside`); written by pai-control, read by `pai-mind`; local, no audio (#8406) |
| `AppCall` | `apps/call` | event | none / none | A tool call the model made, as checked by `pai-mind`, which answered the line: its own `call` id (`app-<boot>-<request>-<n>`, never reused), its `line` as `hearing/line` names it (0.378), the `app`, the tool's `name` and its checked `args` (an object of at most 2,048 bytes); `pai-mind` to pai-control, once per call; no transcript, no name (#8406) |
| `AppCalled` | `apps/called` | event | none / none | A call's answer: its `call` and `app`, and exactly one of the app's `result` (an object of at most 2,048 bytes) and an `error` line (the app's own, or the lamp's word: timeout, too_long, busy, private, stopped, unknown tool, not running); pai-control to whoever called, once per call (#8406) |
| `AppRemember` | `apps/remember` | event | none / none | An installed app's fact for the lamp's known person, checked and tidied at the door (`ask`, `app`, `name`, `text`, `at_unix_ms`); **said and read by nobody in Brain v3** ([memory-days.md](memory-days.md)): it went from pai-control to the old voice, which kept it with memory's `remember_app_fact` (`pai_msgs::app_fact`, #7415 C166, [apps.md](apps.md)) |
| `AppRemembered` | `apps/remembered` | event | none / none | How an `AppRemember` went (`ask`, `app`, `outcome`: `kept` or one code); **said by nobody in Brain v3**, as `AppRemember` |
| `AppContext` | `apps/context` | event | none / none | An installed app's live context line, checked and tidied at the door (`app`, `name`, `line` at most 120 characters, `for_ms` 1 to 600000); a clear is `line` `""`, `name` `""`, `for_ms` 0, sent too when the app's last connection closes; pai-control says it, and **nobody reads it in Brain v3** ([hear-and-speak.md](hear-and-speak.md)); the old voice held it in RAM only (`app_context::set` / `clear`, #7415, [apps.md](apps.md)) |
| `AppHelps` | `apps/help` | latest | 10 s / 30 s | The help of every installed app with one, started or not (each manifest's `help`, by language key, `en` always there, at most 8 languages of at most 300 bytes, tidied to one line: no double quotes, markup or links; an app whose help holds a backslash, zero-width or bidi character is left out; at most 32 apps and 48,000 bytes); written by pai-control every 5 s, read by `pai-mind` for `app_help`; local, no audio (#7415, [apps.md](apps.md)) |
| `InstalledApps` | `apps/installed` | latest | 10 s / 30 s | Every installed app, started or not: its manifest name, its title tidied (1 to 40 characters) and, when its English `help` passes the Store's rules, a one-line summary of what it does (`app_installed::summary_of`: the help tidied, its first sentence, at most 120 characters cut at a word); at most 32 apps; written by pai-control every 5 s, local, no audio |
| `AppSaid` | `apps/said` | event | none / none | An installed app's exact `say` that played whole (`app`, `name` as `app_fact::said_name`, `words` tidied and cut at a word to at most 200 characters, `app_fact::said_words`); **said and read by nobody in Brain v3**; it went from the old voice's coordinator, where it played, to its second-route worker, which keeps it in RAM for 2 min under its own privacy reading and tells it as a quoted note on the owner's turn (`app_context::played` / `heard`, `PAI_APP_MEMORY` only, #8422). A say cut short is never sent |

`STAYS_ON_THE_LAMP` names the topics whose messages never leave the lamp:
`ears/body`, a person's body sounds (#7685), `robot/did`, what the lamp
did and why (#7757), `humans/seems`, how the near face seems (#1671: a
mood is read on the lamp and never sent out), and `humans/doing_now`, what
the person at the desk is doing as the lamp's eyes read it (#10529), and
`world/doing`, the same kind as Brain v3's world passes it to the mind
(contract 0.5), and `voice/level`, how loud the voice in play is, drawn from
the person's microphone (contract 0.23), and `thought/step`,
what the lamp thinks (contract 0.33), and `hearing/line`,
every line heard, with who said it and its words (contract 0.42), and
`call/verdict`, whether each was said to the lamp
(contract 0.53), `memory/today` and `memory/week`, what the lamp remembers
of the days (contract 0.150), and `voice/care`, the voice's care line (contract 0.186). Each person's own topic, `memory/people/<person>`
(`person_topic` makes the name from memory's id, `person_of_topic` reads it
back), stays too, with anything else below `memory/people`. No list can name
those, so whether a topic stays is asked of `stays_on_the_lamp`, and whether
a skill may never read it of `pai_skills::never_read`; a test holds every part
to that. So do `mind/state`, `look/found`, `world/missed`, `look/at` and `talk/state`, what the thinking noticed, what its looks found and where they looked, and what the
talk is saying (contract 0.162). A part that carries the bus off
the lamp, the developer kit's bridge to laptops (`sdk/bridge`), never lists or
forwards one, whether or not it is switched on, and no client publishes on
one. `FIELDS_STAY_ON_THE_LAMP` names the fields that stay though their topic
leaves: `expression/state`'s `mood.felt`, which a face read can start; such a part sends
each message as `leaving_the_lamp` makes it, without them (a message that is
not a JSON object goes as `{}`). A field is named by its dotted path
(`world/state`'s `self.mood.felt`), and a path walks into every item of a
list it meets. A skill sees `felt` only with the
face-expressions yes (`Mood::for_skills`, beside `Faces::for_skills`).
`humans/doing_now` has its own guard, as `robot/did` has
(`crates/msgs/tests/doing_now_stays_home.rs`): only the crates it names (msgs,
eyes, skills' never-read list and the update's pinned unit) and the reference's generator may name the topic or its
type.

Levels are dBFS from -120 (digital silence) to 0; `check()` refuses
anything else, and a peak under its quiet.

## Whether it was said to the lamp

`Addressed` lives in `src/attention.rs` and is re-exported at the crate
root ([attention.md](attention.md), "Said to the lamp from close to it").
The voice publishes it with `PAI_ADDRESSED=on`. It carries no sound, no
words and no picture, and no voice print: only how alike two prints are.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `Addressed` | `attention/addressed` | event | none / none | One request: its session and number, when its sound began and ended (the lamp's monotonic clock), the room microphone's highest rise over the quiet and whether that is near, how many looks of the eyes, the tallest face turned to the lamp, the share of looks with a close face turned to it and whether that is facing, the name's best score, whether it was said to the lamp from close to it, and, with the same-voice check in a conversation, `like_asker`: how alike its voice is to the conversation's asker's, a cosine from -1 to 1 (#4306). No program writes or reads it since `pai-policy` was removed (20 Dec 2026); the type stays |

`like_asker` was added as an optional field: left out when there is
none and read as none from an older voice's message, so the type's
version stays 1, as for the other optional fields added to messages.

`check()` refuses an end before the beginning, a rise outside ±120 dB, a
face height, share or score outside 0 to 1, a `like_asker` that is not a
number from -1 to 1, a face height without looks
or looks without one, a share of fewer than two looks, `near` or
`facing_close` said with no reading under it, and an `addressed` that is
not exactly near and facing. A sign the ears or
the eyes said nothing fresh about is `null`.

The Schedule contract tests establish message shape and declaration rules
only. They do not establish durable delivery, Voice integration, clock
accuracy, acoustic completion or reminder latency on a lamp.

The touch contract tests likewise establish shape, sampled recognition and
receiver fences. They do not establish real electrode/head calibration,
physical contact latency, capture closure or applied Sleep/Wake/Stop on a lamp.

## The Brain v3 contract

The types of [brain-v3-contract.md](brain-v3-contract.md) (version 0.30), in
`src/brain_v3.rs` (topics), `src/brain_world.rs` (the world view's
additions, its events, the notes and the gate), `src/brain_asks.rs`
(the asks) and `src/brain_vision.rs` (the vision split's names), re-exported at the crate root. `brain_v3_topics()` lists every
topic and every ask's request and reply topic, and `declaration_of()` finds
each; `first_topics()` is unchanged. Nothing publishes them yet: each lands
with the program that sends it.

Every id is 1 to 64 ASCII letters, digits or `-_.:@`; every short code
(`why`, a state, a scope, `by`) 1 to 64 lowercase letters, digits or
`_-:.`, as `pai-world` makes one; every act, verb or move name 1 to 64
lowercase letters, digits or `_-./:`. An act's name on `act/progress` is
its verb, then after a dot what it acted on where it names one
(`is_act_name`, contract 0.10). None has a space, so a person's words
cannot pass for one. A person is a `PersonSlot`, a number, never a name.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `BodyPosture` | `body/posture` | latest | 1 s / 3 s | Where the lamp's own body is (`pai-posture`): `stand` (`folded`, `rising`, `standing`, `folding`), `share` from folded 0 to standing 100, `waits_for_hand` (left out otherwise: it lies as it fell and waits for a hand; `stand` is `folded` and `share` 0 meanwhile), `aim` (`yaw_rad`, `pitch_rad`, finite, within a turn), `moving`, `at_us`; and since 0.82 `since_us`, when `stand` became what it is on the clock of `at_us` (0 from an older writer; a lamp stands until it is folded, whatever its arm does meanwhile), and `asked` (`AskedStand`: `share` 1 to 100, `at_unix_ms`), the stand a person asked on the kept `body/stand_asked` (its `person`; a lower one of the lamp's own isn't told here), or null (none kept, or 100, the stand as made), and `by_hand`, a hand left it where it is (the last turn of a joint came while `body/hand` said pushed) |
| `BodyLease` | `body/lease` | latest | 1 s / 3 s | Whether a paired computer holds the body by `pai-control`'s lease (contract 0.59), from `pai-body.service` alone (`BodyLease::WRITERS`): `state` (`free`, `held`: someone talking to the lamp included, `suspended`: waiting while the lamp keeps still for somebody in need (`world/state`; `voice/care` till Brain v3)), `why` (only while `free`: the code the last hold ended by, `hand`, `slumped`, `private`, `paused`, `asleep`, `lapsed` or `gone`), `since_us`. Never who holds it; an SDK app through `pai-bridge` takes no lease and reads `free`. A reader that hears none for 3 s takes the body as free |
| `BodyNow` | `body/now` | latest | 1 s / 3 s | What the body's head and arm really play (stage 1, seam 1), from `pai-body.service` alone (`BodyNow::WRITERS`): `ask`, the id of the `body/move` ask that plays, or null; `reflex`, `called` while the body looks to someone who called the lamp, or null; `other`, true while a move plays that came by the mood socket or `body/request`; `since_us`; and `sits_since_us` (0.148), since when it has sat at rest the way it sits, absent while it doesn't. At most one of the first three. A move's outcome is said before this leaves it. A small shift at rest isn't told. The optional `stand_motion` reports the stand controller alone (`rising`, `folding` or `still`). The optional `arm_seat` reports a protective seat with `since_us`, `joint` (shoulder or elbow), `reason` (`hot_until_cool`, `hot_until_hold` or `strained_until_hold`) and the duration of a deliberate touch of a head pad in `head_hold_us` |
| `BodyMotors` | `body/motors` | latest | 1 s / 3 s | How the body's motors are (contract 0.144), from `pai-body.service` alone (`BodyMotors::WRITERS`): `motors`, each with its joint's `name`, its own reading `temperature_c` and its `load` now (0 to 1 of all it can), and `folds_at_c`, the reading at which the body sits down by itself. No word for warm or tired: that is for who reads it |
| `ActProgress` | `act/progress` | event | none / none | How one of the lamp's own acts goes, by the part that does it: `id`, `status` (`waits` from `pai-act` alone, `started`, `done`, `failed`, `stopped`), `kind` (`speech`, `move`, `light`, `timer`, `setting`; `skill` and `work` for a skill's run and a goal of an agent's, contract 0.336), `what` as `RobotOutcome`'s, and where they are known `cause`, `from`, `task`, `heard`, `why`, `by`, `by_ask`, `undone`; `began` is false for one that never began, else absent; `at_us`, `took_ms`. One end for each id |
| `ActHolds` | `act/holds/<part>` | latest | none / none | What one part has, and how its last asks ended (contract 0.336): `asks`, each an `ActHeldAsk` with `id`, `cause` (absent: none), `who`, `what` as `RobotOutcome`'s, and `at_us`, when it was taken; `telling` and `ended` (absent: none), each an `ActProgress`: ends written and not yet told, and the last 64 told. Kept while the part is gone, so the next one ends what was left. A part keeps it through `pai_ipc::act_ends::Holds`. Ids and names only |
| `RobotOutcome` | an end on `act/progress`, in the code (`ActProgress::of`, `end`); never sent | – | – | How one act went, exactly one per ask an actor took: `ask`, `cause` (null when none), `who` (`voice`, `body`, `light`, `actions`, `skills`, `tasks`), `what` (the act's name: `say`, `say.<skill>`, `move.<move>`, an action's own such as `set_reminder`; `RobotOutcome::act` makes one, `verb()` and `acted_on()` split it, and neither part is empty), `outcome` (`did`, `dropped`, `failed`, `cut`), `why` (always for `failed`), `by` (the claim's source that cut or outranked it, never for `did`), `by_ask` (that one's ask, which took this one's place or held it; absent when no ask did or the actor doesn't know; `pai-body` says it for a move asked on `body/move`), `from` (only where `ask` is an id the actor made, nobody having given one: `reflex` for the body's own, such as its look to someone who calls it, `other` for a move by the mood socket or `body/request`; `pai-body` alone says it), `at_us`, `took_ms`. It tells each run of `pai-skills` too, in place of `robot/did`, which is no longer said (contract 0.14). `undone` (contract 0.115, a skill's run only, absent when empty): each step that wasn't done, as `{what, outcome, why, by}`; the run itself may still be `did` |
| `HearingTurn` | `hearing/turn` | latest | none (every 100 ms while a line is open) / 500 ms | Where a person's line is: `line`, `state` (`speaking`, `pausing`, `ended`, `resumed`, and `goes_on`: a voice that was speaking before somebody asked and speaks on, a radio say), `since_us`, and `request`, the voice's own number for the line, when known. `words` says whether it has any: of an ended line once it's heard whole; of an open one yes as soon as one is heard, no in a pause up to which it was read and has none, and nothing while that isn't known. Lapses when not renewed, so a stopped voice leaves no line open |
| `HearingHeard` | `hearing/heard` | latest | 100 ms / 1 s | Up to which moment `pai-hear` has decided about what it hears (0.338): `until_us`, on `mic2/audio`'s clock, and `line` (`id`, `start_us`), the open one, if one is. What sounded before then is in a line that has begun, or in none |
| `HearingWord` | `hearing/word` | event | none | What stands in the sound a stop word was heard in (0.356): `word_us`, `from_us`, `until_us`, `words`, `words_unknown`, and `first` where the better reading follows. For `pai-mind`, to settle that word; no line, and it never leaves the lamp |
| `HearingItsName` | `hearing/its_name/request` (private service `hearing/its_name`) | event | none / none | What a sleeping lamp heard before something like its name opened its ears ([0.543](contract/0.543.md)): `hearing`, `until_us`, and the sound attached. `pai-name` gives it to `pai-hear` alone, once, to be heard as the beginning of a line; it is kept nowhere |
| `HearingLine` | `hearing/line` | event | none / none | A heard line, every one while the lamp is awake, said to it or not: `line`, `final`, `called` (`open`, and `why` exactly when open: `name`, `window`, `touch`, `computer`), `who` (a slot), `face` (the eyes' own id of that person's face; without `who` once they have left the picture, contract 0.354), `start_us`; `words` (1 to 4,000 bytes, the person's alone: the lamp's own heard back are taken out; absent when none were heard or a mute came over it; on a line not final yet, what speech to text has settled of it so far, 0.158); `until_us` (0.249, only on a line not final yet that has words): at a pause, `words` are all that whoever began it had said by then, and they have said nothing since; `words_unknown` (0.165, only when true, on a final line with no `words`): speech to text failed on it, so what was said is not known, and it is not read again; and on the final one only, `faced` (true when someone was turned to the lamp as it was said, whoever it was, 0.141) and `sound` (`for_ms`, first speech to last; `finished`, 0 to 100, at a pause alone: how sure the ear is by their voice that they had finished, contract 0.546; `named`, only when true: the piece up to something like the lamp's name, read by itself, calls it, contract 0.547; `over_room_db`, its loudest 100 ms over the room's quiet, 0 to 120, absent when the ears said no level; `heard_by`, `nova` or `parakeet`, the model that heard it from its start under the speech split, absent otherwise; `early: true` when its words are those speech to text had while the line was being said, as its reading of the whole line came back empty, 0.133; `voice`, a passing number for whose voice it was among those heard lately, absent when nobody can say, 0.215; `sure`, never without `voice`: how sure that number is, in hundredths and rounded down, 99 is known, and absent nobody knows, 0.548); `voices` (0.512, a list of `of`, `voice` and `sure`, 0.548): of lines told before this one, whose voice they are as it is known now. It stays on the lamp (`STAYS_ON_THE_LAMP`), and no skill reads it (`NEVER_READ`) `care` (0.121, only when true): its words say a person might harm themselves, so no reader keeps them or a note of them; `opened` (0.114, absent from a writer before it): who opened the line, `person`, `touch`, `computer` or `typed`. Since contract 0.114 the final one goes out as soon as the words are whole, before anything judges the line, and every line gets one, with no words when none will come; its `called` says only the name heard, a touch or `typed`: whether the line was for the lamp is `call/verdict`'s. `since_name` (0.331, only when true, with `until_us`): it is no pause, but somebody was speaking already as the lamp's name was said; `words` are what was heard from the name on, whoever said it, and `CallPause` answers which are the caller's. `another_voice` (0.331, only when true, with `since_name`): by the sound somebody else speaks by then than who called. `language` (0.540, only with `words`, in a home that speaks two languages): the one these words were read in, the surer of the two, at a pause too. `other_reading` (0.540, only with `language`: its own `language` and `words`): what the other reader made of the same sound. It is for who judges the line; no memory and no list has it, and it goes when `words` go. `first_words` (0.577, only with `again` `none`, which has no `words`): what the first reader had written of a sound in which the better one found no word. Nobody knows which is right, so nobody is answered by them; the thinking is told them as just that |
| `WhoseVoice` | `voices/whose/reply` (private service `voices/whose`) | event | none / none | The passing number of the voice in the sound `pai-hear` attached, among those heard lately; absent when it cannot be told (contract 0.332). `sure`: how sure that is, in hundredths, 99 the most; absent is not known ([0.549](contract/0.549.md)). `changed`, a list of `of` and `voice`: whose voice what was asked about before is, as it is known now (0.512). `beside`, a list of `of` and `voices`: which other voices are likelier in it than not, as two spoke at once ([0.532](contract/0.532.md)). The sound is kept nowhere |
| `HearingOpen` | `hearing/open/request` (private service `hearing/open`) | event | none / none | A paired computer opens the next line (contract 0.316): `pai-control` alone asks `{for_ms}`, and `pai-hear` answers `{line}` as somebody begins to speak, or refuses with `nobody_spoke`, `muted` or `newer` |
| `CallVerdict` | `call/verdict` | kept | none / none | Whether a line was meant for the lamp, said by `pai-mind` once for each line, before its words are known but for one the brain decides: `line`, `called` (`open`, and `why` exactly when open: `name`, `window`, `touch`, `typed`, `for_me`, and `computer` on a settled one alone), `score` (the best hearing of the name in the line's window, 0 to 1, or none), `waited_ms`, `at_us`, `kind` (`start`, `stop`, `pause`; 0.56), `settled` (0.114): what the line was, for good, said once for every line after its words are read; only a settled one may say `computer`, and it always names its line; and on a settled one alone (0.122), `over` (what the lamp was at as the line was said: `words`, `move`, both or, absent, neither) and `ended_us` (when the line ended, if that was said). `stop_sound` on any (0.308): the stop model heard what may be a stop in it, or just before it began, and this verdict says what it was A settled no can carry `said_to` ([0.425](contract/0.425.md)). |
| `StopSettled` | `stop/settled` | latest | 1 s / 3 s | Up to which stop word `pai-mind`, its one writer (`WRITERS`), knows what each was (0.338): `until_us`, a `StopHeard.word_us`; 0 before any. Read by `pai-gate`, which holds the lamp for a word until this has reached it |
| `CallOpen` | `call/open` | latest | 1 s / 3 s | Whether a line begun now is for the lamp without its name (0.435), from `pai-mind.service` alone (`WRITERS`): `open` (`why`: `touch`; `since_us`; `until_us`), absent while it isn't so. `pai-world` passes it on as `signals.open` |
| `CallPause` | `call/pause` | event | none / none | Whether somebody who paused in a line still open has finished (0.249), from `pai-mind.service` alone (`CallPause::WRITERS`), the answer to `hearing/line`'s `until_us`: `line`, `until_us` (the pause, as it came), `finished` (`yes`: the line ends there; `no`: it stays open, and another answer on the same pause may follow; `not_known`: nobody could be asked or no answer came, and how it sounded decides), `at_us`. `theirs` (0.331, only with `yes`): of a line told with `since_name`, which of its words are the caller's, from the first up to, not with, the second number. `to_others` (0.389, only when it is news): `true` once the line's words so far were said to somebody else or by a radio, `false` when later words of it say otherwise. `others_follow` (0.450, only with `no`): by the words, somebody else has spoken on after whoever called the lamp, so `pai-hear` has the caller's words cut out of the line; it holds after they have spoken on too. `leaves` (0.506, only with `not_known`): of a line that is over, the older line whose answer is under way and stays |
| `Impulses` | `skills/impulses` | latest | none (each second while any stands, once empty when the last ends) / 3 s | What the skills would start: at most 32 `impulses`, ids unique, each `id`, `skill`, `kind` (`owed`, `moment`, `own`), `words`, `plain` (a yes or no: its skill can say it in its own words if the mind is late, for an owed impulse or a moment with a plain way such as the hello, with words, never the lamp's own; absent or null is no. The words never travel here, contracts 0.3 and 0.8), `person`, `since_us`, `until_us` (not before it), `facts` (at most 16: numbers, yes or no, or short codes, never words). `pai-skills` writes `skills/impulses` |
| `ImpulseDecision` | `policy/decisions` | event | none / none | The choice's verdict on one impulse: today's `Decision` under its type name, with `about` `impulse` and `choice` the verdict, and beside it `impulse`, `verdict` (`go`, `wait`, `dropped`), `why`, with `by` a name and at most 16 `answers` keyed by short codes, `to` (`skill` or `mind`, for a go only and always for one), `opening`, `deadline_ms` (for a go only). Today's readers read it as a `Decision`; a `Decision` about anything else is no `ImpulseDecision`. The rule is `Impulse::verdict(opening, busy, now_us)`, once `lapsed` (`expired`) and the holds are passed: the contract's table by kind and opening, with its why codes (`open`, `owed`, `left`, `pausing`, `talking`, `talking_to_lamp`, `waited_long`, `nobody`, `no_world`, `one_at_a_time`), and the times as constants (`OWED_WAITS_AT_MOST` 120 s, `MIND_BEGINS_WITHIN` 2 s, `FIRST_WORDS_WITHIN` 3 s, `MIND_ANSWER_GRACE` 1.5 s, `MIND_AWAY_FOR` 30 s, `AGAIN_AFTER` 5 s doubling to `AGAIN_AT_MOST` 300 s, `OUTCOME_WITHIN` 30 s; contract 0.10) |
| `MindDecision` | `mind/decision` | event | none / none | What the mind decided: `id`, `cause` (`line`, `moment`, `repair`), `cause_id`, `also` (the ids of the earlier lines it answers, absent when there is none, 0.117), all its `acts`, however many (`actor`, `verb`, a closed `setting`: one short code, and `looked_back` for one a look back at its own words asked for, 0.416; a tasks act (`prepare`, `run`, `stop`, `cancel`, `sign_in`) says `accepted` or its refusal's code and never its target, contract 0.6), `models` (the models that answered, by name, each once, absent when none was asked, 0.422), `said`, `says` (the `speak/say` asks that carry a moment's or a talk's words, in order, absent when there is none, 0.115), `quiet` (why it stayed quiet, never with `said`), `withheld` (why its own words may be in no record: `sign_in`, 0.235), and of a remark of the lamp's own `about` (the ask of the earlier remark it is about) and `taken_up` (whether anybody took that one up; both stay on the lamp, 0.456). No words |
| `SttUse` | `voice/stt` | event | none / none | A speech-to-text model opened or closed under the speech split, by the former Software V2 worker, for one line: `model` (`nova`, `parakeet`), `open`, `why` (`line`, `reread`), `request` (the old voice's number for the line); `took_ms` exactly as it closes; a re-read's `from_us`, when its sound began, and as it closes `used`, whether its words are the ones answered. No words |
| `ThoughtStep` | `thought/step` | event | none / none | One step of the stream, by `pai-thought` alone (`WRITERS`: `pai-thought.service` as root): `id`, `at_us`, `seen_at_us` (when the newest picture it was shown was taken, absent when shown none), `last_saw` (`at_us`, `what`: for a step shown none, what the last picture showed and when it was taken), `felt` (`kind`, `since_us`: the feeling it holds and since when, absent when calm), `attends` (`to`: `person`, `thing` or `nothing`; `what`, which one in its own words, always for a thing and never for `nothing`; `since_us`: what it attends to when nothing asks for its head, contract 0.143; absent until a step names one), `withheld` (`care`: it was told of words the day's record may not have, so its own are kept out too, contract 0.124; absent when not), `cause` (`change`, `clock`), `cause_id` (what changed: a line's, an event's or an outcome's id; never for `clock`), `answers` (ten, `notes` left out when empty, short text of at most 480 bytes, one line, possibly empty: `seeing`, `listening`, `people`, `mood`, `awareness`, `thought`, `habits`, `selection`, `learning`, `notes`), at most 8 `actions` (`kind`: `body`, `light`, `skill`, `talk`, `task`, `note`, `intention`, never a `voice`: a `talk` is what to say, which `pai-mind` words; `what`, short text; `answers`, the `hearing/line` it answers: a `talk`'s goes only on `pai-mind`'s yes, and any other act's is the line in which a person asked for it, absent when it is the lamp's own idea; `args`, at most 8 by short code, 1,024 bytes as JSON; a `talk` with `args.when: "turned"` waits until somebody turns to the lamp, 0.288). **Carries words**, so it stays on the lamp (`STAYS_ON_THE_LAMP`) and no skill reads it |
| `ActRequest` | `act/request` | event | none / none | One act a mind of the lamp asks of `pai-act`, the shared action layer (`WRITERS`: `pai-thought.service` as root, `pai-mind.service`, `pai-attention.service` and `pai-expression.service` as `pai`; each other sender adds its own): `id` (`<step>-<n>` for a step's act, unique across restarts), `at_us`, `cause` (the step's id, a reflex's own cause, or null), `from` (`thought`, `attention`, `expression`, `talk`, `skill` for a step of a skill's run, and `app` for a person's own app once one sends here: what `pai-act` ranks by), `asked_by` (the line, touch or app's ask in which a person asked for it, or absent: the lamp's own idea), `drawn` (from `skill` alone: a move it drew, whole, as `body/move` takes it), `action` (a `StepAction` as `thought/step` carries it, never an `intention`), and, for a move or a light marked in the lamp's words, `when` (`of` the speech, `mark` the phrase), which `pai-act` waits for on `voice/phrase`. `pai-act` alone reads it and says done or cut on `act/progress` by `id`. **Carries words**, so it stays on the lamp (`STAYS_ON_THE_LAMP`) and no skill reads it |
| `Missed` | `world/missed` | event | none / none | What was said on one of `Missed::OF` (`hearing/line`, `call/verdict`, `mind/decision`, `voice/line`, `act/progress`) while `pai-world` was gone, said to it once more (contract 0.606): `topic`, `at_us`, `body`, and `boot`, which start of its writer said it there (0.609, optional). From whoever said it (`Missed::WRITERS`), for `pai-world` alone |
| `LookFound` | `look/found` | event | none / none | What a look of the lamp's own found to be another in a place it had seen before (contract 0.584), from the program that thinks alone (`LookFound::WRITERS`): `at_us`, `since_us`, `what`, `thing`, `who`, `nobody_between`, `unseen`, `twice`, `forgot_us`. `pai-world` puts it into `happened` |
| `LookAt` | `look/at` | event | none / none | Where a look of the lamp's own looked, once it has its answer, and the thing it found another there (contract 0.601), from the program that thinks alone (`LookAt::WRITERS`): `at_us`, `since_us`, `pose`, `thing`, `forgot_us`. `pai-world` makes the room of it |
| `RoomKnown` | a part of the world, `room` | | | What the lamp knows of the place it stands in (contract 0.601): `n`, `places` (`n`, `at`, `since_ms`, `looked_ms`) and `things` (`n`, `what`, `lies`, `place`, `gone`, `since_ms`, `older`, `told_ms`) |
| `MindState` | `mind/state` | latest | 1 s / 3 s | What the mind says back to the world (contract 0.152), from the program that thinks alone (`MindState::WRITERS`): `at_us` (when it was said), `thinking`, `why` when it can't (`asleep`, `offline`, `no_model`, `no_world`, `unanswered`: its last ask of the model failed and none has been answered since) and `since_us` (0.119). `attends` (`ThoughtAttends`, 0.143) is what the lamp attends to when nothing asks for its head: `to` (`person`, `thing` or `nothing`), `step` (the `thought/step` that named it), `since_us` (when that step began), `said_at_us` (when the newest step that said it again began, absent until one has), `seen_at_us` (when the newest picture it was shown was taken, absent when shown none) and `at` (where a thing is in that picture, 0.134). Kept until a step names another; absent before one does, and while it can't think. `why` is `gone` only in `pai-world`'s word, on `world/state`'s `signals.mind`. `aware`, `saw`, `felt` and `withheld` are what it noticed (contract 0.162), `told` (0.592) is the number of the last entry of `happened` that a whole thought was told, and `chose` (`MindReason`, 0.436) is why its newest steps that asked for an act did, by the step's id. **Carries words**, so it stays on the lamp; which thing it attends to is on `thought/step` `near` (`{at_us, somebody}`, 0.580): whether somebody is at the lamp's own desk by the newest look that could tell, if only an arm, and when that picture was taken; absent before anybody was seen there, asleep and while the eyes are shut. |
| `TalkState` | `talk/state` | latest | 1 s / 3 s | What the talk says back to the world (contract 0.162), from the program that talks alone (`TalkState::WRITERS`): `at_us`, `answers` (the last line it answered; absent before one and after a forget), `at_it` (words of it are still to come, or it waits to hear that they were said), `said` (its answer as far as it is written), `looking` (contract 0.315: each line it looks something up on the web for, since when, and `what`, each look's words (0.417), until what came is told or let go of) and `withheld` (`care`: its words may say again what the record may not have). `pai-world` shows it as `signals.talk` (`WorldTalk`: `line`, `since_us`, `said`, `withheld`) while the talk is at it or `voice/now` names that line. It stays on the lamp |
| `ActTurn` | `act/turns` | event | none / none | What became of each `act/request`, from `pai-act` alone (`WRITERS`: `pai-act.service` as `pai`): `id`, `cause` (or none), `asked_by` (who asked for it, where a person did), `from`, `kind`, `turn` (`given`, `follows`, `waits` or `passed`), `why` (a fixed code, only when passed over: `busy`, `before_ended`, `not_a_turn`, `leased`, `held`, `shut`, `world_holds`, `unknown_move`, `empty`, `seen`, `not_ours`, `already_set`, `not_carried`, `speech_over`, `phrase_passed`, `no_speech`, `too_many`, `withdrawn`, `over`, `stopped`, `unknown_work`, `not_theirs`, `unknown_act`), `at_us` and `of` (the line it answers or was asked in, or the speech whose words it goes with; 0.443). Ids and codes only, never words, so it may leave the lamp; a line not for the lamp is said `held` here (`ActTurn::check`) |
| `ActNow` | `act/now` | latest | 1 s / 3 s | What holds each device and what waits for it (stage 1, seam 1), from `pai-act.service` alone (`ActNow::WRITERS`): `head`, `voice` and `skills`, each `now` (an act, or null) and `waiting` (the next first). An act is `id`, `from`, `kind` (0.336; absent for the answer to a line, which is no ask), `asked_by` (absent: the lamp's own idea), `cause`, `what` (a move's or a skill's name, absent for a talk, whose `what` is words) and `since_us` (its turn's start, or when it was asked while it waits). `posture` (contract 0.119) is the last `stand` or `fold` that was done, as an act, `since_us` when it was done; dropped once the lamp is the other way, and absent while none is known. Ids and names only |
| `ActLibrary` | `act/library` | latest | 1 s / none | Every act the lamp can do (contract 0.197), from `pai-act.service` alone (`ActLibrary::WRITERS`): `acts`, each `name` (its file's) and `line` (what it shows, the first line its file says of itself), and with 0.221 `voice` (how the voice says the words it is marked on) and `voice_only` (it asks nothing of the body or the light), and with 0.256 `says` (what it says itself as it goes). Read from the files, none of them run, and told again when one changes |
| `ActAskRequest` | `act/ask/request` | event | none / none | The private ask `act/ask` (stem `pai_msgs/ActAsk`, stage 1's seam 1), from `pai-mind`, for an agent's work from `pai-control` or `pai-tasks`, and for what they have to say from `pai-skills`, `pai-control`, set-up and the updater, to `pai-act`: an `ActRequest` as on `act/request`, for an ask that answers a person. Private, as it and its answer may hold words. A talk comes with its words (`piece`) or a recording (`args.file`). Not a note or a marked act |
| `ActAskReply` | `act/ask/reply` | event | none / none | `turn` (`given`, `waits` or `refused`), `behind` (the ask it waits behind), `why` (a short code, only when refused), and the part's own `next` and `result` as they came. How the act ended is an end on `act/progress` under the request's id |
| `WorldView` | `world/state` | latest | as `WorldState` | Today's `WorldState` under its type name, with beside it `people` (at most 4: `track`, `known`, `familiar`, `near`, `facing`, `speaking`, `here_s`; what a person is doing stays out, contract 0.3), `here` (`someone`, `since_us`), `turn` (`state` as `TurnState`, `since_us`), `self` (`doing` {`who`, `what`, `since_us`}, `last` at most 8 {`ask`, `cause`, `act`, `outcome`, `why`}, `mood` {`awake`, `energy`, `warmth` 0 to 1, `felt`}, `needs` {`company`, `rest`, `curiosity` 0 to 1}, `health`, `posture` {`stand`, `share`, `since_us`, `asked`, `by_hand`, contract 0.82}, `waiting` {`kind`, `since_us`}, `hand` {`pushed`, `since_us`} from `body/hand`, contract 0.10), `touch` {`kind` as `TouchGesture`, `ms_ago`}, `air` {`feel`, `co2_ppm`, and since contract 0.326 `since_us`: since when it has felt so, absent when it wasn't heard to turn}, `hold` {`scope`, `why`}, `focus` {`track`, `why`: `called`, `speaking`, `facing` or `arrived`} from `attention/focus`; and since contract 0.149 `signals` (`WorldSignals`, what the senses said, as they said it; [world.md](world.md)) and `happened` (`WorldHappened`, with the words). Each is absent until filled; today's readers pass over them. `self.mood.felt`, `signals`, `happened` and `memory` stay on the lamp (`FIELDS_STAY_ON_THE_LAMP`, which now takes dotted paths), and all but the first are never given to a skill (`WorldView::for_skills`) |
| `WorldEvent` | `world/events` | event | none / none | `kind` (`arrived`, `left`, `paused`, `touch`, `outcome`, `hand_on`, `hand_off`, and a kind for each other change in the picture: the table in [world.md](world.md)), `at_us`, `ref` (null when none). Each also shows in the kept state |
| `WorldDoing` | `world/doing` | latest | 1 s / 3 s | What the person at the lamp is doing, for `pai-mind` alone (contract 0.5, #10529): `track` (the nearest face's, null when cleared or nobody in view), `kind` (the eyes' kind as a code, `none` when cleared), `sure` (0 to 1), `since_s`. Written by `pai-world` while `humans/doing_now` is fresh (15 s at most) and the seen-activity yes holds, cleared at once when either ends. Stays on the lamp (`STAYS_ON_THE_LAMP`); no skill reads it (`NEVER_READ`) |
| `WorldHappened` | in `world/state`, as `happened` | | | What happened, each once and in order, with the words (contract 0.149): `n`, the last number given, `picture.at_us`, when the newest picture was taken, and `entries`, at most 64 and the newest twelve finds, each `{n, kind, at_us, since_us, ref}` with `heard`, `judged`, `said` or `went` as its kind says, `rights` (which entry it puts right, and how) `turned` (a fact and whether it is so) or `found` (what a look of the lamp's own found, [0.584](contract/0.584.md); the newest twelve stay whatever else comes). `taken_back` has the numbers of entries that were told and aren't so any more ([0.586](contract/0.586.md)). A line in it has `early` ([0.587](contract/0.587.md)), all of `hearing/line` ([0.589](contract/0.589.md)), and `call` beside its judgment ([0.588](contract/0.588.md)). A hand on the lamp is one `touch`, once it is off, with what it was in `touched` ([0.572](contract/0.572.md)). A new start of `pai-world` goes on with it, words and all unless something was forgotten in between ([0.608](contract/0.608.md)), and says so (`anew`, [0.571](contract/0.571.md)). It stays on the lamp |
| `GateSenses` | `gate/senses` | latest | 500 ms / 1.5 s | Whether the senses may take anything in: `open`, `why` (always when shut) |
| `GateMaySay` | `gate/may_say` | latest | 500 ms / 1.5 s | What the lamp may say (0.367): `may` (`nothing`, `set`, `all`), and `ends_before_us` where a person asked for less |
| `GateHold` | `gate/hold` | latest | 1 s / 3 s | What every actor and the choice hold: at most 16 `scopes`, each a `GateScope` (`own`, `speak`, `move`, `light`, `all`; a scope this version does not know is passed over and the known ones still hold), `why` (always when any; `maybe_stop` with `move`: the lamp may have been told to stop, contract 0.67 and 0.308), and then `word_us`, the newest word it holds for (0.338). `told_to_wait` (0.346): the lamp was told to wait, in which `line` and `since_us`, and nobody has spoken to it or touched it since; nothing is held for it. Readers ask `holds(act, output)`: only the lamp's own acts are ever held; what is owed or a person asked never is, and every act the mind calls in answer to a person's line is a person's (contract 0.9) |
| `GateStop` | `act/request` (0.151) | event | said once / 3 s held | A person's stop, as `pai-gate` alone asks it, an `ActRequest` of kind `stop` (`GateStop::asks`, `GateStop::of`; contract 0.57): `id`, `by` (`said`: a line `pai-mind` judged a stop; `touch`: a press the controls read as one; `wait`: a line judged a "wait", 0.346, which nothing is held after), `at_us` (when the gate took it), `said_us` (0.122: when the person asked, never later). Every actor ends what it has under way, and `pai-body` stops the motors on it at once, from `pai-gate.service` alone (`GateStop::WRITERS`); `gate/hold` holds `all` for 3 s after it |
| `GateAskStopRequest` | `gate/ask_stop/request` | event | none / none | The ask `gate/ask_stop` (stem `pai_msgs/GateAskStop`, contract 0.122), from `pai-mind` to `pai-gate`: the model that answered a line found it a stop. `line`, and `said_us`, when that line ended. Private, as it names who may ask; no words |
| `GateAskStopReply` | `gate/ask_stop/reply` | event | none / none | `said`: the stop was asked for it; false when a stop asked no earlier had ended all of it already, so an ask repeated stops nothing twice |
| `GateMuteRequest` | `gate/mute/request` | event | none / none | The ask `gate/mute` (stem `pai_msgs/GateMute`, contract 0.19), to `pai-gate`: a person's mute (`muted: true`, with `reason: "sleep"` for a lamp put to sleep, and `muted_by`) or its lift (`muted: false`, with neither), and `by`, who asked: `button`, `head`, `computer` (its lift lifts its own mute alone) `app` or `said` (a person's "go to sleep"). Private: only `pai-controls`, `pai-control`, `pai-cloud` and `pai-mind` may ask |
| `GateMuteReply` | `gate/mute/reply` | event | none / none | `muted`, the mute as it now is, and `kept`, whether it is on the disk: a mute that isn't yet still shuts the senses, and the gate goes on trying. A lift that couldn't be kept is refused |
| `MemoryAhead` | `memory/ahead` | latest | 1 s / none | Whether memory holds a recall for the open line (contract 0.5): `line` (null when none), `known` (a recall under way or ready is only for a known person; an unknown one's is `none`), `state` (`recalling`, `ready`, `none`), `entries`, `took_ms` (null until done), `at_us`. No words, no person's id: the lines come by the private ask `memory/recall {ahead: line}`, the caller's own line. Written by `pai-memory`, read by `pai-mind` |
| `MindHearRequest` | `mind/hear/request` | event | none / none | The ask `mind/hear` (stem `pai_msgs/MindHear`), from `pai-cloud` to `pai-mind` in Software V3: a note the lamp or one of its programs wrote for the talker to word, on no `hearing/line` as nobody said it: `line` (an ID from the caller), `words` (1 to 4,000 bytes), and `care: true` on a care turn, which the mind doesn't journal (0.121). A person's line comes on `hearing/line` (0.153). The earlier worker used this service for the end of a second reading: `again: true` with the better `words` or none, and `none_heard: true` when it was read whole and there were none (0.232). Private, so no observer sees it. Answered within 100 ms |
| `MindHearReply` | `mind/hear/reply` | event | none / none | `accepted`, or not with `why` |
| `MindMomentRequest` | `mind/moment/request` | event | none / none | The ask `mind/moment` (stem `pai_msgs/MindMoment`), from `pai-act`: a step's `talk` (`MindTalk`: `id`, `what` 1 to 480 bytes, a step's own bound, `answers` a line or none; contract 0.33; `args`, its `feeling`, `moves` and `light`; 0.97; `task`, the work it offers, 1 to 480 bytes; 0.109), `opening` and `deadline_ms`. No `impulses` any more (0.447) |
| `MindMomentReply` | `mind/moment/reply` | event | none / none | `taken` (the talk's id or none, `check_answers`), `said` (never of nothing taken), `why` (a short code, only when nothing was said) and `say` (the `speak/say` ask that carries the first words; without `said`, the voice was asked and gave no answer, and that ask's own end tells whether they were said) |
| `SkillsRunRequest` | `skills/run/request` | event | none / none | The ask `skills/run` (stem `pai_msgs/SkillsRun`), from `pai-choice` and `pai-mind`: `id`, `cause`, `claim` (today's `Claim`), `renews` (the ask a renewal extends, contract 0.5: a fresh id, no outcome of its own), `skill`, `impulse`, `args` (facts, never words), `said_us` (0.122: when a person asked for it, as `body/move`'s) |
| `SkillsRunReply` | `skills/run/reply` | event | none / none | `accepted`, or not with a `why`. How the run went is a `RobotOutcome` |
| `BodyMoveRequest` | `body/move/request` | event | none / none | The ask `body/move` (stem `pai_msgs/BodyMove`), later than the first loop: `id`, `cause`, `claim`, `renews`, `move`, and `drawn` for a move sent whole (`DrawnMove`: `step_ms`, `frames`, `hand_over_at_ms`, `path`, `smooth` or for a recording `straight`, 0.197, and `as_it_is`: it never stands a folded lamp up), and `level`, 1 to 5, 1 for the small look, a glance, `asked_at_us` (when the ask was made) and `said_us` (0.122: when a person asked for it, compared with a stop's own) |
| `BodyMoveReply` | `body/move/reply` | event | none / none | `accepted`, or not with a `why`. How the move went is a `RobotOutcome` |
| `SkillsBriefRequest` | `skills/brief/request` | event | none / none | The private ask `skills/brief` (stem `pai_msgs/SkillsBrief`, contract 0.7), to `pai-skills` for a named `skill` or the list (`all`). The schedule reads the list for enabled page times |
| `SkillsBriefReply` | `skills/brief/reply` | event | none / none | `brief`: the skill's own line on how it wants to be worded, from its manifest, 1 to 300 bytes, one line, or null for none. Nobody asks for it now (0.447). For `all`, each listed page can include its `schedule` while on. A paused skill includes `rest` with its `reason` and the monotonic deadline `until_us` for suggesting again |
| `SkillsTurnRequest` | `skills/turn/request` | event | none / none | The private ask `skills/turn` (stem `pai_msgs/SkillsTurn`, contract [0.296](contract/0.296.md)), from `pai-act` alone to `pai-skills`, for what a person said: `skills`, 1 to 64 names, and `to` (`on`, `off`, `off_until_tomorrow`); without `to` nothing changes |
| `SkillsTurnReply` | `skills/turn/reply` | event | none / none | `skills` gives each switch’s current state. A write also reports the previous state of each named switch and whether it was saved. `until_restart` means saving failed and the change lasts until restart or a new choice. Refused `no_skill` or `part_of_the_robot`, and then none is turned |
| `SkillsOpenRequest` | `skills/open/request` | event | none / none | The private ask `skills/open` (stem `pai_msgs/SkillsOpen`, contract 0.188), from `pai-tasks` alone to `pai-skills`, as a skill's run starts: `skill` |
| `SkillsOpenReply` | `skills/open/reply` | event | none / none | `page`: the whole of its `SKILL.md`; `folder`: the absolute path of its script and files, read only. One that isn't there or may not run is an error with its code |
| `MemoryPerson` | `memory/person` (service) | event | none / none | The private ask `memory/person` (stem `pai_msgs/MemoryPerson`, contract 0.24), from `pai-skills` alone to `pai-memory`: `{who: "owner"}` (`ask_owner`, the only ask) gives `Person {name}`, the owner's name as typed at setup, from memory's credential (`--owner-file`), one line of 1 to 64 characters with no control character, or null for none. Private, as its answer is a person's name ([memory.md](memory.md)) |
| `ThoughtForget` | `thought/forget` (service) | event | none / none | Private from memory to the thinking. `{before, after, about}` gives `{forgot}` ([0.493](contract/0.493.md)). |
| `ThoughtFound` | `thought/found` (service) | event | none / none | The private ask `thought/found` (`pai_msgs::thought_found`, contract 0.423) from `pai-mind` to `pai-thought`: `{id}` gives `{query, found_s_ago, results}`, the pages of a look-up the thinking made itself, or the refusal `gone`. Private, as the web's words and what was looked up are in no journal |
| `WorldPart` | `world/part/<name>` | latest | none / none | One part of what the lamp knows, whole (contract [0.600](contract/0.600.md)), from `pai-world` alone (`WorldPart::WRITERS`): `name`, `run_us`, `n`, `forgot_us`, `body`. A reader takes it by `PartsHeld`, never by itself. None is said yet |
| `WorldParts` | in `world/state`, as `parts` | | | Which of its parts are so now (contract 0.600): `run_us`, `forgot_us` and `n`, each part's name with its number. Absent: there are none |
| `WorldAsk` | `world/ask` (service) | event | none / none | The private ask for parts one hasn't got as `world/state` names them (contract 0.600), to `pai-world`: `{parts: [{name, held}]}` gives `{parts, nothing_new}`. Nobody answers it yet |
| `CameraGlimpse` | `camera/glimpse` (service) | event | none / none | The private ask `camera/glimpse` (`pai_msgs::camera_glimpse`, contract 0.73), from `pai-thought`, from `pai-control` for an agent that asks to `see` (0.204), and from `pai-mind` for the talk's own `see` (0.237), to `pai-eyes`: `asked` takes `{}` (640) or `{longest: 160..1280}`, with `larger` for a second size (0.488) or, from `pai-thought` alone, `of_us` for the frame of its last picture (0.535), and the answer is `Glimpse {width, height, at_us, at_unix_ms, changed_pct?}` (how much changed since the one before, in percent) with the camera's newest frame attached as a JPEG, or the refusal `no picture` when the camera is shut, its permission ended or its frame older than 2 s. Private, as its answer is a picture, sent only as the reply's attachment ([eyes.md](eyes.md), "The stream's glimpse") |
| `SoundPair` | `sound/pair` (service) | event | none / none | The private ask `sound/pair` (`pai_msgs::sound_pair`, 0.551), from `pai-stop` alone to `pai-sound`: `{until_us}`, the stamp of a block of `mic2/over_voice`. The answer is the same with the four seconds up to it attached: what microphone 2 heard before anything was taken out (64,000 samples at 16 kHz), then what the speaker was given beside it (96,000 at 24 kHz), 16 bits each. Or the refusal `not that sound`: there aren't four seconds in one piece up to then, or the senses were shut since. Sealed memory to that one caller, so it is on no topic and in no recording ([stop-word.md](stop-word.md)) |
| `MemoryPage` | `memory/page` (service) | event | none / none | The private ask `memory/page` (stem `pai_msgs/MemoryPage`, contract 0.40), from `pai-thought` alone to `pai-memory`: `Page::asked` takes `{page: "yesterday" \| "today" \| "place" \| "self"}` or `{page: "person", who}` (a memory person id) and gives `Answer {page, day, text}`, the page as written or its newest lines within 8 KiB (`newest`), and an empty text for no page. From `pai-mind`, `{page: "told", who?: person}` gives `{today, week, person?}`, all three as they are now, in one reply (`pai_msgs::MemoryTold`) (contract 0.239). Private, as its answer is words ([memory.md](memory.md), "The pages") |
| `Remember` | `memory/remember` (service) | event | none / none | The private ask `memory/remember` to `pai-memory`. `pai-voice`'s asks have no type here. `pai-thought`'s is a moment kept for good (`pai_msgs::memory_moment`, contract 0.103): `Moment {op: "moment", at_unix_ms, feeling, text}` with the moment's picture attached as a JPEG |
| `MemoryNote` | `memory/note` (service) | event | none / none | The private ask `memory/note` (stem `pai_msgs/MemoryNote`, contract 0.58), from `pai-act` alone to `pai-memory`: `Note {id, cause, what, about?}`, a note the stream keeps (`what` one line of 1 to 280 characters, `about` a memory person id), checked by `Note::check`, gives `Answer {taken}` or `{taken: false, why}` (`full`, `none`, `failed`): the line goes on today's page, or the person's page when `about` names them. Private, as it carries words ([memory.md](memory.md), "The pages") |
| `MemoryNight` | `memory/night` (service) | event | none / none | The private ask `memory/night` (stem `pai_msgs/MemoryNight`, contract 0.295), from `pai-learn` alone to `pai-memory`: what is still to be written about the people from the days that are over (`memory_night::Ask`: `owed`, `day`, `week`, `keep`). The texts for the model and what it said are attached, **words** never logged |
| `MemoryRecord` | `memory/record` (service) | event | none / none | The private ask `memory/record` (stem `pai_msgs/MemoryRecord`, contract 0.124), from `pai-thought`, `pai-mind` and `pai-act` alone to `pai-memory`: an empty body with a `memory_record::Row` attached as JSON (`id`, `what`, `at_ms`, `at_us`, `began_us`, `care`, `facts`, `words`, `parts`; at most 4 MiB), checked by `Row::check`, gives `{ok}`, or the error `full` or `none`. What the lamp did and why, kept for a day and gone at any forget ([memory.md](memory.md), "The day's record") |
| `MemoryRoutines` | `memory/routines` (service) | event | none / none | The private ask `memory/routines` (stem `pai_msgs/MemoryRoutines`, contract 0.62), from `pai-tasks` alone (the night's tidy) to `pai-memory`: `routines::Ask {who, routines}`, a memory person id and at most 8 lines each in the one form `- HH:MM DAYS: what` (`Routine::parse`), gives `routines::Answer {taken}` or `{taken: false, why}` (`full`, `none`, `failed`): the person's page's `## Routines` section, written whole under its title; an empty list removes it. A routine is a fact the stream reads, never a rule ([memory.md](memory.md), "The pages") |
| `CameraDecoded` | `camera/decoded` | latest | 1 s / 1 s | The vision split's announce (contract 0.13, [vision-split.md](vision-split.md)), from the ring's holder (`pai-eyes` until step 11, then `pai-eyes-capture`) to the vision programs: `gen` (the ring's generation, from 1, new at each camera open), `frame` (the camera frame decoded, as `camera/image`'s `frame`, a field that comes with step 2), `look` (its ring slot is `look` mod 3, `slot()`), `at_us` (the capture stamp), `at_unix_ms`, `width`, `height` (the full frame), `filled` (look slots holding a look, 0 to 3), `closed` (the camera closed or its permit lapsed: the ring was zeroed and dropped). No pixels: they stay in the ring. Nothing publishes it yet |
| `CameraRingRequest` | `camera/ring/request` | event | none / none | The private ask `camera/ring` (stem `pai_msgs/CameraRing`, `PRIVATE`), served by the ring's holder (`pai-eyes` until step 11, then `pai-eyes-capture`), called once by each of the eight vision programs in `CALLERS`. Empty: who asks is the bus's to know |
| `CameraRingReply` | `camera/ring/reply` | event | none / none | `accepted` with `gen` and the ring's `layout` (`RingLayout`: `bytes`; `ring_head_bytes`, the ring's own head at 0; `slot_head_bytes`; `jpegs` and `looks` as `RingSlots {at, count, stride}`, slot `n` at `at + (n mod count) * stride`, 3 look slots; `planes` and `frame` sizes in pixels, three bytes a pixel (`Pixels::bytes`, none on an overflow); `jpeg_at`, `jpeg_most`, `planes_at`, `frame_at` give the offsets; `check` refuses an empty part, a slot inside the ring's head or past `bytes`, overlapping runs, a look slot too small for its pictures and any sum that overflows; the offsets saturate, never wrap), the ring itself the reply's attachment, a memfd sealed for reading; or not, with a `why` (`closed`) |
| `FacesMarks` | `humans/faces/marks` | latest | none / none | The faces' five marks of one look, from `pai-eyes` to speaking, gaze, who, hands, seems and activity: `frame`, `at_us`, at most 16 `faces` (`VISION_FACES_MOST`: the writer keeps the 16 it is surest of), each `id` (as `humans/faces/tracked` has it, once) and `marks`: five `[x, y]`, each a fraction of the picture from the top left, outside it for a face half out of view but within `FaceMarks::REACH` (−1 to 2), in the order left-of-picture eye, right eye, nose, mouth's left corner, its right. Stays on the lamp |
| `FacesSpeaking` | `humans/faces/speaking` | latest | none / none | Whether each face speaks, for one look, from `pai-eyes-speaking` to `pai-eyes`, which folds it into `humans/faces/tracked`'s `speaking`: `frame`, `at_us`, at most 16 `faces`, each `id` and `speaking` (today's `Speaking`, its `score` a number from 0). Stays on the lamp |
| `FacesGaze` | `humans/faces/gaze` | latest | none / none | Where each face looks, for one look, from `pai-eyes-gaze` to `pai-eyes`, which votes it into `humans/faces/tracked`'s `looking`: `frame`, `at_us`, at most 16 `faces`, each `id` and `angle_deg` (0 to 180, from the camera; looking at 16 or less over the last second). Stays on the lamp |
| `FacesMouth` | `humans/faces/mouth` | latest | none / 2 s | How wide the largest face's mouth is, for one look, from `pai-eyes` to `pai-thought`: `at_us` (when the picture was taken) and `faces`, one at most, `id` (as `humans/faces/tracked` has it) and `width`, over the distance between the eyes' middles; empty where it can't be measured. A look that was passed over says nothing, so go by `at_us`. A measure that says when to look at a face, never how somebody feels. Stays on the lamp |

`ImpulseDecision` and `WorldView` keep the type name and kind of the topic
they grow (`pai_msgs/Decision`, `pai_msgs/WorldState`), as contract 0.1
asks of a grown topic: the bus refuses a second type on a topic. An ask's
request and reply are version 1 events of `<stem>Request` and
`<stem>Reply`, as `pai_bus::service` declares them.

## The skills contract

Added by the seventh builder on 2026-10-16 (#938). The type lives in
`src/skills.rs` and is re-exported at the crate root; `skills_topics()` and
`declaration_of()` find its topic, and `first_topics()` is unchanged.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `SkillEvent` | `skills/events` | event | none / none | One stage of a run of a physical skill ([skills.md](skills.md)): the skill's name, the `SkillStage` (`triggered`, `asked`, `answered`, `done`), why in words, and, with `answered` only, whether the Policy `allowed` it |
| `SkillHolds` | `skills/holds` | latest | none / none | `pai-skills`' long held triggers and the nudges' limits kept across a short restart (#10709): its own record `{"version", "boot", "written_us", "holds", "limits"}`, or `"unknown": true` with no holds when it can't be kept (over `PAYLOAD_MOST`, 59,000 bytes, or not published). Read by `pai-skills` at its start on the same boot |
| `SkillTools` | `skills/tools` | latest | none / none | Where `pai-skills` keeps the skills' tool catalog (#10709): `file`, the absolute path of its `tools.json`, never the file. Said once at its start with `--tools-dir`. The voice reads the skills' tools there when it is in its skills folder |
| `SkillFolder` | `skills/folder` | latest | none / none | The skills folder and what it holds (#10709): `folder`, its absolute path, and `fingerprint`, the SHA-256 in hex of each file's path under it, size and time written (`folder_fingerprint`; hidden files and `tests/` left out). Said by the manage helper and lamp-update when it changed; read by `pai-skills`. Never the files |
| `SkillPush` | `skills/push_kept` | latest | none / none | The skill push `pai-control` keeps for the manage helper (#10709): `folder`, the push folder's absolute path (`/var/lib/pai-control/push`), and `sha256`, the kept package's SHA-256. Said once `push.json` and `package.tar` are written, before the helper is asked; the helper refuses a push of another SHA-256 said for its push folder. Never the files |
| `SkillTask` | `skills/tasks` | event | none / none | A skill's `do.task` run and its answer at its gate (#7873): the skill's name and a `SkillTaskStage`. `pai-tasks` (with `serve --progress`) says `started` with the run's id (`task-<ms>-<pid>-<n>`, as its journal names it) and the engine it began on, then `ran` or `failed`; `pai-skills` says `held` with the gate's own reason (`not alone`, `a voice heard`, `private`), then `told` or `dropped`. `run` only with `started`/`ran`/`failed`, `engine` only with `started`, `gate` only with `held`. Never a word of the task's, the agent's or the answer's: a skill's run is no task in the store, so `tasks/status` never lists it |

Published by `pai-skills` only. `check()` holds the name to 1 to 64
lowercase letters, digits and hyphens, `why` to 2,000 bytes, and `allowed`
to `answered`. `SkillStage` is an enumeration: a stage this version does
not know refuses the message.

## The texting contract

Added by the Fourth on 2026-10-19 (#1673). The types live in `src/chat.rs`
and are re-exported at the crate root; `chat_topics()` and
`declaration_of()` find their topics, and `first_topics()` is unchanged.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `ChatIn` | `chat/in` | event | none / 60 s | A text the person sent from the Autonomous app ([messages.md](messages.md)): the `run_id` `pai-cloud` acked it with, the app's `session_id` if it gave one, the text, and `speak` (say the reply aloud too; off unless asked) |
| `ChatOut` | `chat/out` | event | none / none | A piece of the lamp's answer: the `run_id` it answers (none only for task news), the `session_id`, the `ChatPart` (`delta`, `final`, `error`, `task_news`) and its text |
| `MessageOut` | `messages/out` | event | none / 10 min | A short text the lamp sends unasked, for the person's phone: `from` (`skill:<name>`) and `text`, one line of at most 280 bytes; guard mode's news ([messages.md](messages.md), "Unasked texts"). Published by `pai-skills`; `pai-cloud` subscribes and sends it to the person's phone ([messages.md](messages.md), "Unasked texts") |

In Software V2, `pai-cloud` published `chat/in` and the text worker published `chat/out`. See [the current text paths](messages.md). `check()`
holds a run or session name to 1 to 64 letters, digits, `-`, `_`, `.` or
`:`, and a text to 16,000 bytes; a `ChatIn` has words in it, and a `ChatOut`
carries a run unless it is task news, which never does. Photos and files
are not carried yet: a bus message is at most 60,000 bytes. A `ChatIn`
lasts `CHAT_ANSWER_WITHIN` (60 s), the minute `pai-cloud` waits for its
answer before it ends the run, so one still queued after that is passed
over, never answered (the reviewer on #1713).

## The devices contract (#7470)

The owner's desk and Hydrate bottles, reached through the cloud
(`PAI_DEVICES=on`, off unless set). The types live in `src/devices.rs`;
`devices_topics()` and `declaration_of()` find their topics.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `DevicesAsk` | `devices/ask` | event | none / 10 s | One question or command by its `req_id`: `list`, `state` of a `device_id`, or a `command` to a desk, `goto_height` (60 to 132 cm) or `stop`. **Asked by nobody in Brain v3,** and `PAI_DEVICES` is on in no unit; `pai-cloud` would send it up as `devices.list.get`, `devices.state.get` or `devices.command` |
| `DevicesAnswer` | `devices/answer` | event | none / 30 s | The cloud's reply under the same `req_id`: `list` (the owner's devices), `state` (`height_cm`, `online`, `today_ml`, `sips_today`, `goal_ml`, each only when the cloud has it), `command` (`ok`, `refused` or `error`, and its reason for the journal), or `none` with why the lamp has no answer (`timeout`, `away`, `unlisted`, `busy`, `cancelled`). Published by `pai-cloud` |

`pai-cloud` takes an ask only from the publisher `voice`, sends a desk
command only to a desk and a state only for a device the cloud's last list
gave it, and answers any other `unlisted` without sending. At most 8 asks wait
and 20 are taken a minute (`busy`); a `stop` skips both, goes first, and
cancels every command still waiting. An ask is sent once, never again after a
reconnect: with the broker away it is answered `away`. `ok` to a command means
it was handed to the desk, not that the desk moved: read `state` after.

## Lamps on one network

`src/brain_lamps.rs`; the program is [pai-lamps](programs/pai-lamps.md). No program of the developer kit is offered these topics.

| Type | Topic | Kind | Every / lasting | What it says |
|---|---|---|---|---|
| `LampsAskRequest` | `lamps/ask/request` | event | none / none | The private ask `lamps/ask` (stem `pai_msgs/LampsAsk`), from `pai-mind` and `pai-thought` alone: `op` (`tell`), `id`, `text` (one line, at most 400 characters), `to` (one lamp's name; absent, every lamp) (contract [0.555](contract/0.555.md)) |
| `LampsAskReply` | `lamps/ask/reply` | event | none / none | At once: `accepted`, and `why` (a short code) only when refused (contract [0.555](contract/0.555.md)) |
| `LampsNear` | `lamps/near` | latest | none / none | The names of the lamps heard from in the last 90 s, said when that changes. Nobody vouches for a name (contract [0.555](contract/0.555.md)) |
| `LampsHeard` | `lamps/heard` | event | none / none | What another lamp said, once: `id`, `from`, `to`, `mine`, `text`, `in_a_row` (which message between lamps since a person spoke), `at_us` (contract [0.555](contract/0.555.md)) |
| `LampsSpeaking` | `lamps/speaking` | event | none / none | Another lamp began or stopped speaking: `from`, `on`, `ms` (how long, once it stopped; absent when its end was never heard), `name` (while the name sounds in what it says; said again as that ends), `at_us`. `words` only in the comparison's build, which no lamp has. Nothing reads it yet: `pai-mind` does in the next step (contract [0.555](contract/0.555.md)) |
| `LampsSent` | `lamps/sent` | event | none / none | Once a text has been said the last time: `id` (the ask's), `got` (the lamps that said they have it), `at_us` (contract [0.555](contract/0.555.md)) |

## The attachments contract (#7659)

A photo or a text the owner sent from the app (`PAI_ATTACHMENTS=on`, off
unless set). The type lives in `src/attachments.rs`; `attachments_topics()`
and `declaration_of()` find its topic.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `AttachRef` | `attachments/arrived` | event | none / 120 s | Where an attachment from the app is, never its bytes: `path` (`/run/pai-attachments/<id>` on a lamp), `id` (16 lowercase hex, its SHA-256's start), `kind` (`photo` or `text`), `mime` (`image/jpeg`; `text/plain` or `text/markdown`), `bytes` (at most 184 KiB for a photo, 64 KiB for a text) and `sent_at` (Unix ms, 0 if unsaid). Published by `pai-cloud` ([cloud.md](cloud.md), "A photo or a text from the app"); the second route's worker takes it only from `cloud` and only in that folder ([second-voice.md](second-voice.md), "A photo from the app") |

`check()` holds the id to 16 lowercase hex, the path to an absolute one
ending in the id, the mime to the kind's, and the size to 1 byte up to the
kind's bound. The 120 s is the window the owner's next line carries it in.

## The reports contract

Added by Jarvis on 2026-10-19 (#1683). The types live in `src/reports.rs`
and are re-exported at the crate root; `reports_topics()` and
`declaration_of()` find their topics, and `first_topics()` is unchanged.

| Type | Topic | Kind | Period / lifespan | Meaning |
|---|---|---|---|---|
| `ReportsRequest` | `reports/request` | event | none / none | A part asks for health and crash reports to stop: `share`, and `held` (left out when false) when the line's answer was held. `pai-cloud` takes only `false` from the bus, which anything on the lamp can write ([cloud.md](cloud.md), "Health and crash reports") |
| `AccountState` | `account/state` | latest | 5 s / 15 s | Whether this lamp's login is no longer accepted (`signed_out`) and how long that has lasted (`for_s`), said by `pai-cloud` with `PAI_SERVICES=on` and read by `pai-world`, which tells it as `self.signed_out_since_us` (contract 0.343) ([cloud.md](cloud.md), "Signed out"). No voice print is kept any more, and `pai-eyes` removes an old one ([services.md](services.md)). Past its lifespan or absent means signed in |
| `SetupLanguage` | `setup/language` | latest | none / none | The owner's language as setup keeps it (`{language: "en" \| "vi" \| "ja" \| "zh" \| "ko" \| "fr" \| "da" \| "es" \| null}`), published kept by `pai-setup` at each start of the lamp (`pai-setup-language.service`) and by the change helper after each new language, and read by `pai-skills` for the turn-off's spoken yes by `pai-control` for a program's `lamp.language` and by `pai-cloud` for `system.info`'s `host.language` ([setup.md](setup.md), "The owner's language on the bus"). Absent or null means English, as no language file was (#10709's A41) |
| `SetupMeeting` | `setup/meeting` | latest | none / none | What a new lamp has met since it was set up (`{began_ms?, ended_ms?, greeted_ms?, seen_ms?, face_ms?, petted_ms?, called_ms?, updating}`, contract 0.212): each the time it came true, and whether the first update is still owed. Kept by `pai-setup`; read by `pai-world` for `world/state`'s `self.meeting` ([brain-v3-first-talk.md](brain-v3-first-talk.md)). Never said by a lamp set up before it |
| `SetupVoice` | `setup/voice` | latest | none / none | The voice the lamp speaks in (`{voice: "Brian" \| null, own?: "HeyGen"}`): the one chosen, else the language's; `own` names the service when it is the person's own, with `voice` null where the service knows it by an id alone. Published kept by `pai-setup` whenever it publishes `setup/language`, after each new voice, and after each change of a person's own keys; read by `pai-mind` for `status` and by `pai-act` before it takes another ([setup.md](setup.md), "The owner's language on the bus") |
| `SetupZone` | `setup/zone` | latest | none / none | The time zone a person gave the lamp (`{zone: "Asia/Ho_Chi_Minh" \| null}`), published kept by `pai-setup` whenever it publishes `setup/language` and after each new zone, and read by `pai-world` for `world/state`'s `zone` ([setup.md](setup.md), "The owner's language on the bus"). Null while the zone is still the image's own |
| `SetupPlace` | `setup/place` | latest | none / none | The area a person set in the app for where the lamp stands (`{name: "Thao Dien, Thu Duc" \| null}`, contract 0.302): its name, never the position. Published kept by `pai-setup` whenever it publishes `setup/language`, and at once after it is set or cleared; read by `pai-mind` for a search about here ([owner-place.md](owner-place.md)). Null while none is set |
| `SetupCharacter` | `setup/character` | latest | none / none | How a person wrote in the app that they would like the lamp to be (`{words: "calm, a bit cheeky" \| null}`, contract 0.375), at most 200 characters on one line. Published kept by `pai-setup` whenever it publishes `setup/language`, and at once after it is set or cleared; `pai-mind` and `pai-thought` tell their models it in one sentence, right after who the lamp is ([chosen-voice.md](chosen-voice.md)). It never leaves the lamp and no skill reads it |
| `EyesNear` | `eyes/near` | latest | 600 ms / 1.5 s | The near face's height as a share of the picture's (`size`, 0 to 1), said by the eyes after each look that finds a face, with no picture, place or identity; **read by nobody in Brain v3**; it was for the old voice's `speak_up` and pai-body's first stand ([speaking-first.md](speaking-first.md)). Past its lifespan or absent means nobody seen. A file in the eyes' runtime folder until 12 Dec (#10152) |
| `EyesLight` | `eyes/light` | latest | 1 s / 3 s | How light the camera's picture is: the mean luma (`luma`, BT.601, 0 to 255) of the picture each look is made from, said by the eyes at the first look after the camera opens, then once a second and at once when it moves by a fifth or more (at least 3 levels), with no picture, place or person. In office light the camera holds it near 120; after a look that found no face in a picture under 70, the eyes make the next from it lifted ([eyes.md](eyes.md), "A dark picture"). `dark` (contract 0.301): whether that is dark, by the eyes' own bound, turning only with a real change past it; the first look after the camera opens doesn't say it. Past its lifespan or absent means no light known: the camera shut or the eyes not looking |
| `Bodies` | `humans/bodies/tracked` | latest | none (with each look while someone may be there) / 1 s | The body in view (`crates/msgs/src/bodies.rs`): `stamp`, the frame's capture time as its `camera/image` says it (wall-clock seconds), so a reader pairs a body with that frame; `bodies`, none or one (MoveNet SinglePose): its `score` (the points' mean, at least 0.2, `Bodies::LEAST_SCORE`) and `keypoints`, COCO's 17 in order (`Bodies::KEYPOINTS`: nose, eyes, ears, shoulders, elbows, wrists, hips, knees, ankles), each `x` and `y` a share of the whole frame from its left and top, 0 to 1, and a `score`; and `model`, the model's id. Never a picture, never who. Said by the eyes, MoveNet on the NPU (pai-npu's `pose`, asked on the bus's private call `npu/body` with the 192 by 192 input they fit from each look's own picture), with each look (2 to 4 a second, at most once each 100 ms) while their `room/presence` says someone, or while a sure body (both shoulders seen and apart) said within 20 s holds it, for up to 10 minutes after the last face or voice (`bodies::HOLD`, `bodies::MOST_HELD`), through `pose`'s own heat budget; nothing otherwise ([eyes.md](eyes.md), "The body in view"). `bodies_topics()` lists it |
| `Energy` | `character/energy` | latest | 5 s / none | How lively the lamp moves, 1 (as it always moved) to 5 (`level`), and whether the owner picked it or it was worked out from the character words (`chosen`), said by `pai-cloud` from `/etc/pai/setup/energy` whatever switch is set, for the body ([chosen-voice.md](chosen-voice.md), "Energy", #6893). A setting, not a reading: no lifespan, a reader keeps the last it heard; none heard is level 1 |
| `ReportsState` | `reports/state` | latest | 5 s / 15 s | Whether reports are being sent (`share`: the switch on and the person's choice, on unless they kept a no), how many wait (`queued`), and how the newest choice was made: `by` (`voice`, `app`, `setup` or null), `held`, and `at_s` (wall seconds) |

Published by `pai-act` (`reports/request`) and
`pai-cloud` (`reports/state`), the latter only with `PAI_REPORTS=on`.

## The owner's place (not a topic)

`pai_msgs::owner_place` (#4333, [owner-place.md](owner-place.md)) is no
message on the bus: it is the one copy of the owner's place's rules, read by
`pai-cloud`, by `pai-setup change` and by the voice. `Place` is
`{name, lat, lon, set_at}`: `name` an area name (the neighbourhood, district
or city as the phone's geocoder gives it, which the app builds from
sub-locality and locality), never a street address, checked only for 1 to 64
characters on one line, digits allowed ("District 1"); `lat`/`lon` already
rounded to 2 decimals by the app. `fit` checks the app's `data` and rounds it
(`rounded`: latitude to 0.01°, longitude to a step at least 1 km wide at the
cell's edge nearest the pole); `read` reads `/etc/pai/person/place` and
rounds again; `utc_time` keeps `set_at` as ISO 8601 UTC to the second.

## The chosen voice and character (not a topic)

`pai_msgs::chosen_voice` (#5394, [chosen-voice.md](chosen-voice.md)) is no
message on the bus either: the one copy of the rules for the owner's chosen
voice and character words, read by `pai-cloud`, by `pai-setup change` and
by the voice. `ELEVENLABS_VOICES` is the lamp's voice table (moved here from
the voice's `net::tts`), `fit_voice` takes a name of it or `""`,
`fit_character` takes plain text on one line of at most 200 characters or
`""`, and `told` is the sentence the model is given for the words.

## Required-face local contract (#8971, not a bus topic)

`pai_msgs::required_face` owns the one shared wire/proof implementation.
The Software V2 voice controller re-exported it as `onboarding::required_face::proof`. It depends on `pai-turn-owner::BootId`; it adds no
bus topic, socket, clock, entropy source or storage. The actual Eyes runtime
serves it, with `PAI_ONBOARDING_WALK_V2=on` in its own unit (no product sets it), on the bus's `eyes/who`
(#10152; the eyes' `--who-socket` is taken and ignored).
See [the trial and its limits](eyes.md#required-face-setup-trial-8971).

Each request/reply is one JSON line inside `required_face_v1`. Request
`operation` and reply `result` tags use snake case. Decoders reject unknown
fields, unknown enum values, trailing data and oversized bodies before
deserialization: at most 2,048 request bytes and 16,384 reply bytes,
excluding the terminal newline. Names are bounded to 160 UTF-8 bytes and
40 characters, must already be trimmed and contain no controls. Stable
person IDs retain the existing bounded shape, at most 32 bytes. For example,
a read-only request is
`{"required_face_v1":{"operation":"state"}}`.

The Software V2 trial required a Linux caller identified by the kernel as UID 0 in `pai-voice.service`.
Caller-supplied fields do not authenticate a service. Malformed or disabled
v2 traffic cannot fall back to legacy remembering. In v2, legacy ingress
allows only Who/List/ListWaiting; legacy Forget and all other mutations are
refused. The actual caller keeps
at most four pending RPCs, and the one Eyes writer has eight queued work
slots; full queues return typed unavailability.

| Request | Fields and meaning |
|---|---|
| `state` | No fields; read Eyes' durably current authority |
| `reserve` | `attempt`, `authority`, `recipe`, `target`; an exact idempotent reservation, not capture or a completed face save |
| `begin` | `binding`; enter that reserved attempt only after its whole notice acknowledgement and actual camera permission |
| `query` | `binding`; ask about precisely that attempt, including recovery after an unknown transport outcome |
| `cancel` | `binding`; fence capture/queued work, then reconcile with the authoritative writer; an already committed receipt wins |
| `release` | `binding`, `receipt` (the exact durable `receipt_id`, a `BootId`); release a completed reservation without changing its identity, bank or retained proof |
| `cue_finished` | `ticket`, `playback`; acknowledge the exact whole actual playback for an Eyes-issued cue |
| `forget` | `person`, `authority`; invalidate capture before the writer's scoped durable erasure |
| `inspect_target` | fresh `query` (`BootId`), nonzero 32-byte `target`; read the complete durable identity inventory without capture |

`Attempt` is `{boot, number}`, with a nonzero number and validated `BootId`.
`Authority` is `{privacy_epoch, reset_generation}`, owned and persisted by
Eyes, not inferred from a transient microphone hold. `Target` is either
`{"kind":"existing","person":...}` or
`{"kind":"new","display_name":...}`; the latter accepts `null` for a
declined name. Eyes allocates a new stable ID. Voice must not invent an ID
or a placeholder human name.

`Binding` carries the exact `attempt`, `authority`, opaque 32-byte `target`,
`gallery_revision`, `identity_revision`, `recipe` (currently `1`) and
`verification_bank`. Eyes alone selects that bank field on Reserve: `null`
means a new identity's first setup bank; a nonzero 32-byte digest means explicit
verification against the existing immutable bank. Supplying a bank field on
the Reserve request is rejected. Existing-bank verification preserves the
identity revision, including `0` for an imported identity's original 1–5 v1
prints. A new identity's first enrollment advances its revision exactly once.
The gallery revision advances exactly once for either completed attempt.
Checked revisions and exact target/request equality prevent a
retry from silently becoming a different enrollment. An older authority or
a conflicting target is not a new permission.

Corrected Voice requires an Existing reservation to match the requested target
and carry a bank. An older Eyes reply with `verification_bank: null` is refused
before checkpointing or capture; its exact ticket is retained for cancellation,
with uncertainty still held until acknowledgement. Older Voice rejects a
nonzero bank at identity revision `0`. Completing imported setup requires both
corrected parts; there is no fallback to unbound enrollment. Eyes also refuses
unsafe previously overwritten imported sidecars without automatic migration.

`CueTicket` is `{binding, cue, sequence}`. The only cues are `notice` (`1`),
`closer` (`2`) and `turn` (`3`). Turn is the single approved combined
left/right sentence; there are no independent left, right, look-away or
look-back playback tickets. `WholePlayback` carries
`{voice_boot, turn, revision, finished_us}` for the trusted player's actual
whole completion, not generated text or queued audio. The nonzero turn,
revision and finish time correlate the event; they are not authentication.
Eyes echoes the exact ticket and playback in `cue_accepted`. Exact retries
are idempotent; a reused token, wrong binding, future or out-of-order finish
is rejected. Captures must be newer than the applicable playback.

Replies are `authority`, `state_unavailable`, `reserved`, `progress`,
`verified`, `absent`, `cancelled`, `released`, `unavailable`, `conflict`, `cue_needed`,
`cue_accepted`, `forgotten`, `forget_unavailable`, `target_state` or
`target_unavailable`, with the fields in the
shared Rust types. Unavailability uses fixed reasons: `disabled`,
`unsupported`, `authority`, `quality`, `confirmation`, `classification`,
`camera`, `gallery`, `storage` or `busy`. A timeout is never `absent`.
After accepted notice and before `Begin`, `absent` means capture has not
started for that exact reserved binding; it does not allocate another
attempt.

`target_state` echoes the exact `query` and `target`, and carries the current
`authority`, gallery `revision` and `present` boolean. Zero is a valid revision;
it does not mean absence. This is an exclusive-writer read after canonical and
sidecar checks, with no uncertain write or pending erasure. Presence includes
live identities, pending reservations and retained receipts, even after a
reservation is released. Only `present: false` from that complete inventory
can support local checkpoint reconciliation. `target_unavailable` echoes the
query with a fixed refusal reason. A timeout, old peer, missing name, absent
reservation or changed authority never substitutes for this result. Voice must
authenticate the connected Eyes UID and service and bind the response to its
unchanged local setup state; the query token is correlation, not authentication.
This read uses the existing private typed endpoint and bounded writer queue,
works with the camera closed and adds no public topic or model tool.

Voice retains `forgotten` as a typed private erasure effect outside the model
answer. Its setup mailbox also binds the original walk ID, cancellation
generation and expected face receipt. The runner compares the erased person's
`PersonId::target_digest()` with the saved receipt target before clearing setup.
Unbound legacy forget packets cannot reset the required-face walk.
For an imported identity, `forgotten` acknowledges erasure of its sidecar data,
including descriptors, metadata, receipts, reservation and scoped crash copies.
Imported erasure retains an aggregate count (at most 20) bound to the original
source hash, with no per-person suppression ID. The count must match the missing
imported rows; survivors must match the pinned source, and no new identity or
reservation may reuse any original-source ID. Older strict readers refuse the
nonzero count field; corrected readers refuse old per-person tombstone files
without automatic migration.
The v1 file, source hash, opaque root additive metadata and external backups
remain unchanged by this product operation. Under the
[owner-confirmed trial policy](https://github.com/autonomous-ai/physical-ai/pull/9013#issuecomment-7267794462),
the operator must inspect active state, additive metadata and every retained
copy and erase the participant's identifying records and templates. Keep only
aggregates and a non-identifying erasure record. Source changes require a
reviewed replacement baseline; restoring pre-erasure state is prohibited.

`released` echoes the exact `binding` and `receipt`. Only a retained completed
receipt at the current authority can produce it. Exact replay is idempotent;
it does not rebind a stale receipt after startup or remove prior evidence.
The release permits a new explicit Existing attempt, never a shortcut past
verification. A transport loss requires replay/reconciliation of that same
release, not an assumed rollback or a new ID.

`progress` contains `binding`, `phase`, `anchors` and `verified` counts.
Phases are `admission_pending`, `collecting`, `awaiting_look_back`,
`verifying` and `commit_pending`. `admission_pending` has zero counts and
is not input readiness; the first admitted capture is separately observed.
Progress and a staged proof are not durable success.

`verified` contains a `Receipt`: the exact binding, `receipt_id`, exact
successor gallery revision, the identity revision required by its bound mode,
`durably_committed` and `proof`.
`Proof` binds one camera boot/epoch and anchor-set digest to 8–10 ordered
anchor metadata records, a fresh look-away/back pair and exactly three
verification records. Each capture is its original `{sequence, at_us}`.
The wire contains metadata/scores, never the 128-value print vectors or
frames. Anchor metadata covers all three yaw bins and both distances;
coverage is not a six-cell cross-product. Prints are at least 500,000 µs
apart. Each verification must independently meet cosine `>= 0.50` and
margin `>= 0.15` against the best other identity, when one exists. For every
Existing attempt, including first setup of a v1 import, the score comes from
the bound immutable bank; `anchor_set` names the new
coverage evidence, which remains separate and cannot replace that bank.

The proof enums retain their exact Rust/JSON names, including the `Gate`
values `TrialCueFitAlone`, `ConfirmedFitAlone`, `Unavailable` and `Rejected`.
The trial gate is distinct from a confirmed-person verdict. Unknown or
rejected input never becomes acceptance. `validate_proof` checks a staged
proof only; `validate` additionally requires the exact durable receipt and
bound revision rules. Only the authoritative writer may issue `verified`.
Same-authority storage recovery preserves the original staged proof and
receipt ID; uncertain authority transitions cannot republish an assumed
old pair.

`KnownObservation` is a separate local record, kept in the eyes' memory
and given to the voice alone as `v2` (`{observation, age_ms}`) in the eyes'
answers to the voice on the bus (its waits on `eyes/known`, and
`{"known":true}` on `eyes/who`) (`pai_msgs::known::KnownV2`,
[eyes.md](eyes.md#who-is-known-asked-10152); until #10152 a file,
`{"required_face_known_v2":...}` at `<known-file>-required-face-v2`).
It contains `person`, optional `display_name`, actual kernel `clock_id`,
`camera_boot`, `camera_epoch` and original `capture`. A rewrite of the
record or a held observation must not renew capture time. Eyes additionally fences its local
projection by the original runtime generation and permission hold, so a
quick revoke/regrant cannot revive it. Consumers must check clock lineage
and freshness; a missing name is never replaced by the stable ID. This is
identity recognition, not a speaking-face attribution or liveness verdict.
The underlying frame retains its actual dequeue permission hold, and its
driver-monotonic capture time must follow the most recent observed runtime
permission/generation boundary. Regrant never redates a buffered frame.
