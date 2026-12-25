# `pai-lamps`: lamps together: what other lamps on this network say, and the books of an invitation

## What it owns

The lamp's word to other lamps on the same network, and theirs to it. The whole is in [lamps.md](../lamps.md).

- **Messages.** Each goes out five times, 0.25 s apart; a lamp that has it answers with a receipt. One that comes in is told once, on `lamps/heard`.
- **The books of an invitation:** its code, who said yes or no, when it closes, and the one plan this lamp is in (`lamps/plan`).
- **How each ask ended:** `robot/outcome`, with the lamps' names on `lamps/sent`.

## What it never does

- It decides nothing: not what to say, whom to ask, nor whether to join. That is `pai-thought` and `pai-mind`.
- It does not move the lamp or light it. `pai-act` starts the agreed acts, and checks them again.
- It does not hear a person's words. It learns from `hearing/turn` only that someone spoke.
- It passes on nothing but a text, a move's name and a light. Another lamp can't make this one speak, run a skill, start a task or change a setting.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/library` | – | `pai-act` |
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `gate/hold` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-voice` |
| `lamps/plan` | kept | – |
| `robot/outcome` | event | `pai-act`, `pai-actions`, `pai-body`, `pai-light`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `lamps/heard` | event | `pai-world` |
| `lamps/invited` | event | `pai-world` |
| `lamps/plan` | kept | `pai-act`, `pai-mind`, `pai-world` |
| `lamps/sent` | event | `pai-world` |
| `robot/outcome` | event | `pai-act`, `pai-control`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `lamps/ask` | `pai-act` |

## Its code and tests

- **Code:** `os/crates/lamps`
- **On a lamp:** `os/deploy/product/pai-lamps.service`
- **Tests:** beside the code
- **Run them,** from `os/`: `cargo test --locked -p pai-lamps`
- **Scenes that check a topic it writes:** `act-turns`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `idle-shift`, `mind-both-know`, `reminder`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `skill-look`, `task`, `task-stop`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-tools`, `thought-welcome`

<!-- /facts -->

## Rules to go

None. Its fixed numbers are the network's (a port, five sends, sizes and how much it takes in), the start of an act on several lamps at once, and how far apart their clocks may be.

## Run it alone

Two of them on one computer, each a virtual lamp with its own bus: `python3 os/tools/brain-v3-acceptance/run-lamps.py --help` says how. `LAMPS_PORT` and `LAMPS_TO` keep them off the real network.

## Start reading here

- `os/crates/lamps/src/program.rs`: the bus side, and the loop.
- `os/crates/lamps/src/invitations.rs`: an invitation from its first word to its end, with no clock or socket of its own.
- `os/crates/lamps/src/link.rs`: the frames, receipts, repeats and limits; `net.rs` beside it, whom it listens to.
- `os/crates/msgs/src/brain_lamps.rs`: what it says and is asked.
