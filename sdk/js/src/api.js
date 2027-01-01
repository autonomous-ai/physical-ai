// Every topic and service by name, for an editor to complete: `api` from @autonomous-ai/physical-ai.
//
//   import * as pai from "@autonomous-ai/physical-ai";
//   await pai.connect("lamp-xxxx.local");
//   console.log(await pai.api.topics.room_presence.latest());
//   console.log(await pai.api.services.voice_say.call({ text: "Hello" }));
//
// Made by sdk/reference/gen.py from the same sources as the reference; do not edit by hand.

import { Service, Topic } from "./names.js";

export const topics = Object.freeze({
  /** Whether this lamp's login is no longer accepted (`signed_out`) and how long that has lasted (`for_s`), said by `pai-cloud` with `PAI_SERVICES=on` and read by `pai-world`, which tells it as `self.si`… */
  account_state: new Topic("account/state"),
  /** `turn` (`given`, `waits` or `refused`), `behind` (the ask it waits behind), `why` (a short code, only when refused), and the part's own `next` and `result` as they came. */
  act_ask_reply: new Topic("act/ask/reply"),
  /** The private ask `act/ask` (stem `pai_msgs/ActAsk`, stage 1's seam 1), from `pai-mind`, for an agent's work from `pai-control` or `pai-tasks`, and for what they have to say from `pai-skills`, `pai-c`… */
  act_ask_request: new Topic("act/ask/request"),
  /** What holds each device and what waits for it (stage 1, seam 1), from `pai-act.service` alone (`ActNow::WRITERS`): `head`, `voice` and `skills`, each `now` (an act, or null) and `waiting` (the next… */
  act_now: new Topic("act/now"),
  /** How one of the lamp's own acts goes, by the part that does it: `id`, `status` (`waits` from `pai-act` alone, `started`, `done`, `failed`, `stopped`), `kind` (`speech`, `move`, `light`, `timer`, `se`… */
  act_progress: new Topic("act/progress"),
  /** What became of each `act/request`, from `pai-act` alone (`WRITERS`: `pai-act.service` as `pai`): `id`, `cause` (or none), `asked_by` (who asked for it, where a person did), `from`, `kind`, `turn` (… */
  act_turns: new Topic("act/turns"),
  /** Optional v2 capability and closed-prefix counters for one observation publisher boot, including loss, rejection, unknown source intervals and the quiet tail. */
  actions_coverage: new Topic("actions/coverage"),
  /** A direct socket's terminal reply or Body intake: fixed server/caller class, operation, outcome/reason, elapsed microseconds and a server-assigned request count. */
  actions_done: new Topic("actions/done"),
  /** One step of an agent's job, said once done by whoever did it (contract 0.340): `what` (`handed`, `doing`, `asked_leave`, `skill_start`, `skill_call`, `model_call`, `stopped`, `ended`), `engine` (`o`… */
  agent_step: new Topic("agent/step"),
  /** The air at the lamp's sensor, from pai-air (air.md): particles under 1, 2.5, 4 and 10 µm (µg/m³), humidity and temperature inside the base (warmed by the lamp, not the room's), fine dust by PM2.5 (… */
  air_state: new Topic("air/state"),
  /** A tool call the model made, as checked by `pai-mind`, which answered the line: its own `call` id (`app-<boot>-<request>-<n>`, never reused), its `line` as `hearing/line` names it (0.378), the `app`… */
  apps_call: new Topic("apps/call"),
  /** A call's answer: its `call` and `app`, and exactly one of the app's `result` (an object of at most 2,048 bytes) and an `error` line (the app's own, or the lamp's word: timeout, too_long, busy, priv… */
  apps_called: new Topic("apps/called"),
  /** An installed app's live context line, checked and tidied at the door (`app`, `name`, `line` at most 120 characters, `for_ms` 1 to 600000); a clear is `line` `""`, `name` `""`, `for_ms` 0, sent too… */
  apps_context: new Topic("apps/context"),
  /** The help of every installed app with one, started or not (each manifest's `help`, by language key, `en` always there, at most 8 languages of at most 300 bytes, tidied to one line: no double quotes,… */
  apps_help: new Topic("apps/help"),
  /** Every installed app, started or not: its manifest name, its title tidied (1 to 40 characters) and, when its English `help` passes the Store's rules, a one-line summary of what it does (`app_install`… */
  apps_installed: new Topic("apps/installed"),
  /** The app took that line (`turn`, `app`): it speaks for itself, and `pai-mind` says nothing more to it; from pai-control (#7415 piece 6, 0.303) */
  apps_took: new Topic("apps/took"),
  /** The tools of the apps running now, each with a session open: the app's name, title, session start and its checked tools (at most 8, the Store's checks: name, plain-words description, schema subset,… */
  apps_tools: new Topic("apps/tools"),
  /** A person's line handed to a running app by one of its triggers: `turn` is the start's own number, always higher than the one before, with its `line` as `hearing/line` names it, the `app`, its `trig`… */
  apps_trigger: new Topic("apps/trigger"),
  /** The spoken triggers of the apps running now (each manifest's `triggers`, at most 8 an app); written by pai-control, read by `pai-mind`; local, no audio (#7415 piece 6, apps.md) */
  apps_triggers: new Topic("apps/triggers"),
  /** Where an attachment from the app is, never its bytes: `path` (`/run/pai-attachments/<id>` on a lamp), `id` (16 lowercase hex, its SHA-256's start), `kind` (`photo` or `text`), `mime` (`image/jpeg`;… */
  attachments_arrived: new Topic("attachments/arrived"),
  /** How hot the board is for the work that can wait (#7879, health.md): `level` (`ok`, `warm` or `hot`, with hysteresis), `zone` (the hotter processor zone), its temperature `c` and `trip_c`, where tha… */
  board_heat: new Topic("board/heat"),
  /** The computer's numbers: each temperature by sensor (°C), load per processor, memory in use and disk free as fractions, uptime, and the Wi-Fi signal and whether the clock is set if they could be asked */
  board_state: new Topic("board/state"),
  /** body/gaze_command */
  body_gaze_command: new Topic("body/gaze_command"),
  /** What became of one of the body's gestures: its `name` (the clip's, the body's own `idle` and shifts included) and `state`, `began`, `over` (played out, replaced, or the run stopped) or `dropped` (a… */
  body_gesture: new Topic("body/gesture"),
  /** Whether a hand is pushing the lamp now, as the body feels it (`pushed`), and when that push began on the body's own clock (`since_us`, 0 when not pushed); `wanted`, left out otherwise: the body can… */
  body_hand: new Topic("body/hand"),
  /** Each joint's `name`, `position` (rad), `velocity` (rad/s), and `effort`, which here is the share of its full strength each servo reports (0 to 1), not newton metres. */
  body_joint_states: new Topic("body/joint_states"),
  /** Whether a paired computer holds the body by `pai-control`'s lease (contract 0.59), from `pai-body.service` alone (`BodyLease::WRITERS`): `state` (`free`, `held`: someone talking to the lamp include… */
  body_lease: new Topic("body/lease"),
  /** What the body may do, joint by joint, in its servos' counts (4,096 a turn): each joint's `name` (as `JointState`'s), `min` and `max`, `home` (where it was found at start, the frame a computer's deg… */
  body_limits: new Topic("body/limits"),
  /** body/mood_command */
  body_mood_command: new Topic("body/mood_command"),
  /** How the body's motors are (contract 0.144), from `pai-body.service` alone (`BodyMotors::WRITERS`): `motors`, each with its joint's `name`, its own reading `temperature_c` and its `load` now (0 to 1… */
  body_motors: new Topic("body/motors"),
  /** `accepted`, or not with a `why`. */
  body_move_reply: new Topic("body/move/reply"),
  /** The ask `body/move` (stem `pai_msgs/BodyMove`), later than the first loop: `id`, `cause`, `claim`, `renews`, `move`, and `drawn` for a move sent whole (`DrawnMove`: `step_ms`, `frames`, `hand_over_`… */
  body_move_request: new Topic("body/move/request"),
  /** What the body's head and arm really play (stage 1, seam 1), from `pai-body.service` alone (`BodyNow::WRITERS`): `ask`, the id of the `body/move` ask that plays, or null; `reflex`, `called` while th… */
  body_now: new Topic("body/now"),
  /** Where the lamp's own body is (`pai-posture`): `stand` (`folded`, `rising`, `standing`, `folding`), `share` from folded 0 to standing 100, `waits_for_hand` (left out otherwise: it lies as it fell an… */
  body_posture: new Topic("body/posture"),
  /** body/request */
  body_request: new Topic("body/request"),
  /** The stand last asked for, by voice or an app, or by a `stand` asked of `pai-act`: `share`, 1 to 100 percent of the lamp's own stand (`StandAsked::check`), and `person`, the one a person asked for (… */
  body_stand_asked: new Topic("body/stand_asked"),
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  body_unplug_cancel: new Topic("body/unplug_cancel"),
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  body_unplug_request: new Topic("body/unplug_request"),
  /** body/unplug_state */
  body_unplug_state: new Topic("body/unplug_state"),
  /** The absolute path of the newest frame's file, its width, height and encoding, and when it was captured. */
  camera_image: new Topic("camera/image"),
  /** The eyes' newest frame as a JPEG, made by the bridge from the eyes' frame file (never put on the bus). */
  camera_jpeg: new Topic("camera/jpeg"),
  /** How lively the lamp moves, 1 (as it always moved) to 5 (`level`), and whether the owner picked it or it was worked out from the character words (`chosen`), said by `pai-cloud` from `/etc/pai/setup/`… */
  character_energy: new Topic("character/energy"),
  /** A text the person sent from the Autonomous app (messages.md): the `run_id` `pai-cloud` acked it with, the app's `session_id` if it gave one, the text, and `speak` (say the reply aloud too; off unle… */
  chat_in: new Topic("chat/in"),
  /** The lamp's yeses, as their one always-running writer reads the consent folder: `face_expressions`, `room_sounds` and `seen_activity`, each a `Consent` with `allowed` (exactly `pai_msgs::consent::al`… */
  consent_state: new Topic("consent/state"),
  /** Original release time, duration, source and gesture, with an explicit Stop, SoftwareMute or Pet intent and shadow/enabled status */
  controls_gesture: new Topic("controls/gesture"),
  /** A hand that strokes the head, once over it or to and fro (#3997, 0.615) */
  controls_pet: new Topic("controls/pet"),
  /** Input freshness/fault, button holds, head/base status and independently retained latest Stop and SoftwareMute requests (the hold's wire name; since #9036 the voice takes it as sleep) */
  controls_state: new Topic("controls/state"),
  /** A touch gesture on the head or the strip, from `pai-controls --touch` */
  controls_touch: new Topic("controls/touch"),
  /** A contact told on `controls/touch` is over: from when till when, and what it was, once for each (contract 0.572) */
  controls_touch_ended: new Topic("controls/touch_ended"),
  /** Each touch source's state now, and its events kept */
  controls_touch_state: new Topic("controls/touch_state"),
  /** The cloud's reply under the same `req_id`: `list` (the owner's devices), `state` (`height_cm`, `online`, `today_ml`, `sips_today`, `goal_ml`, each only when the cloud has it), `command` (`ok`, `ref`… */
  devices_answer: new Topic("devices/answer"),
  /** One part's health (`diagnostics`): its level, the part, what is the matter for a person, and a few facts that explain the level. */
  diagnostics: new Topic("diagnostics"),
  /** Unavailable with no scores, or multi-label speech/music/laughter scores with original window times, completion, capture epoch, model id and own-voice evidence, in music the likeliest of four styles… */
  ears_classes: new Topic("ears/classes"),
  /** The room microphone's last 100 ms in dBFS, the room's quiet (none for the first two seconds), whether the lamp's own voice is in it */
  ears_level: new Topic("ears/level"),
  /** A sound that rose suddenly out of the quiet: its loudest 20 ms, the quiet, how long it stayed loud in 300 ms, whether that was short, how long ago it began */
  ears_sudden: new Topic("ears/sudden"),
  /** Relative radian offsets, hold or a normalized calibrated-owner gaze request */
  expression_body: new Topic("expression/body"),
  /** Skills' leased rest, wake or cancel intent, bound to the host clock, publisher, Expression session and episode */
  expression_rest_request: new Topic("expression/rest_request"),
  /** Expression's correlated planning receipt: idle, resting, waking, completed, cancelled or refused, a refusal with its optional `reason` (at most 160 bytes, absent otherwise) */
  expression_rest_state: new Topic("expression/rest_state"),
  /** Planned behaviors, shadow/enabled status, missing facts and warnings, and `mood` (`Mood`), what the lamp feels: `{energy, warmth, breath}` (mood.md). */
  expression_state: new Topic("expression/state"),
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  expression_unplug_state: new Topic("expression/unplug_state"),
  /** How light the camera's picture is: the mean luma (`luma`, BT.601, 0 to 255) of the picture each look is made from, said by the eyes at the first look after the camera opens, then once a second and… */
  eyes_light: new Topic("eyes/light"),
  /** The near face's height as a share of the picture's (`size`, 0 to 1), said by the eyes after each look that finds a face, with no picture, place or identity; **read by nobody in Brain v3**; it was f… */
  eyes_near: new Topic("eyes/near"),
  /** `said`: the stop was asked for it; false when a stop asked no earlier had ended all of it already, so an ask repeated stops nothing twice */
  gate_ask_stop_reply: new Topic("gate/ask_stop/reply"),
  /** The ask `gate/ask_stop` (stem `pai_msgs/GateAskStop`, contract 0.122), from `pai-mind` to `pai-gate`: the model that answered a line found it a stop. */
  gate_ask_stop_request: new Topic("gate/ask_stop/request"),
  /** What every actor and the choice hold: at most 16 `scopes`, each a `GateScope` (`own`, `speak`, `move`, `light`, `all`; a scope this version does not know is passed over and the known ones still hol… */
  gate_hold: new Topic("gate/hold"),
  /** What the lamp may say (0.367): `may` (`nothing`, `set`, `all`), and `ends_before_us` where a person asked for less */
  gate_may_say: new Topic("gate/may_say"),
  /** `muted`, the mute as it now is, and `kept`, whether it is on the disk: a mute that isn't yet still shuts the senses, and the gate goes on trying. */
  gate_mute_reply: new Topic("gate/mute/reply"),
  /** The ask `gate/mute` (stem `pai_msgs/GateMute`, contract 0.19), to `pai-gate`: a person's mute (`muted: true`, with `reason: "sleep"` for a lamp put to sleep, and `muted_by`) or its lift (`muted: fa`… */
  gate_mute_request: new Topic("gate/mute/request"),
  /** Whether the voice's software mute is on (`muted`), and why: `reason: "sleep"` when a hold (the head's, the button's or the base's, #9036) or a spoken "go to sleep" put the lamp to sleep, absent for… */
  gate_muted: new Topic("gate/muted"),
  /** Whether the senses may take anything in: `open`, `why` (always when shut) */
  gate_senses: new Topic("gate/senses"),
  /** Where a person's line is: `line`, `state` (`speaking`, `pausing`, `ended`, `resumed`, and `goes_on`: a voice that was speaking before somebody asked and speaks on, a radio say), `since_us`, and `re`… */
  hearing_turn: new Topic("hearing/turn"),
  /** The body in view (`crates/msgs/src/bodies.rs`): `stamp`, the frame's capture time as its `camera/image` says it (wall-clock seconds), so a reader pairs a body with that frame; `bodies`, none or one… */
  humans_bodies_tracked: new Topic("humans/bodies/tracked"),
  /** What the person at the desk was last seen doing this sitting, from pictures sent to be labelled (#6543, cloud perception): `drank_s_ago`, `ate_s_ago`, `break_s_ago`, whole seconds since a drink, ea… */
  humans_doing: new Topic("humans/doing"),
  /** The sitting's other timers (#6543), a topic of its own so a skill given `humans/doing` never receives them: `tired_s_ago` (a yawn, or a stretch of an arm or a leg, which still counts as a break on… */
  humans_doing_more: new Topic("humans/doing_more"),
  /** One activity newly seen (#6543): `what` (`drinking`, `eating` or `break`, never `none`) and its `confidence`, 0 to 1. */
  humans_doing_seen: new Topic("humans/doing_seen"),
  /** A list of faces: a passing id, a box in fractions of the picture, confidence, yaw if it was estimated, whether it faces the lamp if that was judged, and with `PAI_EYES_SPEAKING=on` whether its mout… */
  humans_faces_tracked: new Topic("humans/faces/tracked"),
  /** How familiar the remembered person at the lamp is: `level` `new`, `regular` or `close`, or `null` for nobody near, someone not remembered or not recognised. */
  humans_familiar: new Topic("humans/familiar"),
  /** A gesture seen: a person near the lamp raised a hand. */
  humans_gestures: new Topic("humans/gestures"),
  /** A hand in view: the palm's centre from the picture's left and top and its width (shares of the picture, 0 to 1), whether it is open, and the tracker's confidence; never the picture or its keypoints. */
  humans_hands_tracked: new Topic("humans/hands/tracked"),
  /** Whether anyone wants a hand looked for: `true` while a paired computer's `look` at `hand` stands, `false` when it ends. */
  humans_hands_wanted: new Topic("humans/hands/wanted"),
  /** How the person at the desk has sat over the current window (#6543): `window_s`, the time the window stands for, in every value said, at most 3600 (pai-seen's: the oldest kept sample's age plus 30 s… */
  humans_posture: new Topic("humans/posture"),
  /** At once: `accepted`, and `why` (a short code) only when refused (contract 0.555) */
  lamps_ask_reply: new Topic("lamps/ask/reply"),
  /** The private ask `lamps/ask` (stem `pai_msgs/LampsAsk`), from `pai-mind` and `pai-thought` alone: `op` (`tell`), `id`, `text` (one line, at most 400 characters), `to` (one lamp's name; absent, every… */
  lamps_ask_request: new Topic("lamps/ask/request"),
  /** What another lamp said, once: `id`, `from`, `to`, `mine`, `text`, `in_a_row` (which message between lamps since a person spoke), `at_us` (contract 0.555) */
  lamps_heard: new Topic("lamps/heard"),
  /** The names of the lamps heard from in the last 90 s, said when that changes. */
  lamps_near: new Topic("lamps/near"),
  /** Once a text has been said the last time: `id` (the ask's), `got` (the lamps that said they have it), `at_us` (contract 0.555) */
  lamps_sent: new Topic("lamps/sent"),
  /** Another lamp began or stopped speaking: `from`, `on`, `ms` (how long, once it stopped; absent when its end was never heard), `name` (while the name sounds in what it says; said again as that ends),… */
  lamps_speaking: new Topic("lamps/speaking"),
  /** `Light::TOPICS` names the first two; `light/test` is the self-test's (`pai_selftest::ring::TEST_TOPIC`) and `light/drawn` the ring's drawn light. */
  light_command: new Topic("light/command"),
  /** What the ring shows now: its base setting (`light/state`) with what is drawn over it, a program's `pai.light()` included, which shows here only. */
  light_drawn: new Topic("light/drawn"),
  /** A light asked for on `light/request` that the ring holds but doesn't show: its `source` (the hidden request's `claim.source`) and `by`, the `claim.source` shown over it or `person` for the person's… */
  light_outranked: new Topic("light/outranked"),
  /** A light asked for on `light/request` that the ring has shown on resting frames for 350 ms, said then and again after each renewal while it is shown: its `source` (the request's `claim.source`) and… */
  light_reached: new Topic("light/reached"),
  /** A light asked for that lapses (#940, skills.md): a `claim` (`source`, a part or `skill:<name>`; `priority`, one of `idle`, `skill`, `conversation`, `safety`, `person`, in the order they give way; t… */
  light_request: new Topic("light/request"),
  /** What the ring shows at rest, as `pai-light` settled it (light.md): `person`, the person's own light, with `person_at_ms`, when they asked for it (both absent while nobody has asked since the lamp s… */
  light_show: new Topic("light/show"),
  /** What the ring shows over the light, told by the program that draws once the ring took the frame: `what`, the reason, by whoever chose to show it; `since_us`; `looks`, how it was drawn; and `of`, th… */
  light_sign: new Topic("light/sign"),
  /** The ring's base setting, the light as it was set (by voice, the app, `actions/call`); a program's `pai.light()` doesn't show here, only in `light/drawn`. */
  light_state: new Topic("light/state"),
  /** `Light::TOPICS` names the first two; `light/test` is the self-test's (`pai_selftest::ring::TEST_TOPIC`) and `light/drawn` the ring's drawn light. */
  light_test: new Topic("light/test"),
  /** One bounded operational summary. */
  logs: new Topic("logs"),
  /** Whether memory holds a recall for the open line (contract 0.5): `line` (null when none), `known` (a recall under way or ready is only for a known person; an unknown one's is `none`), `state` (`reca`… */
  memory_ahead: new Topic("memory/ahead"),
  /** One completed request on the restricted forget socket. */
  memory_forget_calls: new Topic("memory/forget_calls"),
  /** Memory has forgotten everything it kept under a person, asked by the app or by voice: the person's id only, or none for every person (memory.md). */
  memory_forgot: new Topic("memory/forgot"),
  /** Memory was asked to forget one thing (`forget_about`) and is done, found or not (0.108, 0.493). */
  memory_forgot_one: new Topic("memory/forgot_one"),
  /** How often each of memory's pages was written since memory started (contract 0.115): `run`, `pages` (`person`, `yesterday`, `today`, `place`, `self`, `learned`, `moments`, and `asked`, what was aske… */
  memory_pages: new Topic("memory/pages"),
  /** What the people at the lamp asked of it from then on, as a count (contract 0.263): `rules`, how many of the room's wishes hold. */
  memory_rules: new Topic("memory/rules"),
  /** A short text the lamp sends unasked, for the person's phone: `from` (`skill:<name>`) and `text`, one line of at most 280 bytes; guard mode's news (messages.md, "Unasked texts"). */
  messages_out: new Topic("messages/out"),
  /** A block's header: sample rate, channels, sample format, the block's count. */
  mic1_audio: new Topic("mic1/audio"),
  /** A block's header: sample rate, channels, sample format, the block's count. */
  mic2_audio: new Topic("mic2/audio"),
  /** Microphone 2 at the same moment as `mic2/audio`, block for block, cleaned so that a person who speaks while the lamp does is kept. */
  mic2_over_voice: new Topic("mic2/over_voice"),
  /** What the mind decided: `id`, `cause` (`line`, `moment`, `repair`), `cause_id`, `also` (the ids of the earlier lines it answers, absent when there is none, 0.117), all its `acts`, however many (`act`… */
  mind_decision: new Topic("mind/decision"),
  /** `taken` (the talk's id or none, `check_answers`), `said` (never of nothing taken), `why` (a short code, only when nothing was said) and `say` (the `speak/say` ask that carries the first words; with… */
  mind_moment_reply: new Topic("mind/moment/reply"),
  /** The ask `mind/moment` (stem `pai_msgs/MindMoment`), from `pai-act`: a step's `talk` (`MindTalk`: `id`, `what` 1 to 480 bytes, a step's own bound, `answers` a line or none; contract 0.33; `args`, it… */
  mind_moment_request: new Topic("mind/moment/request"),
  /** Something like the lamp's name was heard in what its microphone hears (contract 0.342): `hearing`, which one it is, `score`, how sure `pai-name` is, from 0 to 1, how many milliseconds before this w… */
  name_heard: new Topic("name/heard"),
  /** Actions session, persisted revision and up to eight source-owned light/volume ceilings */
  output_caps: new Topic("output/caps"),
  /** What became of each request to act, one for each request's turn: `about` is `impulse` and `choice` is `go`, `wait` or `dropped`, with the fields of `ImpulseDecision` beside them. */
  policy_decisions: new Topic("policy/decisions"),
  /** privacy/observation */
  privacy_observation: new Topic("privacy/observation"),
  /** privacy/state */
  privacy_state: new Topic("privacy/state"),
  /** privacy/switch */
  privacy_switch: new Topic("privacy/switch"),
  /** Which of the relay's services have a nearer address now (contract 0.309): `read_us` (when the relay said so), and `chat`, `speech`, `listening`, each an `https` address, left out at the relay's own. */
  relay_near: new Topic("relay/near"),
  /** A part asks for health and crash reports to stop: `share`, and `held` (left out when false) when the line's answer was held. */
  reports_request: new Topic("reports/request"),
  /** Whether reports are being sent (`share`: the switch on and the person's choice, on unless they kept a no), how many wait (`queued`), and how the newest choice was made: `by` (`voice`, `app`, `setup`… */
  reports_state: new Topic("reports/state"),
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  ring_unplug_state: new Topic("ring/unplug_state"),
  /** How the whole lamp is: the worst level, one sentence, every part that has reported with its level, message and age, worst first, and the parts that are expected and never reported */
  robot_health: new Topic("robot/health"),
  /** `online` true, false or absent (nobody knows), `from` the part whose link said so, `down_for_s` while offline */
  robot_online: new Topic("robot/online"),
  /** Whether the lamp is paused, as `pai-keeper pause` or `resume` last said; kept until the next, read with `latest` by each part that honours it (keeper.md, "Named states and the pause") */
  robot_pause: new Topic("robot/pause"),
  /** The self-test's newest run, kept until the next (selftest.md) */
  robot_selftest: new Topic("robot/selftest"),
  /** Turn the lamp off (#3697): `stamp` (the asker's boot clock), `source` (`button` from `controls`, the only one: the app asks through setup's change helper) and `reason`. */
  robot_shutdown_request: new Topic("robot/shutdown_request"),
  /** What the face at the desk shows, against the person's own sitting (#1678, eyes.md): `state` (`away`, `at_desk`, `leaning_in`, `head_down`; `leaning_back` and `sitting_low` were dropped after lamp-7… */
  room_activity: new Topic("room/activity"),
  /** Whether anyone is at the lamp (#1677, presence.md): `someone`, a face seen within 20 s (`RoomPresence::SOMEONE_WITHIN_S`), held so a reader that acts on a leaving stays calm through a glance away,… */
  room_presence: new Topic("room/presence"),
  /** Unknown, quiet or busy; and `another_voice`, only where the second worker's one-face rule tracks it (`PAI_PERSON_SCOPE_ONE_FACE=on`): `false` when the conversation has shown no other person, `true`… */
  room_state: new Topic("room/state"),
  /** Someone at the desk stood up and left (#1678): `sitting_s`, the sitting they left, and `side` (`left` or `right`, the side of the picture they were last seen at; added 2026-10-20, optional, left ou… */
  room_stood_up: new Topic("room/stood_up"),
  /** Counts and, while enabled and ready, the identity and timing of the first pending speech. */
  schedule_due: new Topic("schedule/due"),
  /** Whether the owner's opt-in to seen activity stands as `pai-seen` holds it (#6543, seen.md): `on`, yes or no, with no name, time or word; no fresh value is no. */
  seen_opt_in: new Topic("seen/opt_in"),
  /** The voice's answer: what its microphone made of the lamp's own last speaking turn; nothing is played (speaker-check.md) */
  selftest_speaker: new Topic("selftest/speaker"),
  /** pai-selftest asks `pai-sound` for its speaker check: an `id` the answer repeats and the `occasion`, `factory` or `on_demand` (speaker-check.md) */
  selftest_speaker_request: new Topic("selftest/speaker/request"),
  /** `{linked: [{name, ended?, cant_read?, cant_write?}]}` from `pai-services`: each service once, by the name a person says, `ended` when it has to be linked again, `cant_read` and `cant_write` where t… */
  services_linked_reply: new Topic("services/linked/reply"),
  /** Which accounts are linked (contract 0.191), asked by `pai-mind` for a person's line, by `pai-control` for an agent's work (0.207) and by `pai-thought` for a skill's moment (0.326): `{line}` */
  services_linked_request: new Topic("services/linked/request"),
  /** The owner's language as setup keeps it (`{language: "en" \\| "vi" \\| "ja" \\| "zh" \\| "ko" \\| "fr" \\| "da" \\| "es" \\| null}`), published kept by `pai-setup` at each start of the lamp (`pai-se`… */
  setup_language: new Topic("setup/language"),
  /** What a new lamp has met since it was set up (`{began_ms?, ended_ms?, greeted_ms?, seen_ms?, face_ms?, petted_ms?, called_ms?, updating}`, contract 0.212): each the time it came true, and whether th… */
  setup_meeting: new Topic("setup/meeting"),
  /** The voice the lamp speaks in (`{voice: "Brian" \\| null, own?: "HeyGen"}`): the one chosen, else the language's; `own` names the service when it is the person's own, with `voice` null where the ser… */
  setup_voice: new Topic("setup/voice"),
  /** The time zone a person gave the lamp (`{zone: "Asia/Ho_Chi_Minh" \\| null}`), published kept by `pai-setup` whenever it publishes `setup/language` and after each new zone, and read by `pai-world` f… */
  setup_zone: new Topic("setup/zone"),
  /** The skills on the lamp changed: one was added, changed, removed, or turned on or off (contract 0.115): `run`, `n` and `at_us`. */
  skills_changed: new Topic("skills/changed"),
  /** One stage of a run of a physical skill (skills.md): the skill's name, the `SkillStage` (`triggered`, `asked`, `answered`, `done`), why in words, and, with `answered` only, whether the Policy `allow`… */
  skills_events: new Topic("skills/events"),
  /** The skills folder and what it holds (#10709): `folder`, its absolute path, and `fingerprint`, the SHA-256 in hex of each file's path under it, size and time written (`folder_fingerprint`; hidden fi… */
  skills_folder: new Topic("skills/folder"),
  /** `pai-skills`' long held triggers and the nudges' limits kept across a short restart (#10709): its own record `{"version", "boot", "written_us", "holds", "limits"}`, or `"unknown": true` with no hol… */
  skills_holds: new Topic("skills/holds"),
  /** The skill push `pai-control` keeps for the manage helper (#10709): `folder`, the push folder's absolute path (`/var/lib/pai-control/push`), and `sha256`, the kept package's SHA-256. */
  skills_push_kept: new Topic("skills/push_kept"),
  /** `accepted`, or not with a `why`. */
  skills_run_reply: new Topic("skills/run/reply"),
  /** The ask `skills/run` (stem `pai_msgs/SkillsRun`), from `pai-choice` and `pai-mind`: `id`, `cause`, `claim` (today's `Claim`), `renews` (the ask a renewal extends, contract 0.5: a fresh id, no outco… */
  skills_run_request: new Topic("skills/run/request"),
  /** A skill's `do.task` run and its answer at its gate (#7873): the skill's name and a `SkillTaskStage`. */
  skills_tasks: new Topic("skills/tasks"),
  /** Where `pai-skills` keeps the skills' tool catalog (#10709): `file`, the absolute path of its `tools.json`, never the file. */
  skills_tools: new Topic("skills/tools"),
  /** A computer's sound for the lamp's speaker (`speaker.stream`, control.md "The speaker"): the same header and `json+pcm` payload as a microphone's block, 24 kHz mono S16LE, in blocks of 10 to 100 ms. */
  speaker_audio: new Topic("speaker/audio"),
  /** The lamp's own sound on its way to the speaker (contract 0.252): a header `{of, from, last, drop}`, a line end, then 24 kHz mono S16LE, at most 100 ms, as `json+pcm`. */
  speaker_play: new Topic("speaker/play"),
  /** What of an ask was heard (contract 0.252): `of`, its samples `from` to `to`, when they sounded (`start_us`, `end_us`), how loud (`level`, 0 to 1), and once it is over `ended`: `whole`, `dropped` or… */
  speaker_played: new Topic("speaker/played"),
  /** The volume service in `pai-sound` reports host `stamp`, publisher `session_id`, monotonic `mute_generation`, optional `volume_raw` (0–100) and logical/observed `muted`; unavailable volume grants no… */
  speaker_state: new Topic("speaker/state"),
  /** The speaker's volume as everyone sees it: `volume` 0–100 of the lamp's allowed range, `muted` exactly at 0. */
  speaker_volume: new Topic("speaker/volume"),
  /** The sound the VOICE plays, put on the bus instead of into a sound card (`pai-sound --speaker bus:speaker1`, for a developer's computer beside pai-sim): the voice publishes it and a simulator plays it. */
  speaker1_play: new Topic("speaker1/play"),
  /** A stop word heard in what the microphone hears, by `pai-stop` alone (`WRITERS`): `score` when it reached the bar, 0 to 1, `ago_ms`, how long before this was sent, `word_us` (0.338), when that was o… */
  stop_heard: new Topic("stop/heard"),
  /** What the stop model makes of a hint over the lamp's own voice, looked at twice (0.551), by `pai-stop` alone (`WRITERS`), once for each score of 0.3 and more: `word_us`, when the hint came, on the s… */
  stop_looked: new Topic("stop/looked"),
  /** The lamp's own engines' health and readiness and the engine choice (#10724 step 1, tasks.md): `default`, the lamp's default agent as last read (absent until one is read), and for each engine with a… */
  tasks_engines: new Topic("tasks/engines"),
  /** How each piece of work handed over is going (tasks.md): the store, the run of the tasks part that counted the changes (counts begin again at each run), and for each task its engine, `AgentState`, s… */
  tasks_status: new Topic("tasks/status"),
  /** Events of a job handed to the lamp's agent with `think/slow`, made by the bridge (`sdk/bridge/src/slow.rs`). */
  think_slow_events: new Topic("think/slow/events"),
  /** The app's Check for update (#4153, cloud.md): `{}`, or `{"retry": SEQUENCE}` when the owner retries a refused build (#6266): `serve` drops that refusal (if it is one) before the round. */
  update_check: new Topic("update/check"),
  /** The app's install of a missing agent (#6240, cloud.md, "The lamp's agents"): `{"engine": "hermes"}`. */
  update_engine_install: new Topic("update/engine_install"),
  /** What lamp-update is doing and last did: the running build, `now` (`idle`, `checking`, `fetching`, `switching`, `watching`, `restoring`) and the last round's outcome by name, build and time, with no… */
  update_status: new Topic("update/status"),
  /** What the lamp heard or said, as text for apps. */
  voice_heard: new Topic("voice/heard"),
  /** A line the lamp says, once, as it begins to play (a reply: once it has played out, `cut` when it was talked over or stopped, so its `text` is what the model wrote, not all of what was said; a recor… */
  voice_line: new Topic("voice/line"),
  /** Whether the voice's software mute is on (`muted`), and why: `reason: "sleep"` when a hold (the head's, the button's or the base's, #9036) or a spoken "go to sleep" put the lamp to sleep, absent for… */
  voice_mute: new Topic("voice/mute"),
  /** Said by `pai-speak`: which line of a person's is being answered now: `answers`, the line's id on `hearing/line` (a note's, as `mind/hear` had it), or null, and `at_us`, when it was so. */
  voice_now: new Topic("voice/now"),
  /** voice/permission */
  voice_permission: new Topic("voice/permission"),
  /** When a marked phrase of the lamp's words starts to play, or that those words have ended: `of` (the line answered), then `mark` (the phrase's id, as `voice/say` gave it) or `ended` (`done`, `cut`),… */
  voice_phrase: new Topic("voice/phrase"),
  /** What the lamp heard or said, as text for apps. */
  voice_said: new Topic("voice/said"),
  /** What it is once kept: `{value, was?, changed, note?}`, `changed` false when it was so already, `note` what else the person will notice. */
  voice_set_reply: new Topic("voice/set/reply"),
  /** A person asked for one of the settings `pai-setup settings` keeps (contract 0.167): `pai-act` alone asks, `{line, name, value}`, the name `watching_desk`, `language` or `voice` */
  voice_set_request: new Topic("voice/set/request"),
  /** Resting, listening, thinking or speaking */
  voice_state: new Topic("voice/state"),
  /** `kind` (`arrived`, `left`, `paused`, `touch`, `outcome`, `hand_on`, `hand_off`, and a kind for each other change in the picture: the table in world.md), `at_us`, `ref` (null when none). */
  world_events: new Topic("world/events"),
  /** One snapshot of the moment from pai-world (world.md, #9154): `people_in_view`, `known_in_view` (a count, never who, never more than `people_in_view`) and `facing_lamp`; `someone_talking`, `talking_`… */
  world_state: new Topic("world/state"),
  get lamp_health() { return this.robot_health; },
  get lamp_online() { return this.robot_online; },
  get lamp_pause() { return this.robot_pause; },
  get lamp_selftest() { return this.robot_selftest; },
  get lamp_shutdown_request() { return this.robot_shutdown_request; },
  /** No longer sent: add-ons do not run any more, and nothing replaces this. */
  addon_ask: new Topic("addon/ask", "No longer sent: add-ons do not run any more, and nothing replaces this."),
  /** No longer sent: add-ons do not run any more, and nothing replaces this. */
  addon_decision: new Topic("addon/decision", "No longer sent: add-ons do not run any more, and nothing replaces this."),
  /** No longer sent: add-ons do not run any more, and nothing replaces this. */
  addon_proposal: new Topic("addon/proposal", "No longer sent: add-ons do not run any more, and nothing replaces this."),
  /** No longer sent: nothing replaces it yet, since a program cannot write into the robot's memory. */
  apps_remember: new Topic("apps/remember", "No longer sent: nothing replaces it yet, since a program cannot write into the robot's memory."),
  /** No longer sent: it only answered apps/remember, which was always refused. */
  apps_remembered: new Topic("apps/remembered", "No longer sent: it only answered apps/remember, which was always refused."),
  /** No longer sent: the answer of your own say tells whether it was spoken, and act/progress how each thing the robot says goes. */
  apps_said: new Topic("apps/said", "No longer sent: the answer of your own say tells whether it was spoken, and act/progress how each thing the robot says goes."),
  /** No longer sent: read talking_to in world/state: lamp when the last words were for the robot, each_other when they weren't and two or more people are in view, else unknown. */
  attention_addressed: new Topic("attention/addressed", "No longer sent: read talking_to in world/state: lamp when the last words were for the robot, each_other when they weren't and two or more people are in view, else unknown."),
  /** No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does. */
  brain_events: new Topic("brain/events", "No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does."),
  /** No longer sent: what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it. */
  chat_out: new Topic("chat/out", "No longer sent: what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it."),
  /** No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them. */
  devices_ask: new Topic("devices/ask", "No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them."),
  /** No longer sent: nothing on the robot sent it, and nothing replaces it. */
  devices_event: new Topic("devices/event", "No longer sent: nothing on the robot sent it, and nothing replaces it."),
  /** No longer sent: read light/drawn for the light the ring is showing. */
  expression_light: new Topic("expression/light", "No longer sent: read light/drawn for the light the ring is showing."),
  /** No longer sent: nothing replaces the claim; asleep in expression/state says whether the robot is asleep. */
  expression_sleep_claim: new Topic("expression/sleep_claim", "No longer sent: nothing replaces the claim; asleep in expression/state says whether the robot is asleep."),
  /** No longer sent: nothing replaces this receipt; world/state says in privacy whether the camera may see. */
  eyes_camera_closed: new Topic("eyes/camera_closed", "No longer sent: nothing replaces this receipt; world/state says in privacy whether the camera may see."),
  /** No longer sent: a program cannot set quiet hours on this robot, the owner sets them in the app. */
  goals_set: new Topic("goals/set", "No longer sent: a program cannot set quiet hours on this robot, the owner sets them in the app."),
  /** No longer sent: read quiet_hours (true or false) in world/state; focus windows and the nudge limit are gone. */
  goals_state: new Topic("goals/state", "No longer sent: read quiet_hours (true or false) in world/state; focus windows and the nudge limit are gone."),
  /** Stays on the robot: no program gets it. */
  humans_seems: new Topic("humans/seems", "Stays on the robot: no program gets it."),
  /** No longer sent: the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it. */
  light_mark: new Topic("light/mark", "No longer sent: the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it."),
  /** No longer sent: the ring no longer says that it drew such a dot, and nothing replaces it. */
  light_mark_drawn: new Topic("light/mark_drawn", "No longer sent: the ring no longer says that it drew such a dot, and nothing replaces it."),
  /** No longer sent: it is the robot's own, for hearing its name while it sleeps; read name/heard, which tells when it was called. */
  mic2_sleep_audio: new Topic("mic2/sleep_audio", "No longer sent: it is the robot's own, for hearing its name while it sleeps; read name/heard, which tells when it was called."),
  /** No longer sent: a program cannot push the robot's mood any more. */
  mood_nudge: new Topic("mood/nudge", "No longer sent: a program cannot push the robot's mood any more."),
  /** The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
  mood_state: new Topic("mood/state", "The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it."),
  /** No longer sent: read name/heard, which tells each hearing of the name with how sure it is. */
  name_near: new Topic("name/near", "No longer sent: read name/heard, which tells each hearing of the name with how sure it is."),
  /** No longer sent: read name/heard, which tells each hearing of the name with how sure it is. */
  name_rising: new Topic("name/rising", "No longer sent: read name/heard, which tells each hearing of the name with how sure it is."),
  /** No longer sent: no topic says whether the setup walk is under way. */
  onboarding_pending: new Topic("onboarding/pending", "No longer sent: no topic says whether the setup walk is under way."),
  /** No longer sent: nothing on the robot says it any more, and nothing replaces it. */
  peek_monitor: new Topic("peek/monitor", "No longer sent: nothing on the robot says it any more, and nothing replaces it."),
  /** No longer sent: skills do not ask before they act this way any more, and nothing replaces it. */
  skills_ask: new Topic("skills/ask", "No longer sent: skills do not ask before they act this way any more, and nothing replaces it."),
  /** No longer sent: read tasks/status for the tasks under way; think_slow tells its own steps to on_step. */
  tasks_step: new Topic("tasks/step", "No longer sent: read tasks/status for the tasks under way; think_slow tells its own steps to on_step."),
  /** No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  voice_activity: new Topic("voice/activity", "No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking."),
  /** No longer sent: read world/events and take the events of kind arrived. */
  voice_arrival: new Topic("voice/arrival", "No longer sent: read world/events and take the events of kind arrived."),
  /** No longer sent: read gate/senses: open says whether the robot may hear, and it may see too unless why is touched. */
  voice_camera_permit: new Topic("voice/camera_permit", "No longer sent: read gate/senses: open says whether the robot may hear, and it may see too unless why is touched."),
  /** No longer sent: what a line led to is not told any more, and nothing replaces it. */
  voice_decision: new Topic("voice/decision", "No longer sent: what a line led to is not told any more, and nothing replaces it."),
  /** No longer sent: the times of an exchange are not told any more, and nothing replaces them. */
  voice_exchange: new Topic("voice/exchange", "No longer sent: the times of an exchange are not told any more, and nothing replaces them."),
  /** No longer sent: read robot/online to know whether the robot is online. */
  voice_link: new Topic("voice/link", "No longer sent: read robot/online to know whether the robot is online."),
  /** No longer sent: read voice/state, which says when the robot is speaking. */
  voice_playout: new Topic("voice/playout", "No longer sent: read voice/state, which says when the robot is speaking."),
  /** No longer sent: read privacy and muted in world/state. */
  voice_privacy: new Topic("voice/privacy", "No longer sent: read privacy and muted in world/state."),
  /** No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  voice_progress: new Topic("voice/progress", "No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking."),
  /** No longer sent: nothing on the robot sends it, and nothing replaces it. */
  voice_remarked: new Topic("voice/remarked", "No longer sent: nothing on the robot sends it, and nothing replaces it."),
  /** No longer sent: read voice/state, which says when the robot is speaking. */
  voice_sound: new Topic("voice/sound", "No longer sent: read voice/state, which says when the robot is speaking."),
  /** No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  voice_timing: new Topic("voice/timing", "No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking."),
  /** No longer sent: nothing says how a voice sounded, and nothing replaces it. */
  voice_tone: new Topic("voice/tone", "No longer sent: nothing says how a voice sounded, and nothing replaces it."),
  /** No longer sent: read voice/heard and voice/said, which have the words of each request. */
  voice_turn: new Topic("voice/turn", "No longer sent: read voice/heard and voice/said, which have the words of each request."),
  /** No longer sent: the voice's own counts are not told to programs. */
  voice_turn_accounting: new Topic("voice/turn_accounting", "No longer sent: the voice's own counts are not told to programs."),
  /** No longer sent: the robot's records of its turns are not told to programs any more. */
  voice_turn_record: new Topic("voice/turn_record", "No longer sent: the robot's records of its turns are not told to programs any more."),
  /** No longer sent: take the time from voice/heard to the first speaker/played after it. */
  voice_turn_time: new Topic("voice/turn_time", "No longer sent: take the time from voice/heard to the first speaker/played after it."),
});

