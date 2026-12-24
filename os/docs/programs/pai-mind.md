# `pai-mind`: words, and acts on purpose

## What it owns

The lamp's words, what it does because a person asked, and what it thinks by itself. Two halves run side by side in it, so neither waits for the other, and beside them the judge of each line.

**The talking half**

- **Every line the lamp says in its own words:** the answer to a person (`mind/hear`, `mind/words`), and a talk the stream asks for (`mind/moment`). It speaks as the same character as the stream: both read one file, `character.md`.
- **Which act a person's line asks for.** The model may call a short list of functions: a move, a skill, the volume, the light, a timer, a task, a search, remember, forget. The code decides what is on that list.
- **The moves and lights inside its words.** The model marks them; `pai-mind` takes the marks out and sends them on `act/request`.
- **An answer that was cut:** its words are kept after a "wait", so the next line can go on with them. A yes to a task counts only on a later line.
- **What it decided for each line,** on `mind/decision`: codes and times, never words.

**The thinking half, the stream:** one conversation with a model that goes on all day. As soon as one step ends the next begins. Its journal lines begin `pai-thought:`, the name it had as a program of its own.

- **What each step is told:** what happened since the last one, the world as it is now, the camera's newest pictures, and what was said. It also keeps the conversation short enough, by summing up its older part.
- **What the step decided,** read from the model's answer: what it sees, feels and thinks, and up to 8 actions. All of it goes on `thought/step`; the actions go on `act/request`.
- **Whether a line it heard was meant for the lamp,** as the model reads it, on `thought/listening`.
- **The feeling held, and awake or asleep,** on `mood/state`. Sleep is parked in the code today: the lamp is always awake, though [brain-v3.md](../brain-v3.md) still describes the sleep rule.
- **Its own notes of what it saw today,** in words, kept for one day.

**The judge.** One question for each line heard: was it for the lamp? The answer is `call/verdict`, and no other program judges it. Its journal lines begin `pai-call:`, the name it had as a program of its own, and it needs no model.

- **Called or not, and why:** the name, a touch, the talk still open after the lamp spoke, or the stream saying the line was for it.
- **What kind of line it is:** a stop, a pause, or something to answer. A stop heard in the sound comes first; the words come after. When the sound can't tell "stop" from "wait", it says `unsure` until the words do.
- **Early, then settled.** A call or a stop is said at once, so others can act on it. Then each line gets one `settled` verdict after its words are read. The voice answers by that one.
- **The time the talk stays open** after a call and after the lamp's own words.

## What it never does

