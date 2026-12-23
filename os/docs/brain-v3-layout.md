# Brain v3: the 17:00 layout, topic by topic

This page lists every topic, service and program that comes, goes or changes writer in the layout being built for 17:00 on 23 Dec 2026. The plan is the PM's 09:40 post on #12464, and the shapes are rows 14 to 19 of the design page. Each piece's own PR changes its rows in [the contract](brain-v3-contract.md) and takes its number in the version line. This page is the checklist that keeps the numbers apart and gives every topic one writer, and it records which pieces have landed. It is piece K (first-hey), read by Reviewer 1 or 4.

**When this page and a merged contract row disagree, the contract row is right**, and this page is corrected. A shape below that is still open is marked **open**, with the person who settles it.

## The contract's numbers

| Number | What it covers | Piece | Owner | PR | Merged |
|---|---|---|---|---|---|
| 0.49 | `thought/step` comes nonstop while awake: the next as soon as the last ends | B | Core Loop-140c | #12525 | no |
| 0.50 | `stop/heard`, from `pai-stop`, the stop model as its own sense | E | Hear | | no |
| 0.51 | the record's `timer` kind (`{kind: timer, what: label, args: {seconds}}`), sent on as a `schedule/call` set | B | core-loop-m2 | #12547 | no |
| 0.52 | `act/request` and `pai-act`, the shared action layer; `pai-choice` goes | A | Quiet 2 (lead), Peter-actor (the rank) | | no |
| 0.53 | `thought/listening`, the brain's "for me" answer for a line | D | Hearing (Dec 22) | #12542 | no |
| 0.54 | `thought/state`, awake or asleep, in place of `mood/state`'s `asleep` | B, C | Mood (Dec 22), Core Loop-140c | #12537 | no |
| 0.55 | `thought/mood`, the feeling, in place of `pai-mood`'s | B, C | Mood (Dec 22), Core Loop-140c | #12537 | no |
| 0.56 | `call/verdict` gains `kind` (`start`, `stop`, `pause` or none), and `why: faced` becomes `for_me`. Builder 4 adds the field to `pai_msgs` with the gate; Hearing's `pai-call` writes it | D, G | Hearing (Dec 22), Builder 4 | #12542 | no |
| 0.57 | `gate/hold` gains `stop: {line, at_us}`: a person's stop, said with `scopes: ["all"]` and `why: "stop"` for 3 s. Every output's act under way ends at once, a person's own included | G | Builder 4 | | no |

The next free number is 0.58. A change that only admits a new caller or writer changes no message's shape, so it takes no number of its own. Its row changes with the piece that needs it.

## New topics

