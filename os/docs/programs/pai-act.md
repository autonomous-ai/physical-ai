# `pai-act`: gives each device a turn and reports how each request ended

## What it owns

Turns. The lamp's own minds say what they want done; `pai-act` gives each device (head, voice, skills) to one of them at a time, and asks the part.

- **Who goes first,** by one fixed rank (`pai_msgs::rank`): attention, then a talk, then the stream's thought, then expression. A person's stop is above them all and ends every turn.
- **What waits.** A step's second move waits for its first. A move or light marked in the lamp's words waits for its phrase. A talk that answers a line waits for `pai-mind`'s verdict on that line.
- **The asks themselves.** Only `pai-act` asks the parts for what the stream, attention and the marks in the lamp's words want. It turns the stream's words for moves and lights into the names the parts know.
- **What became of each request,** on `act/turns`: given, passed over or ended, and why. Codes only, never words.

## What it never does

- It does not decide to move or speak, or what it means. That is `pai-thought`, and `pai-mind` for what a person asked.
- It does not write or say the words. `pai-mind` writes them, `pai-voice` says them. Only while no mind is there it has one of the lamp's fixed lines said to who called, and a due timer or reminder in plain words.
- It does not judge whether a line was for the lamp, or was a stop. That is `pai-mind`. The holds and the stop itself come from `pai-gate`; `pai-act` obeys them.
- It does not drive a motor or draw a light. That is `pai-body` and `pai-light`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/holds/act` | – | `pai-act` |
| `act/holds/body` | – | `pai-body` |
| `act/holds/light` | – | `pai-light` |
| `act/holds/mind` | – | `pai-mind` |
| `act/holds/schedule` | – | `pai-schedule` |
| `act/holds/skills` | – | `pai-skills` |
| `act/holds/sound` | – | `pai-sound` |
| `act/holds/speak` | – | `pai-speak` |
| `act/holds/tasks` | – | `pai-tasks` |
| `act/now` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-sound`, `pai-speak`, `pai-tasks` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `body/stand_asked` | – | `pai-act` |
| `call/verdict` | kept | `pai-mind` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `hearing/line` | event | `pai-hear`, `pai-mind` |
| `light/show` | kept | `pai-light` |
| `light/state` | – | `pai-light` |
| `mind/decision` | event | `pai-mind` |
| `name/heard` | – | `pai-name` |
| `reports/state` | – | `pai-cloud` |
| `robot/online` | – | `pai-health` |
| `schedule/due` | – | `pai-schedule` |
| `setup/language` | – | `pai-setup` |
| `setup/voice` | – | `pai-setup` |
| `tasks/progress` | kept | `pai-tasks` |
| `voice/line` | – | `pai-speak` |
| `voice/now` | – | `pai-speak` |
| `voice/phrase` | event | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/act` | – | `pai-act`, `pai-world` |
| `act/library` | – | `pai-control`, `pai-expression`, `pai-mind`, `pai-world` |
| `act/now` | – | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-skills`, `pai-stop`, `pai-thought`, `pai-world` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `act/turns` | event | `pai-world` |
| `body/request` | – | `pai-body`, `pai-world` |
| `body/stand_asked` | – | `pai-act`, `pai-body`, `pai-posture`, `pai-world` |
| `light/request` | event | `pai-light`, `pai-world` |
| `policy/decisions` | event | `pai-world` |
| `reports/request` | – | `pai-cloud`, `pai-world` |
| `world/missed` | event | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `act/ask` | `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-schedule`, `pai-skills`, `pai-tasks` |