- It does not hear or speak. That is `pai-voice`.
- It does not hear the name or a stop itself: `pai-name` and `pai-stop` hear them in the sound. It does not stop anything either: `pai-gate` turns a stop into `gate/stop`, and `pai-voice` cuts the speech.
- It does not decide whose turn it is. That is `pai-act`.
- The stream does not write the lamp's words. It says "greet him"; the talking half writes the line.
- It does not work out who is there or hold the camera. That is `pai-world` and `pai-eyes`. What the lamp remembers past today is `pai-memory`'s.
- It does not do the acts. It asks `pai-body`, `pai-skills`, `pai-actions`, `pai-tasks` and `pai-memory`, and tells the model how each went.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `apps/called` | – | `pai-control` |
| `apps/tools` | – | `pai-control` |
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `call/verdict` | kept | – |
| `camera/decoded` (the design's; not seen in the code) | kept | by the design, not seen in the code: `pai-eyes` |
| `controls/touch` | – | `pai-controls` |
| `gate/stop` | kept | `pai-gate` |
| `hearing/line` | event | `pai-voice` |
| `hearing/turn` | kept | `pai-voice` |
| `learn/notes` | event | `pai-learn` |
| `memory/ahead` | kept | `pai-memory` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `memory/pages` | kept | `pai-memory` |
| `mind/moment` | – | by the design, not seen in the code: `pai-skills` |
| `name/heard` | – | `pai-name`, `pai-voice`; by the design, not seen in the code: `pai-controls` |
| `name/near` | – | `pai-name` |
| `robot/online` | – | – |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `schedule/due` | – | `pai-schedule` |
| `skills/changed` | kept | `pai-skills` |
| `skills/events` | – | `pai-skills` |
| `skills/impulses` | kept | `pai-skills` |
| `stop/heard` | event | `pai-stop` |
| `thought/listening` | – | – |
| `thought/step` | event | – |
| `voice/camera_permit` | – | `pai-voice` |
| `voice/line` | – | `pai-voice` |
| `voice/say` | – | by the design, not seen in the code: `pai-gate` |
| `voice/state` | – | `pai-voice` |
| `voice/turn` | – | `pai-voice` |
| `world/doing` | kept | `pai-world` |
| `world/events` | event | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act` |
| `apps/call` | – | `pai-control` |
| `call/verdict` | kept | `pai-act`, `pai-attention`, `pai-gate`, `pai-learn`, `pai-tasks`, `pai-voice` |
| `mind/decision` | event | `pai-act`, `pai-skills`, `pai-world`; not yet: `pai-learn` |
| `mind/thread` (not yet) | kept | not yet: `pai-learn`, `pai-memory` |
| `mood/state` | kept | `pai-body`, `pai-control`, `pai-expression`, `pai-gate`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `thought/attends` | kept | `pai-attention` |
| `thought/listening` | – | no program |
| `thought/now` | – | `pai-act` |
| `thought/step` | event | no program |

## Asks

| It answers | Asked by |
|---|---|
| `mind/hear` | `pai-voice` |
| `mind/moment` | `pai-act` |
| `mind/words` | `pai-voice` |

| It asks | Answered by |
|---|---|
| `actions/call` | `pai-actions` |
| `body/move` | `pai-body` |
| `camera/glimpse` | `pai-eyes` |
| `camera/ring` (the design's; not seen in the code) | by the design, not seen in the code: `pai-eyes` |
| `eyes/who` (not yet) | `pai-eyes` |
| `memory/forget` | `pai-memory` |
| `memory/page` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `memory/remember` | `pai-memory` |
| `search/ask` | `pai-search` |
| `skills/brief` | `pai-skills` |
| `skills/run` | `pai-skills` |
| `tasks/prepare` | `pai-tasks` |
| `tasks/run` | `pai-tasks` |
| `tasks/status` | `pai-tasks` |
| `voice/say` | `pai-voice` |

## Its code and tests

- **Code:** `os/crates/mind`
- **On a lamp:** `os/deploy/product/pai-mind.service`
- **Tests:** beside the code and in `os/crates/mind/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-mind`
- **Scenes that check a topic it writes:** `act-rank`, `act-turns`, `company-answered`, `company-unanswered`, `first-faced`, `first-hold-silent`, `first-joke`, `first-pause`, `first-stop`, `first-stop-word`, `first-two-talking`, `first-unnamed`, `seam-answer-waits`, `seam-asks-end`, `seam-looks-line`, `seam-offer-yes`, `seam-one-judge`, `seam-record`, `seam-same-ask`, `split-room`, `task`, `thought-finds-thing`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-mood`, `thought-reply`, `thought-welcome`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 145 fixed rules here (it calls the program `pai-talk`) and marked 53 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| Its own remark starts within 3 s (`SAY_START_WITHIN_US`), an answer within 8 s (`ANSWER_START_WITHIN_US`), the rest of a remark within 8 s (`REST_START_WITHIN_US`), or it is never said | Speaking is one of `pai-act`'s turns. The stream, told what still waits and how old it is, keeps it or drops it |
| Every remark is asked for as "one or two short sentences" (`ASK`, `TALK_ASK`) | Length belongs to the character |
| Counts in the prompt: "ask one thing at most", "one or two" moves, one "about every second sentence" (`MOMENTS`, `note`) | The stream decides: how often it asks and how much it moves is the character's |
| Fixed example answers in the code (`PERSONA`, `MOMENTS`) | They belong in the character file that both minds share |
| Thoughts and stage directions are cut out of the words (`THINK`, `SPAN_MOST`) | The model's own mode or fault is fixed. The `[name]` marks for moves stay: they are the designed way |

In the thinking half, the same audit read 76 and marked 36 to go:

| Rule | What replaces it |
|---|---|
| The prompt says "most often it is a look", and names some moves "for big moments only" | The question stays. The examples show it, and the stream is told what its body did lately |
| A feeling is locked for 5 s (`FELT_STAYS_US`), outlasts "calm" for 20 s (`CALM_WAITS_US`) and ends after 90 s (`FELT_HOLD_US`) | The stream is told its own feeling and since when. An end by time stays only for when steps stop coming |
| With nobody speaking for 10 s, it is told so; below that, nothing (`QUIET_TOLD_AFTER`) | It is always told how long since anyone spoke |
| A routine is "due now" from 5 min before to 5 min after (`DUE_WITHIN_MINUTES`) | Each routine comes with its time to go, always |
| A line is for the lamp if the answer's prose begins with "for me:" (`FOR_ME`) | A field of its own in the step's record |
| A talk that names no line is tied to the newest one (`answered`) | The model names the line it answers, or none |
| At most 3 moves go inside a talk (`MOVES_MOST`), and "glance" goes left and right in turn | `pai-act` gives the body's turn, and the model names the side |

The judge's, marked by its builder on #12831, 24 Dec:

| Rule | What replaces it |
|---|---|
| The stop and pause words: `STOPS`, `PAUSES`, `PAUSE_PAIRS`, `WITH_IT`, `ASKS`, `SHORT` (4 words), `NOT` | One action, `stop`, for `pai-mind`'s model, sent through `pai-gate`. With the line it is told two facts: what the lamp was saying or doing as the line began, and that `pai-stop` may have heard a stop. The lists go only once a lamp shows that the model does better |
| `WINDOW_US` (20 s after the lamp's words) and `CALL_CARRIES_US` (15 s after a call): any line in that time is for the lamp | The model's judgment. It is the product owner's own rule, so it is theirs to change |
| "Hey Lamp" found in the words (`GREETINGS`, `NAMES`), and a near hearing of it (`NEAR_SCORE`, 0.8) | Nothing: it goes when `pai-name` alone is good enough |
| `STREAM_WITHIN_US` (14 s): how long a line waits when the stream gives no answer | Mostly gone since group 20: the stream answers for each line once, so its no ends the wait. What is left is for a stream that is down |

By the same marks, the stop heard in the sound stays a reflex, and matching a name, a touch or a stop to its line by time is plumbing and stays.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-mind
```

It builds the program and runs it beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap mind/decision      # leave this running
pai-bus --root BUS tap voice/line         # in a third terminal: what the lamp said
pai-sim hear "Hey Lamp, hello" LAMP       # one decision, and one line said
```

To watch it judge, with nothing said for 30 s before the second line, so the talk is no longer open:

```sh
pai-bus --root BUS tap call/verdict                       # leave this running
pai-sim hear "Hey Lamp, what time is it?" LAMP            # called, why `name`; then the same line `settled`
pai-sim hear "The kettle is on" LAMP                      # not called, once the thinking half says so
```

The scene for it is `seam-one-judge`: "stop the timer" is a request, "stop" is a stop, and "the bus stop is far" is neither.

The model here is scripted: a line with "timer" in it gets a timer, any other gets "Sorry, could you say that again?". Your own script goes after `--`, as `--mind-script FILE`.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py first-joke`: someone tells a joke, and the answer has a laugh and a nod marked in its words. It needs no key.

To watch it think, start it beside the world, since the stream takes no step without one:

```sh
os/tools/program-pages/alone.sh pai-mind pai-world
```

```sh
pai-bus --root BUS tap thought/step     # each step's record
pai-bus --root BUS tap mood/state       # the feeling, and awake: every second
```

The model here is scripted, and by default it answers that nothing happens. To see actions, start with a script, then make someone leave and come back:

```sh
os/tools/program-pages/alone.sh pai-mind pai-world -- --thought-script "$PWD/os/crates/sim/scenes/thought-step.thought.json"
pai-sim people 0 LAMP     # wait 90 s: pai-world must say "left" first
pai-sim people 1 LAMP     # the arrival begins a step, with actions
```

Steps come a few a second and most have no action. To see only the others, add `| grep -v '"actions":\[\]'` to the tap.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py thought-step`: a person arrives, and the step's actions reach the head, the light and the voice. It needs no key.

## Start reading here

- `os/crates/mind/src/lib.rs`: start at the notes at the top and `PERSONA`, then `Mind::hear`: one line, from the reads to the answer and its acts. It is long.
- `os/crates/mind/src/acts.rs`: the functions the model may call, and who each one asks. `os/crates/mind/src/rules.rs` says what code checks whatever the model writes.
- `os/crates/mind/src/moment.rs`: a talk the stream asked for.
- `os/crates/mind/src/marks.rs`: the moves and lights inside the words.
- The long page is [mind.md](../mind.md); [the crate's README](../../crates/mind/README.md) has more detail.

The thinking half:

- `os/deploy/robots/lamp/thought/`: what the model is told at the start of the day. `character.md` is who the lamp is, `record.md` the form of its answer.
- `os/crates/mind/src/think/stream.rs`: when a step begins, what each one is told, and how the conversation is kept short.
- `os/crates/mind/src/think/record.rs`: the model's answer, read into answers and actions.
- `os/crates/mind/src/think/rest.rs`: the feeling held, and the parked sleep rule. `os/crates/mind/src/think/run.rs` is the loop around it all.
- The long page is [thought.md](../thought.md).

The judge:

- `os/crates/mind/src/call.rs`: all of the judging, with no bus. Read the notes at the top, then the `Call` type: one method for each thing it hears.
- `os/crates/mind/src/call/asked.rs`: the word lists: what a line's words ask for.
- `os/crates/mind/src/call/run.rs`: the topics in and out, and the loop.
- The long page is [call.md](../call.md).
