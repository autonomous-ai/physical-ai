# Brain v3: the contract

The messages and services the Brain v3 programs share. The design is [brain-v3.md](brain-v3.md); the plan for the first working loop is [brain-v3-mvp.md](brain-v3-mvp.md).

**Version 0.26, 21 Dec 2026** (0.26: `light/show`, the light `pai-light` settled, which the voice draws (Scholes, 12:13); see "Who settles the light, and who draws it". 0.25 is #12186's and 0.24 #12163's. 0.23: the ring of light's rows, for `pai-light`: `light/command`, `light/request` with an optional `id` and `cause`, `voice/progress` with the face the ring shows, and `voice/level`, which stays on the lamp; see "What the ring of light shows" (the PM, 11:38). 0.22 is #12175's. 0.21: `gate/mute` carries the mute's `reason` and `muted_by`, as `voice/mute` does, so a person putting the lamp to sleep and the restart guard's mute reach the gate as what they are (Reviewer 1 on #12168). 0.20 is #12151's. 0.19: a person's mute is the gate's, kept by it and asked of it on `gate/mute`, and `gate/senses` is the one permission every sense takes; see "A person's mute, and what the senses may take" (the product owner's call and the PM's brief, 11:41). 0.18: `mind/words` gives a line's answer back, and `mind/hear` only takes it; `hearing/turn` carries the voice's `request`, so a line is handed over under its own id. 0.17: `call/verdict`, whether a line was meant for the lamp, said by `pai-call` before its words are known, by the voice's own rules; the rules, and the bridge until the detector alone is enough, are under "When a line is called" (the PM, 08:10 and 08:3x). 0.16: `robot/outcome`'s writers name `pai-world`, which tells what the voice and the body don't tell themselves yet (`world_outcomes`), and `pai-mind` takes it only from the six units it names; a check fails when an allow list in code differs from the contract's row (`brain_design.allow_list_drift`); an act a decision promised goes out even when its turn is cut. 0.15: a person's stand is a `skills/run` of Pose through the mind, and a skill with a function, asked with `impulse: null`, runs as its function would, with `args` as its arguments (the PM's item 2, 05:39). 0.14: `body/gaze_command` has its row, the head's aim from the focus; an act is weighed once, by the part that starts it (#12014); `camera/ring`'s layout refuses any sum that overflows; an actor doesn't weigh the mind's asks at `skill` again, as each carries a go the choice weighed (#12028); `robot/did` is no longer said, and `robot/outcome` tells each run (#12031). 0.13: the vision split's names, so each vision detector can run as its own program ([vision-split.md](vision-split.md)): `camera/decoded`, the private call `camera/ring`, and the faces' marks, mouths and gazes as their own topics, on the lamp only. 0.12: on a scene's clock only topics follow it, and every ask and claim stays on the host's. 0.11: `attention/focus` has its row, and `world/state` its `focus`; the choice reads `mind/decision`. 0.10: when the choice gives a go, by kind and opening, and its times; the lamp's own needs on `mood/impulses`; one decision for each line and each moment; how an act is named on `robot/outcome`; the body's hand in the world view, and `hand_on`/`hand_off` on `world/events`. 0.9: `gate/hold`'s scopes, and that none holds what is owed or what a person asked; a claimed `voice/say` line names its ask, and the voice alone tells its outcome; `pai-skills` reads outcomes and the mind's decisions. 0.8: a moment with a plain way goes plain once, as an owed impulse does. 0.7: what the choice decides and what asks its actor directly; a skill's brief for the mind. 0.6: a tasks act's setting is one code; whose an agent's news is. 0.5: what a person is doing, by the vision owner's rule; memory ahead of the turn; how a claim is renewed. 0.4: the agents' asks; who an actor takes asks from; consent as today. 0.3: an impulse carries no words, its skill keeps them; what a person is doing is not in the world view until the vision owner says how it may travel. 0.2: an id is unique across its maker's restarts; the gate starts shut. 0.1: the claim is today's `Claim`; the kept world view carries each outcome's ids; how a grown topic fits a lamp that runs today's build). Every component builds against this page. It changes only by a pull request to this file, read by the PM, so that two teams never build to two shapes. The types live in `pai_msgs` on this branch; where this page and the code differ, fix the code or change this page first.

Kinds: **kept** (the latest value stays for a reader that starts later), **event** (may be lost when a reader is busy, so it is never the only carrier of something that must not be lost), **service** (an ask, acknowledged).

Rules for every message: times are microseconds on the host's monotonic clock (`_us`); ids are opaque strings of at most 64 bytes that the cause carries to its outcome, and an id is never made twice, across restarts of its maker too (it carries a tag of that process's start), because a bus server answers a repeated call id from what it kept, without doing the act again; no topic carries a person's words or a name, except the private `mind/thread`.

## Topics

