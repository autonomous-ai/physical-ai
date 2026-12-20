# Brain v3: the contract

The messages and services the Brain v3 programs share. The design is [brain-v3.md](brain-v3.md); the plan for the first working loop is [brain-v3-mvp.md](brain-v3-mvp.md).

**Version 0, 20 Dec 2026.** Every component builds against this page. It changes only by a pull request to this file, read by the PM, so that two teams never build to two shapes. The types live in `pai_msgs` on this branch; where this page and the code differ, fix the code or change this page first.

Kinds: **kept** (the latest value stays for a reader that starts later), **event** (may be lost when a reader is busy, so it is never the only carrier of something that must not be lost), **service** (an ask, acknowledged).

Rules for every message: times are microseconds on the host's monotonic clock (`_us`); ids are opaque strings that the cause carries to its outcome; no topic carries a person's words or a name.

## Topics

| Name | Kind | Written by | Read by | Shape |
|---|---|---|---|---|
| `body/posture` | kept; on change and each second | `pai-posture` | `pai-world` | `{stand: "folded" \| "rising" \| "standing" \| "folding", share: 0..100, aim: {yaw_rad, pitch_rad}, moving: bool, at_us}` |
| `robot/outcome` | event | every actor: `pai-voice`, `pai-body`, `pai-light`, `pai-actions`, `pai-skills`, `pai-tasks` | `pai-world`, `pai-policy`, `pai-mind`, `pai-learn` | `{ask: id, cause: id \| null, who: "voice" \| "body" \| "light" \| "actions" \| "skills" \| "tasks", what: act name, outcome: "did" \| "dropped" \| "failed" \| "cut", why: short code \| null, by: who cut or outranked it \| null, at_us, took_ms}` |
| `hearing/turn` | kept; each 100 ms while a line is open | `pai-voice` | `pai-expression`, `pai-world` | `{line: id, state: "speaking" \| "pausing" \| "ended" \| "resumed", since_us}` |
| `hearing/line` | event | `pai-voice` | `pai-attention`, `pai-world`, `pai-learn` | `{line: id, final: bool, called: {open: bool, why: "name" \| "window" \| "touch" \| "computer" \| null}, who: person slot \| null, start_us}`. No words: the words go only by `mind/hear` |
| `skills/impulses` | kept; renewed each second while any is true | `pai-skills` (needs join later, from `pai-mood`) | `pai-policy` | `{impulses: [{id, skill, kind: "owed" \| "moment" \| "own", words: bool, plain: text to say if the mind is late (owed only) \| null, person: slot \| null, since_us, until_us, facts: {numbers and states only}}]}` |
| `policy/decisions` | event | `pai-policy` | `pai-learn`, the why tool | `{impulse: id, verdict: "go" \| "wait" \| "dropped", why: short code, to: "skill" \| "mind" \| null, opening: the opening it saw, deadline_ms}` |
| `mind/decision` | event | `pai-mind` | `pai-learn`, `pai-world` | `{id, cause: "line" \| "moment" \| "repair", cause_id, acts: [{actor, verb, setting}], said: bool, quiet: why \| null}`. Names and closed settings, no words |
| `world/state` | kept; on change, at most 10 a second, and each second | `pai-world` | every program | Today's fields stay. Added: `people[<=4]{track, known, familiar, near, facing, speaking, doing, here_s}`, `open: "away" \| "busy" \| "settled" \| "arrived" \| "paused" \| "to_me"`, `self{doing[], last[<=8]{act, outcome, why}, mood{awake, energy, warmth, felt}, needs{company, rest, curiosity}, health, posture{stand, share}, waiting[]{kind, since_us}}`, `touch{kind, ms_ago}`, `air{feel, co2_ppm}`, `hold[]{scope, why}`. No words |
| `world/events` | event | `pai-world` | `pai-mood`, `pai-skills` | `{kind: "arrived" \| "left" \| "paused" \| "touch" \| "outcome", at_us, ref: id \| null}`. Each also shows in the kept state, so a lost event costs nothing |
| `learn/notes` | event | `pai-learn` (later) | `pai-policy`, `pai-mood` | `{after: outcome ask id, what: "repeated" \| "corrected" \| "cut_in" \| "left" \| "thanked" \| "went_on", within_ms}` |
| `gate/senses`, `gate/hold` | kept; republished each second | `pai-gate` (later) | every sense; every actor and the choice | `{open: bool, why}`; `{scopes: [..], why}` |

## Services

| Name | Provided by | Called by | Ask and answer |
|---|---|---|---|
| `mind/hear` | `pai-mind` | `pai-voice` | `{line: id, words, who: slot \| null, called{open, why}, start_us}`. Accepted or busy within 100 ms. The answer's words stream back to the caller clause by clause. In the first loop the voice uses its existing hand-over (the final line to a local endpoint, the answer streamed back), and `pai-mind` serves both doors with one handler |
| `mind/moment` | `pai-mind` | `pai-policy` | `{impulses: [id..], opening, deadline_ms}` gives `{taken: [id..], said: bool}`. Everything waiting, at an opening |
| `skills/run` | `pai-skills` | `pai-policy`, `pai-mind` | `{skill, impulse: id \| null, args}` gives accepted or refused with a short code |
| `body/move` | `pai-body` | `pai-mind`, `pai-skills` | `{move: name, claim}` gives accepted or refused; how it went is a `robot/outcome`. Later than the first loop: until then the body's present entrances stay |
| `voice/say`, `actions/call`, `tasks/run`, `memory/recall`, `eyes/who`, `schedule/call` | as today | as in the table of programs in [brain-v3.md](brain-v3.md) | unchanged |

## An ask, a claim, an outcome

Every ask to an actor carries `{id, cause: id \| null, claim: {source, priority: 0..9, until_us}}`. An actor that takes an ask ends it with exactly one `robot/outcome` whose `ask` is that id. A person's own ask outranks anything the lamp starts by itself.

## What must not be lost

A person's line reaches the mind by a call. Something owed (a reminder, a timer, a task's news) is an impulse that its skill renews until a `robot/outcome` says it was said. Events only tell readers sooner what the kept state already holds.
