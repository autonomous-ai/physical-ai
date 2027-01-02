// Types for `api` from @autonomous-ai/physical-ai: each topic's message as the Rust types have it, each
// service's request and (loosely: an example may be an excerpt) its answer.
// Made by sdk/reference/gen.py from the same sources as the reference; do not edit by hand.

import type { Service, Topic } from "./names.js";

export declare const topics: {
  /** Whether this lamp's login is no longer accepted (`signed_out`) and how long that has lasted (`for_s`), said by `pai-cloud` with `PAI_SERVICES=on` and read by `pai-world`, which tells it as `self.si`… */
  readonly account_state: Topic<"account/state", AccountState>;
  /** `turn` (`given`, `waits` or `refused`), `behind` (the ask it waits behind), `why` (a short code, only when refused), and the part's own `next` and `result` as they came. */
  readonly act_ask_reply: Topic<"act/ask/reply", ActAskReply>;
  /** The private ask `act/ask` (stem `pai_msgs/ActAsk`, stage 1's seam 1), from `pai-mind`, for an agent's work from `pai-control` or `pai-tasks`, and for what they have to say from `pai-skills`, `pai-c`… */
  readonly act_ask_request: Topic<"act/ask/request", unknown>;
  /** What holds each device and what waits for it (stage 1, seam 1), from `pai-act.service` alone (`ActNow::WRITERS`): `head`, `voice` and `skills`, each `now` (an act, or null) and `waiting` (the next… */
  readonly act_now: Topic<"act/now", ActNow>;
  /** How one of the lamp's own acts goes, by the part that does it: `id`, `status` (`waits` from `pai-act` alone, `started`, `done`, `failed`, `stopped`), `kind` (`speech`, `move`, `light`, `timer`, `se`… */
  readonly act_progress: Topic<"act/progress", ActProgress>;
  /** What became of each `act/request`, from `pai-act` alone (`WRITERS`: `pai-act.service` as `pai`): `id`, `cause` (or none), `asked_by` (who asked for it, where a person did), `from`, `kind`, `turn` (… */
  readonly act_turns: Topic<"act/turns", ActTurn>;
  /** Optional v2 capability and closed-prefix counters for one observation publisher boot, including loss, rejection, unknown source intervals and the quiet tail. */
  readonly actions_coverage: Topic<"actions/coverage", ActionCoverage>;
  /** A direct socket's terminal reply or Body intake: fixed server/caller class, operation, outcome/reason, elapsed microseconds and a server-assigned request count. */
  readonly actions_done: Topic<"actions/done", ActionDone>;
  /** One step of an agent's job, said once done by whoever did it (contract 0.340): `what` (`handed`, `doing`, `asked_leave`, `skill_start`, `skill_call`, `model_call`, `stopped`, `ended`), `engine` (`o`… */
  readonly agent_step: Topic<"agent/step", AgentStep>;
  /** The air at the lamp's sensor, from pai-air (air.md): particles under 1, 2.5, 4 and 10 µm (µg/m³), humidity and temperature inside the base (warmed by the lamp, not the room's), fine dust by PM2.5 (… */
  readonly air_state: Topic<"air/state", AirState>;
  /** A tool call the model made, as checked by `pai-mind`, which answered the line: its own `call` id (`app-<boot>-<request>-<n>`, never reused), its `line` as `hearing/line` names it (0.378), the `app`… */
  readonly apps_call: Topic<"apps/call", AppCall>;
  /** A call's answer: its `call` and `app`, and exactly one of the app's `result` (an object of at most 2,048 bytes) and an `error` line (the app's own, or the lamp's word: timeout, too_long, busy, priv… */
  readonly apps_called: Topic<"apps/called", AppCalled>;
  /** An installed app's live context line, checked and tidied at the door (`app`, `name`, `line` at most 120 characters, `for_ms` 1 to 600000); a clear is `line` `""`, `name` `""`, `for_ms` 0, sent too… */
  readonly apps_context: Topic<"apps/context", AppContext>;
  /** The help of every installed app with one, started or not (each manifest's `help`, by language key, `en` always there, at most 8 languages of at most 300 bytes, tidied to one line: no double quotes,… */
  readonly apps_help: Topic<"apps/help", AppHelps>;
  /** Every installed app, started or not: its manifest name, its title tidied (1 to 40 characters) and, when its English `help` passes the Store's rules, a one-line summary of what it does (`app_install`… */
  readonly apps_installed: Topic<"apps/installed", InstalledApps>;
  /** The app took that line (`turn`, `app`): it speaks for itself, and `pai-mind` says nothing more to it; from pai-control (#7415 piece 6, 0.303) */
  readonly apps_took: Topic<"apps/took", AppTook>;
  /** The tools of the apps running now, each with a session open: the app's name, title, session start and its checked tools (at most 8, the Store's checks: name, plain-words description, schema subset,… */
  readonly apps_tools: Topic<"apps/tools", AppTools>;
  /** A person's line handed to a running app by one of its triggers: `turn` is the start's own number, always higher than the one before, with its `line` as `hearing/line` names it, the `app`, its `trig`… */
  readonly apps_trigger: Topic<"apps/trigger", AppTrigger>;
  /** The spoken triggers of the apps running now (each manifest's `triggers`, at most 8 an app); written by pai-control, read by `pai-mind`; local, no audio (#7415 piece 6, apps.md) */
  readonly apps_triggers: Topic<"apps/triggers", AppTriggers>;
  /** Where an attachment from the app is, never its bytes: `path` (`/run/pai-attachments/<id>` on a lamp), `id` (16 lowercase hex, its SHA-256's start), `kind` (`photo` or `text`), `mime` (`image/jpeg`;… */
  readonly attachments_arrived: Topic<"attachments/arrived", AttachRef>;
  /** How hot the board is for the work that can wait (#7879, health.md): `level` (`ok`, `warm` or `hot`, with hysteresis), `zone` (the hotter processor zone), its temperature `c` and `trip_c`, where tha… */
  readonly board_heat: Topic<"board/heat", BoardHeat>;
  /** The computer's numbers: each temperature by sensor (°C), load per processor, memory in use and disk free as fractions, uptime, and the Wi-Fi signal and whether the clock is set if they could be asked */
  readonly board_state: Topic<"board/state", BoardState>;
  /** body/gaze_command */
  readonly body_gaze_command: Topic<"body/gaze_command", unknown>;
  /** What became of one of the body's gestures: its `name` (the clip's, the body's own `idle` and shifts included) and `state`, `began`, `over` (played out, replaced, or the run stopped) or `dropped` (a… */
  readonly body_gesture: Topic<"body/gesture", BodyGesture>;
  /** Whether a hand is pushing the lamp now, as the body feels it (`pushed`), and when that push began on the body's own clock (`since_us`, 0 when not pushed); `wanted`, left out otherwise: the body can… */
  readonly body_hand: Topic<"body/hand", Hand>;
  /** Each joint's `name`, `position` (rad), `velocity` (rad/s), and `effort`, which here is the share of its full strength each servo reports (0 to 1), not newton metres. */
  readonly body_joint_states: Topic<"body/joint_states", JointState>;
  /** Whether a paired computer holds the body by `pai-control`'s lease (contract 0.59), from `pai-body.service` alone (`BodyLease::WRITERS`): `state` (`free`, `held`: someone talking to the lamp include… */
  readonly body_lease: Topic<"body/lease", BodyLease>;
  /** What the body may do, joint by joint, in its servos' counts (4,096 a turn): each joint's `name` (as `JointState`'s), `min` and `max`, `home` (where it was found at start, the frame a computer's deg… */
  readonly body_limits: Topic<"body/limits", BodyLimits>;
  /** body/mood_command */
  readonly body_mood_command: Topic<"body/mood_command", unknown>;
  /** How the body's motors are (contract 0.144), from `pai-body.service` alone (`BodyMotors::WRITERS`): `motors`, each with its joint's `name`, its own reading `temperature_c` and its `load` now (0 to 1… */
  readonly body_motors: Topic<"body/motors", BodyMotors>;
  /** `accepted`, or not with a `why`. */
  readonly body_move_reply: Topic<"body/move/reply", BodyMoveReply>;
  /** The ask `body/move` (stem `pai_msgs/BodyMove`), later than the first loop: `id`, `cause`, `claim`, `renews`, `move`, and `drawn` for a move sent whole (`DrawnMove`: `step_ms`, `frames`, `hand_over_`… */
  readonly body_move_request: Topic<"body/move/request", BodyMoveRequest>;
  /** What the body's head and arm really play (stage 1, seam 1), from `pai-body.service` alone (`BodyNow::WRITERS`): `ask`, the id of the `body/move` ask that plays, or null; `reflex`, `called` while th… */
  readonly body_now: Topic<"body/now", BodyNow>;
  /** Where the lamp's own body is (`pai-posture`): `stand` (`folded`, `rising`, `standing`, `folding`), `share` from folded 0 to standing 100, `waits_for_hand` (left out otherwise: it lies as it fell an… */
  readonly body_posture: Topic<"body/posture", BodyPosture>;
  /** body/request */
  readonly body_request: Topic<"body/request", unknown>;
  /** The stand last asked for, by voice or an app, or by a `stand` asked of `pai-act`: `share`, 1 to 100 percent of the lamp's own stand (`StandAsked::check`), and `person`, the one a person asked for (… */
  readonly body_stand_asked: Topic<"body/stand_asked", StandAsked>;
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  readonly body_unplug_cancel: Topic<"body/unplug_cancel", unknown>;
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  readonly body_unplug_request: Topic<"body/unplug_request", unknown>;
  /** body/unplug_state */
  readonly body_unplug_state: Topic<"body/unplug_state", unknown>;
  /** The absolute path of the newest frame's file, its width, height and encoding, and when it was captured. */
  readonly camera_image: Topic<"camera/image", ImageRef>;
  /** The eyes' newest frame as a JPEG, made by the bridge from the eyes' frame file (never put on the bus). */
  readonly camera_jpeg: Topic<"camera/jpeg", { timestamp: { sec: number; nsec: number }; frame_id: string; data: string; format: string }>;
  /** How lively the lamp moves, 1 (as it always moved) to 5 (`level`), and whether the owner picked it or it was worked out from the character words (`chosen`), said by `pai-cloud` from `/etc/pai/setup/`… */
  readonly character_energy: Topic<"character/energy", Energy>;
  /** A text the person sent from the Autonomous app (messages.md): the `run_id` `pai-cloud` acked it with, the app's `session_id` if it gave one, the text, and `speak` (say the reply aloud too; off unle… */
  readonly chat_in: Topic<"chat/in", ChatIn>;
  /** The lamp's yeses, as their one always-running writer reads the consent folder: `face_expressions`, `room_sounds` and `seen_activity`, each a `Consent` with `allowed` (exactly `pai_msgs::consent::al`… */
  readonly consent_state: Topic<"consent/state", ConsentState>;
  /** Original release time, duration, source and gesture, with an explicit Stop, SoftwareMute or Pet intent and shadow/enabled status */
  readonly controls_gesture: Topic<"controls/gesture", ControlGesture>;
  /** A hand that strokes the head, once over it or to and fro (#3997, 0.615) */
  readonly controls_pet: Topic<"controls/pet", HeadPet>;
  /** Input freshness/fault, button holds, head/base status and independently retained latest Stop and SoftwareMute requests (the hold's wire name; since #9036 the voice takes it as sleep) */
  readonly controls_state: Topic<"controls/state", ControlsState>;
  /** A touch gesture on the head or the strip, from `pai-controls --touch` */
  readonly controls_touch: Topic<"controls/touch", TouchEvent>;
  /** A contact told on `controls/touch` is over: from when till when, and what it was, once for each (contract 0.572) */
  readonly controls_touch_ended: Topic<"controls/touch_ended", TouchEnded>;
  /** Each touch source's state now, and its events kept */
  readonly controls_touch_state: Topic<"controls/touch_state", TouchState>;
  /** The cloud's reply under the same `req_id`: `list` (the owner's devices), `state` (`height_cm`, `online`, `today_ml`, `sips_today`, `goal_ml`, each only when the cloud has it), `command` (`ok`, `ref`… */
  readonly devices_answer: Topic<"devices/answer", DevicesAnswer>;
  /** One part's health (`diagnostics`): its level, the part, what is the matter for a person, and a few facts that explain the level. */
  readonly diagnostics: Topic<"diagnostics", Diagnostic>;
  /** Unavailable with no scores, or multi-label speech/music/laughter scores with original window times, completion, capture epoch, model id and own-voice evidence, in music the likeliest of four styles… */
  readonly ears_classes: Topic<"ears/classes", SoundClasses>;
  /** The room microphone's last 100 ms in dBFS, the room's quiet (none for the first two seconds), whether the lamp's own voice is in it */
  readonly ears_level: Topic<"ears/level", RoomSound>;
  /** A sound that rose suddenly out of the quiet: its loudest 20 ms, the quiet, how long it stayed loud in 300 ms, whether that was short, how long ago it began */
  readonly ears_sudden: Topic<"ears/sudden", SuddenSound>;
  /** Relative radian offsets, hold or a normalized calibrated-owner gaze request */
  readonly expression_body: Topic<"expression/body", ExpressionBody>;
  /** Skills' leased rest, wake or cancel intent, bound to the host clock, publisher, Expression session and episode */
  readonly expression_rest_request: Topic<"expression/rest_request", ExpressionRestRequest>;
  /** Expression's correlated planning receipt: idle, resting, waking, completed, cancelled or refused, a refusal with its optional `reason` (at most 160 bytes, absent otherwise) */
  readonly expression_rest_state: Topic<"expression/rest_state", ExpressionRestState>;
  /** Planned behaviors, shadow/enabled status, missing facts and warnings, and `mood` (`Mood`), what the lamp feels: `{energy, warmth, breath}` (mood.md). */
  readonly expression_state: Topic<"expression/state", ExpressionState>;
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  readonly expression_unplug_state: Topic<"expression/unplug_state", unknown>;
  /** How light the camera's picture is: the mean luma (`luma`, BT.601, 0 to 255) of the picture each look is made from, said by the eyes at the first look after the camera opens, then once a second and… */
  readonly eyes_light: Topic<"eyes/light", EyesLight>;
  /** The near face's height as a share of the picture's (`size`, 0 to 1), said by the eyes after each look that finds a face, with no picture, place or identity; **read by nobody in Brain v3**; it was f… */
  readonly eyes_near: Topic<"eyes/near", EyesNear>;
  /** `said`: the stop was asked for it; false when a stop asked no earlier had ended all of it already, so an ask repeated stops nothing twice */
  readonly gate_ask_stop_reply: Topic<"gate/ask_stop/reply", GateAskStopReply>;
  /** The ask `gate/ask_stop` (stem `pai_msgs/GateAskStop`, contract 0.122), from `pai-mind` to `pai-gate`: the model that answered a line found it a stop. */
  readonly gate_ask_stop_request: Topic<"gate/ask_stop/request", GateAskStopRequest>;
  /** What every actor and the choice hold: at most 16 `scopes`, each a `GateScope` (`own`, `speak`, `move`, `light`, `all`; a scope this version does not know is passed over and the known ones still hol… */
  readonly gate_hold: Topic<"gate/hold", GateHold>;
  /** What the lamp may say (0.367): `may` (`nothing`, `set`, `all`), and `ends_before_us` where a person asked for less */
  readonly gate_may_say: Topic<"gate/may_say", GateMaySay>;
  /** `muted`, the mute as it now is, and `kept`, whether it is on the disk: a mute that isn't yet still shuts the senses, and the gate goes on trying. */
  readonly gate_mute_reply: Topic<"gate/mute/reply", GateMuteReply>;
  /** The ask `gate/mute` (stem `pai_msgs/GateMute`, contract 0.19), to `pai-gate`: a person's mute (`muted: true`, with `reason: "sleep"` for a lamp put to sleep, and `muted_by`) or its lift (`muted: fa`… */
  readonly gate_mute_request: Topic<"gate/mute/request", GateMuteRequest>;
  /** Whether the voice's software mute is on (`muted`), and why: `reason: "sleep"` when a hold (the head's, the button's or the base's, #9036) or a spoken "go to sleep" put the lamp to sleep, absent for… */
  readonly gate_muted: Topic<"gate/muted", VoiceMute>;
  /** Whether the senses may take anything in: `open`, `why` (always when shut) */
  readonly gate_senses: Topic<"gate/senses", GateSenses>;
  /** Where a person's line is: `line`, `state` (`speaking`, `pausing`, `ended`, `resumed`, and `goes_on`: a voice that was speaking before somebody asked and speaks on, a radio say), `since_us`, and `re`… */
  readonly hearing_turn: Topic<"hearing/turn", HearingTurn>;
  /** The body in view (`crates/msgs/src/bodies.rs`): `stamp`, the frame's capture time as its `camera/image` says it (wall-clock seconds), so a reader pairs a body with that frame; `bodies`, none or one… */
  readonly humans_bodies_tracked: Topic<"humans/bodies/tracked", Bodies>;
  /** What the person at the desk was last seen doing this sitting, from pictures sent to be labelled (#6543, cloud perception): `drank_s_ago`, `ate_s_ago`, `break_s_ago`, whole seconds since a drink, ea… */
  readonly humans_doing: Topic<"humans/doing", HumanDoing>;
  /** The sitting's other timers (#6543), a topic of its own so a skill given `humans/doing` never receives them: `tired_s_ago` (a yawn, or a stretch of an arm or a leg, which still counts as a break on… */
  readonly humans_doing_more: Topic<"humans/doing_more", HumanDoingMore>;
  /** One activity newly seen (#6543): `what` (`drinking`, `eating` or `break`, never `none`) and its `confidence`, 0 to 1. */
  readonly humans_doing_seen: Topic<"humans/doing_seen", DoingSeen>;
  /** A list of faces: a passing id, a box in fractions of the picture, confidence, yaw if it was estimated, whether it faces the lamp if that was judged, and with `PAI_EYES_SPEAKING=on` whether its mout… */
  readonly humans_faces_tracked: Topic<"humans/faces/tracked", Faces>;
  /** How familiar the remembered person at the lamp is: `level` `new`, `regular` or `close`, or `null` for nobody near, someone not remembered or not recognised. */
  readonly humans_familiar: Topic<"humans/familiar", HumanFamiliar>;
  /** A gesture seen: a person near the lamp raised a hand. */
  readonly humans_gestures: Topic<"humans/gestures", HumanGesture>;
  /** A hand in view: the palm's centre from the picture's left and top and its width (shares of the picture, 0 to 1), whether it is open, and the tracker's confidence; never the picture or its keypoints. */
  readonly humans_hands_tracked: Topic<"humans/hands/tracked", HandTrack>;
  /** Whether anyone wants a hand looked for: `true` while a paired computer's `look` at `hand` stands, `false` when it ends. */
  readonly humans_hands_wanted: Topic<"humans/hands/wanted", HandsWanted>;
  /** How the person at the desk has sat over the current window (#6543): `window_s`, the time the window stands for, in every value said, at most 3600 (pai-seen's: the oldest kept sample's age plus 30 s… */
  readonly humans_posture: Topic<"humans/posture", HumanPosture>;
  /** At once: `accepted`, and `why` (a short code) only when refused (contract 0.555) */
  readonly lamps_ask_reply: Topic<"lamps/ask/reply", LampsAskReply>;
  /** The private ask `lamps/ask` (stem `pai_msgs/LampsAsk`), from `pai-mind` and `pai-thought` alone: `op` (`tell`), `id`, `text` (one line, at most 400 characters), `to` (one lamp's name; absent, every… */
  readonly lamps_ask_request: Topic<"lamps/ask/request", LampsAsk>;
  /** What another lamp said, once: `id`, `from`, `to`, `mine`, `text`, `in_a_row` (which message between lamps since a person spoke), `at_us` (contract 0.555) */
  readonly lamps_heard: Topic<"lamps/heard", LampsHeard>;
  /** The names of the lamps heard from in the last 90 s, said when that changes. */
  readonly lamps_near: Topic<"lamps/near", LampsNear>;
  /** Once a text has been said the last time: `id` (the ask's), `got` (the lamps that said they have it), `at_us` (contract 0.555) */
  readonly lamps_sent: Topic<"lamps/sent", LampsSent>;
  /** Another lamp began or stopped speaking: `from`, `on`, `ms` (how long, once it stopped; absent when its end was never heard), `name` (while the name sounds in what it says; said again as that ends),… */
  readonly lamps_speaking: Topic<"lamps/speaking", LampsSpeaking>;
  /** `Light::TOPICS` names the first two; `light/test` is the self-test's (`pai_selftest::ring::TEST_TOPIC`) and `light/drawn` the ring's drawn light. */
  readonly light_command: Topic<"light/command", Light>;
  /** What the ring shows now: its base setting (`light/state`) with what is drawn over it, a program's `pai.light()` included, which shows here only. */
  readonly light_drawn: Topic<"light/drawn", Light>;
  /** A light asked for on `light/request` that the ring holds but doesn't show: its `source` (the hidden request's `claim.source`) and `by`, the `claim.source` shown over it or `person` for the person's… */
  readonly light_outranked: Topic<"light/outranked", LightOutranked>;
  /** A light asked for on `light/request` that the ring has shown on resting frames for 350 ms, said then and again after each renewal while it is shown: its `source` (the request's `claim.source`) and… */
  readonly light_reached: Topic<"light/reached", LightReached>;
  /** A light asked for that lapses (#940, skills.md): a `claim` (`source`, a part or `skill:<name>`; `priority`, one of `idle`, `skill`, `conversation`, `safety`, `person`, in the order they give way; t… */
  readonly light_request: Topic<"light/request", LightRequest>;
  /** What the ring shows at rest, as `pai-light` settled it (light.md): `person`, the person's own light, with `person_at_ms`, when they asked for it (both absent while nobody has asked since the lamp s… */
  readonly light_show: Topic<"light/show", LightShow>;
  /** What the ring shows over the light, told by the program that draws once the ring took the frame: `what`, the reason, by whoever chose to show it; `since_us`; `looks`, how it was drawn; and `of`, th… */
  readonly light_sign: Topic<"light/sign", LightSign>;
  /** The ring's base setting, the light as it was set (by voice, the app, `actions/call`); a program's `pai.light()` doesn't show here, only in `light/drawn`. */
  readonly light_state: Topic<"light/state", Light>;
  /** `Light::TOPICS` names the first two; `light/test` is the self-test's (`pai_selftest::ring::TEST_TOPIC`) and `light/drawn` the ring's drawn light. */
  readonly light_test: Topic<"light/test", unknown>;
  /** One bounded operational summary. */
  readonly logs: Topic<"logs", Log>;
  /** Whether memory holds a recall for the open line (contract 0.5): `line` (null when none), `known` (a recall under way or ready is only for a known person; an unknown one's is `none`), `state` (`reca`… */
  readonly memory_ahead: Topic<"memory/ahead", MemoryAhead>;
  /** One completed request on the restricted forget socket. */
  readonly memory_forget_calls: Topic<"memory/forget_calls", ServiceCall>;
  /** Memory has forgotten everything it kept under a person, asked by the app or by voice: the person's id only, or none for every person (memory.md). */
  readonly memory_forgot: Topic<"memory/forgot", MemoryForgot>;
  /** Memory was asked to forget one thing (`forget_about`) and is done, found or not (0.108, 0.493). */
  readonly memory_forgot_one: Topic<"memory/forgot_one", MemoryForgotOne>;
  /** How often each of memory's pages was written since memory started (contract 0.115): `run`, `pages` (`person`, `yesterday`, `today`, `place`, `self`, `learned`, `moments`, and `asked`, what was aske… */
  readonly memory_pages: Topic<"memory/pages", MemoryPages>;
  /** What the people at the lamp asked of it from then on, as a count (contract 0.263): `rules`, how many of the room's wishes hold. */
  readonly memory_rules: Topic<"memory/rules", Rules>;
  /** A short text the lamp sends unasked, for the person's phone: `from` (`skill:<name>`) and `text`, one line of at most 280 bytes; guard mode's news (messages.md, "Unasked texts"). */
  readonly messages_out: Topic<"messages/out", MessageOut>;
  /** A block's header: sample rate, channels, sample format, the block's count. */
  readonly mic1_audio: Topic<"mic1/audio", { audio: Audio; pcm_b64: string }>;
  /** A block's header: sample rate, channels, sample format, the block's count. */
  readonly mic2_audio: Topic<"mic2/audio", { audio: Audio; pcm_b64: string }>;
  /** Microphone 2 at the same moment as `mic2/audio`, block for block, cleaned so that a person who speaks while the lamp does is kept. */
  readonly mic2_over_voice: Topic<"mic2/over_voice", { audio: Audio; pcm_b64: string }>;
  /** What the mind decided: `id`, `cause` (`line`, `moment`, `repair`), `cause_id`, `also` (the ids of the earlier lines it answers, absent when there is none, 0.117), all its `acts`, however many (`act`… */
  readonly mind_decision: Topic<"mind/decision", MindDecision>;
  /** `taken` (the talk's id or none, `check_answers`), `said` (never of nothing taken), `why` (a short code, only when nothing was said) and `say` (the `speak/say` ask that carries the first words; with… */
  readonly mind_moment_reply: Topic<"mind/moment/reply", MindMomentReply>;
  /** The ask `mind/moment` (stem `pai_msgs/MindMoment`), from `pai-act`: a step's `talk` (`MindTalk`: `id`, `what` 1 to 480 bytes, a step's own bound, `answers` a line or none; contract 0.33; `args`, it… */
  readonly mind_moment_request: Topic<"mind/moment/request", MindMomentRequest>;
  /** Something like the lamp's name was heard in what its microphone hears (contract 0.342): `hearing`, which one it is, `score`, how sure `pai-name` is, from 0 to 1, how many milliseconds before this w… */
  readonly name_heard: Topic<"name/heard", NameHeard>;
  /** Actions session, persisted revision and up to eight source-owned light/volume ceilings */
  readonly output_caps: Topic<"output/caps", OutputCaps>;
  /** What became of each request to act, one for each request's turn: `about` is `impulse` and `choice` is `go`, `wait` or `dropped`, with the fields of `ImpulseDecision` beside them. */
  readonly policy_decisions: Topic<"policy/decisions", Decision>;
  /** privacy/observation */
  readonly privacy_observation: Topic<"privacy/observation", unknown>;
  /** privacy/state */
  readonly privacy_state: Topic<"privacy/state", unknown>;
  /** privacy/switch */
  readonly privacy_switch: Topic<"privacy/switch", unknown>;
  /** Which of the relay's services have a nearer address now (contract 0.309): `read_us` (when the relay said so), and `chat`, `speech`, `listening`, each an `https` address, left out at the relay's own. */
  readonly relay_near: Topic<"relay/near", RelayNear>;
  /** A part asks for health and crash reports to stop: `share`, and `held` (left out when false) when the line's answer was held. */
  readonly reports_request: Topic<"reports/request", ReportsRequest>;
  /** Whether reports are being sent (`share`: the switch on and the person's choice, on unless they kept a no), how many wait (`queued`), and how the newest choice was made: `by` (`voice`, `app`, `setup`… */
  readonly reports_state: Topic<"reports/state", ReportsState>;
  /** Not a program's to publish: on a real lamp the bridge refuses it. */
  readonly ring_unplug_state: Topic<"ring/unplug_state", unknown>;
  /** How the whole lamp is: the worst level, one sentence, every part that has reported with its level, message and age, worst first, and the parts that are expected and never reported */
  readonly robot_health: Topic<"robot/health", Health>;
  readonly lamp_health: Topic<"robot/health", Health>;
  /** `online` true, false or absent (nobody knows), `from` the part whose link said so, `down_for_s` while offline */
  readonly robot_online: Topic<"robot/online", Online>;
  readonly lamp_online: Topic<"robot/online", Online>;
  /** Whether the lamp is paused, as `pai-keeper pause` or `resume` last said; kept until the next, read with `latest` by each part that honours it (keeper.md, "Named states and the pause") */
  readonly robot_pause: Topic<"robot/pause", Pause>;
  readonly lamp_pause: Topic<"robot/pause", Pause>;
  /** The self-test's newest run, kept until the next (selftest.md) */
  readonly robot_selftest: Topic<"robot/selftest", SelfTest>;
  readonly lamp_selftest: Topic<"robot/selftest", SelfTest>;
  /** Turn the lamp off (#3697): `stamp` (the asker's boot clock), `source` (`button` from `controls`, the only one: the app asks through setup's change helper) and `reason`. */
  readonly robot_shutdown_request: Topic<"robot/shutdown_request", ShutdownRequest>;
  readonly lamp_shutdown_request: Topic<"robot/shutdown_request", ShutdownRequest>;
  /** What the face at the desk shows, against the person's own sitting (#1678, eyes.md): `state` (`away`, `at_desk`, `leaning_in`, `head_down`; `leaning_back` and `sitting_low` were dropped after lamp-7… */
  readonly room_activity: Topic<"room/activity", RoomActivity>;
  /** Whether anyone is at the lamp (#1677, presence.md): `someone`, a face seen within 20 s (`RoomPresence::SOMEONE_WITHIN_S`), held so a reader that acts on a leaving stays calm through a glance away,… */
  readonly room_presence: Topic<"room/presence", RoomPresence>;
  /** Unknown, quiet or busy; and `another_voice`, only where the second worker's one-face rule tracks it (`PAI_PERSON_SCOPE_ONE_FACE=on`): `false` when the conversation has shown no other person, `true`… */
  readonly room_state: Topic<"room/state", RoomState>;
  /** Someone at the desk stood up and left (#1678): `sitting_s`, the sitting they left, and `side` (`left` or `right`, the side of the picture they were last seen at; added 2026-10-20, optional, left ou… */
  readonly room_stood_up: Topic<"room/stood_up", StoodUp>;
  /** Counts and, while enabled and ready, the identity and timing of the first pending speech. */
  readonly schedule_due: Topic<"schedule/due", ScheduleDue>;
  /** Whether the owner's opt-in to seen activity stands as `pai-seen` holds it (#6543, seen.md): `on`, yes or no, with no name, time or word; no fresh value is no. */
  readonly seen_opt_in: Topic<"seen/opt_in", SeenOptIn>;
  /** The voice's answer: what its microphone made of the lamp's own last speaking turn; nothing is played (speaker-check.md) */
  readonly selftest_speaker: Topic<"selftest/speaker", SpeakerCheck>;
  /** pai-selftest asks `pai-sound` for its speaker check: an `id` the answer repeats and the `occasion`, `factory` or `on_demand` (speaker-check.md) */
  readonly selftest_speaker_request: Topic<"selftest/speaker/request", SpeakerCheckRequest>;
  /** `{linked: [{name, ended?, cant_read?, cant_write?}]}` from `pai-services`: each service once, by the name a person says, `ended` when it has to be linked again, `cant_read` and `cant_write` where t… */
  readonly services_linked_reply: Topic<"services/linked/reply", ServicesLinkedReply>;
  /** Which accounts are linked (contract 0.191), asked by `pai-mind` for a person's line, by `pai-control` for an agent's work (0.207) and by `pai-thought` for a skill's moment (0.326): `{line}` */
  readonly services_linked_request: Topic<"services/linked/request", ServicesLinkedRequest>;
  /** The owner's language as setup keeps it (`{language: "en" \\| "vi" \\| "ja" \\| "zh" \\| "ko" \\| "fr" \\| "da" \\| "es" \\| null}`), published kept by `pai-setup` at each start of the lamp (`pai-se`… */
  readonly setup_language: Topic<"setup/language", SetupLanguage>;
  /** What a new lamp has met since it was set up (`{began_ms?, ended_ms?, greeted_ms?, seen_ms?, face_ms?, petted_ms?, called_ms?, updating}`, contract 0.212): each the time it came true, and whether th… */
  readonly setup_meeting: Topic<"setup/meeting", SetupMeeting>;
  /** The voice the lamp speaks in (`{voice: "Brian" \\| null, own?: "HeyGen"}`): the one chosen, else the language's; `own` names the service when it is the person's own, with `voice` null where the ser… */
  readonly setup_voice: Topic<"setup/voice", SetupVoice>;
  /** The time zone a person gave the lamp (`{zone: "Asia/Ho_Chi_Minh" \\| null}`), published kept by `pai-setup` whenever it publishes `setup/language` and after each new zone, and read by `pai-world` f… */
  readonly setup_zone: Topic<"setup/zone", SetupZone>;
  /** The skills on the lamp changed: one was added, changed, removed, or turned on or off (contract 0.115): `run`, `n` and `at_us`. */
  readonly skills_changed: Topic<"skills/changed", SkillsChanged>;
  /** One stage of a run of a physical skill (skills.md): the skill's name, the `SkillStage` (`triggered`, `asked`, `answered`, `done`), why in words, and, with `answered` only, whether the Policy `allow`… */
  readonly skills_events: Topic<"skills/events", SkillEvent>;
  /** The skills folder and what it holds (#10709): `folder`, its absolute path, and `fingerprint`, the SHA-256 in hex of each file's path under it, size and time written (`folder_fingerprint`; hidden fi… */
  readonly skills_folder: Topic<"skills/folder", SkillFolder>;
  /** `pai-skills`' long held triggers and the nudges' limits kept across a short restart (#10709): its own record `{"version", "boot", "written_us", "holds", "limits"}`, or `"unknown": true` with no hol… */
  readonly skills_holds: Topic<"skills/holds", unknown>;
  /** The skill push `pai-control` keeps for the manage helper (#10709): `folder`, the push folder's absolute path (`/var/lib/pai-control/push`), and `sha256`, the kept package's SHA-256. */
  readonly skills_push_kept: Topic<"skills/push_kept", SkillPush>;
  /** `accepted`, or not with a `why`. */
  readonly skills_run_reply: Topic<"skills/run/reply", SkillsRunReply>;
  /** The ask `skills/run` (stem `pai_msgs/SkillsRun`), from `pai-choice` and `pai-mind`: `id`, `cause`, `claim` (today's `Claim`), `renews` (the ask a renewal extends, contract 0.5: a fresh id, no outco… */
  readonly skills_run_request: Topic<"skills/run/request", SkillsRunRequest>;
  /** A skill's `do.task` run and its answer at its gate (#7873): the skill's name and a `SkillTaskStage`. */
  readonly skills_tasks: Topic<"skills/tasks", SkillTask>;
  /** Where `pai-skills` keeps the skills' tool catalog (#10709): `file`, the absolute path of its `tools.json`, never the file. */
  readonly skills_tools: Topic<"skills/tools", SkillTools>;
  /** A computer's sound for the lamp's speaker (`speaker.stream`, control.md "The speaker"): the same header and `json+pcm` payload as a microphone's block, 24 kHz mono S16LE, in blocks of 10 to 100 ms. */
  readonly speaker_audio: Topic<"speaker/audio", { audio: Audio; pcm_b64: string }>;
  /** The lamp's own sound on its way to the speaker (contract 0.252): a header `{of, from, last, drop}`, a line end, then 24 kHz mono S16LE, at most 100 ms, as `json+pcm`. */
  readonly speaker_play: Topic<"speaker/play", SpeakerPlay>;
  /** What of an ask was heard (contract 0.252): `of`, its samples `from` to `to`, when they sounded (`start_us`, `end_us`), how loud (`level`, 0 to 1), and once it is over `ended`: `whole`, `dropped` or… */
  readonly speaker_played: Topic<"speaker/played", SpeakerPlayed>;
  /** The volume service in `pai-sound` reports host `stamp`, publisher `session_id`, monotonic `mute_generation`, optional `volume_raw` (0–100) and logical/observed `muted`; unavailable volume grants no… */
  readonly speaker_state: Topic<"speaker/state", SpeakerState>;
  /** The speaker's volume as everyone sees it: `volume` 0–100 of the lamp's allowed range, `muted` exactly at 0. */
  readonly speaker_volume: Topic<"speaker/volume", SpeakerVolume>;
  /** The sound the VOICE plays, put on the bus instead of into a sound card (`pai-sound --speaker bus:speaker1`, for a developer's computer beside pai-sim): the voice publishes it and a simulator plays it. */
  readonly speaker1_play: Topic<"speaker1/play", { audio: Audio; pcm_b64: string }>;
  /** A stop word heard in what the microphone hears, by `pai-stop` alone (`WRITERS`): `score` when it reached the bar, 0 to 1, `ago_ms`, how long before this was sent, `word_us` (0.338), when that was o… */
  readonly stop_heard: Topic<"stop/heard", StopHeard>;
  /** What the stop model makes of a hint over the lamp's own voice, looked at twice (0.551), by `pai-stop` alone (`WRITERS`), once for each score of 0.3 and more: `word_us`, when the hint came, on the s… */
  readonly stop_looked: Topic<"stop/looked", StopLooked>;
  /** The lamp's own engines' health and readiness and the engine choice (#10724 step 1, tasks.md): `default`, the lamp's default agent as last read (absent until one is read), and for each engine with a… */
  readonly tasks_engines: Topic<"tasks/engines", TaskEngines>;
  /** How each piece of work handed over is going (tasks.md): the store, the run of the tasks part that counted the changes (counts begin again at each run), and for each task its engine, `AgentState`, s… */
  readonly tasks_status: Topic<"tasks/status", TaskStatus>;
  /** Events of a job handed to the lamp's agent with `think/slow`, made by the bridge (`sdk/bridge/src/slow.rs`). */
  readonly think_slow_events: Topic<"think/slow/events", unknown>;
  /** The app's Check for update (#4153, cloud.md): `{}`, or `{"retry": SEQUENCE}` when the owner retries a refused build (#6266): `serve` drops that refusal (if it is one) before the round. */
  readonly update_check: Topic<"update/check", UpdateCheck>;
  /** The app's install of a missing agent (#6240, cloud.md, "The lamp's agents"): `{"engine": "hermes"}`. */
  readonly update_engine_install: Topic<"update/engine_install", EngineInstallAsk>;
  /** What lamp-update is doing and last did: the running build, `now` (`idle`, `checking`, `fetching`, `switching`, `watching`, `restoring`) and the last round's outcome by name, build and time, with no… */
  readonly update_status: Topic<"update/status", UpdateStatus>;
  /** What the lamp heard or said, as text for apps. */
  readonly voice_heard: Topic<"voice/heard", Speech>;
  /** A line the lamp says, once, as it begins to play (a reply: once it has played out, `cut` when it was talked over or stopped, so its `text` is what the model wrote, not all of what was said; a recor… */
  readonly voice_line: Topic<"voice/line", SaidLine>;
  /** Whether the voice's software mute is on (`muted`), and why: `reason: "sleep"` when a hold (the head's, the button's or the base's, #9036) or a spoken "go to sleep" put the lamp to sleep, absent for… */
  readonly voice_mute: Topic<"voice/mute", VoiceMute>;
  /** Said by `pai-speak`: which line of a person's is being answered now: `answers`, the line's id on `hearing/line` (a note's, as `mind/hear` had it), or null, and `at_us`, when it was so. */
  readonly voice_now: Topic<"voice/now", VoiceNow>;
  /** voice/permission */
  readonly voice_permission: Topic<"voice/permission", unknown>;
  /** When a marked phrase of the lamp's words starts to play, or that those words have ended: `of` (the line answered), then `mark` (the phrase's id, as `voice/say` gave it) or `ended` (`done`, `cut`),… */
  readonly voice_phrase: Topic<"voice/phrase", VoicePhrase>;
  /** What the lamp heard or said, as text for apps. */
  readonly voice_said: Topic<"voice/said", Speech>;
  /** What it is once kept: `{value, was?, changed, note?}`, `changed` false when it was so already, `note` what else the person will notice. */
  readonly voice_set_reply: Topic<"voice/set/reply", VoiceSetReply>;
  /** A person asked for one of the settings `pai-setup settings` keeps (contract 0.167): `pai-act` alone asks, `{line, name, value}`, the name `watching_desk`, `language` or `voice` */
  readonly voice_set_request: Topic<"voice/set/request", VoiceSetRequest>;
  /** Resting, listening, thinking or speaking */
  readonly voice_state: Topic<"voice/state", VoiceState>;
  /** `kind` (`arrived`, `left`, `paused`, `touch`, `outcome`, `hand_on`, `hand_off`, and a kind for each other change in the picture: the table in world.md), `at_us`, `ref` (null when none). */
  readonly world_events: Topic<"world/events", WorldEvent>;
  /** One snapshot of the moment from pai-world (world.md, #9154): `people_in_view`, `known_in_view` (a count, never who, never more than `people_in_view`) and `facing_lamp`; `someone_talking`, `talking_`… */
  readonly world_state: Topic<"world/state", WorldState>;
  /** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
  readonly addon_ask: Topic<"addon/ask", AddonAsk>;
  /** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
  readonly addon_decision: Topic<"addon/decision", AddonDecision>;
  /** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
  readonly addon_proposal: Topic<"addon/proposal", AddonProposal>;
  /** @deprecated No longer sent: nothing replaces it yet, since a program cannot write into the robot's memory. */
  readonly apps_remember: Topic<"apps/remember", AppRemember>;
  /** @deprecated No longer sent: it only answered apps/remember, which was always refused. */
  readonly apps_remembered: Topic<"apps/remembered", AppRemembered>;
  /** @deprecated No longer sent: the answer of your own say tells whether it was spoken, and act/progress how each thing the robot says goes. */
  readonly apps_said: Topic<"apps/said", AppSaid>;
  /** @deprecated No longer sent: read talking_to in world/state: lamp when the last words were for the robot, each_other when they weren't and two or more people are in view, else unknown. */
  readonly attention_addressed: Topic<"attention/addressed", Addressed>;
  /** @deprecated No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does. */
  readonly brain_events: Topic<"brain/events", BrainEvent>;
  /** @deprecated No longer sent: what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it. */
  readonly chat_out: Topic<"chat/out", ChatOut>;
  /** @deprecated No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them. */
  readonly devices_ask: Topic<"devices/ask", DevicesAsk>;
  /** @deprecated No longer sent: nothing on the robot sent it, and nothing replaces it. */
  readonly devices_event: Topic<"devices/event", DevicesEvent>;
  /** @deprecated No longer sent: read light/drawn for the light the ring is showing. */
  readonly expression_light: Topic<"expression/light", ExpressionLight>;
  /** @deprecated No longer sent: nothing replaces the claim; asleep in expression/state says whether the robot is asleep. */
  readonly expression_sleep_claim: Topic<"expression/sleep_claim", ExpressionSleepClaim>;
  /** @deprecated No longer sent: nothing replaces this receipt; world/state says in privacy whether the camera may see. */
  readonly eyes_camera_closed: Topic<"eyes/camera_closed", CameraClosed>;
  /** @deprecated No longer sent: a program cannot set quiet hours on this robot, the owner sets them in the app. */
  readonly goals_set: Topic<"goals/set", GoalSet>;
  /** @deprecated No longer sent: read quiet_hours (true or false) in world/state; focus windows and the nudge limit are gone. */
  readonly goals_state: Topic<"goals/state", Goals>;
  /** @deprecated Stays on the robot: no program gets it. */
  readonly humans_seems: Topic<"humans/seems", unknown>;
  /** @deprecated No longer sent: the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it. */
  readonly light_mark: Topic<"light/mark", RingMark>;
  /** @deprecated No longer sent: the ring no longer says that it drew such a dot, and nothing replaces it. */
  readonly light_mark_drawn: Topic<"light/mark_drawn", RingMarkDrawn>;
  /** @deprecated No longer sent: it is the robot's own, for hearing its name while it sleeps; read name/heard, which tells when it was called. */
  readonly mic2_sleep_audio: Topic<"mic2/sleep_audio", { audio: Audio; pcm_b64: string }>;
  /** @deprecated No longer sent: a program cannot push the robot's mood any more. */
  readonly mood_nudge: Topic<"mood/nudge", MoodNudge>;
  /** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
  readonly mood_state: Topic<"mood/state", MoodState>;
  /** @deprecated No longer sent: read name/heard, which tells each hearing of the name with how sure it is. */
  readonly name_near: Topic<"name/near", NameHeard>;
  /** @deprecated No longer sent: read name/heard, which tells each hearing of the name with how sure it is. */
  readonly name_rising: Topic<"name/rising", NameHeard>;
  /** @deprecated No longer sent: no topic says whether the setup walk is under way. */
  readonly onboarding_pending: Topic<"onboarding/pending", OnboardingPending>;
  /** @deprecated No longer sent: nothing on the robot says it any more, and nothing replaces it. */
  readonly peek_monitor: Topic<"peek/monitor", PeekMonitor>;
  /** @deprecated No longer sent: skills do not ask before they act this way any more, and nothing replaces it. */
  readonly skills_ask: Topic<"skills/ask", SkillAsk>;
  /** @deprecated No longer sent: read tasks/status for the tasks under way; think_slow tells its own steps to on_step. */
  readonly tasks_step: Topic<"tasks/step", TaskStep>;
  /** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  readonly voice_activity: Topic<"voice/activity", PersonActivity>;
  /** @deprecated No longer sent: read world/events and take the events of kind arrived. */
  readonly voice_arrival: Topic<"voice/arrival", VoiceArrival>;
  /** @deprecated No longer sent: read gate/senses: open says whether the robot may hear, and it may see too unless why is touched. */
  readonly voice_camera_permit: Topic<"voice/camera_permit", CameraPermit>;
  /** @deprecated No longer sent: what a line led to is not told any more, and nothing replaces it. */
  readonly voice_decision: Topic<"voice/decision", VoiceDecision>;
  /** @deprecated No longer sent: the times of an exchange are not told any more, and nothing replaces them. */
  readonly voice_exchange: Topic<"voice/exchange", VoiceExchange>;
  /** @deprecated No longer sent: read robot/online to know whether the robot is online. */
  readonly voice_link: Topic<"voice/link", VoiceLink>;
  /** @deprecated No longer sent: read voice/state, which says when the robot is speaking. */
  readonly voice_playout: Topic<"voice/playout", VoicePlayout>;
  /** @deprecated No longer sent: read privacy and muted in world/state. */
  readonly voice_privacy: Topic<"voice/privacy", MicrophonePrivacy>;
  /** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  readonly voice_progress: Topic<"voice/progress", VoiceProgress>;
  /** @deprecated No longer sent: nothing on the robot sends it, and nothing replaces it. */
  readonly voice_remarked: Topic<"voice/remarked", VoiceRemarked>;
  /** @deprecated No longer sent: read voice/state, which says when the robot is speaking. */
  readonly voice_sound: Topic<"voice/sound", VoiceSound>;
  /** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
  readonly voice_timing: Topic<"voice/timing", VoiceTiming>;
  /** @deprecated No longer sent: nothing says how a voice sounded, and nothing replaces it. */
  readonly voice_tone: Topic<"voice/tone", VoiceTone>;
  /** @deprecated No longer sent: read voice/heard and voice/said, which have the words of each request. */
  readonly voice_turn: Topic<"voice/turn", VoiceTurn>;
  /** @deprecated No longer sent: the voice's own counts are not told to programs. */
  readonly voice_turn_accounting: Topic<"voice/turn_accounting", TurnAccounting>;
  /** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
  readonly voice_turn_record: Topic<"voice/turn_record", TurnRecord>;
  /** @deprecated No longer sent: take the time from voice/heard to the first speaker/played after it. */
  readonly voice_turn_time: Topic<"voice/turn_time", VoiceTurnTime>;
};

