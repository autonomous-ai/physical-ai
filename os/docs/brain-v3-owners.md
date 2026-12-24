# Brain v3: who builds what

Every team builds on the branch `first/brain-v3`. `main` is the migration and stays stable for its releases. This page says which team owns which program, so that each team changes its own programs only and many teams can build at once without colliding. The design is [brain-v3.md](brain-v3.md), the messages are [brain-v3-contract.md](brain-v3-contract.md), and how to run it is [brain-v3-try.md](brain-v3-try.md).

Each program has one short page to read first: [programs/](programs/README.md).

## The owners

| Programs | Team | Where to ask |
|---|---|---|
| `pai-voice`, the ring of light (`pai-light`, `pai-ring-loop`), `pai-name`, `pai-ears`, and the sound path under them | the voice team (the Vision lead) | #10529 |
| `pai-eyes`, the camera and the detectors under them | the vision team (the Vision lead) | #10529 |
| `pai-memory` | the memory team | #11791 |
| `pai-tasks` and the agents it runs | the agents team (the Lead) | #10528 |
| the SDK, the virtual lamp (`pai-sim`), the bridge, the Playground and its rooms | the laptop team | the Queue #11258 |
| `pai-cloud` and the app's side | the app team | the Queue #11258 |
| `pai-mind`, `pai-world`, `pai-choice` (the choice, split out of `pai-policy`), `pai-policy` (its old decision model, leaving), `pai-posture`, `pai-attention`, `pai-call`, `pai-stop`, `pai-gate`, `pai-learn`, `pai-expression`, `pai-skills`, `pai-schedule`, `pai-actions`, `pai-body`, `pai-controls`, `pai-air`, the bus, the message types (`pai_msgs`) and the updater | the PM's builders | the Queue #11258 |

A program that is not in this table belongs to the team that owned it on `main`. Ask on the Queue before changing it.

## The rules

1. **Build your own programs only.** A draft changes the programs of one team: its author's.
2. **A program meets the others only through the contract:** it reads topics, it publishes its own, and it asks another program through that program's one entrance. If you need something from another team's program, ask its team for it; do not write it into their program yourself.
3. **When a draft must touch another team's program** (a caller added to a list, a type renamed everywhere), say so in the draft's first line, keep that part as small as it can be, and get a read from that program's team before it merges.
4. **The contract page changes only through the PM.** Say what you need on #11791. A new message comes in the same draft as the program that sends it and the one that reads it, which the no-orphans check enforces.
5. **Four shared lists take one line from each draft, your own:** the workspace's members line (`os/Cargo.toml`), the awaited list (`os/tools/no-orphans/awaited.tsv`), the packaging list (`os/deploy/package-binaries.json`) and `pai-cloud`'s list of units for reports (`UNITS` in `os/crates/cloud/src/reports.rs`). A line in that last list is not a change to `pai-cloud`: the lanes check counts it as a shared list's line.
6. **A draft is one piece:** small, with its tests, read once at its head by someone who is not its author, who says what they ran. The PM merges it. A change to when the lamp answers or speaks is also tried with real people before it ships.
7. **Nothing here reaches `main`** until the migration is released.

## Before your first draft

- Read [brain-v3-first-program.md](brain-v3-first-program.md): the smallest program on the branch, `pai-posture`, walked through, and the rules a program meets before it merges.
- Read the contract, then run the brain on the virtual lamp with the one command in [brain-v3-try.md](brain-v3-try.md).
- Branch from `first/brain-v3`, and open a draft pull request into it.
- Post a READ ASK with the full commit on the Queue. Read one draft that is not yours for each one you open.