export const services = Object.freeze({
  /** Call one of the executive's functions (the light, the volume…): the same calls the voice's model makes. */
  actions_call: new Service("actions/call"),
  /** The executive's functions now, from its `tools.json`. */
  actions_tools: new Service("actions/tools"),
  /** Put a program on the lamp and run it: its files replace an earlier version whole. */
  apps_deploy: new Service("apps/deploy"),
  /** The programs on the lamp and how each is. */
  apps_list: new Service("apps/list"),
  /** Up to a program's last 200 log records, including bridge notes; `apps/<name>/log` gives them as they come. */
  apps_logs: new Service("apps/logs"),
  /** Stop a program and remove it, files and all; its log channel goes too. */
  apps_remove: new Service("apps/remove"),
  /** Start a deployed program that was stopped or finished; an already running one keeps running. */
  apps_start: new Service("apps/start"),
  /** Stop a program's process group: SIGTERM, then SIGKILL if it remains after 2 s. */
  apps_stop: new Service("apps/stop"),
  /** Tell the body where a face is, as the eyes do: the body looks there while it may. */
  body_gaze: new Service("body/gaze"),
  /** Ask the body for a gesture, a mood or a move, as one datagram. */
  body_mood: new Service("body/mood"),
  /** Ask the eyes about faces they know. */
  eyes_who: new Service("eyes/who"),
  /** Not open to the kit yet: memory's socket is its own user's alone. */
  memory_call: new Service("memory/call"),
  /** One line to one of the kit's own stream sockets, and every line it answers. */
  robot_socket: new Service("robot/socket"),
  /** Ask the schedule (timers and reminders), one line and its answer. */
  schedule_call: new Service("schedule/call"),
  /** Call an installed skill's tool, as the voice does. */
  skills_call: new Service("skills/call"),
  /** Check a skill folder, installing nothing. */
  skills_check: new Service("skills/check"),
  /** The skills the developer kit pushed to this lamp, each as the running pai-skills loads it with every other skill: one whose function another took first is not on, and says why. */
  skills_list: new Service("skills/list"),
  /** Put a skill folder on the lamp, as a skill pushed from the developer kit. */
  skills_push: new Service("skills/push"),
  /** Take a skill the developer kit pushed off the lamp. */
  skills_remove: new Service("skills/remove"),
  /** The installed skills' tools now, from their `tools.json`. */
  skills_tools: new Service("skills/tools"),
  /** Ask the tasks part (work handed to an agent) on its public socket, one line and its answer: `status`, `targets`, `list`, `get_task`, `get_observation`, `get_progress`, `tasks_now`, `work`, `work_li`… */
  tasks_call: new Service("tasks/call"),
  /** Ask the voice's chat model one question, with the lamp's credential added on the lamp. */
  think_fast: new Service("think/fast"),
  /** Hand a job to the lamp's agent (OpenClaw or Hermes), through pai-tasks (`sdk/bridge/src/slow.rs`). */
  think_slow: new Service("think/slow"),
  /** Say something. */
  voice_say: new Service("voice/say"),
  get lamp_socket() { return this.robot_socket; },
});
