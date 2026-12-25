# `pai-mind`: words, and acts on purpose

## What it owns

The lamp's words, and what it does because a person asked.

- **Every line the lamp says in its own words:** the answer to a person (`mind/hear`, `mind/words`), and a talk the stream asks for (`mind/moment`). It speaks as the same character as the stream: both read one file, `character.md`.
- **Which act a person's line asks for.** The model may call a short list of functions: a move, a skill, the volume, the light, a timer, a task, a search, remember, forget. The code decides what is on that list.
- **The moves and lights inside its words.** The model marks them; `pai-mind` takes the marks out and sends them on `act/request`.
- **An answer that was cut:** its words are kept after a "wait", so the next line can go on with them. A yes to a task counts only on a later line.
- **What it decided for each line,** on `mind/decision`: codes and times, never words.

## What it never does

- It does not hear or speak. That is `pai-voice`.
- It does not judge whether a line was for the lamp, or was a stop. That is `pai-call`; only a called line is handed over.
- It does not decide when the lamp speaks up by itself. That is `pai-thought`, and `pai-act` gives the turn.
- It does not do the acts. It asks `pai-body`, `pai-skills`, `pai-actions`, `pai-tasks` and `pai-memory`, and tells the model how each went.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-thought` |
| `apps/called` | – | `pai-control` |
| `apps/tools` | – | `pai-control` |
| `call/verdict` | kept | `pai-call` |
| `hearing/line` | event | `pai-voice` |
| `hearing/turn` | kept | `pai-voice` |
| `memory/ahead` | kept | `pai-memory` |
| `memory/forgot` | – | `pai-memory` |
| `memory/forgot_one` | – | `pai-memory` |
| `mind/moment` | – | by the design, not seen in the code: `pai-skills` |
| `reports/state` | – | `pai-cloud` |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `skills/changed` | kept | `pai-skills` |
| `skills/impulses` | kept | `pai-skills` |
| `thought/step` | event | `pai-thought` |
| `voice/care` | – | `pai-voice` |
| `voice/line` | – | `pai-voice` |
| `voice/say` | – | by the design, not seen in the code: `pai-gate` |
| `voice/turn` | – | `pai-voice` |
| `world/doing` | kept | `pai-world` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/request` | event | `pai-act`, `pai-body`, `pai-skills`, `pai-voice` |
| `apps/call` | – | `pai-control` |
| `mind/decision` | event | `pai-act`, `pai-skills`, `pai-world`; not yet: `pai-learn` |
| `mind/thread` (not yet) | kept | not yet: `pai-learn`, `pai-memory` |
| `mind/turn` (the design's; not seen in the code) | event | by the design, not seen in the code: `pai-learn`, `pai-world` |
| `reports/request` | – | `pai-cloud` |

## Asks

| It answers | Asked by |
|---|---|
| `mind/hear` | `pai-voice` |
| `mind/moment` | `pai-act` |
| `mind/words` | `pai-voice` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `actions/call` | `pai-actions` |
| `consent/ask` | `pai-voice` |
| `eyes/who` (not yet) | `pai-eyes` |
| `gate/ask_stop` | `pai-gate` |
| `memory/forget` | `pai-memory` |
| `memory/recall` | `pai-memory` |
| `memory/remember` | `pai-memory` |
| `search/ask` | `pai-search` |
| `skills/brief` | `pai-skills` |
| `tasks/prepare` (not yet) | `pai-tasks` |
| `tasks/run` (not yet) | `pai-tasks` |
| `tasks/status` (not yet) | `pai-tasks` |
| `voice/say` | `pai-voice` |

## Its code and tests

- **Code:** `os/crates/mind`
- **On a lamp:** `os/deploy/product/pai-mind.service`
- **Tests:** beside the code and in `os/crates/mind/tests/own_model_health.rs`, `os/crates/mind/tests/program.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-mind`
- **Scenes that check a topic it writes:** `act-rank`, `act-turns`, `company-answered`, `company-unanswered`, `first-faced`, `first-joke`, `first-stop-word`, `first-two-talking`, `first-unnamed`, `idle-shift`, `living-heard`, `seam-answer-waits`, `seam-asked-stop`, `seam-asks-end`, `seam-looks-line`, `seam-offer-yes`, `seam-one-judge`, `seam-record`, `seam-same-ask`, `split-room`, `task`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-reply`, `thought-welcome`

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

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-mind pai-call
```

It builds both programs and runs them beside `pai-sim`, the virtual lamp, until Ctrl-C. `pai-call` is there because the virtual lamp's voice hands a line over only once `pai-call` says it was for the lamp. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap mind/decision      # leave this running
pai-bus --root BUS tap voice/line         # in a third terminal: what the lamp said
pai-sim hear "Hey Lamp, hello" LAMP       # one decision, and one line said
```

The model here is scripted: a line with "timer" in it gets a timer, any other gets "Sorry, could you say that again?". Your own script goes after `--`, as `--mind-script FILE`.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py first-joke`: someone tells a joke, and the answer has a laugh and a nod marked in its words. It needs no key.

## Start reading here

- `os/crates/mind/src/lib.rs`: start at the notes at the top and `PERSONA`, then `Mind::hear`: one line, from the reads to the answer and its acts. It is long.
- `os/crates/mind/src/acts.rs`: the functions the model may call, and who each one asks. `os/crates/mind/src/rules.rs` says what code checks whatever the model writes.
- `os/crates/mind/src/moment.rs`: a talk the stream asked for.
- `os/crates/mind/src/marks.rs`: the moves and lights inside the words.
- The long page is [mind.md](../mind.md); [the crate's README](../../crates/mind/README.md) has more detail.
