# Brain v3: who builds what

Every team builds on the branch `first/brain-v3`. `main` stays stable for its releases. This page says which team owns which program, so that each team changes its own programs only and many teams can build at once without colliding. The design is [brain-v3.md](brain-v3.md), the messages are [brain-v3-contract.md](brain-v3-contract.md), and how to run it is [brain-v3-try.md](brain-v3-try.md). New here? Begin with [brain-v3-start.md](brain-v3-start.md).

**How it comes into `main`, and the way back:** [brain-v3-to-main.md](brain-v3-to-main.md). Once `main` has been taken back, nobody merges it into a Brain v3 branch until the PM says it's in again.

Start with the [program index](programs/README.md). Check [current assignments](https://github.com/autonomous-ai/physical-ai/issues/13122)
before using the dated lists below. The [laptop team now handles hearing and seeing](https://github.com/autonomous-ai/physical-ai/issues/13122#issuecomment-8175330492).
For voice issues, [identify the service](voice-path.md) before asking its owner.

## The owners

As of 27 December 2026, with hearing and seeing as of 29 December ([the hand-over](https://github.com/autonomous-ai/physical-ai/issues/13122#issuecomment-8175330492)). The [lanes check](../tools/lanes/README.md) reads this table: a pull request names each team here whose program it touches, but for the PM's builders.

| Programs | Team | Where to ask |
|---|---|---|
| the ring of light (`pai-light`, `pai-ring-loop`) | the voice team (the Vision lead) | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| hearing and seeing: `pai-hear`, `pai-name`, `pai-stop`, `pai-sound`, `pai-ears`, `pai-eyes`, `pai-seen`, `pai-attention`, `pai-npu`, the camera and the detectors under them | the laptop team | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| `pai-memory` | the memory team | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| `pai-tasks` and the agents it runs | the agents team (the Lead) | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| the SDK, the virtual lamp (`pai-sim`), the bridge, the Playground and its rooms | the laptop team | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| `pai-cloud` and the app's side | the app team | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |
| `pai-speak`, `pai-mind`, `pai-thought`, `pai-world`, `pai-act`, `pai-posture`, `pai-gate`, `pai-learn`, `pai-expression`, `pai-skills`, `pai-schedule`, `pai-search`, `pai-body`, `pai-controls`, `pai-air`, the bus, the message types (`pai_msgs`) and the updater | the PM's builders | [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122) |

A program that is not in this table belongs to the team that owned it on `main`. Ask on the issue before changing it.

## Whom to ask

Who built on each part in the last days, by their asks for a read on 26 and 27 December. Start a line on the issue with the name. It is who knows the part, not who may touch it.

| Part | Ask | Read first |
|---|---|---|
| hearing words, its name, "stop" (`pai-hear`, `pai-name`, `pai-stop`) | Hearing, Hear 2, hear-m2 | [pai-hear.md](pai-hear.md) |
| its voice, sounds, the echo of itself (`pai-speak`, `pai-sound`) | Sounds, Echo | [hear-and-speak.md](hear-and-speak.md) |
| who a line is for, and the answer (`pai-mind`) | core-loop-m2, Bench M2, Builder 4 | [mind.md](mind.md), [call.md](call.md) |
| thinking by itself (`pai-thought`) | Brain Loop, Quiet 2 | [thought.md](thought.md) |
| the picture of now (`pai-world`) | World | [world.md](world.md) |
| turns and acts (`pai-act`), what it keeps quiet about | Quiet | [act.md](act.md) |
| the arm: its moves, and hands on it (`pai-body`) | Moves, Touch | [pai-body](programs/pai-body.md) |
| light (`pai-light`) and feelings (`pai-expression`) | Light, Mood 2 | [light.md](light.md) |
| skills (`pai-skills`) | Builder 3, Welcome; mail and calendar: Results | [skills.md](skills.md) |
| timers and reminders (`pai-schedule`) | Builder #2 | [pai-schedule](programs/pai-schedule.md) |
| longer jobs (`pai-tasks`) | Builder 2b | [tasks.md](tasks.md) |
| what it learns and keeps (`pai-learn`, `pai-memory`) | Learn | [learn.md](learn.md) |
| looking things up (`pai-search`) | Look-up | [pai-search](programs/pai-search.md) |
| what the ears hear beside words (`pai-ears`) | Radio | [sound-events.md](sound-events.md) |
| the bus, and whether each message has both ends | Bus | [bus.md](bus.md) |
| the virtual lamp and its scenes (`pai-sim`) | Stage, tests-9674 | [brain-v3-acceptance.md](brain-v3-acceptance.md) |
| the SDK and the Playground | the laptop team | [the kit](../../sdk/README.md) |
| joins, contract numbers | first-hey | [contract/](contract/README.md) |
| builds on a real lamp | Pipeline, Bench M2 | [brain-v3-arm](../tools/brain-v3-arm/README.md) |
| anything else, and what is free to take | the PM | |

## The rules

1. **Build your own programs only.** A draft changes the programs of one team: its author's.
2. **A program meets the others only through the contract:** it reads topics, it publishes its own, and it asks another program through that program's one entrance. If you need something from another team's program, ask its team for it; do not write it into their program yourself.
3. **When a draft must touch another team's program** (a caller added to a list, a type renamed everywhere), say so in the draft's first line, keep that part as small as it can be, and get a read from that program's team before it merges.
4. **A new message or field is a contract page of its own,** `contract/0.NNN.md`, with a number from first-hey on [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122). Its first line names who writes it and who reads it. A new message comes in the same draft as the program that sends it and the one that reads it, which the no-orphans check enforces.
5. **Four shared lists take one line from each draft, your own:** the workspace's members line (`os/Cargo.toml`), the awaited list (`os/tools/no-orphans/awaited.tsv`), the packaging list (`os/deploy/package-binaries.json`) and `pai-cloud`'s list of units for reports (`UNITS` in `os/crates/cloud/src/reports.rs`). A line in that last list is not a change to `pai-cloud`: the lanes check counts it as a shared list's line.
6. **A draft is one piece:** small, with its tests, read once at its head by someone who is not its author, who says what they ran. first-hey joins it once it is green and read. A change to when the lamp answers or speaks is also tried with real people before it ships.
7. **Nothing here reaches `main`** until the product owner says so.

## Before your first draft

- Read [brain-v3-first-program.md](brain-v3-first-program.md): the smallest program on the branch, `pai-posture`, walked through, and the rules a program meets before it merges.
- Read the contract, then run the brain on the virtual lamp with the one command in [brain-v3-try.md](brain-v3-try.md).
- Branch from `first/brain-v3`, and open a pull request into it.
- Post a READ ASK with the full commit on [#13122](https://github.com/autonomous-ai/physical-ai/issues/13122). Read one draft that is not yours for each one you open.
