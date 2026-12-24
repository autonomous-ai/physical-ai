# `pai-act`: the shared action layer: one turn per device by rank

## What it owns

Turns. The lamp's own minds say what they want done; `pai-act` gives each device (head, voice, skills) to one of them at a time, and asks the part.

- **Who goes first,** by one fixed rank (`pai_msgs::rank`): attention, then a talk, then the stream's thought, then expression. A person's stop is above them all and ends every turn.
- **What waits.** A step's second move waits for its first. A move or light marked in the lamp's words waits for its phrase. A talk that answers a line waits for `pai-call`'s verdict on that line.
- **The asks themselves.** Only `pai-act` asks the parts for what the stream, attention and the marks in the lamp's words want. It turns the stream's words for moves and lights into the names the parts know.
- **What became of each request,** on `act/turns`: given, passed over or ended, and why. Codes only, never words.

## What it never does

- It does not decide to move or speak, or what it means. That is `pai-thought`, and `pai-mind` for what a person asked.
- It does not write or say the words. `pai-mind` writes them, `pai-voice` says them.
- It does not judge whether a line was for the lamp, or was a stop. That is `pai-call`. The holds and the stop itself come from `pai-gate`; `pai-act` obeys them.
- It does not drive a motor or draw a light. That is `pai-body` and `pai-light`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-mind`, `pai-thought`; not yet: `pai-expression` |
| `body/lease` | kept | `pai-body` |
| `call/verdict` | kept | `pai-call` |
| `gate/hold` | kept | `pai-gate` |
| `gate/senses` | kept | `pai-gate` |
| `gate/stop` | kept | `pai-gate` |
| `light/state` | – | – |
| `robot/outcome` | event | `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |
| `voice/phrase` | event | `pai-voice` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/turns` | event | no program |
| `light/request` | event | `pai-light` |
| `policy/decisions` | event | by the design, not seen in the code: `pai-learn` |

## Asks

| It asks | Answered by |
|---|---|
| `actions/call` | `pai-actions` |
| `body/move` | `pai-body` |
| `memory/note` (the design's; not seen in the code) | `pai-memory` |
| `mind/moment` | `pai-mind` |
| `skills/run` | `pai-skills` |
| `tasks/prepare` (not yet) | `pai-tasks` |
| `tasks/run` (not yet) | `pai-tasks` |
| `tasks/status` (not yet) | `pai-tasks` |

## Its code and tests

- **Code:** `os/crates/act`
- **On a lamp:** `os/deploy/product/pai-act.service`
- **Tests:** beside the code
- **Run them,** from `os/`: `cargo test --locked -p pai-act`
- **Scenes that check a topic it writes:** `act-turns`, `company-answered`, `first-joke`, `seam-answer-waits`, `seam-asks-end`, `seam-one-giver`, `thought-welcome`

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

Look at these first (our reading of the code, not a ruling):

- `ATTENTION_TURNS` (called, arrived, speaking): the only reasons for which attention may turn the head.
- `TALKERS_LINE_US` (15 s): a timer the stream asks for this soon after a called line is taken as already set by `pai-mind`, and passed over.
- `VERDICT_WITHIN_US` (8 s): a talk that answers a line is dropped if no verdict came by then. `pai-call` itself may wait 14 s.
- `DIM_BY` (2 of the 5 levels) and `LEVEL` (3): how far "dim" goes, and how bright a colour is when the request names no level.

## Run it alone

```sh
os/tools/program-pages/alone.sh pai-act
```

It builds the program and runs it alone beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder: `BUS` below. `LAMP` is the folder above it, and `pai-bus` and `pai-sim` are in `LAMP/alone/`. In another terminal:

```sh
pai-bus --root BUS tap act/turns     # leave this running
pai-bus --root BUS pub act/request event '{"id":"try-1","at_us":1,"cause":null,"from":"app","action":{"kind":"body","what":"nod"}}' --type pai_msgs/ActRequest
```

On a Mac the request should show as `given`, and the virtual lamp nods. Use a new `id` each time. With `"from":"thought"` it should show as passed over, `held`: `pai-gate` isn't running, and without it the lamp's own acts are held. On Linux `pai-act` takes requests only from the units that may send them, so use the scene there.

The scene that exercises it best is `python3 os/tools/brain-v3-acceptance/run-scene.py act-turns`. Moves of the stream meet a turn to a caller, then a stop. It needs no key: the models are scripted.

## Start reading here

- `os/crates/act/src/turns.rs`: the rules, with no bus: who has the turn, what follows, what is passed over and why.
- `os/crates/act/src/lib.rs`: the bus side: what it reads, how each kind of act is asked, and the stop. (Its first lines say a timer is not carried yet; the code below them carries it.)
- `os/crates/act/src/phrases.rs`: moves and lights that wait for a phrase of the voice.
- `os/crates/msgs/src/brain_act.rs`: the rank, and the codes on `act/turns`.
- The long page is [act.md](../act.md).
