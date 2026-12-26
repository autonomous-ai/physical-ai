# `pai-act`: the shared action layer: one turn per device by rank

## What it owns

Turns. The lamp's own minds say what they want done; `pai-act` gives each device (head, voice, skills) to one of them at a time, and asks the part.

- **Who goes first,** by one fixed rank (`pai_msgs::rank`): attention, then a talk, then the stream's thought, then expression. A person's stop is above them all and ends every turn.
- **What waits.** A step's second move waits for its first. A move or light marked in the lamp's words waits for its phrase. A talk that answers a line waits for `pai-mind`'s verdict on that line.
- **The asks themselves.** Only `pai-act` asks the parts for what the stream, attention and the marks in the lamp's words want. It turns the stream's words for moves and lights into the names the parts know.
- **What became of each request,** on `act/turns`: given, passed over or ended, and why. Codes only, never words.

## What it never does

- It does not decide to move or speak, or what it means. That is `pai-thought`, and `pai-mind` for what a person asked.
- It does not write or say the words. `pai-mind` writes them, `pai-voice` says them. Only while no mind is there it has one of the lamp's fixed lines said to who called.
- It does not judge whether a line was for the lamp, or was a stop. That is `pai-mind`. The holds and the stop itself come from `pai-gate`; `pai-act` obeys them.
- It does not drive a motor or draw a light. That is `pai-body` and `pai-light`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/lease` | kept | `pai-body` |
| `body/now` | – | `pai-body` |
| `body/posture` | kept | `pai-posture` |
| `body/stand_asked` | – | – |
| `call/verdict` | kept | `pai-mind` |
| `gate/hold` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `hearing/line` | event | `pai-mind`, `pai-voice` |
| `hearing/turn` | kept | `pai-voice` |
| `light/show` | kept | `pai-light` |
| `light/state` | – | – |
| `mind/decision` | event | `pai-mind` |
| `name/heard` | – | `pai-name` |
| `reports/state` | – | `pai-cloud` |
| `robot/online` | – | – |
| `robot/outcome` | event | `pai-actions`, `pai-body`, `pai-light`, `pai-schedule`, `pai-skills`, `pai-speak`, `pai-tasks`, `pai-voice`, `pai-world` |
| `room/presence` | – | `pai-eyes` |
| `setup/language` | – | `pai-setup` |
| `setup/voice` | – | `pai-setup` |
| `speaker/played` | – | – |
| `tasks/progress` | kept | `pai-tasks` |
| `voice/line` | – | `pai-voice` |
| `voice/now` | – | `pai-speak`, `pai-voice` |
| `voice/phrase` | event | `pai-voice` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/library` | – | `pai-mind`, `pai-voice` |
| `act/now` | – | `pai-body`, `pai-cloud`, `pai-control`, `pai-expression`, `pai-mind`, `pai-skills`, `pai-stop`, `pai-thought` |
| `act/progress` | event | `pai-world` |
| `act/turns` | event | `pai-world` |
| `body/request` | – | `pai-body` |
| `body/stand_asked` | – | `pai-body`, `pai-posture` |
| `light/request` | event | `pai-light` |
| `policy/decisions` | event | no program |
| `reports/request` | – | `pai-cloud` |
| `robot/outcome` | event | `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `speaker/play` | – | no program |
| `voice/line` | – | `pai-control`, `pai-mind`, `pai-name`, `pai-peek`, `pai-stop`, `pai-thought`, `pai-world` |
| `voice/now` | – | `pai-mind` |
| `voice/phrase` | event | no program |
| `voice/saying` | event | `pai-name`, `pai-stop` |
| `voice/state` | – | `pai-body`, `pai-control`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-mind`, `pai-peek`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-voice`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `act/ask` | `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills` |
| `speak/say` | `pai-body`, `pai-cloud`, `pai-seen` |

| It asks | Answered by |
|---|---|
| `actions/call` | `pai-actions` |
| `body/move` | `pai-body` |
| `expression/feel` | `pai-expression` |
| `eyes/who` | `pai-eyes` |
| `light/call` | `pai-light` |
| `memory/note` | `pai-memory` |
| `mind/moment` | `pai-mind` |
| `schedule/call` | `pai-schedule` |
| `skills/run` | `pai-skills` |
| `tasks/prepare` | `pai-tasks` |
| `tasks/run` | `pai-tasks` |
| `tasks/status` | `pai-tasks` |
| `voice/set` | `pai-voice` |
| `volume/call` | – |

## Its code and tests

- **Code:** `os/crates/act`
- **On a lamp:** `os/deploy/product/pai-act.service`
- **Tests:** beside the code and in `os/crates/act/tests/full_log.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-act`
- **Scenes that check a topic it writes:** `act-added`, `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `asked-from-then-on`, `asked-while-writing`, `company-answered`, `company-unanswered`, `cut-by-sound`, `cut-then-go-on`, `first-joke`, `first-rest`, `first-two-talking`, `idle-shift`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `reminder-asked`, `repeat-focus`, `repeat-long`, `seam-asked-stop`, `seam-asks-end`, `seam-looks-line`, `seam-need-focus`, `seam-offer-yes`, `seam-one-giver`, `seam-record`, `seam-same-ask`, `seam-stand-fold`, `seam-stop-waits`, `seam-wish-left`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `task`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-said`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `words-of-harm`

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