export declare const services: {
  /** Call one of the executive's functions (the light, the volume…): the same calls the voice's model makes. */
  readonly actions_call: Service<"actions/call", { name?: string; args?: Record<string, unknown> }, { ok?: boolean; result?: Record<string, unknown>; [key: string]: unknown }>;
  /** The executive's functions now, from its `tools.json`. */
  readonly actions_tools: Service<"actions/tools", Record<string, never>, { tools?: unknown[]; [key: string]: unknown }>;
  /** Put a program on the lamp and run it: its files replace an earlier version whole. */
  readonly apps_deploy: Service<"apps/deploy", { name?: string; entry?: string; files?: Record<string, unknown>; restart?: string }, { name?: string; state?: string; pid?: number; started?: number; restarts?: number; last_exit?: unknown; [key: string]: unknown }>;
  /** The programs on the lamp and how each is. */
  readonly apps_list: Service<"apps/list", Record<string, never>, unknown>;
  /** Up to a program's last 200 log records, including bridge notes; `apps/<name>/log` gives them as they come. */
  readonly apps_logs: Service<"apps/logs", { name?: string }, { lines?: unknown[]; [key: string]: unknown }>;
  /** Stop a program and remove it, files and all; its log channel goes too. */
  readonly apps_remove: Service<"apps/remove", { name?: string }, { name?: string; removed?: boolean; [key: string]: unknown }>;
  /** Start a deployed program that was stopped or finished; an already running one keeps running. */
  readonly apps_start: Service<"apps/start", { name?: string }, { name?: string; state?: string; pid?: number; started?: number; restarts?: number; last_exit?: unknown; [key: string]: unknown }>;
  /** Stop a program's process group: SIGTERM, then SIGKILL if it remains after 2 s. */
  readonly apps_stop: Service<"apps/stop", { name?: string }, { name?: string; state?: string; pid?: unknown; started?: number; restarts?: number; last_exit?: Record<string, unknown>; [key: string]: unknown }>;
  /** Tell the body where a face is, as the eyes do: the body looks there while it may. */
  readonly body_gaze: Service<"body/gaze", { face?: unknown }, { sent?: boolean; [key: string]: unknown }>;
  /** Ask the body for a gesture, a mood or a move, as one datagram. */
  readonly body_mood: Service<"body/mood", { gesture?: string; mood?: string; level?: unknown; move?: Record<string, unknown> }, { sent?: boolean; [key: string]: unknown }>;
  /** Ask the eyes about faces they know. */
  readonly eyes_who: Service<"eyes/who", { remember?: string; forget?: string; list?: boolean; who?: boolean }, { forgot?: boolean; name_id_free?: boolean; [key: string]: unknown }>;
  /** Not open to the kit yet: memory's socket is its own user's alone. */
  readonly memory_call: Service<"memory/call", Record<string, never>, unknown>;
  /** One line to one of the kit's own stream sockets, and every line it answers. */
  readonly robot_socket: Service<"robot/socket", { path?: string; line?: unknown; timeout_ms?: unknown; lines?: unknown }, { lines?: unknown[]; [key: string]: unknown }>;
  readonly lamp_socket: Service<"robot/socket", { path?: string; line?: unknown; timeout_ms?: unknown; lines?: unknown }, { lines?: unknown[]; [key: string]: unknown }>;
  /** Ask the schedule (timers and reminders), one line and its answer. */
  readonly schedule_call: Service<"schedule/call", { op?: string; name?: string; args?: Record<string, unknown>; [key: string]: unknown }, { ok?: boolean; store_id?: string; revision?: number; pending?: number; [key: string]: unknown }>;
  /** Call an installed skill's tool, as the voice does. */
  readonly skills_call: Service<"skills/call", { name?: string; args?: Record<string, unknown> }, { ok?: boolean; result?: Record<string, unknown>; [key: string]: unknown }>;
  /** Check a skill folder, installing nothing. */
  readonly skills_check: Service<"skills/check", { name?: string; files?: Record<string, unknown> }, { ok?: boolean; said?: string; [key: string]: unknown }>;
  /** The skills the developer kit pushed to this lamp, each as the running pai-skills loads it with every other skill: one whose function another took first is not on, and says why. */
  readonly skills_list: Service<"skills/list", Record<string, never>, { ok?: boolean; skills?: unknown[]; [key: string]: unknown }>;
  /** Put a skill folder on the lamp, as a skill pushed from the developer kit. */
  readonly skills_push: Service<"skills/push", { name?: string; files?: Record<string, unknown> }, { ok?: boolean; skill?: Record<string, unknown>; [key: string]: unknown }>;
  /** Take a skill the developer kit pushed off the lamp. */
  readonly skills_remove: Service<"skills/remove", { name?: string }, { ok?: boolean; said?: string; [key: string]: unknown }>;
  /** The installed skills' tools now, from their `tools.json`. */
  readonly skills_tools: Service<"skills/tools", Record<string, never>, { tools?: unknown[]; [key: string]: unknown }>;
  /** Ask the tasks part (work handed to an agent) on its public socket, one line and its answer: `status`, `targets`, `list`, `get_task`, `get_observation`, `get_progress`, `tasks_now`, `work`, `work_li`… */
  readonly tasks_call: Service<"tasks/call", { op?: string; [key: string]: unknown }, { ok?: boolean; targets?: unknown[]; [key: string]: unknown }>;
  /** Ask the voice's chat model one question, with the lamp's credential added on the lamp. */
  readonly think_fast: Service<"think/fast", { prompt?: string; system?: string | null; persona?: boolean }, { text?: string; [key: string]: unknown }>;
  /** Hand a job to the lamp's agent (OpenClaw or Hermes), through pai-tasks (`sdk/bridge/src/slow.rs`). */
  readonly think_slow: Service<"think/slow", { task?: string; say?: boolean }, { task_id?: string; store?: string; [key: string]: unknown }>;
  /** Say something. */
  readonly voice_say: Service<"voice/say", { text?: string; exact?: boolean; priority?: unknown; expires_in_ms?: number; quiet?: boolean; skill?: string; cue?: string; voice?: string }, { outcome?: string; [key: string]: unknown }>;
};