| Name | Kind | Written by | Read by | Shape |
|---|---|---|---|---|
| `body/posture` | kept; on change and each second | `pai-posture` | `pai-world` | `{stand: "folded" \| "rising" \| "standing" \| "folding", share: 0..100, aim: {yaw_rad, pitch_rad}, moving: bool, at_us}` |
| `robot/outcome` | event | every actor: `pai-voice`, `pai-body`, `pai-light`, `pai-actions`, `pai-skills`, `pai-tasks`; and `pai-world` (until each tells all its own, for them, as `world_outcomes`: the lines the voice doesn't end itself, such as a reply for a line, from `voice/state`, `voice/said` and `voice/line`, and a body or say receipt on `actions/done` its actor doesn't tell; `who` names the actor) | `pai-world`, `pai-choice`, `pai-mind` (only from the units it names: `pai-body`, `pai-actions`, `pai-skills`, `pai-tasks`, `pai-voice` and `pai-world`), `pai-learn`, `pai-skills`, `pai-call` (the voice's own words only) | `{ask: id, cause: id \| null, who: "voice" \| "body" \| "light" \| "actions" \| "skills" \| "tasks", what: act name (the verb, then after a dot what it acted on where it names one: `say` for a line the voice says for the mind or for itself, `say.<skill>` for a skill's say, `move.<move>` for a body move, an action's own name such as `set_reminder`), outcome: "did" \| "dropped" \| "failed" \| "cut", why: short code \| null, by: who cut or outranked it \| null, at_us, took_ms}` Never read by a skill: each run ends with one, so it would wake itself |
| `hearing/turn` | kept; each 100 ms while a line is open | `pai-voice` | `pai-expression`, `pai-world`, `pai-call` | `{line: id, state: "speaking" \| "pausing" \| "ended" \| "resumed", since_us}`, and the voice's own number for the line as `request`, when known |
| `hearing/line` | event | `pai-voice` | `pai-attention`, `pai-world`, `pai-learn`, `pai-memory` | `{line: id, final: bool, called: {open: bool, why: "name" \| "window" \| "touch" \| "computer" \| null}, who: person slot \| null, start_us}`. No words: the words go only by `mind/hear`. `who` is null unless the eyes saw that person saying the line: never just the one face in view |
| `call/verdict` | kept; once for each line | `pai-call` | `pai-voice` (not yet: until a real-person session the voice keeps its own check, and until the detector alone is enough, the words check too), `pai-attention` (not yet) | `{line: id, called: {open: bool, why: "name" \| "window" \| "touch" \| null}, score: 0..1 \| null (the best hearing of the name in the line's window, at the bar or not), waited_ms (from the line's start to the verdict), at_us}`. Exactly one for each line `hearing/turn` begins, said before its words are known; never `computer`, as a paired computer's turn is no heard line. No words. See "When a line is called" |
| `skills/impulses` | kept; renewed each second while any is true | `pai-skills` | `pai-choice` | `{impulses: [{id, skill, kind: "owed" \| "moment" \| "own", words: bool, plain: bool (its skill can say it in its own words if the mind is late: an owed impulse, and a moment that has one, such as the hello; the choice runs it plain once when the mind has not begun it within its window or answers without taking it, so a slow model never costs what the lamp says today), person: slot \| null, since_us, until_us, facts: {numbers and states only}}]}`. The words themselves never travel on this topic: the skill keeps them, and says them when the choice runs it plain |
| `mood/impulses` | kept; renewed each second while any is true | `pai-mood` | `pai-choice` | The lamp's own needs' impulses (company's lean, look and line): the shape of `skills/impulses`, on `pai-mood`'s own topic so two writers never replace each other's kept set |
| `policy/decisions` | event | `pai-choice` | `pai-learn`, the why tool | `{impulse: id, verdict: "go" \| "wait" \| "dropped", why: short code, to: "skill" \| "mind" \| null, opening: the opening it saw, deadline_ms}` |
| `mind/decision` | event | `pai-mind` | `pai-learn`, `pai-world`, `pai-skills`, `pai-choice` (a moment's decision names the impulse it words) | `{id, cause: "line" \| "moment" \| "repair", cause_id, acts: [{actor, verb, setting}], said: bool, quiet: why \| null}`. Names and closed settings, no words. Exactly one for each line `pai-mind` is handed and each moment it is asked, its acts and words or why it stayed quiet; a repair is one of its own |
| `world/state` | kept; on change, at most 10 a second, and each second | `pai-world` | every program | Today's fields stay. Added: `people[<=4]{track, known, familiar, near, facing, speaking, here_s}` (what a person is doing never shows here as a kind; see "What a person is doing" below), `open: "away" \| "busy" \| "settled" \| "arrived" \| "paused" \| "to_me"`, `self{doing[], last[<=8]{ask, cause, act, outcome, why}, mood{awake, energy, warmth, felt}, needs{company, rest, curiosity}, health, posture{stand, share}, hand: {pushed: bool, since_us} \| null (the body's hand: `since_us` is pai-world's own time of the change, and `null` when the body says nothing), waiting[]{kind, since_us}}`, `touch{kind, ms_ago}`, `air{feel, co2_ppm}`, `hold[]{scope, why}`, `focus{track, why}` (from `attention/focus`; absent with nobody in view, or when the focus is stale). No words |
| `world/events` | event | `pai-world` | `pai-mood`, `pai-skills`, `pai-learn` | `{kind: "arrived" \| "left" \| "paused" \| "touch" \| "hand_on" \| "hand_off" \| "outcome", at_us, ref: id \| null}`. Each also shows in the kept state, so a lost event costs nothing |
| `learn/notes` | event | `pai-learn` | `pai-choice`, `pai-mood` | `{after: outcome ask id, what: "repeated" \| "corrected" \| "cut_in" \| "left" \| "thanked" \| "went_on", within_ms}`. **What the choice does with a note** (the PM's 01:17, 21 Dec, with Reviewer 1's HOLD on #12017): a note only makes the lamp's own starts more careful, and only for an own act the choice let through (the note's `after` is that act's outcome ask). `cut_in` or `left` ends that impulse (`dropped`, `not_wanted`: never tried again), and the skill's own impulses then wait 10 min (`wait`, `not_wanted_lately`), doubling with each such note in a row, at most 1 h, until one of its own acts is welcome (`went_on`). `repeated` and the rest change nothing. Never an owed impulse, a moment (the hello) or anything a person asked |
| `attention/focus` | kept; on change and each second | `pai-attention` | `pai-world` | `{track: id \| null (the eyes' passing face id, never a name), why: "called" \| "speaking" \| "facing" \| "arrived" \| null (in that order it wins; given exactly with a track), since_us, aim: {x, y} \| null (the face's middle, each 0 to 1 of the picture, from the top left), at_us}`. One focus: the face the lamp attends to. `pai-world` shows `{track, why}` as `world/state`'s `focus` |
| `camera/decoded` | kept; with each look, at least once a second, lasting 1 s | the ring's holder: `pai-eyes` until step 11, then `pai-eyes-capture` | `pai-eyes` (faces), `pai-eyes-speaking`, `pai-eyes-gaze`, `pai-eyes-who`, `pai-eyes-hands`, `pai-eyes-bodies`, `pai-eyes-seems`, `pai-eyes-activity` | `{gen, frame, look, at_us, at_unix_ms, width, height, filled: 0..3, closed: bool}`. The decoded look the frame ring holds now: its slot is `look` mod 3, `gen` is the ring's generation (new at each camera open), `frame` is the camera frame as `camera/image`'s `frame` names it (that field comes with step 2), `closed` says the ring was zeroed and dropped. No pixels: a reader copies its crop from the ring it mapped by `camera/ring` |
| `humans/faces/marks` | kept; with each look | `pai-eyes` | `pai-eyes-speaking`, `pai-eyes-gaze`, `pai-eyes-who`, `pai-eyes-hands`, `pai-eyes-seems`, `pai-eyes-activity` | `{frame, at_us, faces[<=16, the 16 the writer is surest of]: [{id, marks: [[x, y] x5]}]}`: each face's five marks (left-of-picture eye, right eye, nose, mouth's left corner, its right), each a fraction of the picture from the top left, (1, 1) its bottom right. A face half out of the picture keeps its marks outside it, where the model put them, never moved in: from −1 to 2, finite. `id` as `humans/faces/tracked` has it. Stays on the lamp |
| `humans/faces/speaking` | kept; with each look | `pai-eyes-speaking` | `pai-eyes` | `{frame, at_us, faces[<=16]: [{id, speaking}]}`, `speaking` as `humans/faces/tracked` carries it today; `pai-eyes` folds it back into `humans/faces/tracked` for today's readers. Stays on the lamp |
| `humans/faces/gaze` | kept; with each look | `pai-eyes-gaze` | `pai-eyes` | `{frame, at_us, faces[<=16]: [{id, angle_deg: 0..180}]}`: the angle between where the eyes look and the camera; `pai-eyes` votes it into `humans/faces/tracked`'s `looking` (16 degrees or less over the last second). Stays on the lamp |
| `body/gaze_command` | kept, the newest replacing the last; one after each look, each lasting 250 ms | `pai-attention`, from the focus (#11994); a skill's `look_at` from `pai-skills`; and, while Connect SDK is on, the bridge's clients (`pai-bridge`) | `pai-body` (only from the units it names: `pai-attention`, `pai-skills` and `pai-bridge`, `pai_body::targets::GAZE`) | `{face: {x, y, size, turned} \| null}`: the face's centre from the middle of the picture, −1 (left, top) to 1 (right, bottom); `size` its height as a share of the picture's; `turned` 0, as the body doesn't read it. `null` is no move: the body holds its aim, and after a while lets go. One aim from the looks, attention's: the eyes' own aim to the body goes, so the head has one; until it does, the body takes this topic's word over the eyes' datagram for 1 s after each value (`targets::Aims`) |
| `world/doing` | kept; stays on the lamp, never read by a skill | `pai-world` | `pai-mind` alone | `{track, kind, sure, since_s}`. See "What a person is doing" |
| `memory/ahead` | kept; on change and each second | `pai-memory` | `pai-mind` | `{line: id \| null, known: bool, state: "recalling" \| "ready" \| "none", entries: how many, took_ms \| null, at_us}`. No words and no person's id: what was recalled is fetched by the private ask `memory/recall {ahead: line}` for the caller's own line, which answers at once from what is kept. Recalled only for a line `hearing/line` places on a person (`who`), who is the one person in view and known, and whom the eyes know at the lamp (`eyes/who` `known`); asked again while kept, and dropped if it is anyone else |
| `mind/thread` | kept; private to its two readers | `pai-mind` (later) | `pai-memory`, `pai-learn` | The thread of the talk. The one topic here that carries words, so it is private: only those two may read it |
| `light/command` | kept; on change and each second | `pai-actions`, `pai-cloud` (the app's Light row) | `pai-light`; the voice's ring worker while `pai-light` says nothing | `{on: bool, colour: one of ten names, level: 1..5}`: the person's own light, which stays until it is asked again. It carries no id: the action that asked tells its own outcome |
| `light/request` | event | `pai-skills`, `pai-control` (a paired computer's light), `pai-cloud` (the app's preview), `pai-expression` (not yet) | `pai-light` | `{claim, light: {on, colour, level}, pattern: {kind, period_ms, low} \| absent, fade_ms \| absent, pixels: [[r, g, b] x32] \| absent, id: id \| absent, cause: id \| absent}`: a light that lapses at its claim's `until_us`. `id` and `cause` are 0.23's; a `cause` only with an `id` |
| `light/show` | kept; on change and each second, each lasting 3 s | `pai-light` | `pai-voice`, which draws the ring | `{person: {on, colour, level} \| absent, person_at_ms \| absent, request: a light/request \| absent, taken_at_us \| absent}`: the person's own light and when they asked for it (absent until someone asks after a start), and the one request shown over it while its `claim` holds, with when it was last taken |
| `voice/progress` | kept; at once when the turn or its state changes, and every 80 ms | `pai-voice` | `pai-expression`, `pai-light` (not yet) | Today's fields stay (`stamp`, `session_id`, `turn`, `request`, `state`, `accepting_input`, `event`, `first_audio_us`, `audio_generation`, `held`). Added in 0.23, each absent when there is nothing to say: `face: "listening" \| "thinking" \| "speaking"`, `offline: true`, `hidden: true`, `tapped: true`, `accent: {gesture: "happy" \| "caring" \| "surprised" \| "confused" \| "curious" \| "acknowledge" \| "sleepy", at_us}`. The voice doesn't say them yet. No words |
| `voice/level` | kept; every 20 ms while a face shows, each lasting 250 ms | `pai-voice` (not yet) | `pai-light` alone (not yet) | `{level: 0..255, clock_id, at_us}`: how loud the voice in play is, the person's while they are listened to and the lamp's own while it speaks. **It is drawn from the person's microphone, so it stays on the lamp and no skill ever reads it**, as `humans/doing_now`. With the microphone muted nothing is said, and the last one lapses |
| `gate/senses`, `gate/hold` | kept; republished each second | `pai-gate` | every sense; every actor and the choice | `{open: bool, why}`; `{scopes: [..], why}`, each scope one of `own`, `speak`, `move`, `light`, `all` (see "What a hold holds"). **The gate starts shut** and opens only on a reading that says open: a slide not yet read, or read with a fault, is shut, as today's voice stays muted. A lamp built without a slide says open, with `why: "no_slide"`. The gate never says open where today's voice would stay muted. **A person's mute shuts it too** (`why: "muted"`), kept by the gate across every restart, its own included; and a sense that hears no `gate/senses` within its 3 s takes nothing in ("A person's mute, and what the senses may take") |

## Services

| Name | Provided by | Called by | Ask and answer |
|---|---|---|---|
| `mind/hear` | `pai-mind` | `pai-voice` | `{line: id, words, who: slot \| null, called{open, why}, start_us}`. Accepted or busy within 100 ms. The answer's words come back by `mind/words`. The voice also has its first hand-over (the final line to a local endpoint, the answer streamed back) until this ask is proven on a lamp, and `pai-mind` serves both doors with one handler |
| `mind/words` | `pai-mind` | `pai-voice` | `{line: id, from: how many pieces the caller has, stop}` gives `{words: [..], ended: "whole" \| "cut" \| "failed" \| null}`: the words written since, at once, or none within 500 ms. Asked again until one says how the answer ended. `stop` ends the answer, and so does a caller silent for 3 s, from the line's taking on. A line the mind is not answering is refused with `unknown_line`. Private, because it is the lamp's words to a person: no topic carries them |
| `mind/moment` | `pai-mind` | `pai-choice` | `{impulses: [id..], opening, deadline_ms}` gives `{taken: [id..], said: bool}`. Everything waiting, at an opening. Private: only the choice may ask |
| `skills/run` | `pai-skills` | `pai-choice`, `pai-mind` | `{skill, impulse: id \| null, args}` gives accepted or refused with a short code. With `impulse: null` (a person asked, through the mind), a skill that has a function runs as that function would, `args` its arguments, checked as it checks them. A person's stand is asked so: `{skill: "pose", args: {pose: "normal" \| "lower" \| "sit"}}` |
| `skills/brief` | `pai-skills` | `pai-mind` | `{skill}` gives `{brief}`: the skill's own line on how its impulses are to be worded, from its manifest, at most 300 bytes, or none. Private to the mind, because it is words; the mind keeps it for the skill until the skill changes. A skill with no brief gets one plain line from the mind |
| `body/move` | `pai-body` | `pai-mind`, `pai-skills` | `{move: name, claim}` gives accepted or refused; how it went is a `robot/outcome`. Every body plays these by name, never refusing one for its name: `nod`, `headshake`, `look_left`, `look_right`, `look_up`, `look_down` and `look_at_face` (the head turned to the largest face in view, as a skill's `look_at = "face"`; with none in view its outcome says so) (`BodyMoveRequest::NAMED`), the moves the mind may ask; a body's own recorded moves may add more. Later than the first loop: until then the body's present entrances stay |
| `memory/recall` | `pai-memory` | `pai-voice`, `pai-mind` | as today, and `{ahead: line}`, the caller's own line, gives the recall kept for that line at once, only while the eyes still know the same person there, or `none` / `not_ready`; with `person`, only if it was recalled for that person. Private, as today |
| `camera/ring` | the ring's holder: `pai-eyes` until step 11, then `pai-eyes-capture` | the eight vision programs that read `camera/decoded`, and only they | `{}` gives `{gen, layout: {bytes, ring_head_bytes, slot_head_bytes, jpegs{at, count, stride}, looks{at, count: 3, stride}, planes{width, height}, frame{width, height}}}` with the ring as the reply's attachment: a memfd sealed so a reader can only map it to read. The ring begins with its own head (`magic`, `gen`, `open`, the newest frame and look), then the JPEG slots, then the look slots; slot `n` of a run begins at `at + (n mod count) × stride` with its head (`seq`, odd while written; `frame`; `at_us`; `bytes`), then its data: a JPEG as it came, or the planes then the full frame. Every offset is given, none worked out, and no slot runs past `bytes`. Or no with `closed`. Private: it hands out the camera's pictures. Asked once, and again when `camera/decoded`'s `gen` changes |
| `gate/mute` | `pai-gate` | `pai-controls` (the button and the head), `pai-control` (a paired computer's `listen.set`), `pai-voice` (its hand controls and a spoken mute, until they move out of it) | `{muted: bool, reason: "sleep" \| null, muted_by: "sleep" \| "button" \| "restart_guard" \| "unreadable" \| null, by: "button" \| "head" \| "computer" \| "voice"}`, `reason` and `muted_by` as `voice/mute` says them (`pai_msgs::MuteReason`, `MutedBy`), gives `{muted, kept: true}` only once the gate has kept it on disk, else a refusal and the mute as it was. Private: only those three. A mute is kept before it is answered; a person's lift is the only thing that clears it |
| `voice/say`, `actions/call`, `tasks/run`, `eyes/who`, `schedule/call` | as today | as in the table of programs in [brain-v3.md](brain-v3.md) | unchanged |

## An ask, a claim, an outcome

Every ask to an actor carries `{id, cause: id | null, claim}`. An actor that takes an ask ends it with exactly one `robot/outcome` whose `ask` is that id.

**A line the voice says for a claimed `voice/say` ask names that ask** on `voice/line` (`ask`), and the voice's own `robot/outcome` for it is the only one: no other part tells an outcome for that line.

**The claim is the one the code already has:** `pai_msgs::arbitration::Claim`, `{source, priority, clock_id, until_us}`. No second kind of claim is added.

- `priority` is its order, lowest first: `idle`, `skill`, `conversation`, `safety`, `person`. A request gives way to any of higher priority.
- `source` is the asking part's name, or a skill's as `skill:<name>`.
- A claim lapses at `until_us` unless it is asked again, and holds for 30 s at most.
- **Who asks at which priority.** `person`: what a person asked for: the mind for a line said to the lamp (its `cause` is that line), the touch controls, the app. `conversation`: the mind's own acts inside a talk, and the listening signs. `skill`: what the choice let through, the lamp's own line at an opening included. `idle`: the idle life.
- **Who may say `person`.** Only the parts that speak for a person: `pai-mind`, `pai-controls` and the app's bridge. An actor knows its sender by its unit, as the kernel names it; any other sender that claims `person` is refused.
- A higher claim takes the actor, and the act it ends reports `cut`, with `by` the new claim's source. An ask that cannot be taken reports `dropped`, with `by` the holder. Only the asker cancels its own ask; a person's stop and a higher claim are settled inside the actor.

## What a person is doing

The vision owner's rule (#10529, 20 Dec), kept exactly:

- `humans/doing_now` stays on the lamp and is never read by a skill, as today. **`pai-world` is its one new reader**, named in the code's guard with this reason.
- **`world/state` carries no activity kind.** `pai-world` uses the reading only to set `open` (on a call is `busy`), only while it is fresh (at most 15 s old), and drops it at once when the owner's seen-activity yes lapses.
- **The kind itself travels on `world/doing`,** kept, written by `pai-world`, read by `pai-mind` alone, with the same two guards as the eyes' topic, and cleared on a lapse.
- **It stays out of the model's prompt.** `pai-mind` may use it on the lamp only, for example to hold an impulse while the person is busy, until the product owner rules whether it may go to the model's provider.

## When a line is called

`pai-call` says one verdict for each line a person begins, on `call/verdict`, before the line's words are known. Its rules are the voice's own under the product's simple call. It reads `hearing/turn` (a line's start and end), `name/heard` (the lamp's name, from `pai-name`), `controls/touch` (taps), `voice/state` (whether the lamp speaks) and `robot/outcome` (where the lamp's words ended: any act of the voice's, an answer, a fixed line or an asked line). A line is called:

- **by a tap** (`touch`): a tap of the head, or a press of the main button let go under its hold, let go no more than 8 s before the line began, or while it is still being judged. A tap whose hand came while the lamp spoke, or within 40 ms after, stopped it and is no call. A tap read more than 2 s after it was let go is not taken.
- **in the window** (`window`):
  - begun while the lamp speaks;
  - or within 20 s of where its words ended, played to their end or cut: a stop keeps the window (the product owner, 27 Nov 2026: "any conversation has a 20s window");
  - or within 15 s of the end of a line called by its name or a tap, before the lamp has spoken. A stop ends this carry.
- **by its name** (`name`): heard at 0.9 or more, begun no earlier than 1.5 s before the line and no later than 2.5 s into it.

A tap or the window decides at once. The name decides as soon as its hearing is read. A line with neither is not called 3.3 s after its start: 2.5 s, and the 0.8 s `pai-name` may take to say a hearing. The numbers are the voice's own, except that 3.3 s wait, which is new: the real-person session sets it. A line first seen already ended is not judged. A turn a paired computer opened, and one the lamp opened itself, have no topic `pai-call` reads yet: the voice calls those lines itself.

**The bridge:** until the detector alone is shown to be good enough, the voice still sends every line to be transcribed, and a line the verdict doesn't call can still be called by "Hey Lamp" in its words. Only then does the voice send a line to be transcribed once its verdict calls it, and not before. **None of this decides on a lamp until a real-person session**, because it decides which lines are heard.

## A person's mute, and what the senses may take

The gate is the one place that says whether the lamp may take anything in. It only closes (rules R6, R7 and R9 in [brain-v3-rules-in-code.md](brain-v3-rules-in-code.md)).

- **What shuts `gate/senses`, first that fits:** nothing read yet (`unknown`); the controls gone (`controls_gone`); the slide closed (`slide`) or faulty (`slide_fault`), or said elsewhere (`slide_elsewhere`, `slide_unsaid`); a person's mute (`muted`), or a person putting the lamp to sleep (`put_to_sleep`: a hand held on the head or the button, or a spoken "go to sleep", asked on `gate/mute` with `reason: "sleep"`, which a tap on the head lifts). It's open only when none fits: `open`, or `no_slide` on a lamp built without one. The lamp's own sleepiness on `mood/state` holds only its own acts on `gate/hold` and doesn't shut the senses.
- **A person's mute is the gate's.** It keeps the mute in its own state folder (`/var/lib/pai-gate/mute.json`, 0600, synced before it answers), and reads it before it first says anything. A record it can't read is a mute. The change that moves the mute carries over the voice's record (`/var/lib/pai/voice/mute/record.json`, root's) as a root step at install, and marks the carry-over done in the gate's folder. **Until that mark is there, the gate reads the voice's old record too, and a mute there is a mute;** no record anywhere is no mute only once the mark is there. A failed or skipped carry-over never opens a lamp muted today (Scholes's HOLD on #12168). A mute the voice's restart guard put on after a fault stays apart from a person's (`muted_by: "restart_guard"`), and the gate keeps both, `muted_by` with the record.
- **A mute closes at once.** At a mute's ask, `gate/senses` goes shut and is said at once, before the record is synced; the sync only comes before the `kept: true` answer. Closing is always safe, and an SD card's sync can take hundreds of ms. Any change of `gate/senses` is said at once; the 1 s republish is only a keep-alive. The change that moves the mute measures the time from the button to the microphones closed, and from a lift to listening, before and after it (rule 7), and neither may be slower than today.
- **A person's mute is never dropped.** Each asker (`pai-controls`, `pai-control`, `pai-voice`) keeps a mute that wasn't answered `kept: true`, and asks again until it is: a gate that's down or refusing never loses a press. Kill the gate, press mute, start the gate, and the lamp stays muted.
- **Only a person lifts it**, on `gate/mute` (`muted: false`) from a person's button, head or paired computer. No restart, no update and no program's start ever sends a lift: a restart never undoes a mute.
- **One build apart, both ways.** While the voice still keeps a mute of its own (until its controls move out), it says each one on `gate/mute` as it happens, and never says `permitted` while `gate/senses` is shut. So a reader already moved to `gate/senses` never takes in while the voice holds a mute the gate doesn't know of.
- **A sense with no gate takes nothing in.** Every sense starts shut, and stays shut while `gate/senses` is older than its 3 s, or isn't `pai-gate.service`'s (the bus's writer check). Killing `pai-gate`, or `pai-voice` while muted, leaves the microphones and the camera closed until a fresh `open` comes.
- **`gate/senses` is the capture permission.** Today the voice gives it on `voice/privacy` (the microphones' lease) and `voice/camera_permit`. Each reader moves to `gate/senses` in its own change: the ears, the eyes, `pai-control`, the recorder and the rest. The voice's two topics go once nothing reads them.
- **The mute light comes from the gate:** `pai-light` draws the mute look from `why: "muted"`, the sleep look from `why: "put_to_sleep"` and the slide's from `why: "slide"`, never from the voice.
- **What must hold, in every change on this path:** stop each program in turn and the lamp stays alive; kill `pai-voice` while muted and the microphone stays closed; kill `pai-gate` and the senses stay closed until it's back; a restart never undoes a mute; kill the gate, press mute, start the gate, and it stays muted. It holds a person's line, so the change that moves the mute ships only after a session with a real person.

## What a hold holds

`gate/hold`'s `scopes` are these five, and only these (`pai_msgs::GateScope`):

| Scope | Holds, of the lamp's own acts |
|---|---|
| `own` | everything the lamp would start by itself, on every output: what `pai-gate` holds while the lamp sleeps |
| `speak` | its own speech and sound |
| `move` | its own moves |
| `light` | its own light |
| `all` | every output, as `own`; named for a reader that holds by output |

**No scope ever holds what is owed (a reminder, a timer, an agent's news) or what a person asked** (a line said to the lamp, a tap, a hand, the app). `all` included. A reader asks `GateHold::holds(act, output)`, where `act` is `own`, `owed` or `person` and `output` is `speak`, `move` or `light`, and never weighs the scopes itself.

**Whose an act in a person's turn is.** Every act the mind calls in answer to a line said to the lamp is `person`, whatever its output: the setting the line asked for, and any move, light or skill the model adds to its answer. A person's turn is never held in part, so a person never meets a lamp that answers but won't do what it said. The mind's own moments (`mind/moment`: the hello, the lamp's own line) are `own`, and an owed impulse it words is `owed`.

**An act is weighed once, by the part that starts it.** `pai-skills` weighs a run before it begins, so the actors a run asks (`pai-actions`) don't weigh its asks again: they can't tell an owed run's ask from the lamp's own, and a run let begin is let finish. An actor weighs every other ask that isn't a person's as the lamp's own, but not the mind's asks at `skill`: each carries a go the choice weighed, and what is owed is never held.

**An act a decision promised goes out even when its turn is cut.** When a line's turn ends before its model is done (a newer line supersedes it, or the person cuts in), the acts its `mind/decision` already named, and any its words already said it would do, are still asked of their actors, each ending with its own `robot/outcome`. Only the words stop: a cut turn never leaves a promise said and not done.

**A scope a reader doesn't know** is passed over, and the scopes it knows still hold (`GateHold::scope_list`), so a newer gate's scope never makes an older reader drop the whole hold. A new scope comes with a contract version.

## Who settles the light, and who draws it

`pai-light` takes `light/command` and `light/request`, settles which light shows at rest and says it on `light/show`. **The voice draws it for now,** with the turn's faces and the mute light, which never wait for `pai-light`. The ring itself moves to `pai-light` later.

- **The voice takes `light/show` from `pai-light.service` alone,** by the sender the kernel names.
- **Without `pai-light`** (nothing on `light/show` for 3 s, or never), the voice takes `light/command` itself and shows no request. So a person can always turn their lamp on or off, and a request's light never outlives the program that settled it.
- **What was drawn is the drawer's to say:** `light/state`, `light/drawn` and `light/reached` stay the voice's until the ring moves. `light/outranked` is `pai-light`'s.
- **The person's light is kept on disk by the voice.** `pai-light` keeps nothing, so it says no `person` until someone asks after a start, and the voice goes on with the one it kept.

## What the ring of light shows

By these rules, whichever program draws the ring:

- **The turn's face** is `voice/progress`'s `face`, exactly as it is drawn: `listening` too while the lamp gives way to someone. `state` alone would change the look: it never steps back from thinking to listening, and it leaves out the lamp's own short sounds, some of which show a face. With no `face` the ring rests in the lamp's own light.
  - `offline`: a listening face is drawn as the offline breath.
  - `hidden`: a line is in hand that no one called the lamp for, so no face shows for it. It never comes with a `face`.
  - `tapped`: the "hm?" to a tap on the head, or a sound shown the same way. It comes with `listening`, which the ring keeps after it for the tap's window.
  - `accent`: a short accent with the lamp's gesture, from its `at_us`.
- **A face lapses.** The ring shows one only from a `voice/progress` at most 250 ms old, so a voice that stopped never leaves a listening face lit.
- **At rest,** the highest `light/request` that holds shows, the newest claim among equals, and the person's `light/command` once none does. The person's own light wins over every request below `person` that began before it.
- **An outcome for each ask with an `id`.** A `light/request` with one ends with exactly one `robot/outcome` whose `ask` is it, with its `cause`. One without is told as today, on `light/reached` and `light/outranked`.
- **Renewing a light** differs from "Renewing a claim" below, because this is a topic and not a call: the same source asks again with the same `id` and a later `until_us`, and it is still one ask. Another `id` from that source is a new ask, and the one before it ends.
- **The mute light** comes before all of these, from `gate/senses`' `why` ("A person's mute, and what the senses may take").

## What the choice decides, and what it does not

The choice decides the moment for what the lamp starts by itself toward a person: anything with words or sound, and any act of its own while someone is there. That is what can come at a bad moment, so that is what waits for a good one.

Three things never raise an impulse. Each asks its actor directly:

- **A reflex:** a glance at a laugh or a sound. Through the choice it would come a tick late, and a late glance looks like a machine.
- **A look or a change made for nobody:** watching someone leave, the light going out in an empty room. Nobody is there to be disturbed, and the choice lets nothing of the lamp's own through at `away`.
- **A warning:** asked of the voice at `safety`, in its skill's exact words, never worded by the mind and never held for manners. When a warning may sound on a sleeping or held lamp is settled when it is calibrated for the product; until then it is as today.

Each of the three still carries a claim (`skill`, or `safety` for a warning), obeys `gate/hold` as every act of the lamp's own does (a warning's rule apart), and ends with one `robot/outcome` whose `cause` is its own id. So the kept world view and the why tool show it like anything else.

## When the choice gives a go

The choice reads every impulse on `skills/impulses` and `mood/impulses` and the opening from `world/state`'s `open`, and says a verdict for each on `policy/decisions`. Before the opening, for anything not owed: the gate unheard, or `gate/senses` shut for an impulse with words, or a hold of its scope, or a kept rule of the person's, means wait (see "What a hold holds"). So with the slide closed the lamp starts no talk of its own, and what is owed is still let through: the voice keeps its own slide and mute for it. Then, by the impulse's kind and the opening:

| Opening | `moment` (the hello) | `owed` (what a person asked for) | `own` (the lamp's own idea) |
|---|---|---|---|
| `away` | dropped: they left | go | wait: nobody |
| `arrived`, `settled` | go | go | go |
| `paused` | wait | go | wait |
| `busy` (talking with someone else) | wait | wait; go once it has waited 120 s | wait |
| `to_me` (talking to the lamp) | wait | wait | wait |

So nothing of the lamp's own, and no hello, goes while anyone is speaking; what a person asked for goes at any quiet, never over them talking to the lamp, and over others' talk only after two minutes. With no world view, what is owed goes and the rest waits. One go at a time: while one is under way, another go waits (`one_at_a_time`). An impulse past its `until_us` is dropped.

**The times.** A go to the mind is a `mind/moment` with one deadline for the choice, the mind and the voice. For an impulse with a plain way, the mind has 2 s from the go to begin it; past that, or when it answers without taking it, its skill says it plain once. So the lamp's first words for something owed begin within 3 s of the go, the first loop's bar. The choice waits 1.5 s past the deadline for an answer before taking it as lost. When the mind didn't answer, the choice goes straight to the skills for 30 s. After a refusal or a failure the same impulse goes again no sooner than 5 s later, doubling up to 5 minutes. A begun act with no outcome after 30 s is decided again.

**Why, as a code.** `policy/decisions` says one of these as its `why`, the first that fits, from the top:

| Verdict | `why` | When |
|---|---|---|
| dropped | `hello_this_hour` | a hello to someone greeted within the hour |
| dropped | `expired` | past its `until_us` |
| dropped | `not_wanted` | an own impulse whose act the person cut in on or left after (`learn/notes`; said as the note comes) |
| wait | `gate_unheard` | not owed, and `pai-gate` hasn't been heard |
| wait | `senses_shut` | not owed, with words, and `gate/senses` is shut |
| wait | `gate_holds` | not owed, and `gate/hold` holds its scope |
| wait | `held` | not owed, and the world view's own hold, mute or closed slide holds its scope |
| wait | `kept_rule` | not owed, and a person's kept rule holds it |
| wait | `no_world` | not owed, and there is no world view |
| dropped | `left` | a hello at `away` |
| wait | `nobody`, `pausing`, `talking`, `talking_to_lamp` | the opening doesn't allow it (the table above) |
| wait | `one_at_a_time` | it could go, but another go is under way |
| wait | `again_soon` | it could go, but its last try was refused or failed too recently |
| wait | `not_wanted_lately` | it could go, but it is the lamp's own and the person didn't want its skill's own acts lately (`learn/notes`: 10 min, doubling, at most 1 h, until a `went_on`) |
| go | `open`, `owed`, `waited_long` | at a quiet moment; owed, with nobody there or no world view; owed, after 120 s of others' talk |
| go | `mind_away` | any of those, with words, sent to the skill because the mind didn't answer lately |

One more comes after a go: wait, `no_outcome`, for an act with no outcome after 30 s. A hello whose plain way was tried and not said is over, and no verdict says so: its `robot/outcome` does. With no world view the decision's `opening` is `away`: there is no name for an opening not seen. A wait is told when its reason changes, not each second, and an impulse's go is told once, however often it is tried.

## Renewing a claim

A claim lapses unless it is asked again. Asking again is a new call with a fresh id that names the ask it renews: `renews: id`, with the same source, cause and priority and a later `until_us`, sent before the claim lapses. The actor extends the act it is doing, without starting it again. A renewal is answered accepted or refused and has no outcome of its own: the act still ends with exactly one `robot/outcome`, under the first ask's id.

## The agents' asks, and who an actor takes asks from

- **Every actor takes `pai-mind.service` as a caller,** beside the callers it has today, and the mind may say `person` for a line said to the lamp. That is `pai-tasks` (`tasks/status`, `tasks/prepare`, `tasks/run`), `pai-actions`, `pai-skills`, `pai-body` and `pai-voice`.
- **An ask's bus call id is its ask id.** The agents' prepare and confirm bodies also take an optional `cause` and `claim`, so `pai-tasks`' outcomes carry the cause.
- **A tasks act in `mind/decision`:** the verbs `prepare`, `run` and `cancel` (a plain no to an offer). Its `setting` is one code, as every act's is: `accepted`, or the refusal's code. The target is not in the decision.
- **Whose an agent's news is.** No program reads another's processes to find out. An agent's news is something owed, raised as an impulse like a due reminder. The choice asks the mind to word it; when the mind is not there, the call is not served and the news goes the way it goes today. It has one speaker and is never said twice, by the same pattern as the reminder's.
- **`tasks/status`'s settled task has `no_news: bool`,** filled by `pai-tasks`, so a reader knows not to say a kit task's news.
- **Consent is as today's voice has it:** a yes within the time allowed, with no check of who said it. `mind/hear`'s `who` is carried for the record and is not needed for a consent act. Refusing when the offer and the yes come from two placed people is a change to when the lamp acts for a person, so it waits for a test with real people.

## On a scene's clock

A scene played on the laptop (`pai-sim scene-clock`) has its own clock and boot id, and a part put on it (`--clock-file`, `--boot-id`) stamps with them. **Only topics follow a scene's clock:** what a part reads and publishes, kept and event, carries the scene's time and boot id, and so does what the part decides from them (a `mind/decision`, a verdict on `policy/decisions`). **Every ask stays on the host's monotonic clock with the kernel's boot id**, as caller and as server, services and actions alike, with the claims, deadlines and `until_us` inside it. An actor judges a claim on its own clock, the actors run on the host, and a bus server drops unseen a request stamped on another boot's clock. So a part on a scene makes its asks on the host's clock: the mind's to the actors and to memory, and the choice's `mind/moment` and `skills/run` (`pai-choice` takes `--clock-file` and `--boot-id`). On a lamp the two clocks are one, and nothing changes.

## Fitting a lamp that runs today's build

The first loop runs on a test lamp beside today's programs, with no reboot, so:

- A topic that grows keeps its type name and its kind. The bus refuses a publisher that names another type or kind for a topic until the lamp restarts; the version, the period and the lifespan are the newest publisher's to say.
- Fields added to a message that exists are optional, and old readers ignore them. No grown type refuses unknown fields.
- `robot/did` is no longer said: `pai-skills`, its one writer, tells each run on `robot/outcome` instead, and no program read it. Its name stays reserved (never a skill's to read, never through the bridge). `robot/outcome`'s writers move one by one.
- A new program never needs a file that only a new install has.
- **A bridge, to remove (the PM, 21 Dec 08:10, #11876):** a line also calls the lamp when its transcribed words open with "Hey Lamp" (`called.why: "name"`, `attention::explicit_greeting`), as in today's build. It goes once `pai-name`, retrained on the "Hey Lamp" set recorded through the base microphone, hears at least 95% of real calls with at most 1 false wake a day. Then the detector is the only gate, and transcription starts only after a wake or inside the open window.

## What must not be lost

A person's line reaches the mind by a call. Something owed (a reminder, a timer, a task's news) is an impulse that its skill renews until it sees it was said: a `robot/outcome` whose `cause` is the impulse's id, or the same ids in the kept world view's `self.last`, whichever comes first. So a lost event never makes the lamp say it twice, or not at all. Events only tell readers sooner what the kept state already holds.
