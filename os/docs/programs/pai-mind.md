# `pai-mind`: decides when to answer and what to say or do

## What it owns

The lamp's words, what it does because a person asked, and whether each line was for the lamp at all.

- **Every line the lamp says in its own words:** the answer to a person, as a talk in pieces on `speak/say`, begun as `call/verdict` settles the line, and a talk the stream asks for (`mind/moment`). It speaks as the same character as the stream: both read one file, `character.md`.
- **Which act a person's line asks for.** The model may call a short list of functions: a move, a skill, the volume, the light, a timer, a task, a search, think back, remember, correct, forget. The code decides what is on that list.
- **The moves and lights inside its words.** The model marks them; `pai-mind` takes the marks out and sends them on `act/request`.
- **An answer that was cut:** its words are kept after a "wait", so the next line can go on with them. A yes to a task counts only on a later line.
- **What it decided for each line,** on `mind/decision`: codes and times, never words.

**The judge.** One question for each line heard: was it for the lamp? The answer is `call/verdict`, and no other program judges it. Its journal lines begin `pai-call:`, the name it had as a program of its own, and it needs no model.

- **Called or not, and why:** the name, a touch, the talk still open after the lamp spoke, or the stream saying the line was for it.
- **What kind of line it is:** a stop, a pause, or something to answer. The sound can't tell "stop" from "wait", so it says which by the words. Until then `pai-gate` holds the motors and the voice is quiet, by `pai-stop`'s own word.
- **Early, then settled.** A call is said at once, so others can act on it. Then each line gets one `settled` verdict after its words are read. The voice answers by that one.
- **The time the talk stays open** after a call and after the lamp's own words.

## What it never does

- `pai-hear` supplies words and `pai-speak` speaks the answer.
- It does not hear the name or a stop itself: `pai-name` and `pai-stop` hear them in the sound. It does not stop anything either: `pai-gate` asks a stop on `act/request`, and `pai-speak` cuts the speech.
- It does not think about a line with no name in it. That is `pai-thought`; the judge only takes its yes.
- It does not decide when the lamp speaks up by itself. That is `pai-thought`, and `pai-act` gives the turn.
- It does not do the acts. It asks `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-tasks` and `pai-memory`, and tells the model how each went.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/holds/tasks` | – | `pai-tasks` |
| `act/library` | – | `pai-act` |
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `apps/called` | – | `pai-control` |
| `apps/help` | – | `pai-control` |
| `apps/took` | – | `pai-control` |
| `apps/tools` | – | `pai-control` |
| `apps/triggers` | – | `pai-control` |
| `body/lease` | kept | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `call/verdict` | kept | `pai-mind` |
| `consent/state` | – | `pai-setup` |
| `control/skills_waiting` | kept | `pai-control` |
| `controls/touch` | – | `pai-controls` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/heard` | kept | `pai-hear` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `hearing/turn` | kept | `pai-hear` |
| `hearing/word` | event | `pai-hear` |
| `memory/ahead` | kept | `pai-memory` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `memory/pages` | kept | `pai-memory` |
| `memory/people/<person>` | – | `pai-memory` |
| `memory/today` | kept | `pai-memory` |
| `memory/week` | kept | `pai-memory` |
| `name/heard` | – | `pai-name` |
| `relay/near` | kept | `pai-cloud` |
| `robot/online` | – | `pai-health` |
| `robot/pause` | – | `pai-keeper` |
| `schedule/due` | – | `pai-schedule` |
| `skills/changed` | kept | `pai-skills` |
| `skills/events` | – | `pai-skills` |
| `speaker/played` | – | `pai-sound` |
| `stop/heard` | event | `pai-stop` |
| `talk/state` | kept | `pai-mind` |
| `tasks/progress` | kept | `pai-tasks` |
| `voice/care` | – | – |
| `voice/line` | – | `pai-speak` |
| `voice/now` | – | `pai-speak` |
| `voice/saying` | event | `pai-speak` |
| `voice/state` | – | `pai-speak` |
| `world/doing` | kept | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/mind` | – | `pai-act` |
| `act/request` | event | `pai-act`, `pai-body`, `pai-controls`, `pai-light`, `pai-mind`, `pai-skills`, `pai-speak`, `pai-thought`, `pai-world` |
| `apps/call` | – | `pai-control` |
| `apps/trigger` | – | `pai-control` |
| `call/open` | kept | `pai-gate`, `pai-world` |
| `call/pause` | event | `pai-hear`, `pai-speak` |
| `call/verdict` | kept | `pai-act`, `pai-body`, `pai-cloud`, `pai-gate`, `pai-hear`, `pai-mind`, `pai-speak`, `pai-tasks`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `hearing/line` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-memory`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `mind/decision` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-speak`, `pai-thought`, `pai-world` |
| `stop/settled` | kept | `pai-gate` |
| `talk/state` | kept | `pai-mind`, `pai-world` |
| `tasks/request` | event | `pai-tasks` |

## Services and actions

| It answers | Asked by |
|---|---|
| `mind/hear` | `pai-cloud` |
| `mind/moment` | `pai-act` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `camera/glimpse` | `pai-eyes` |
| `control/skill_yes` | `pai-control` |
| `eyes/who` | `pai-eyes` |
| `gate/ask_stop` | `pai-gate` |
| `gate/mute` | `pai-gate` |
| `memory/forget` | `pai-memory` |
| `memory/page` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `memory/record` | `pai-memory` |
| `memory/remember` | `pai-memory` |
| `schedule/call` | `pai-schedule` |
| `search/ask` | `pai-search` |
| `services/linked` | `pai-services` |
| `skills/brief` | `pai-skills` |
| `speak/say` | `pai-speak` |
| `tasks/forget_sessions` | `pai-tasks` |
| `tasks/get_observation` | `pai-tasks` |
| `tasks/read` | `pai-tasks` |
| `tasks/targets` | `pai-tasks` |
| `tasks/work_told` | `pai-tasks` |
| `thought/found` | `pai-thought` |

## Its code and tests

- Start in [`os/crates/mind/src/main.rs`](../../../os/crates/mind/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-mind.service`
- **Tests:** beside the code and in `os/crates/mind/tests`
- From `os/` run `cargo test --locked -p pai-mind --test call`.
<<<<<<< 026086191264640b1637fcd89d5a27cf31ce0e60
- **Scenes that check a topic it writes:** `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `door-phone`, `door-said`, `first-faced`, `first-hold-silent`, `first-joke`, `first-pause`, `first-stop`, `first-stop-word`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `idle-shift`, `known-next-morning`, `light-at-its-lowest`, `living-heard`, `news-on-the-phone`, `reminder-asked`, `seam-answer-waits`, `seam-asked-stop`, `seam-asks-end`, `seam-looks-line`, `seam-offer-yes`, `seam-one-judge`, `seam-record`, `seam-same-ask`, `seam-tap-stop`, `seam-wish-left`, `skill-dance-mind-gone`, `split-room`, `task`, `task-fails`, `task-long-talk`, `task-stop`, `task-two`, `thought-acts-first`, `thought-busy`, `thought-feeling-acts`, `thought-hello-waits`, `thought-hey`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-no-room`, `thought-reply`, `thought-skill-twice`, `thought-theirs-first`, `thought-tools`, `thought-waited`, `thought-welcome`, `words-of-harm`
=======
- **Scenes that check a topic it writes:** `act-nod-called`, `act-rank`, `act-turns`, `act-two-marks`, `answer-noise`, `asked-at-a-pause`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `first-faced`, `first-hold-silent`, `first-joke`, `first-pause`, `first-stop`, `first-stop-word`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `idle-shift`, `known-next-morning`, `light-at-its-lowest`, `living-heard`, `need-and-a-call`, `need-as-it-rings`, `news-on-the-phone`, `reminder-asked`, `seam-answer-waits`, `seam-asked-stop`, `seam-asks-end`, `seam-looks-line`, `seam-offer-yes`, `seam-one-judge`, `seam-record`, `seam-same-ask`, `seam-tap-stop`, `seam-wish-left`, `skill-dance-mind-gone`, `split-room`, `task`, `task-fails`, `task-long-talk`, `task-stop`, `task-two`, `thought-acts-first`, `thought-busy`, `thought-feeling-acts`, `thought-hello-waits`, `thought-hey`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-no-room`, `thought-reply`, `thought-skill-twice`, `thought-theirs-first`, `thought-tools`, `thought-waited`, `thought-welcome`, `words-of-harm`
>>>>>>> 9ef9003c08738f5086754c81b8923a2b701be7bd

## Judgments in the register

| Rule | Why it is one |
|---|---|
| `mind/lately.rs this time you don't keep the talk going by asking.` | ruled c8097982828: the rule that stands in marks.rs MOMENTS (after a question of its own the next thing asks nothing), told where it matters; it is about small talk alone |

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

