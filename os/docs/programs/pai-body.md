# `pai-body`: owns the servos: moves them and reads them

## What it owns

- **The servo port.** No other program talks to the motors. Every 20 ms it reads the five joints, says where they are, and writes the next step.
- **Which move plays now,** whether the lamp stands or is folded, and how each move is eased in and out.
- **Its own protection:** reach, speed and tip limits, strain, heat, and a hand on the lamp.
- **The hold:** `pai-control` may take the body for a while, and gives it back.
- **Life at rest in the arm:** the breath and the small shifts. The head's breath is `pai-expression`'s.

## What it never does

- It doesn't choose where to look: `pai-attention` says it on `body/gaze_command`.
- It shouldn't choose whose turn it is: that is `pai-act`'s job. Today it still ranks moves itself (see "Rules to go").
- It doesn't plan the listening posture, the nods or the feeling in the head: `pai-expression` does.
- It doesn't say "standing" or "folded" to the others, or decide a stop: `pai-posture` and `pai-gate` do.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/now` | – | `pai-act` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `body/gaze_command` | kept | `pai-attention` |
| `body/mood_command` | – | – |
| `body/request` | – | `pai-act` |
| `body/stand_asked` | – | `pai-act` |
| `body/unplug_cancel` | – | `pai-skills` |
| `body/unplug_request` | – | `pai-skills` |
| `body/unplug_state` | – | – |
| `call/verdict` | kept | `pai-hear`, `pai-mind` |
| `character/energy` | – | `pai-cloud` |
| `controls/state` | – | `pai-controls` |
| `controls/touch_state` | – | `pai-controls` |
| `expression/body` | – | `pai-expression`, `pai-selftest` |
| `eyes/near` | – | `pai-eyes` |
| `gate/hold` | kept | `pai-gate` |
| `gate/muted` | kept | `pai-gate` |
| `hearing/line` | event | `pai-mind`, `pai-voice` |
| `name/heard` (the design's; not seen in the code) | – | `pai-name` |
| `robot/pause` | – | – |
| `robot/selftest` | – | `pai-selftest` |
| `voice/care` | – | `pai-voice` |
| `voice/line` | – | `pai-speak`, `pai-voice` |
| `voice/state` | – | `pai-speak`, `pai-voice` |
| `world/state` | kept | `pai-world` |

From the hardware: the servos' own readings.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-skills`, `pai-world` |
| `body/gesture` | – | `pai-world` |
| `body/hand` | – | `pai-controls`, `pai-posture`, `pai-selftest`, `pai-skills`, `pai-world` |
| `body/joint_states` | – | `pai-control`, `pai-expression`, `pai-eyes`, `pai-peek`, `pai-posture`, `pai-selftest`, `pai-setup` |
| `body/lease` | kept | `pai-act`, `pai-mind`, `pai-stop` |
| `body/limits` | – | `pai-posture`, `pai-skills`, `pai-voice` |
| `body/motors` | – | `pai-world` |
| `body/now` | – | `pai-act`, `pai-mind`, `pai-stop`, `pai-world` |
| `body/unplug_state` | – | `pai-expression`, `pai-skills`, `pai-voice` |
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |

To the hardware: the servos.

## Asks

| It answers | Asked by |
|---|---|
| `body/move` | `pai-act`; not yet: `pai-skills` |

| It asks | Answered by |
|---|---|
| `voice/say` (the design's; not seen in the code) | `pai-voice` |

## Its code and tests

- **Code:** `os/crates/body`
- **On a lamp:** `os/deploy/product/pai-body.service`
- **Tests:** beside the code and in `os/crates/body/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-body`
- **Scenes that check a topic it writes:** `act-dance-called`, `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `idle-shift`, `living-heard`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `slide-job`, `slide-sleeps`, `task`, `task-stop`, `thought-feeling-acts`, `thought-finds-thing`, `thought-knock`, `thought-learned`, `thought-lets-go`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `told-to-sleep`, `yours-later`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). Marked by the program's builder on #12464, 24 Dec:

| Rule | What replaces it |
|---|---|
| Talk ends a move of rank `skill` or lower (`unprompted`) | Talk ends nothing here; `pai-act` ends a move with `{end}` |
| A drawn move is taken from `pai-skills` alone (`admitted`) | `pai-act` passes the drawn move on whole; the reach, speed and tip checks stay |
| Moves blend only at rank `skill` (`handing_on`) | An `instead` that names a move on its way home blends into it; any other eases out first |
| "Keep still" drops every waiting move but a nod (`stilled`) | A `gate/hold`, which `pai-act` reads |
| A waiting move is dropped after 3 s (`GESTURE_WAIT`) | It waits until the lamp stands, or ends `failed` and says why |
| The ranks (`wins`, `socket_rank`, `by_the_person_again`), `FILLS`, `held_while_answering`, and dropping a waiting move on a new energy level | `pai-act` alone gives turns |
| `CALLED_EVERY` 10 s, `ASKED_MOVE_REST` 15 s, `GLANCE_AFTER_TALK` 2.5 s | `act/now`: what the lamp is doing |
| The shifts and their waits, `LIVELY_FOR`, `SHIFT_QUIET`, the energy levels, `EXPRESSION_REACH`, `LET_GO_US`, `MOVE_HEADROOM` | The stream asks for each small move, with its size and pace |
| Fold after 90 s (`--awake-seconds`), since 24 Dec only with `pai-act` gone; stand after 6 looks (`COMPANY_SIGHTS`) | The stream decides to stand or fold |

The idle life's builder marked some of the same rules that day, and differs on one: the shifts are life, not judgment, and should move to `pai-expression`. That is still open.

**What stays:** reach, speed and acceleration limits, the tip checks, strain, heat, a hand on the lamp (safety); the look on a call (a reflex); retries and sizes. The heat reason behind the 15 min must stay, as a safety rule of its own.

The audit of the same day read 558 fixed rules here and marked 109 to go.

## Run it alone

    os/tools/program-pages/alone.sh pai-body

It builds the program and runs it beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. In another terminal, listen for a hand on the lamp; in a third, push it:

    ~/.lampsim/body/alone/pai-bus --root ~/.lampsim/body/bus tap body/hand
    ~/.lampsim/body/alone/pai-sim push ~/.lampsim/body

`tap body/joint_states` shows the joints. The best acceptance scene is moves that take turns:

    python3 os/tools/brain-v3-acceptance/run-scene.py act-turns

## Start reading here

- `os/crates/body/src/claims.rs`: `body/move`, from the ask to its outcome. Who may ask, the ranks, what is refused.
- `os/crates/body/src/body.rs`: the loop, `run_on_dyn`. Very long: read the constants near line 1010 first, then `Asked` and `Limits`, then the part of the loop from about line 8800, where it decides what plays, stands and folds.
- `os/crates/body/src/idle.rs` and `os/crates/body/src/breath.rs`: life at rest.
- `os/crates/body/src/bin/pai-body.rs`: the flags, and how the parts are joined. The lamp's own flags are in the unit file.
- The long page: [body.md](../body.md). Its status is from October and says standing has not run on a lamp; the product's unit now has the lamp stand.