/** What `pai-cloud` knows of the lamp's login. */
export type AccountState = { signed_out: boolean; for_s?: number };

/** What `act/ask` answers at once (stage 1, seam 1). */
export type ActAskReply = { turn: string; behind?: string | null; why?: string | null; next?: string | null; result?: unknown | null };

/** The beat of a move (`crate::DrawnMove::beat`), so that what goes with it can go in time. */
export type ActBeat = { every_ms: number; since_us: number; high_us?: number | null };

/** Who asks for an act on `ActRequest`: the lamp's own minds, which `pai-act` ranks (the design's row 19, the PM's 09:39 and 10:05 on #12464). */
export type ActFrom = "thought" | "attention" | "expression" | "talk" | "app" | "computer" | "skill" | "gate" | "agent" | "part" | "program";

/** One act that holds a device, or waits for it. */
export type ActHeld = { id: string; from: ActFrom; kind?: ActionKind | null; asked_by?: string | null; cause?: string | null; what?: string | null; since_us: number; beat?: ActBeat | null };

/** What holds each device now and what waits for it (`act/now`; stage 1, seam 1), from `pai-act` alone: on a change, and once a second. */
export type ActNow = { head: ActQueue; voice: ActQueue; skills: ActQueue; posture?: ActHeld | null };