The judge's, marked by its builder on #12831, 24 Dec:

| Rule | What replaces it |
|---|---|
| The stop and pause words: `STOPS`, `PAUSES`, `PAUSE_PAIRS`, `WITH_IT`, `ASKS`, `SHORT` (4 words), `NOT` | One action, `stop`, for `pai-mind`'s model, sent through `pai-gate`. With the line it is told two facts: what the lamp was saying or doing as the line began, and that `pai-stop` may have heard a stop. The lists go only once a lamp shows that the model does better |
| `WINDOW_US` (20 s after the lamp's words): a bare "stop" in that time is still for them, and is not answered. It calls no line any more | The model's judgment, with the stop words above |
| "Hey Lamp" found in the words (`GREETINGS`, `NAMES`), and a near hearing of it (`NEAR_SCORE`, 0.8) | Nothing: it goes when `pai-name` alone is good enough |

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

The model here is scripted: a line with "timer" in it gets a timer, any other gets "Sorry, could you say that again?". Your own script goes after `--`, as `--mind-script FILE`.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py first-joke`: someone tells a joke, and the answer has a laugh and a nod marked in its words. It needs no key.

To watch it judge, with nothing said for 30 s before the second line, so the talk is no longer open:

```sh
pai-bus --root BUS tap call/verdict                       # leave this running
pai-sim hear "Hey Lamp, what time is it?" LAMP            # called, why `name`; then the same line `settled`
pai-sim hear "The kettle is on" LAMP                      # not called, after 14 s: it waits for `pai-thought`, which isn't running here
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
pai-bus --root BUS tap expression/state # `mood`: what it feels, as it is shown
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

The judge:

- `os/crates/mind/src/call.rs`: all of the judging, with no bus. Read the notes at the top, then the `Call` type: one method for each thing it hears.
- `os/crates/mind/src/call/asked.rs`: the word lists: what a line's words ask for.
- `os/crates/mind/src/call/run.rs`: the topics in and out, and the loop.
- The long page is [call.md](../call.md).