| It asks | Answered by |
|---|---|
| `body/move` | `pai-body` |
| `expression/feel` | `pai-expression` |
| `eyes/who` | `pai-eyes` |
| `light/call` | `pai-light` |
| `memory/note` | `pai-memory` |
| `memory/record` | `pai-memory` |
| `mind/moment` | `pai-mind` |
| `schedule/call` | `pai-schedule` |
| `skills/run` | `pai-skills` |
| `skills/turn` | `pai-skills` |
| `speak/say` | `pai-speak` |
| `tasks/answer_ask` | `pai-tasks` |
| `tasks/get_task` | `pai-tasks` |
| `tasks/remote_default` | `pai-tasks` |
| `tasks/remote_default_clear` | `pai-tasks` |
| `tasks/sign_in_confirm` | `pai-tasks` |
| `tasks/sign_in_start` | `pai-tasks` |
| `tasks/sign_in_state` | `pai-tasks` |
| `tasks/status` | `pai-tasks` |
| `tasks/stop` | `pai-tasks` |
| `tasks/targets` | `pai-tasks` |
| `tasks/tasks_now` | `pai-tasks` |
| `voice/set` | `pai-setup` |
| `volume/call` | `pai-sound` |

## Its code and tests

- Start in [`os/crates/act/src/main.rs`](../../../os/crates/act/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-act.service`
- **Tests:** beside the code and in `os/crates/act/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-act --lib`.
- **Scenes that check a topic it writes:** `act-added`, `act-dance-called`, `act-nod-called`, `act-turns`, `act-two-marks`, `door-phone`, `door-said`, `first-joke`, `light-at-its-lowest`, `seam-asks-end`, `seam-one-giver`, `seam-stand-fold`, `skill-light-out`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-feeling-acts`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `thought-waited`, `thought-welcome`, `warning-talked-into`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 35 fixed rules here and marked 12 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| A talk is begun within 3 s or dropped (`TALK_WITHIN_MS`) | The talker is told how old the thought is, and decides whether it is still worth saying. Only a long limit stays, as plumbing |
| A light asked for holds 10 s at most (`HOLDS_US`), and 25 s when marked in the words (`SAID_LIGHT_US`) | The stream decides how long, and renews it. A light marked in the words holds until that speech ends |
| Attention may turn the head for three reasons only (`ATTENTION_TURNS`) | `pai-attention` asks only for a real turn, and this program keeps no list of reasons |
| Free text is matched to a move by its first word (`BODY_WORDS`): "look at the door" turns to the face, "look away" is dropped | The stream picks from the contract's closed list, and names a side or a target. `pai-body` aims |
| "Dim" is 2 of 5 levels down, "lift" 1 up (`DIM_BY`) | The stream decides: it asks for a level, knowing the light's level now |
| A move timed to a phrase is asked 200 ms before it (`MOVE_LEAD_US`) | The phrase's time goes with the move, and `pai-body`, which knows its motors, leads |
| When a talk is passed over, its moves and light are still asked for, one by one (`left_of`) | The stream asks for them as acts of their own, beside the talk |

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-act
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap act/turns     # leave this running
pai-bus --root BUS pub act/request event '{"id":"try-1","at_us":1,"cause":null,"from":"app","action":{"kind":"body","what":"nod"}}' --type pai_msgs/ActRequest
```

On a Mac the request should show as `given`, and the virtual lamp nods. A folded lamp stands up first, so the first nod comes several seconds later. Use a new `id` each time. With `"from":"thought"` it should show as passed over, `held`: `pai-gate` isn't running, and without it the lamp's own acts are held. On Linux `pai-act` takes requests only from the units that may send them, so use the scene there.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py act-turns`. Moves of the stream meet a turn to a caller, then a stop. It needs no key: the models are scripted.

## Start reading here

- `os/crates/act/src/turns.rs`: the rules, with no bus: who has the turn, what follows, what is passed over and why.
- `os/crates/act/src/lib.rs`: the bus side: what it reads, how each kind of act is asked, and the stop. (Its first lines say a timer is not carried yet; the code below them carries it.)
- `os/crates/act/src/phrases.rs`: moves and lights that wait for a phrase of the voice.
- `os/crates/msgs/src/brain_act.rs`: the rank, and the codes on `act/turns`.
- The long page is [act.md](../act.md).