/** How one act goes: that it waits, its start, or its end. */
export type ActProgress = { id: string; status: ActStatus; kind: ActSort; what: string; cause?: string | null; asked_by?: string | null; from?: OutcomeFrom | null; task?: number | null; heard?: number | null; effect?: Effect | null; changes?: Array<Change>; why?: string | null; by?: string | null; by_ask?: string | null; began?: boolean; undone?: Array<Undone>; at_us: number; took_ms: number };

/** One device's turn, and those waiting behind it, the next first. */
export type ActQueue = { now?: ActHeld | null; waiting: Array<ActHeld> };

/** What kind of act it is. */
export type ActSort = "speech" | "move" | "light" | "timer" | "setting" | "skill" | "work";

/** How an act stands. */
export type ActStatus = "waits" | "started" | "done" | "failed" | "stopped";

/** What became of one asked act (`act/turns`), for the Stream screen and the live watch: ids and codes, never words. */
export type ActTurn = { id: string; cause?: string | null; asked_by?: string | null; of?: string | null; from: ActFrom; kind: ActionKind; turn: string; why?: string | null; at_us: number };

/** A known part or authenticated caller class. */
export type ActionCaller = "voice" | "skills" | "control" | "tasks" | "expression" | "eyes" | "cloud" | "actions" | "addons" | "policy" | "setup" | "body" | "root_helper" | "skill" | "computer" | "unknown";

export type ActionCapability = "volume" | "button_gestures" | "head_gestures" | "strip_gestures" | "privacy_slide" | "playback_stop" | "speech_context" | "microphone_mute";

/** A closed prefix, including the quiet tail. */
export type ActionCoverage = { version: number; server: ActionServer; producer_boot: string; capabilities: Array<ActionCapability>; start_us: number; end_us: number; terminal_sequence: number; published: number; queue_dropped: number; publish_failed: number; rejected: number; coverage_failed: number; source_known: boolean; unknown_intervals: number };

/** One completed direct call. */
export type ActionDone = { server: ActionServer; caller: ActionCaller; operation: string; outcome: ActionOutcome; reason?: ActionReason | null; elapsed_us: number; request_id: number };

/** What kind of act an action is, and so which actor `pai-choice` asks. */
export type ActionKind = "body" | "light" | "skill" | "talk" | "task" | "note" | "intention" | "timer" | "call" | "withdraw" | "stop" | "feel" | "search" | "act";

/** Done means the server's existing success receipt, not physical completion. */
export type ActionOutcome = "done" | "refused" | "failed";

/** Fixed codes only: neither an error's Display nor a refusal's words go here. */
export type ActionReason = "bad_request" | "unknown_operation" | "not_allowed" | "unavailable" | "busy" | "expired" | "interrupted" | "conflict" | "limit" | "io" | "internal" | "uncertain";

/** The boundary which answered, not necessarily the final actuator. */
export type ActionServer = "actions" | "light" | "body_mood" | "body_gaze" | "tasks" | "say" | "control" | "controls" | "voice";

/** What the face at the desk shows, against this sitting's baseline. */
export type Activity = "away" | "at_desk" | "leaning_in" | "head_down";

/** An actor: the one program that owns an output and takes asks for it. */
export type Actor = "voice" | "body" | "light" | "actions" | "skills" | "tasks" | "schedule" | "apps";

/** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
export type AddonAsk = { proposal: number; addon: string; why: string; sure: number };

/** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
export type AddonDecision = { proposal: number; addon: string; act: string; choice: string; by: string; why: string };

/** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
export type AddonLight = { colour: string; level: number; pattern?: LightPattern | null };

/** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
export type AddonMood = { energy?: number | null; warmth?: number | null; for_ms: number };

/** @deprecated No longer sent: add-ons do not run any more, and nothing replaces this. */
export type AddonProposal = { proposal: number; addon: string; version: string; act: string; why: string; sure: number; holds_ms: number; light?: AddonLight | null; gesture?: string | null; mood?: AddonMood | null; note?: string | null };

/** @deprecated No longer sent: read talking_to in world/state: lamp when the last words were for the robot, each_other when they weren't and two or more people are in view, else unknown. */
export type Addressed = { session: number; request: number; began_us: number; ended_us?: number | null; rise_db?: number | null; near?: boolean | null; looks: number; facing_height?: number | null; facing_share?: number | null; facing_close?: boolean | null; name_score: number; addressed: boolean; like_asker?: number | null };

/** How an agent stands, as Harness last listed it (`harness ps`). */
export type AgentState = "working" | "idle" | "needs_input" | "starting" | "installing" | "stopped" | "offline" | "failed" | "unknown" | "missing";

/** One step of an agent's job (`agent/step`). */
export type AgentStep = { what: AgentStepKind; engine?: string | null; agent?: string | null; task?: number | null; store_id?: string | null; name?: string; outcome: string; bytes_in: number; bytes_out: number; ms: number; at_unix_ms: number };

/** What was done. */
export type AgentStepKind = "handed" | "doing" | "asked_leave" | "skill_start" | "skill_call" | "model_call" | "stopped" | "ended";

/** Where a line's recall ahead of the turn is. */
export type AheadState = "recalling" | "ready" | "none";

/** Where the head points, in radians from the body's home: yaw turns the base (left positive), pitch tips the head (up positive). */
export type Aim = { yaw_rad: number; pitch_rad: number };

/** What stands out about the fine dust alone (the bands in `docs/air.md`). */
export type AirDust = "not_elevated" | "dusty";

/** How stuffy the air is, from its carbon dioxide. */
export type AirFeel = "fresh" | "fine" | "stuffy" | "very_stuffy" | "unknown";

/** What the air sensor read last (`air/state`). */
export type AirState = { pm1_0?: number | null; pm2_5?: number | null; pm4_0?: number | null; pm10?: number | null; humidity?: number | null; temperature?: number | null; co2_ppm?: number | null; feel: AirFeel; dust?: AirDust | null; pm2_5_times_dust_mark?: number | null };

/** How an answer that was said ended (`MindDecision::over`). */
export type AnswerOver = "whole" | "cut";

/** A call the model made, as checked by the voice (`apps/call`): `call` is the voice's own id for it, unique and never reused (the app's idempotency key), `name` the tool's own name and `args` its che… */
export type AppCall = { call: string; line?: string | null; app: string; name: string; args: unknown };

/** An app's answer to a call, or the lamp's word for why there is none (`apps/called`, from pai-control, once a call): exactly one of `result`, a JSON object, and `error`, one plain line. */
export type AppCalled = { call: string; app: string; result?: unknown | null; error?: string | null };

/** An installed app's live context line, checked and tidied at the door, for the voice to tell during the app's session (`apps/context`, pai-control to the voice; `apps.context`, #7415). */
export type AppContext = { app: string; name: string; line: string; for_ms: number };

/** The help of the apps installed now, the newest kept (`apps/help`). */
export type AppHelps = { apps: Array<AppsHelp> };

/** @deprecated No longer sent: nothing replaces it yet, since a program cannot write into the robot's memory. */
export type AppRemember = { ask: number; app: string; name: string; text: string; at_unix_ms: number };

/** @deprecated No longer sent: it only answered apps/remember, which was always refused. */
export type AppRemembered = { ask: number; app: string; outcome: string };

/** @deprecated No longer sent: the answer of your own say tells whether it was spoken, and act/progress how each thing the robot says goes. */
export type AppSaid = { app: string; name: string; words: string };

/** The app took the line (`apps/took`, from pai-control; `turn` as `apps/trigger` had it): it speaks for itself, so `pai-mind` says nothing more to that line. */
export type AppTook = { turn: number; app: string };

/** One of an app's tools, as its checked tools file gives it. */
export type AppTool = { name: string; description: string; parameters?: unknown | null; outside?: boolean };

/** The tools of the apps running now, each with a session open, the newest kept (`apps/tools`, from pai-control). */
export type AppTools = { apps: Array<AppsTools> };

/** A person's line handed to a running app (`apps/trigger`, from `pai-mind`): `turn` is the start's own number, always higher than the one before, `trigger` the manifest's phrase it is started by, and… */
export type AppTrigger = { turn: number; line?: string | null; app: string; trigger: string; phrase: string; at_ms: number };

/** The triggers of the apps running now, the newest kept (`apps/triggers`). */
export type AppTriggers = { apps: Array<AppsTriggers> };

export type AppsHelp = { app: string; help: Record<string, string> };

/** A running app's tools: its manifest name, its title as shown, when its session began (the one running longest keeps the voice's section), its tools, and the phrases its connections listen for (`phr`… */
export type AppsTools = { app: string; title: string; since_ms: number; tools: Array<AppTool>; phrases?: Array<string> };

export type AppsTriggers = { app: string; triggers: Array<string> };

export type ArmJoint = "shoulder" | "elbow";