| Topic | Kind | Written by | Read by | Shape |
|---|---|---|---|---|
| `act/request` | event | `pai-thought`, `pai-attention`, `pai-expression`, `pai-talk`. These are the only topic's writers by design; `pai-act` reads it from those units alone | `pai-act` alone | `{id, at_us, cause, kind, what, args, answers, from}` (Core Loop-140c, 09:39). `id` is `<step>-<n>`, the id `robot/outcome` names. `kind` is one of the record's: `body`, `light`, `talk`, `skill`, `task`, `note`, `timer`. `from` is `thought`, `attention`, `expression` or `talk`. **Open, Quiet 2:** the shape itself, and whether `rank()` lives in `pai-msgs` or in `pai-act` |
| `thought/state` | kept; at each change and each second, good for 2.5 s | `pai-thought` | `pai-expression` | `{at_us, asleep, since_us}` (Mood, 09:20). Asleep after 15 minutes with nobody seen or heard; someone coming, the name or a touch wakes it |
| `thought/mood` | kept; only when it changes | `pai-thought` | `pai-expression` | `{at_us, felt: "glad" \| "lively" \| "low" \| null, since_us}` (Mood, 09:20). A feeling stays 30 s before another replaces it, and goes to null 90 s after a step last named it |
| `thought/listening` | event; just before each step's record | `pai-thought` | `pai-call` alone, in place of `thought/step` | `{step, line, for_me, at_us}`, for each line a `talk` of that step answers, with no words (Hearing, 09:35, #12542) |
| `stop/heard` | **open, Hear** | `pai-stop` | `pai-call` | a stop or a pause ("stop"; "wait", "hold on"), from the stop model (#828). Until it reaches a lamp, after 500 played lines and an office hour, the words decide as now |

## Topics and services that change

| Name | What changes | Piece |
|---|---|---|
| `call/verdict` | gains `kind`: `start` (the name), `stop` and `pause` (while the lamp speaks or is paused), or none. `pai-talk` acts on start and pause, and `pai-gate` on stop. For any other line, `thought/listening` decides. The facing and speaking-mouth checks go, and `humans/faces/tracked` with them (Hearing, 09:36) | D |
| `thought/step` | stays the full record, for the Stream screen, the journal and memory. `pai-choice`, `pai-call`, `pai-mind`, `pai-learn` and `pai-mood` no longer read it | A, B, D |
| `body/move` | one caller for the stream's and the reflexes' moves: `pai-act`, in `pai-choice`'s place, with the same cap (at most `conversation`, never `person`, never a drawn move). `pai-body`'s door lists it (`body/src/claims.rs`; Builder 4, 09:22; #12544) | A, H |
| `light/request` | `pai-act` writes it, in `pai-choice`'s and `pai-expression`'s place. A person's own light (`light/command`) stays outside the rank | A, H |
| `mind/moment` | called by `pai-act` in `pai-choice`'s place (a `talk`) | A, F |
| `skills/run` | called by `pai-act`, in `pai-choice`'s place. `pai-mind` stays a caller until `pai-talk`'s words go through `pai-act` (Builder 3, #12540) | A, I |
| `tasks/run`, `tasks/prepare`, `tasks/status` | called by `pai-act`. A task offer is a `prepare`; the yes is a confirm within 120 s, only for a line `pai-call` said was for the lamp (Brain Loop, 09:29) | A, I |
| `schedule/call` | called by `pai-act`, through `pai_schedule::client::set_after` (Builder 2b, 09:43) | A, I |
| `body/gaze_command` | unchanged: the aim keeps flowing from `pai-attention`. Only the start of a turn to someone goes through `act/request`, at rank 2 (Peter-actor, 09:41) | H |
| `gate/hold` | gains `stop` (0.57): `pai-gate` says it on a fresh `call/verdict` from `pai-call` alone with `kind: "stop"`, so a stop reaches the motors without waiting on `pai-act`. `pai-body` cuts the gesture under way and every `body/move` claim, and the head eases where it is. Breathing and the gaze go on (Builder 4, 09:46) | G |

**The rank** (Peter-actor, 09:41): 1 stop and safety (`safety`), 2 turning to you (`attention`, `conversation`), 3 speaking (`talk`, `conversation`), 4 the brain's moves (`thought`, `skill`), 5 breathing (`expression`, `idle`). A person's own asks stay outside it and above it. **Open, the PM:** that last point.

## Topics and programs that go

| Name | Why | Piece |
|---|---|---|
| `pai-choice`, and `policy/decisions` | `pai-act` gives the turns and decides nothing | A, M |
| `pai-mood`, `mood/impulses` and `mood/state` | `pai-thought` says the state and the feeling | C, M |
| `skills/impulses` | its one reader was `pai-choice`. **Open, Quiet 2 and Builder 3:** gone, or read by `pai-act` | A, I |
| `pai-learn`, and `learn/notes` | the stream writes its own lessons into memory with its note action (PM 08:46). The crate is still on the branch. **Open, the PM:** who takes it out, with M or on its own | M |

## New programs

| Program | Unit and user | Piece |
|---|---|---|
| `pai-act` | **open, the PM, by 10:15:** its own unit (`pai-act.service`, the PM's 09:39 and 09:49), or a part of `pai-thought` (Quiet 2's 09:45 `Carrier` in `thought/src/acts/`). Every caller list waits on it | A, M |
| `pai-stop` | **open, Hear** | E, M |

## Callers named before 09:39

These PRs admit `pai-thought` as a caller, under the 09:16 shape. Under 09:39 the caller is `pai-act`:
- **#12543** (Hearing): `mind/moment` takes `pai-thought.service`.
- **#12545** (Brain Loop): `tasks/*` take `pai-thought.service`.

Each wants `pai-act`'s unit once Quiet 2 names it.