/** A protective seat after repeated retreats. */
export type ArmSeat = { since_us: number; joint: ArmJoint; reason: SeatReason; head_hold_us: number };

/** The stand a person asked of the body (`body/stand_asked`, kept by the bus) as `body/posture` tells it: the share, 1 to 100 of the stand as made, and when the ask was said, in Unix milliseconds. */
export type AskedStand = { share: number; at_unix_ms: number };

/** Where an attachment from the app is and what it is. */
export type AttachRef = { path: string; id: string; kind: string; mime: string; bytes: number; sent_at: number };

/** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
export type AttentionTarget = { kind: "face" } & { publisher_boot: string; id: string } | { kind: "sound" } | { kind: "touch" };

/** One block of sound from a microphone (`mic1/audio`, `mic2/audio`). */
export type Audio = { sample_rate: number; channels: number; sample_format: string; sequence: number };

/** The board's heat now. */
export type BoardHeat = { level: HeatLevel; zone: string; c: number; trip_c: number };

/** The computer the lamp runs on (`board/state`): the numbers, for programs and plots. */
export type BoardState = { temperature_c: Record<string, number>; cpu_load: number; memory_used: number; disk_free: number; uptime_s: number; wifi_dbm?: number | null; clock_synced?: boolean | null };

/** One run's bodies: at most one with MoveNet SinglePose, none when the run found no person. */
export type Bodies = { stamp: number; bodies: Array<Body>; model: string };

/** One person. */
export type Body = { score: number; keypoints: Array<Keypoint> };

/** A gesture of the body's began, ended or was dropped (`body/gesture`), said where pai-body's journal says `gesture NAME`, `gesture over` and `gesture NAME dropped: ...`. */
export type BodyGesture = { name: string; state: GestureState; source?: string | null; why?: string | null; by?: string | null; mark?: string | null };

/** Whether a paired computer holds the body (`body/lease`, contract 0.59), written by `pai-body` alone from the lease `pai-control` takes by its socket (`docs/body.md`, the lease): on change, and once… */
export type BodyLease = { state: LeaseState; why?: string | null; since_us: number };

/** What the body may do, joint by joint (`body/limits`): its bounds, the poses it keeps, and the caps on how it moves. */
export type BodyLimits = { joints: Array<JointLimits>; speed: number; acceleration: number; force?: number | null; heat_stop: number; stands: boolean; app_reach?: boolean };

/** How the body's motors are (`body/motors`, contract 0.144), written by `pai-body` alone, once a second: readings, and no word for them. */
export type BodyMotors = { motors: Array<Motor>; folds_at_c: number };

/** Taken, or refused with a short code. */
export type BodyMoveReply = { accepted: boolean; why?: string | null };

/** Play a named move (`body/move`, asked by `pai-mind` and `pai-skills`, served by `pai-body`). */
export type BodyMoveRequest = { id: string; cause?: string | null; claim: Claim; renews?: string | null; move: string; drawn?: DrawnMove | null; asked_at_us?: number | null; said_us?: number | null; instead?: string | null | null; level?: number | null; from?: ActFrom | null };

/** What the body's head and arm really play now (`body/now`; stage 1, seam 1), written by `pai-body` alone: on change, and once a second. */
export type BodyNow = { ask?: string | null; reflex?: string | null; other?: boolean; since_us: number; sits_since_us?: number | null; stand_motion?: StandMotion | null; arm_seat?: ArmSeat | null };

/** Offsets in radians, not servo counts or absolute readback positions. */
export type BodyOffsets = { base_yaw: number; shoulder: number; elbow: number; head_roll: number; head_pitch: number };

/** Where the lamp's own body is (`body/posture`), from the joints' raw angles and the body's folded and standing poses. */
export type BodyPosture = { stand: Stand; share: number; aim: Aim; moving: boolean; at_us: number; since_us?: number; asked?: AskedStand | null; by_hand?: boolean; waits_for_hand?: boolean };

/** @deprecated No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does. */
export type BrainEvent = { store_id: string; task: number; engine: string; revision: number; hand_over: HandOver; result?: TaskResult | null };

export type ButtonControlState = { name: string; pressed: boolean; armed: boolean; held_us?: number | null; tier: HoldTier };

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type CallKind = "stt" | "llm" | "tts" | "tool" | "app" | "memory" | "task";

/** @deprecated No longer sent: nothing replaces this receipt; world/state says in privacy whether the camera may see. */
export type CameraClosed = { close: number; released: boolean };

/** @deprecated No longer sent: read gate/senses: open says whether the robot may hear, and it may see too unless why is touched. */
export type CameraPermit = { allowed: boolean; close_receipt?: number | null };

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type CaseOutcome = "error" | "timeout" | "refused";

/** One thing an act was about, as it was before and as it is after (contract 0.420): by it "put it back how it was" has something to go back to, whoever changed it. */
export type Change = { thing: string; was: State; now: State; kept?: boolean | null };

/** A text the person sent (`chat/in`). */
export type ChatIn = { run_id: string; session_id?: string | null; text: string; speak?: boolean };

/** @deprecated No longer sent: what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it. */
export type ChatOut = { run_id?: string | null; session_id?: string | null; part: ChatPart; text: string };

/** @deprecated No longer sent: what the robot writes back in the phone app's chat is not sent any more, and nothing replaces it. */
export type ChatPart = "delta" | "final" | "error" | "task_news";

/** Who asks, how much it matters, and until when, on the asker's clock. */
export type Claim = { source: string; priority: Priority; clock_id: string; until_us: number };

/** Microseconds on this machine's CLOCK_MONOTONIC, never a publisher's private process clock or Unix time. */
export type ClockStamp = { clock_id: string; at_us: number; sequence: number };

/** One consent as `consent::allowed` reads its file, and what a reader needs beside it: who kept it, when, and whether there is a file at all. */
export type Consent = { allowed: boolean; no?: boolean; by?: string | null; at_unix_s?: number | null; gone?: boolean };

/** Every consent the lamp keeps, as its one writer reads the consent folder now (`consent/state`). */
export type ConsentState = { face_expressions: Consent; room_sounds: Consent; seen_activity: Consent };

export type ControlFault = "missing" | "stale" | "future" | "out_of_order" | "wrong_clock" | "reader_changed" | "overflow" | "invalid" | "clock_reset";

/** Source edge duration is separate from publication time. */
export type ControlGesture = { stamp: ClockStamp; session_id: string; source: ControlSource; name: string; gesture: Gesture; intent: ControlIntent; duration_us: number; released_us: number; enabled: boolean };

/** One-way requests only. */
export type ControlIntent = "stop" | "software_mute" | "pet";

export type ControlSource = "button" | "headpad" | "base";

export type ControlsState = { stamp: ClockStamp; session_id: string; enabled: boolean; ready: boolean; fault?: ControlFault | null; buttons: Array<ButtonControlState>; head_active: boolean; base_ready: boolean; base_held_us?: number | null; base_tier: HoldTier; latest_stop?: ControlGesture | null; latest_mute?: ControlGesture | null; event_sequence: number; rejected_inputs: number; privacy?: PrivacySwitch | null; no_privacy_slide?: boolean };

/** One thing the policy decided (`policy/decisions`): what the question was about, what was chosen, how likely the policy held it to be right, and what each judgement behind it was. */
export type Decision = { about: string; choice: string; probability: number; answers: Record<string, number>; by: string; took_ms: number; shadow: boolean; request?: number | null; task?: string | null; arrival?: number | null; ask?: number | null; proposal?: number | null };

/** @deprecated No longer sent: what a line led to is not told any more, and nothing replaces it. */
export type DecisionKind = "answered" | "handed" | "held_back" | "error";

/** The desk work last seen, as a coarse kind: never the raw label ("reading newspaper"). */
export type DeskWork = "computer" | "phone" | "reading" | "writing" | "none";

/** What came back, or why nothing did. */
export type DeviceAnswer = { is: "list" } & { devices: Array<DeviceRow> } | { is: "state" } & { device_id: string; status: DeviceStatus; state: DeviceState } | { is: "command" } & { device_id: string; status: DeviceStatus; reason?: string | null } | { is: "none" } & { why: NoAnswer };

/** @deprecated No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them. */
export type DeviceAsk = { what: "list" } | { what: "state" } & { device_id: string } | { what: "command" } & { device_id: string; command: DeviceCommand };

/** @deprecated No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them. */
export type DeviceCommand = { command: "goto_height" } & { cm: number } | { command: "stop" };

/** One device the owner has, as the cloud lists it. */
export type DeviceRow = { device_id: string; device_type: DeviceType; name: string; commands: Array<string> };

/** A device's reading: only the fields its kind has, `None` for one the cloud has not got (a desk that has not reported a height says `null`). */
export type DeviceState = { online?: boolean | null; height_cm?: number | null; today_ml?: number | null; sips_today?: number | null; goal_ml?: number | null };

/** How the cloud answered a command or a read. */
export type DeviceStatus = "ok" | "refused" | "error";

export type DeviceType = "desk" | "hydrate";

export type DevicesAnswer = { req_id: string } & DeviceAnswer;

/** @deprecated No longer sent: the robot's questions about other devices are not sent any more, and nothing replaces them. */
export type DevicesAsk = { req_id: string } & DeviceAsk;

/** @deprecated No longer sent: nothing on the robot sent it, and nothing replaces it. */
export type DevicesEvent = { device_id: string; device_type: DeviceType; event: string; at: string; data: unknown };

/** One part's health (`diagnostics`): its level, the part, what is the matter for a person, and a few facts that explain the level. */
export type Diagnostic = { level: Level; name: string; message: string; values: Array<KeyValue> };

/** What the person was last seen doing, as a coarse kind: never the raw label ("eating burger"). */
export type Doing = "drinking" | "eating" | "break" | "none";

/** One activity newly seen: an event, once each time, for Policy and logs. */
export type DoingSeen = { what: Doing; confidence: number };

/** What was seen since `pai-seen` began to count, for `HumanDoing::seen`. */
export type DoingsSeen = { looked_s: number; watched_s?: number | null; drank: boolean; ate: boolean; break: boolean };

/** A light over time, sent whole as a drawn move is, so that a script needn't send each picture in time: the ring at each step, blended from one to the next. */
export type DrawnLight = { step_ms: number; frames: Array<Array<Array<number>>> };

/** A move sent whole on `BodyMoveRequest`: how far each joint is from the lamp's pose at each step, in servo counts (pitch, roll, yaw, shoulder, elbow), beginning and ending at nothing. */
export type DrawnMove = { step_ms: number; frames: Array<Array<number>>; hand_over_at_ms?: number | null; path?: DrawnPath; as_it_is?: boolean };

/** How a `DrawnMove` goes from one frame to the next. */
export type DrawnPath = "smooth" | "straight";

/** What an act that was done changed (`RobotOutcome::effect`, contract 0.420), as the part that did it saw. */
export type Effect = "changed" | "already" | "partly" | "nothing";

/** The level kept now. */
export type Energy = { level: number; chosen: boolean };

/** One agent (engine) of the lamp's Harness, for the app (#6240): `state` one of `EngineInstall::STATES`, `version` with `installed` only, `reason` with `failed` only and always with it, one of `Engin`… */
export type EngineInstall = { state: string; version?: string | null; reason?: string | null; at_unix_ms?: number | null };

/** The app's install of a missing agent (`update/engine_install`, #6240): pai-cloud asks `lamp-update serve` to install `engine` at its next round, past the install's own quiet-stretch and clock windo… */
export type EngineInstallAsk = { engine: string };

/** Why an engine's kept session is not ready, from a fixed list (pai-tasks' `pai_agent_gateway::Error`, #10724). */
export type EngineNotReady = "not_ready" | "refused" | "lost" | "timed_out" | "busy" | "resetting" | "other";

/** One engine of the lamp's own, as pai-tasks last looked at it. */
export type EngineReadiness = { engine: string; ready: boolean; why?: EngineNotReady | null; since_unix_ms?: number | null };

/** @deprecated No longer sent: the voice's own counts are not told to programs. */
export type Evidence = "yes" | "no" | "unknown";

/** @deprecated No longer sent: the times of an exchange are not told any more, and nothing replaces them. */
export type ExchangeCall = { name: string; args?: ExchangeWords | null; result?: ExchangeWords | null };

/** @deprecated No longer sent: the times of an exchange are not told any more, and nothing replaces them. */
export type ExchangeWords = { text: string; cut?: boolean };

/** `gaze` is deprecated: No value comes any more. It was the face that the robot itself was to turn to, with its place in the picture; nothing replaces it. */
export type ExpressionBody = { lease: ExpressionLease; offsets: BodyOffsets; hold: boolean; gaze?: ExpressionGaze | null };

/** @deprecated No longer sent: read light/drawn for the light the ring is showing. */
export type ExpressionFace = "resting" | "listening" | "thinking" | "speaking" | "unavailable";

/** @deprecated No value comes any more. It was the face that the robot itself was to turn to, with its place in the picture; nothing replaces it. */
export type ExpressionGaze = { face_id: string; x: number; y: number; observed_us: number; valid_until_us: number };

/** Receivers compare all times to their own CLOCK_MONOTONIC for this boot, reject older sequence/session/turns and expired leases at the hardware boundary, and stop expression when renewal ceases. */
export type ExpressionLease = { clock_id: string; session_id: string; voice_session_id: string; sequence: number; turn: number; request: number; issued_us: number; apply_us: number; valid_until_us: number };

/** @deprecated No longer sent: read light/drawn for the light the ring is showing. */
export type ExpressionLight = { lease: ExpressionLease; setting: Light; face: ExpressionFace; brightness: number };

export type ExpressionRestOp = "rest" | "wake" | "cancel";

export type ExpressionRestPhase = "idle" | "resting" | "waking" | "completed" | "cancelled" | "refused";

/** A skill's bounded intent, never an actuator command or microphone permit. */
export type ExpressionRestRequest = { stamp: ClockStamp; skill: string; skill_session_id: string; expression_session_id: string; episode: number; op: ExpressionRestOp; valid_until_us: number };

/** Current planning receipt. */
export type ExpressionRestState = { stamp: ClockStamp; expression_session_id: string; enabled: boolean; request?: ExpressionRestRequest | null; phase: ExpressionRestPhase; reason?: string | null };

/** @deprecated No longer sent: nothing replaces the claim; asleep in expression/state says whether the robot is asleep. */
export type ExpressionSleepClaim = { skill: string; on: boolean };

/** What the planner intends, never a hardware completion report. */
export type ExpressionState = { stamp: ClockStamp; enabled: boolean; turn?: number | null; request?: number | null; behaviours: Array<string>; missing: Array<string>; warnings: Array<string>; body: boolean; light: boolean; asleep?: boolean | null; mood?: Mood | null };

/** The mean luma of the eyes' picture (BT.601, 0 black to 255 white). */
export type EyesLight = { luma: number; dark?: boolean | null };

/** The near face's height as a share of the picture's, 0 to 1. */
export type EyesNear = { size: number };

/** One face in the camera's view. */
export type Face = { id: string; xmin: number; ymin: number; xmax: number; ymax: number; confidence: number; yaw?: number | null; facing?: boolean | null; pitch?: number | null; looking?: boolean | null; speaking?: Speaking | null; follows?: string | null };

/** The faces in view now (`humans/faces/tracked`). */
export type Faces = { faces: Array<Face> };

/** A fact an impulse carries for the choice and the mind: a number, a state (a short code) or a yes or no. */
export type Fact = "Flag" | "Number" | "State";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type FailedCall = { kind: CallKind; outcome: CaseOutcome; http?: number | null; fault?: Fault | null; waited_ms: number; request: number };

/** How familiar: `new` until they come by often, `regular` about once a week kept up, `close` about three days a week. */
export type FamiliarLevel = "new" | "regular" | "close";

/** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
export type Familiarity = "unknown";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type Fault = "local" | "transport" | "connect_timeout" | "response_timeout" | "authentication" | "quota_exceeded" | "rate_limited" | "server_unavailable" | "server_rejected" | "protocol";

/** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
export type Felt = { kind: FeltKind; until_us: number };

/** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
export type FeltKind = "glad" | "lively" | "low";

/** `gate/ask_stop`'s answer: the lamp is stopped, for this ask or already. */
export type GateAskStopReply = { said: boolean };

/** The model that answered a line found it a stop, and asks `pai-gate` to say so to every program (`gate/ask_stop`, contract 0.122). */
export type GateAskStopRequest = { line: string; said_us: number };

/** What every actor and the choice must hold (`gate/hold`), written by `pai-gate`. */
export type GateHold = { scopes: Array<string>; why?: string | null; word_us?: number | null };

/** What the lamp may say now (`gate/may_say`, contract 0.367), written by `pai-gate`. */
export type GateMaySay = { may: MaySay; ends_before_us?: number | null };

/** Who asks for a mute or its lift on `gate/mute`. */
export type GateMuteBy = "button" | "head" | "computer" | "app" | "said";

/** `gate/mute`'s answer: the mute as `gate/muted` now has it, so a lift with the slide closed is still `muted`. */
export type GateMuteReply = { muted: boolean; kept: boolean };

/** `gate/mute`: a person's mute or its lift, asked of the gate, which keeps it before it answers (contract 0.19, 0.21; "A person's mute, and what the senses may take"). */
export type GateMuteRequest = { muted: boolean; reason?: MuteReason | null; muted_by?: MutedBy | null; by: GateMuteBy };

/** Whether the senses may take anything in (`gate/senses`). */
export type GateSenses = { open: boolean; why?: string | null; name?: boolean };

export type Gesture = "tap" | "double_tap" | "multi_tap" | "long_press" | "pet";

/** What became of a gesture (`body/gesture`). */
export type GestureState = "began" | "over" | "dropped";

/** @deprecated No longer sent: a program cannot set quiet hours on this robot, the owner sets them in the app. */
export type GoalSet = { op: string; kind: string; window?: GoalWindow | null; per_hour?: number | null; per_day?: number | null; by: string };

/** @deprecated No longer sent: a program cannot set quiet hours on this robot, the owner sets them in the app. */
export type GoalWindow = { from_min: number; to_min: number };

/** @deprecated No longer sent: read quiet_hours (true or false) in world/state; focus windows and the nudge limit are gone. */
export type Goals = { quiet_hours?: GoalWindow | null; focus?: Array<GoalWindow>; nudges_per_hour: number; nudges_per_day: number; set_by: string; set_at_unix_ms: number };

/** Whether a hand is pushing the lamp now (`body/hand`), as the body feels it: a head or base joint that met resistance and is held where it gave way, for as long as it is held. */
export type Hand = { pushed: boolean; since_us: number; wanted?: boolean };

/** @deprecated No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does. */
export type HandOver = "prepared" | "queued" | "attempting" | "accepted" | "pending" | "not_sent" | "uncertain" | "cancelled" | "invalidated";

/** @deprecated No longer sent: what a line led to is not told any more, and nothing replaces it. */
export type HandStage = "prepared" | "started" | "declined";

/** A hand in view (`humans/hands/tracked`, #4375's follow a hand): the palm's centre from the picture's left and top and its width, each a share of the picture's width or height, whether the hand is o… */
export type HandTrack = { x: number; y: number; size: number; open: boolean; confidence: number };

/** Whether anyone wants a hand looked for (`humans/hands/wanted`): pai-control says `true` while a computer's `look` at `hand` stands, `false` when it ends. */
export type HandsWanted = { wanted: boolean };

/** Which hardware the lamp is, to be told (`system.info`, health reports) and nothing else: no update, hold or voice decision may read it. */
export type Hardware = { hat: HardwareVersion; body: HardwareVersion; hat_from: HatFrom; sound_cards?: Array<SoundCard> | null };

export type HardwareVersion = "v1" | "v2" | "unknown";

/** Where Harness's install on the lamp is (#5197), as lamp-update's records keep it, in the app's snapshot form: `install` one of `HarnessInstall::INSTALL`, `error` (with `failed` only) one of `Harnes`… */
export type HarnessInstall = { install: string; revision: number; at_unix_ms: number; version?: string | null; pinned?: boolean | null; error?: string | null; from_version?: string | null; message: string };

/** What told the HAT's version: the board itself, or the factory's record. */
export type HatFrom = "board" | "factory" | "none";

/** A hand stroking the head, once over it or to and fro (#3997, Part of #4133): its own type on its own topic, `controls/pet`, so no reader of `controls/touch` or `controls/touch_state` sees a new mea… */
export type HeadPet = { stamp: ClockStamp; session_id: string; reader_session_id: string; enabled: boolean; contact_id: number; began_us: number; petted_us: number; observed_us: number; swaps: number; swaps_per_second: number; resting: boolean; ended: boolean };

/** How the whole lamp is (`robot/health`): every part's newest report put together in one snapshot. */
export type Health = { level: Level; message: string; items: Array<HealthItem>; missing: Array<string>; quiet_ms?: number };

/** One part's place in the lamp's health. */
export type HealthItem = { name: string; level: Level; message: string; age_ms: number };

/** The turn (`hearing/turn`): where the line a person is saying is, so the body can nod at a pause and stop at a cut-in. */
export type HearingTurn = { line: string; state: TurnState; since_us: number; request?: number | null; began_after?: boolean };

/** How hot the board is, as pai-health works it out with hysteresis. */
export type HeatLevel = "ok" | "warm" | "hot";

export type HoldTier = "none" | "mute" | "extended_mute";

/** The sitting's timers: how long the person has not been seen drinking, eating or taking a break, and the last thing seen. */
export type HumanDoing = { drank_s_ago: number; ate_s_ago: number; break_s_ago: number; last: Doing; confidence: number; seen?: DoingsSeen | null };

/** The sitting's other timers (#6543): how long the person has not been seen tired or at desk work, the desk work last seen, and how often tiredness, a drink, eating and celebrating were newly seen. */
export type HumanDoingMore = { tired_s_ago: number; tired_seen: number; drank_seen: number; ate_seen: number; desk_work_s_ago: number; desk_work: DeskWork; desk_s?: number; celebrate_seen?: number; yawn_seen?: number; yawn_s_ago?: number; stretch_seen?: number; stretch_s_ago?: number };

/** The remembered person the eyes recognise at the lamp now, as a level, or `None`: nobody near, someone not remembered, or not recognised. */
export type HumanFamiliar = { level?: FamiliarLevel | null };

/** A gesture seen (`humans/gestures`): a person near the lamp raised a hand. */
export type HumanGesture = { kind: HumanGestureKind; x: number; y: number; size: number; confidence: number; from: HumanGestureFrom };

/** What a gesture was seen by: a hand's landmarks, or the body's points. */
export type HumanGestureFrom = "hand" | "body";

/** A person's gesture's kind on `humans/gestures` (a hand on the lamp's touch strip is `Gesture`, not this). */
export type HumanGestureKind = "raised_hand" | "thumbs_up" | "index_up" | "wave";

/** How the person has sat over the current window: the time it stands for, the share of its samples read as bad, and the region that was most often bad. */
export type HumanPosture = { window_s: number; bad_share: number; region: PostureRegion };

/** Where the camera's newest picture is (`camera/image`). */
export type ImageRef = { path: string; width: number; height: number; encoding: string; stamp: number };

/** One installed app: its manifest name, its title as the manifest gives it, tidied, and its summary (`summary_of`) when it has English help. */
export type InstalledApp = { app: string; title: string; summary?: string | null };

/** Every installed app, started or not, the newest kept (`apps/installed`). */
export type InstalledApps = { apps: Array<InstalledApp> };

/** One joint's bounds and poses, as `BodyLimits` carries it, in the servo's own counts (4,096 a turn). */
export type JointLimits = { name: string; min: number; max: number; home?: number | null; folded?: number | null; stand?: number | null };

/** The measured state of every joint (`body/joint_states`) alongside the most recent position requested for each joint. */
export type JointState = { name: Array<string>; position: Array<number>; velocity: Array<number>; effort: Array<number>; commanded: Array<number> };

/** One fact beside a part's health: a `key` and its `value`, both text. */
export type KeyValue = { key: string; value: string };

/** One body point: `x` a share of the frame's width from its left edge, `y` of its height from its top, each 0 to 1, and how sure the model is of it. */
export type Keypoint = { x: number; y: number; score: number };

/** What a mind asks of `pai-lamps` (`lamps/ask`), answered at once (`LampsAskReply`). */
export type LampsAsk = { op: "tell" } & { id: string; text: string; to?: string | null };

/** `pai-lamps`' answer, at once. */
export type LampsAskReply = { accepted: boolean; why?: string | null };

/** What another lamp said (`lamps/heard`), once however often it came. */
export type LampsHeard = { id: string; from: string; to?: string | null; mine: boolean; text: string; in_a_row: number; at_us: number };

/** The lamps heard from lately (`lamps/near`), said when that changes and kept. */
export type LampsNear = { lamps: Array<string>; at_us: number };

/** Who has a text that was to be said (`lamps/sent`), once it has been said the last time. */
export type LampsSent = { id: string; got: Array<string>; at_us: number };

/** Another lamp began or stopped speaking (`lamps/speaking`). */
export type LampsSpeaking = { from: string; on: boolean; ms?: number | null; words?: string | null; name?: boolean; at_us: number };

/** Who holds the body now, as its lease says (`body/lease`). */
export type LeaseState = "free" | "held" | "suspended";

/** How well a part is: one of `ok`, `warn`, `error` or `stale`. */
export type Level = "ok" | "warn" | "error" | "stale";

/** The lamp's own light: what is asked for (`light/command`) and what is shown (`light/state`). */
export type Light = { on: boolean; colour: string; level: number };

/** A light asked for on `light/request` that the ring holds but does not show, because another request or the person's own light is over it (`light/outranked`): said when the ring takes it so, when a… */
export type LightOutranked = { source: string; by: string };

/** A light's movement: its kind, its time (a breath's, a candle's wander, the pulse's way around), and for a breath the level it goes down to, under the light's own, which is the top. */
export type LightPattern = { kind: PatternKind; period_ms: number; low: number; beat_ms?: number | null; high_us?: number | null };

/** A light asked for on `light/request` that the ring has shown at rest long enough to have eased in (`light/reached`): said then, and again after each renewal while it is shown, so its asker can wait… */
export type LightReached = { source: string; light: Light };

/** A light asked for that lapses (`light/request`): a skill's glow, or anything else that must not leave the person's own light changed. */
export type LightRequest = { claim: Claim; light: Light; pattern?: LightPattern | null; fade_ms?: number | null; pixels?: Array<Array<number>> | null; drawn?: DrawnLight | null; id?: string | null; cause?: string | null };

/** What the ring of light shows at rest (`light/show`), as `pai-light` settled it from `light/command` and every `light/request`: the person's own light, and the one light asked for that is shown over… */
export type LightShow = { person?: Light | null; person_at_ms?: number | null; request?: LightRequest | null; taken_at_us?: number | null; under?: LightRequest | null };

/** What the ring shows over the light, why and since when (`light/sign`): said by the program that draws, after the ring took the frame, as it changes and once a second. */
export type LightSign = { what?: SignWhat | null; since_us?: number | null; looks?: SignLooks | null; of?: string | null };

/** Who had the lamp say a line (`voice/line`). */
export type LineBy = "lamp" | "computer" | "skill";

/** Whose a line is (`SaidLine::scope`). */
export type LineScope = "owner";

/** Where a line's words came from (`voice/line`). */
export type LineSource = "reply" | "exact" | "cached" | "recording";

/** @deprecated No longer sent: read robot/online to know whether the robot is online. */
export type Link = "ready" | "unavailable";

/** @deprecated No longer sent: read robot/online to know whether the robot is online. */
export type LinkFault = "timeout" | "authentication" | "limited" | "server" | "transport" | "protocol" | "local";

/** One linked account. */
export type LinkedAccount = { name: string; ended?: boolean; cant_read?: boolean; cant_write?: boolean };

/** One second of a face's lips against the sound the lamp heard in it (Light-ASD, `PAI_EYES_SPEAKING_ASD`): read only while a voice is heard, for the one or two faces near the lamp. */
export type LipsRead = { fit: number; end_us: number };

/** One bounded operational summary. */
export type Log = { part: string; level: LogLevel; code: string; message: string; attempt: number; created_unix_ms: number };

/** Operational severity, deliberately distinct from diagnostic health levels. */
export type LogLevel = "debug" | "info" | "warn" | "error" | "fatal";

/** @deprecated No longer sent: the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it. */
export type MarkKind = "camera" | "microphone" | "speaker";

/** What the lamp may say, least first. */
export type MaySay = "nothing" | "set" | "all";

/** Whether memory holds a recall for the line now open (`memory/ahead`, contract 0.5): kept, from `pai-memory`, for `pai-mind`. */
export type MemoryAhead = { line?: string | null; known: boolean; state: AheadState; entries: number; took_ms?: number | null; at_us: number };

/** Memory has forgotten everything it kept under a person, asked by the app or by voice (`memory/forgot`), so every other part lets its own go too. */
export type MemoryForgot = { person?: string | null };

/** Memory was asked to forget one thing (`forget_about`, contract 0.105) and is done (`memory/forgot_one`, contract 0.108), whether or not it held any of it, so a part that keeps what it saw checks it… */
export type MemoryForgotOne = { forgot?: string | null };

/** Which of memory's pages changed (`memory/pages`). */
export type MemoryPages = { run: string; pages: PageCounts; forgot: string; at_us: number };

/** A short text the lamp sends unasked, for the person's phone (`messages/out`): a skill's news while they are away, as guard mode's "Someone was at your desk at 14:31, for about 2 minutes." (`docs/gu`… */
export type MessageOut = { from: string; text: string; unnamed?: string | null; named?: Array<string> };

/** @deprecated No longer sent: read privacy and muted in world/state. */
export type MicrophonePrivacy = { stamp: ClockStamp; session_id: string; controller_boot: string; microphone_generation: number; observed_us: number; expires_at_us: number; permitted: boolean; physical_muted?: boolean | null; no_slide?: boolean };

/** One act the mind asked for: the actor, the verb, and a closed setting: one short code, as every act's is. */
export type MindAct = { actor: Actor; verb: string; setting?: string | null };

/** Why the mind decided. */
export type MindCause = "line" | "moment" | "repair";

/** What the mind decided (`mind/decision`): names and closed settings, no words. */
export type MindDecision = { id: string; cause: MindCause; cause_id: string; also?: Array<string>; acts?: Array<MindAct>; said: boolean; says?: Array<string>; quiet?: string | null; over?: AnswerOver | null; tells?: Array<string>; sleeps?: Sleeps | null };

/** What the mind took of a moment, and whether it said anything. */
export type MindMomentReply = { taken: Array<string>; said: boolean; why?: string | null; say?: string | null };

/** What the lamp's stream of thought wants said (`mind/moment`, contract 0.33), asked by `pai-act` in its turn, served by `pai-mind`: the mind words it, as it words every line. */
export type MindMomentRequest = { talk: MindTalk; opening: Opening; deadline_ms: number };

/** A step's `talk` (contract 0.33): what to say, never the words, from `pai-act`, which asks it only while speech is open, one at a time. */
export type MindTalk = { id: string; what: string; answers?: string | null; args?: Record<string, unknown>; task?: string | null; withheld?: Withheld | null; forgot_us?: number | null };

/** What the lamp feels and how it breathes, as `pai-expression` holds it: `expression/state`'s `mood`, which `pai-world` passes on whole as `world/state`'s `self.mood`. */
export type Mood = { energy: number; warmth: number; breath: MoodBreath };

/** The lamp's one breath: where it was at `at_us`, from 0 (out) through 0.5 (in) to 1, and the pace it goes on at. */
export type MoodBreath = { phase: number; pace: number; at_us: number };

/** @deprecated No longer sent: a program cannot push the robot's mood any more. */
export type MoodNudge = { stamp: ClockStamp; addon: string; energy: number; warmth: number; until_us: number };

/** @deprecated The mood, made by the bridge for programs released before: familiarity is always unknown, and awake and attention are no longer in it. */
export type MoodState = { stamp: ClockStamp; session_id: string; awake: number; energy: number; warmth: number; asleep: boolean; attention?: AttentionTarget | null; familiarity: Familiarity; familiar?: FamiliarLevel | null; breath?: MoodBreath | null; felt?: Felt | null };

/** One of the body's motors, as it reads itself. */
export type Motor = { name: string; temperature_c: number; load: number };

/** The styles of music the lamp has a dance for that the sound model can name (#12464, the PM's 23:49 on 23 Dec 2026, item 6). */
export type MusicStyle = "classical" | "hip_hop" | "jazz" | "rock";

/** Why the voice switched its microphones off (#711). */
export type MuteReason = "sleep";

/** Who or what muted the voice, for the app to tell them apart (`mic.get`'s `muted_by`, #4332): a mute the restart guard put on after a fault is not one the person chose. */
export type MutedBy = "sleep" | "button" | "restart_guard" | "unreadable";

/** Something like the lamp's name was heard in what its microphone hears (`name/heard`): "Hey Lamp" or "Lamp ơi", as a sound, by a part that listens for nothing else, and how sure that part is. */
export type NameHeard = { hearing?: number; score: number; ago_ms: number; rising?: boolean; greeted?: boolean | null };

/** Why the lamp has no answer from the cloud. */
export type NoAnswer = "timeout" | "away" | "unlisted" | "busy" | "cancelled";

/** When the self-test ran. */
export type Occasion = "factory" | "first_boot" | "on_demand";

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingInvitation = { invitation: number; generation: number; attempt: number; step: OnboardingStep; ready: boolean };

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingPending = { invitations: Array<OnboardingInvitation>; walk?: boolean; done_at_unix_ms?: number | null; walk_id?: number | null; steps_ended?: Array<OnboardingStepEnded>; walk_steps?: Array<string>; asking?: OnboardingStepAsked | null };

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingStep = "privacy" | "how_you_sound" | "giving_way" | "unknown";

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingStepAsked = { step: string; at: number; tries?: OnboardingTries | null };

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingStepEnded = { step: string; outcome: string; at: number; tries?: OnboardingTries | null };

/** @deprecated No longer sent: no topic says whether the setup walk is under way. */
export type OnboardingTries = { ok: number; need: number };

export type Online = { online?: boolean | null; from: string; down_for_s?: number | null };

/** Whether the person is open to a word, as the world view judges it: the opening the choice and the mind act at. */
export type Opening = "away" | "busy" | "settled" | "arrived" | "paused" | "to_me";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type Origin = "person" | "task" | "app" | "system" | "other" | "unknown";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type Outcome = "answered" | "stuck" | "refused" | "held" | "asked_again" | "error" | "no_answer" | "lost_answer" | "cancelled";

/** What an act with no ask of its own came from (`RobotOutcome::from`), in the words of `body/now`. */
export type OutcomeFrom = "reflex" | "other";

/** One temporary ceiling. */
export type OutputCap = { source: string; token: string; issued_unix_ms: number; valid_until_unix_ms: number; light_channel_max?: number | null; volume_raw_max?: number | null };

/** The one complete Actions snapshot, including an empty list after release. */
export type OutputCaps = { stamp: ClockStamp; session_id: string; revision: number; entries: Array<OutputCap> };

/** The voice's own lines (`SaidLine::own`): words nobody asked a model for. */
export type OwnLine = "turn_lost" | "offline" | "back_online" | "service_down" | "call_answered" | "no_words" | "stopped" | "make_let_go" | "reminder" | "care" | "sleep" | "back" | "other";

/** Missing voice state is not evidence that the lamp was quiet. */
export type OwnVoiceEvidence = "clear" | "present" | "unknown";

/** How often each page of memory's (`memory/page`) was written since memory started. */
export type PageCounts = { person: number; yesterday: number; today: number; place: number; self: number; learned: number; moments: number; asked?: number };

/** One part's result. */
export type PartResult = { part: string; verdict: Verdict; reason: string; values?: Array<KeyValue>; took: number };

/** The ways a skill's light may move (#940 item 3), V1's effects judged by CLAUDE.md's rule 8: a lamp breathes, flickers like a candle, or sends one soft pulse around for "something came". */
export type PatternKind = "breathe" | "candle" | "pulse" | "circle";

/** Whether the lamp is paused (`robot/pause`), as the keeper was last told (`docs/keeper.md`, "Named states and the pause"). */
export type Pause = { paused: boolean };

/** @deprecated No longer sent: nothing on the robot says it any more, and nothing replaces it. */
export type PeekMonitor = { on: boolean };

/** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
export type PersonActivity = { stamp: ClockStamp; session_id: string; turn: number; request: number; speaking: boolean };

/** How the words a mark was in ended. */
export type PhrasesEnd = "done" | "cut";

/** How an ask's sound ended. */
export type PlayedEnd = "whole" | "dropped" | "failed";

/** The body region that most often scored badly in the window. */
export type PostureRegion = "neck" | "trunk" | "upper_arm" | "lower_arm" | "general";

/** The order requests give way in, lowest first. */
export type Priority = "idle" | "skill" | "conversation" | "safety" | "person";

/** An electrical observation, never microphone permission or software mute. */
export type PrivacySwitch = { stamp: ClockStamp; reader_session_id: string; muted?: boolean | null; fault?: ControlFault | null };

/** The near addresses: none is the relay's own. */
export type RelayNear = { read_us: number; chat?: string | null; speech?: string | null; listening?: string | null };

/** Who made the person's newest choice about reports, as `pai-cloud` keeps it: the voice (only ever a stop), the app (`reports.set`), or the answer at setup. */
export type ReportsBy = "voice" | "app" | "setup";

/** A part on the lamp asks for reports to stop (`reports/request`): the voice, when the person says "stop sending reports". */
export type ReportsRequest = { share: boolean; held?: boolean };

/** Whether reports are being sent now (`reports/state`), as `pai-cloud` holds it: the switch on, the person's yes, and how many wait to go; and how and when the newest choice was made, so a stop from… */
export type ReportsState = { share: boolean; queued: number; by?: ReportsBy | null; held?: boolean; at_s?: number | null };

/** @deprecated No longer sent: the ring's dot for a computer's camera or microphone is not asked for over this any more, and nothing replaces it. */
export type RingMark = { claim: Claim; kind: MarkKind; blink?: boolean };

/** @deprecated No longer sent: the ring no longer says that it drew such a dot, and nothing replaces it. */
export type RingMarkDrawn = { source: string; clock_id: string; at_us: number };

/** What the room sounds like. */
export type Room = "unknown" | "quiet" | "busy";

/** What the person at the lamp is doing, said by the eyes. */
export type RoomActivity = { state: Activity; for_s: number; sitting_s: number; baseline: boolean; yawns?: number; left_by?: Side | null };

/** Someone at the lamp, or nobody for how long, as the eyes judge it. */
export type RoomPresence = { someone: boolean; someone_now?: boolean | null; nobody_s: number; seen_empty?: boolean; by?: SeenBy | null };

/** How loud the room is at the lamp now (`ears/level`): the last 100 ms of the room microphone against the room's own quiet, in dBFS. */
export type RoomSound = { level_db: number; floor_db?: number | null; own_voice: boolean };

/** What the room is like now (`room/state`). */
export type RoomState = { state: Room; another_voice?: boolean | null };

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type Route = "first" | "second" | "unknown";

/** What the people at the lamp asked of it from then on, as facts for its skills, which read no words (`memory/rules`, contract 0.263). */
export type Rules = { person: string; quiet: boolean; quiet_mornings: boolean; rules: number; hello?: Unprompted; news?: Unprompted; keep_light_on?: boolean };

/** A line the lamp says (`voice/line`, #4209): once, when it begins to play (a reply: when it has played to its end or been cut). */
export type SaidLine = { text: string; by: LineBy; source: LineSource; app?: string | null; request?: number | null; cut?: boolean; scope?: LineScope | null; ask?: string | null; own?: OwnLine | null; answers?: string | null };

/** The oldest actionable notice from the Schedule owner's persistent queue. */
export type ScheduleDue = { stamp: ClockStamp; store_id: string; revision: number; enabled: boolean; ready: boolean; pending: number; waiting_for_clock: number; oldest?: ScheduleNotice | null };

/** One pending occurrence, without the person's reminder text. */
export type ScheduleNotice = { id: number; delivery: number; due_unix_ms: number; late_by_ms?: number | null; late: boolean };

/** The guard reports the way back up along with the cause. */
export type SeatReason = "hot_until_cool" | "hot_until_hold" | "strained_until_hold";

/** What showed someone at the lamp. */
export type SeenBy = "face" | "voice";

/** Whether the owner's opt-in to seen activity stands, as `pai-seen` holds it: the kept yes (or, with `PAI_NOTICING_BY_DEFAULT`, no answer yet), not taken back, and not undone by a forget since. */
export type SeenOptIn = { on: boolean };

/** One whole run (`robot/selftest`). */
export type SelfTest = { occasion: Occasion; started: number; took: number; verdict: Verdict; parts: Array<PartResult>; build?: string | null; lamp?: string | null };

export type ServiceCall = { started_us: number; duration_us: number; result: ServiceResult };

export type ServiceResult = 0 | 1 | 2 | 3;

/** The answer: every one, each service once. */
export type ServicesLinkedReply = { linked: Array<LinkedAccount> };

/** Asked for a person's line, or for a skill's moment. */
export type ServicesLinkedRequest = { line: string };

/** The owner's language as setup keeps it. */
export type SetupLanguage = { language?: string | null };

/** What the lamp has met since it was set up. */
export type SetupMeeting = { began_ms?: number | null; ended_ms?: number | null; greeted_ms?: number | null; seen_ms?: number | null; face_ms?: number | null; petted_ms?: number | null; called_ms?: number | null; updating?: boolean };

/** The voice the lamp speaks in. */
export type SetupVoice = { speed?: string | null; voice?: string | null; own?: string | null };

/** The time zone a person gave the lamp. */
export type SetupZone = { zone?: string | null };

/** "Turn the lamp off", on `ShutdownRequest::TOPIC`. */
export type ShutdownRequest = { stamp: ClockStamp; source: ShutdownSource; reason: string };

/** Who asks to turn the lamp off. */
export type ShutdownSource = "button";

/** A side of the camera's picture, as it is filled: left is its left edge. */
export type Side = "left" | "right";

/** A cheap sign, read without any model from the agent's progress line, that its work took a step forward. */
export type Sign = "tests_pass" | "build_works" | "fixed" | "found" | "done" | "pull_request";

/** How a sign was drawn, for somebody who asks after "that red light". */
export type SignLooks = { colour?: string | null; moves: SignMoves };

export type SignMoves = "still" | "brighter" | "darker" | "breathes" | "round" | "blinks" | "with_voice" | "dark";

/** Why a sign shows, by whoever chose to show it. */
export type SignWhat = "called" | "touched" | "notice" | "startled" | "thinks" | "waits_for_them" | "speaks" | "offline" | "slide" | "muted" | "asleep" | "updating" | "updated" | "update_failed" | "hand" | "will_sleep" | "will_turn_off" | "will_open_setup" | "will_reset" | "folds";

/** @deprecated No longer sent: skills do not ask before they act this way any more, and nothing replaces it. */
export type SkillAsk = { ask: number; skill: string; act: string; person?: string | null; away_min?: number | null; there_s?: number | null };

export type SkillEvent = { skill: string; stage: SkillStage; why: string; allowed?: boolean | null };

/** The skills folder and what it holds (`skills/folder`, #10709): said by its writers, the manage helper after each install or remove and lamp-update after a round, so `pai-skills` and the voice learn… */
export type SkillFolder = { folder: string; fingerprint: string };

/** The skill push `pai-control` keeps for the manage helper (`skills/push_kept`, #10709): the folder its `push.json` and `package.tar` are in, and the package's SHA-256, said once both are written, be… */
export type SkillPush = { folder: string; sha256: string };

/** A stage of one run of a skill, in the order they come. */
export type SkillStage = "triggered" | "asked" | "answered" | "done";

/** What became of a skill's `do.task` run and of its answer (#7873): pai-tasks says when it began a run, on which engine, and how it ended; pai-skills says when a skill's answer (its agent's, or a rea… */
export type SkillTask = { skill: string; stage: SkillTaskStage; run?: string | null; engine?: string | null; gate?: string | null };

/** A stage of a skill's `do.task` run, or of a skill's answer at its gate (`skills/tasks`, #7873). */
export type SkillTaskStage = "started" | "ran" | "failed" | "held" | "told" | "dropped";

/** Where `pai-skills` keeps its tool catalog for the voice (`skills/tools`, #10709): the path of its `tools.json`, never the file, which may be larger than the bus's 60,000-byte cap (the voice reads u… */
export type SkillTools = { file: string };

/** Whether the skills on the lamp changed (`skills/changed`): one was added, changed, removed, or turned on or off, so what `skills/brief` answers did. */
export type SkillsChanged = { run: string; n: number; at_us: number };

/** Taken, or refused with a short code. */
export type SkillsRunReply = { accepted: boolean; why?: string | null };

/** Run a skill (`skills/run`, asked by `pai-policy` and `pai-mind`, served by `pai-skills`). */
export type SkillsRunRequest = { id: string; cause?: string | null; claim: Claim; renews?: string | null; skill: string; impulse?: string | null; args?: Record<string, Fact>; said_us?: number | null };

/** The microphone privacy slide, as the voice last read it. */
export type SlideState = "open" | "closed" | "unknown";

/** @deprecated No longer sent: the voice's own counts are not told to programs. */
export type SnapshotReason = "periodic" | "stop";

/** A sound card lampOS knows. */
export type SoundCard = "c-media" | "respeaker-lite" | "basic-dac" | "usb-mic" | "unknown";

export type SoundClasses = { status: "unavailable" } & { reason: SoundUnavailable } | { status: "scored" } & { model_id: string; window: SoundWindow; scores: SoundScores; own_voice: OwnVoiceEvidence; styles?: Array<MusicStyle>; kinds?: Array<SoundKind> };

/** A kind of sound the model hears, by AudioSet's own name ("Dog", "Alarm clock"). */
export type SoundKind = { name: string; score: number };

/** Independent model scores; their sum need not be one. */
export type SoundScores = { speech: number; music: number; laughter: number; door?: number; footsteps?: number };

export type SoundUnavailable = "warming_up" | "privacy" | "device_gap" | "overloaded" | "invalid_model" | "inference_failed" | "own_voice" | "own_voice_unknown";

/** The original source window and completion time, all on the capture clock. */
export type SoundWindow = { start_us: number; end_us: number; completed_us: number; capture_epoch: number };

/** What the voice made of one request. */
export type SpeakerCheck = { id: string; verdict: string; reason: string; rise_db?: number | null; delay_ms?: number | null; cancelled_db?: number | null; cancelled_median_db?: number | null; cancelled_lower_bound?: boolean | null; turn_age_s?: number | null };

/** A request for the speaker check. */
export type SpeakerCheckRequest = { id: string; occasion: string };

/** The header of a block of the lamp's sound to play (`speaker/play`): `Audio::SPEAKER_SAMPLE_RATE` (24 kHz), one channel, signed 16 bits, low byte first. */
export type SpeakerPlay = { of?: string | null; from: number; before?: string | null; last?: boolean; drop?: boolean };

/** What of an ask was heard, and when (`speaker/played`): about every 20 ms while it sounds, and as it ends. */
export type SpeakerPlayed = { of?: string | null; from: number; to: number; start_us: number; end_us: number; level: number; coming?: Array<number>; ended?: PlayedEnd | null };

/** A passive observation, never a request to change the mixer. */
export type SpeakerState = { stamp: ClockStamp; session_id: string; mute_generation: number; volume_raw?: number | null; muted: boolean };

/** The speaker's volume as the person and every caller see it (`speaker/volume`): `volume` is 0 to 100 of what the lamp allows (its ceiling), as the app's slider and pai-control's `volume` op set it,… */
export type SpeakerVolume = { at_floor?: boolean; volume: number; muted: boolean };

/** A face's mouth, judged from its landmarks over the last second or so. */
export type Speaking = { state: SpeakingState; score: number; from?: SpeakingFrom | null; lips?: LipsRead | null };

/** What a face's `speaking` was judged from. */
export type SpeakingFrom = "corners" | "mesh" | "heard";

export type SpeakingState = "yes" | "no" | "unknown";

/** What was heard, or what was said, as text (`voice/heard`, `voice/said`). */
export type Speech = { text: string; finished: boolean; locale?: string | null; request?: number | null };

/** What the lamp's newest words were. */
export type SpokeKind = "answer" | "reminder" | "greeting" | "other";

/** Where the lamp's body is between folded and standing. */
export type Stand = "folded" | "rising" | "standing" | "folding";

/** The stand last asked for (`body/stand_asked`, #4135), by voice or an app: a share of the lamp's own factory stand in percent, 1 to 100 (the stand as made), as pai-body's `--stand-share`. */
export type StandAsked = { share: number; person?: number | null };

/** Direction of the body's stand controller, apart from any gesture laid over it. */
export type StandMotion = "still" | "rising" | "folding";

/** How a thing is: a number where it has one, or words. */
export type State = "Number" | "Words";

/** @deprecated No longer sent: read tasks/status for the tasks under way; think_slow tells its own steps to on_step. */
export type StepKind = "call" | "reply" | "error" | "prompt";

/** The person at the desk stood up and left: the face rose and grew smaller, then was lost. */
export type StoodUp = { sitting_s: number; side?: Side | null };

/** "Stop", "wait" or "hold on" was heard in what the microphone hears (`stop/heard`, #828): by `pai-stop`, the stop model (`stop.onnx`) as its own sense (contract 0.50). */
export type StopHeard = { score: number; ago_ms: number; word?: StopWord | null; over?: StopOver; word_us: number };

/** `stop/looked`: what `pai-stop`'s model makes of a hint of a stop word over the lamp's own voice, a part of a second later. */
export type StopLooked = { word_us: number; heard: number; alone: number };

/** What a stop word was said over (`StopHeard::over`). */
export type StopOver = { words: boolean; move: boolean };

/** What a stop word asks: "stop" ends it, "wait" and "hold on" pause it. */
export type StopWord = "stop" | "pause";

/** A sound that rose suddenly out of the room's quiet (`ears/sudden`): a knock, a clap, something dropped, a door, or a voice beginning close by. */
export type SuddenSound = { peak_db: number; floor_db: number; loud_ms: number; short: boolean; ago_ms: number };

/** To whom the talking near the lamp is, as the voice's verdicts on its lines show it. */
export type TalkingTo = "lamp" | "each_other" | "unknown";

/** The lamp's own engines' health and readiness and the engine choice (`tasks/engines`, #10724 step 1): the lamp's default agent now and, for each engine with a session in pai-tasks, whether it is rea… */
export type TaskEngines = { default?: string | null; engines: Array<EngineReadiness> };

/** One task handed over, as its agent was last read. */
export type TaskProgress = { task: number; engine: string; state: AgentState; working_s?: number | null; last_active_unix_ms?: number | null; read_unix_ms: number; changes: number; changed: boolean; new_share: number; signs: Array<Sign>; signs_seen: Array<Sign> };

/** @deprecated No longer sent: read tasks/status, which holds the list of tasks and changes when one of them does. */
export type TaskResult = { observation: number; state: AgentState; answer_bytes: number };

/** One task whose agent settled (`TaskStatus::settled`). */
export type TaskSettled = { task: number; engine: string; state: AgentState; settled: boolean; at_unix_ms: number };

/** Every task the tasks part is watching, as last read (`pai-tasks serve --progress`). */
export type TaskStatus = { store_id: string; run: number; tasks: Array<TaskProgress>; unread?: Array<number>; settled?: Array<TaskSettled> };

/** @deprecated No longer sent: read tasks/status for the tasks under way; think_slow tells its own steps to on_step. */
export type TaskStep = { task: number; engine: string; n: number; at_unix_ms: number; kind: StepKind; tool: string; args: string; result: string; ok?: boolean | null; store_id?: string | null };

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type Terminal = "completed" | "completed_with_gaps" | "completed_local" | "provider_failed" | "no_audio" | "cancelled_person" | "cancelled_privacy" | "cancelled_deadline" | "cancelled_fault" | "cancelled_other" | "unknown";

/** A contact told on `controls/touch` is over (contract 0.572): when, and what it was. */
export type TouchEnded = { stamp: ClockStamp; session_id: string; reader_session_id: string; enabled: boolean; source: TouchSource; name: string; contact_id: number; gesture: TouchGesture; began_us: number; ended_us: number; lost?: boolean };

export type TouchEvent = { stamp: ClockStamp; session_id: string; reader_session_id: string; enabled: boolean; source: TouchSource; name: string; contact_id: number; gesture: TouchGesture; when_speaking: TouchIntent; when_quiet: TouchIntent; when_asleep?: TouchIntent | null; began_us: number; observed_us: number; released_us?: number | null; active_mask: number; active_names: Array<string>; position?: number | null; toward_pad?: number | null; distance: number; speed: number };

export type TouchGesture = "touch" | "tap" | "stroke" | "hold" | "slide";

/** A request for the final owner, never a microphone/camera permit or proof of applied output. */
export type TouchIntent = "stop" | "notice" | "attend" | "stroke" | "sleep" | "wake" | "slide" | "factory_reset" | "software_mute" | "shutdown" | "open_setup";

export type TouchSource = "primary" | "reset" | "head" | "strip";

export type TouchSourceState = { source: TouchSource; name: string; reader_session_id?: string | null; ready: boolean; fault?: ControlFault | null; observed_us?: number | null; armed: boolean; active?: boolean | null; contact_id?: number | null; began_us?: number | null; held_us?: number | null; active_mask?: number | null; active_names: Array<string>; position?: number | null; toward_pad?: number | null; distance: number; speed: number };

export type TouchState = { stamp: ClockStamp; session_id: string; enabled: boolean; sources: Array<TouchSourceState>; latest: Array<TouchEvent>; event_sequence: number; rejected_inputs: number };

/** @deprecated No longer sent: the voice's own counts are not told to programs. */
export type TurnAccounting = { epoch: number; seq: number; prev_seq: number; at_min: number; clock_set: Evidence; clock_jump: boolean; build: number; build_id?: string | null; reason: SnapshotReason; clean_stop: boolean; admitted: number; finalized: number; finalized_unadmitted: number; unfinished: number; evicted: number; late_finish: number; last_seq: number; published: number; refused: number; bus_failed: number; lost_queue: number; pending: number; cases_truncated: number; proofs_truncated: number; saturated: boolean };

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type TurnRecord = { turn: number; at_min: number; heard_to_first_sound_ms?: number | null; cut_ins?: number | null; tool_calls: number; tool_timeouts: number; tool_errors: number; outcome: Outcome; words_heard?: number | null; words_said?: number | null; heard_wrongly: boolean; name_missed: boolean; held_then_repeated: boolean; failed: Array<FailedCall>; proofs: Array<doctor_Proof>; route: Route; build: number; epoch?: number; seq?: number; admission?: doctor_Admission; origin?: Origin; terminal?: Terminal; provider_wrote?: Evidence; local_wrote?: Evidence; provider_audio?: Evidence; settled?: Evidence; provider_complete?: Evidence; playback_gaps?: number | null; build_id?: string | null; clock_set?: Evidence; cases_truncated?: number; proofs_truncated?: number; signals_measured?: boolean };

/** Where a person's line is. */
export type TurnState = "speaking" | "pausing" | "ended" | "resumed" | "goes_on";

/** @deprecated No longer sent: read voice/heard and voice/said, which have the words of each request. */
export type TurnVerdict = "answered" | "held_back";

/** A step of a run that wasn't done, or not to its end (`RobotOutcome::undone`). */
export type Undone = { what: string; outcome: Went; why: string; by?: string | null };

/** When the lamp was asked not to say one kind of thing unprompted, every such rule merged, the strictest winning. */
export type Unprompted = { never: boolean; not_before_minute?: number | null; not_from_minute?: number | null; not_while_talking: boolean };

/** A build, by its sequence on the channel and its commit. */
export type UpdateBuild = { sequence: number; commit: string };

/** Only these fixed decision codes may cross the update boundary. */
export type UpdateCause = "skill_incompatible" | "part_unwell" | "cut_short" | "self_unconfirmed" | "other";

/** The app's Check for update (`update/check`, #4153): pai-cloud asks `lamp-update serve` for its next round now instead of after its wait. */
export type UpdateCheck = { retry?: number | null; now?: boolean | null };

/** A refused build, for the app (#6266): `reason` one of `UpdateRefused::REASONS`, a fixed name and never the refusal's own text, which names paths and parts. */
export type UpdateRefused = { sequence: number; reason: string; at_unix_ms: number };

/** One round's end. */
export type UpdateResult = { cause?: UpdateCause | null; outcome: string; sequence?: number | null; at_unix_ms: number; reason?: string | null; detail?: string | null; started_at_unix_ms?: number | null };

/** Installation attempts for a target put back after a failed start. */
export type UpdateRetry = { sequence: number; cause: string; attempts: number };

/** A round under way (#5473): when it began (its `checking`), when the step `now` names began, and the build it is going to, once the round has read it from the channel and found it newer (absent befo… */
export type UpdateRound = { started_at_unix_ms: number; step_started_at_unix_ms: number; target?: UpdateBuild | null; waiting?: string | null; asked?: string | null };

/** What lamp-update is doing and last did (`update/status`, #2194), for the app's Lamp 2 page through pai-cloud. */
export type UpdateStatus = { running?: UpdateBuild | null; now: string; last?: UpdateResult | null; harness?: HarnessInstall | null; round?: UpdateRound | null; engines?: Record<string, EngineInstall> | null; refused?: UpdateRefused | null; retry?: UpdateRetry | null; updater?: UpdaterBuild | null; hardware?: Hardware | null };

/** Which lamp-update is running: its `level`, the one a release's `min_updater` is checked against, and `sha12`, the first 12 hex of its own file's SHA-256 (the name its folder under `update/` has), w… */
export type UpdaterBuild = { level: number; sha12?: string | null };

/** What the check found for one part. */
export type Verdict = "pass" | "not_fitted" | "not_checked" | "fail";

/** @deprecated No longer sent: read world/events and take the events of kind arrived. */
export type VoiceArrival = { arrival: number; away_min: number; there_s: number; quiet_s: number; since_hello_min?: number | null };

/** @deprecated No longer sent: what a line led to is not told any more, and nothing replaces it. */
export type VoiceDecision = { request: number; kind: DecisionKind; tools?: Array<string>; task?: number | null; engine?: string | null; stage?: HandStage | null; first_reply_ms?: number | null; host_request?: number | null; error?: string | null };

/** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
export type VoiceEvent = "state" | "scheduled" | "interrupted" | "cancelled" | "finished";

/** @deprecated No longer sent: the times of an exchange are not told any more, and nothing replaces them. */
export type VoiceExchange = { request: number; calls?: Array<ExchangeCall>; words_ms?: number | null; cue_ms?: number | null; chat_first_ms?: number | null; first_answer_audio_ms?: number | null; sent?: ExchangeWords | null; reply?: ExchangeWords | null };

/** @deprecated No longer sent: read robot/online to know whether the robot is online. */
export type VoiceLink = { state: Link; reason?: LinkFault | null };

/** The voice's software mute (`voice/mute`, #711): whether its microphones are switched off, and why. */
export type VoiceMute = { muted: boolean; reason?: MuteReason | null; muted_by?: MutedBy | null; control?: boolean; hears_name?: boolean };

/** `voice/now`: which line of a person's the voice is answering now (contract 0.120), kept, so one lost is made good within a second. */
export type VoiceNow = { answers?: string | null; at_us: number };

/** `voice/phrase`: a marked phrase plays at `at_us`, or, with `ended`, no more of `of`'s phrases will. */
export type VoicePhrase = { of: string; mark?: string | null; at_us: number; ended?: PhrasesEnd | null };

/** @deprecated No longer sent: read voice/state, which says when the robot is speaking. */
export type VoicePlayout = { stamp: ClockStamp; session_id: string; turn: number; request: number; start_us: number; end_us: number; level: number };

/** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
export type VoiceProgress = { audio_generation: number; held: boolean } & VoiceTiming;

/** @deprecated No longer sent: nothing on the robot sends it, and nothing replaces it. */
export type VoiceRemarked = { request: number };

/** `voice/set`'s answer, once the setting is kept. */
export type VoiceSetReply = { value: string; was?: string | null; changed: boolean; note?: string | null };

/** One of the settings `pai-setup settings` keeps, asked for a person's line (`voice/set`, contract 0.167). */
export type VoiceSetRequest = { line: string; name: string; value: string };

/** @deprecated No longer sent: read voice/state, which says when the robot is speaking. */
export type VoiceSound = { audio_generation: number } & VoicePlayout;

/** What the voice is doing now (`voice/state`). */
export type VoiceState = { state: _Voice };

/** @deprecated No longer sent: read voice/state, which says whether the robot is listening, thinking or speaking. */
export type VoiceTiming = { stamp: ClockStamp; session_id: string; turn: number; request: number; state: _Voice; accepting_input: boolean; event: VoiceEvent; first_audio_us?: number | null };

/** @deprecated No longer sent: nothing says how a voice sounded, and nothing replaces it. */
export type VoiceTone = { request: number; arousal: number; sure: number; valence?: number | null };

/** @deprecated No longer sent: read voice/heard and voice/said, which have the words of each request. */
export type VoiceTurn = { request: number; verdict: TurnVerdict };

/** @deprecated No longer sent: take the time from voice/heard to the first speaker/played after it. */
export type VoiceTurnTime = { after_ms: number };

/** How an act ended. */
export type Went = "did" | "dropped" | "failed" | "cut";

/** Whose words a row leaves out: it is of them, or of an answer that was told of them. */
export type Withheld = "care" | "forgot" | "sign_in" | "between_us" | "private_read";

/** Something that happened, or a change in the picture (`world/events`). */
export type WorldEvent = { kind: WorldEventKind; at_us: number; ref?: string | null; since_us?: number | null };

/** What happened or changed, as the world saw it. */
export type WorldEventKind = "arrived" | "left" | "paused" | "touch" | "outcome" | "hand_on" | "hand_off" | "face_came" | "face_gone" | "known" | "facing" | "facing_away" | "near" | "moved_back" | "talking" | "talking_over" | "conversation" | "conversation_over" | "room_quiet" | "room_busy" | "air" | "task_began" | "task_ended" | "muted" | "unmuted" | "slide_shut" | "slide_open" | "quiet_hours" | "quiet_hours_over" | "health" | "laughed" | "called" | "faced_line" | "hand_raised" | "sudden_sound" | "heard" | "judged" | "said" | "sign" | "put_right" | "turned" | "anew" | "found";

/** The moment, as one snapshot (`world/state`). */
export type WorldState = { people_in_view: number; known_in_view: number; facing_lamp: number; someone_talking: boolean; talking_to: TalkingTo; voices_recent: number; lamp_last_spoke_ms_ago?: number | null; lamp_last_spoke_kind?: SpokeKind | null; conversation_open: boolean; window_left_ms: number; tasks_running: number; privacy: SlideState; muted: boolean; quiet_hours: boolean; room: Room; at_ms: number; seq: number };

/** What the voice is doing. */
export type _Voice = "resting" | "listening" | "thinking" | "speaking";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type doctor_Admission = "admitted" | "unadmitted" | "unknown";

/** @deprecated No longer sent: the robot's records of its turns are not told to programs any more. */
export type doctor_Proof = { kind: CallKind; proved: boolean };
