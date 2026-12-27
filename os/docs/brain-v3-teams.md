# Brain v3: building your own program

For a team that builds on Brain v3. The foundation is set so that a team joins it and builds its own programs only. This page lists every rule a program meets: how it joins the others, how it acts, how it is proven, and what it must never do.

- **To see one program built,** read [brain-v3-first-program.md](brain-v3-first-program.md). It walks through `pai-posture` from its topics to its unit on a lamp.
- **The design** is [brain-v3.md](brain-v3.md).
- **The messages** are in [the contract](brain-v3-contract.md).
- **Who owns which program** is [brain-v3-owners.md](brain-v3-owners.md).

Read against `first/brain-v3` on 21 Dec 2026; the way in, section 7, and the impulses in section 4 on 27 Dec. New here? Begin with [brain-v3-start.md](brain-v3-start.md).

## The shape of a program

A program is one process with one job. It is one of three kinds:

- **A detector** turns raw data into a feature (`pai-posture`: joint angles into "standing").
- **An actor** owns one output and takes asks for it (`pai-body`, `pai-voice`, `pai-light`, `pai-actions`, `pai-skills`, `pai-tasks`).
- **A part that decides** reads the world and raises an impulse, or asks an actor directly. Only reflexes, the gaze and the idle life ask an actor directly.

It meets the other programs only on the bus, in three ways:

- **It reads topics,** usually the world view, `world/state`.
- **It publishes its own topics.**
- **It asks an actor through that actor's one entrance,** a service.

A program that keeps to these can be added, replaced or removed without touching any other. Put its logic in a library with no bus in it, and keep the program around it thin.

## 1. The contract row first

Nothing is built to a shape that isn't written down.

- **A topic, a service or a field you need that the contract lacks:** say so on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) and get a number from first-hey. Your pull request brings the page, `contract/0.NNN.md`, whose first line names who writes it and who reads it, together with the code of both ends. No rule lives only in code.
- **Its type goes in `pai_msgs`.** It has its `TYPE`, its `TOPIC` or `SERVICE`, its declaration and a `check()`. The declaration says its kind, how often it is said and how long it lasts: kept (latest) or event. Your program checks what it reads and says against that type, and never keeps a copy of the shape.
- **A topic that grows keeps its type's name and its kind.** The bus refuses a publisher that names another type or kind for a topic.
- **Your program's row in [brain-v3.md](brain-v3.md)'s programs table** says what it reads and publishes. The design check ([`brain-v3-design`](../tools/brain-v3-design/README.md)) reads its links from that table and the contract. The live test compares those links with what the lamp did. A link the lamp doesn't make yet is marked "not yet" in the row.

## 2. Topics and services, with named callers

- **A topic has one writer program.** Declare its publisher (`Bus::publisher_declared`).
- **When a topic's writer matters,** its reader names the units it takes it from: `Bus::subscribe_from` with a list compiled in (a type's `WRITERS`), never read from the bus's folders. The kernel names each message's sender, and anyone else's message is passed over. See [bus.md](bus.md), "Writers checked".
- **A service has one server.**
  - **The server lists its callers,** each a unit and its user (`Writer::new("pai-mind.service", "pai")`). An actor knows its sender by its unit, never by what a message says about itself.
  - **Every actor takes `pai-mind.service` as a caller,** beside its own callers.
- **A service is private** (`Server::bind_private`, `Client::new_private_from`) when either side carries a person's words, who they are, or what the lamp remembers. A private caller also names the server it takes answers from. Requests and answers then go only between the two; observers see a receipt with no content. See [bus.md](bus.md), "Private calls".
- **No words on a topic.** Topics carry codes, counts and states. A person's words travel only by `hearing/line`, which stays on the lamp, and by private calls: `mind/hear`, `memory/recall`, and an ask of `pai-act` to speak.
- **`Writer::same_user()` is for a developer's stand-in only.** It is compiled off Linux, and no product service lists it.

## 3. No orphans, and the lanes

Two checks run on every draft.

- **The no-orphans check** ([`os/tools/no-orphans`](../tools/no-orphans/README.md)) wants every topic read by another program and every service called.
  - **A new message comes in the same draft as the program that sends it and the one that reads it.**
  - **An end the contract promises but nobody has built yet** goes on `awaited.tsv` with the piece that brings it. The check fails once that end comes, so the draft that brings it takes the row out. The list only shrinks.
- **The lanes check** ([`os/tools/lanes`](../tools/lanes/README.md)) maps each changed file to its program's team.
  - **Your draft changes your own team's programs.** Name your team in the title or the description's first line.
  - **If it must touch another team's program,** for example a caller added to their list, name that team in the same line, keep that part small, and get that team's read on it.
  - **Four shared lists take one line from any draft:**
    - the workspace's members (`os/Cargo.toml`);
    - `awaited.tsv`;
    - `os/deploy/package-binaries.json`;
    - `pai-cloud`'s `UNITS`.

## 4. Acting: a claim, the hold, one outcome

How the lamp acts is the same for every program, so that one act can be followed from its cause to its end ([`brain-v3-why`](../tools/brain-v3-why/README.md) does this from a recording).

- **Every ask to an actor carries `{id, cause, claim}`.**
  - **The id** is unique across your program's restarts, and is also the bus call's id.
  - **The cause** is what the ask answers: the line, the impulse or the go, or null.
  - **The claim** is `pai_msgs::arbitration::Claim`: `{source, priority, clock_id, until_us}`. It lapses at `until_us`, 30 s at most, unless it is renewed (`renews: id`).
- **Priority, lowest first:** `idle`, `skill`, `conversation`, `safety`, `person`.
  - Only `pai-mind`, `pai-controls` and the app's bridge may say `person`.
  - Ask at the priority your part has (a skill's run is `skill`, the idle life `idle`). An actor refuses `person` from anyone else.
- **The gate's hold.** Before the lamp does something of its own, ask `GateHold::holds(act, output)` with what `gate/hold` says. `act` is `Own`, `Owed` or `Person`, and `output` is `Speak`, `Move` or `Light`.
  - Never read the scopes yourself. What is owed (a reminder, a timer, an agent's news) and what a person asked are never held.
  - **An act is weighed once, by the part that starts it.** An actor doesn't weigh again what a run or a go already weighed.
- **An actor ends each ask it takes with exactly one end on `act/progress`.**
  - Its `ask` is the ask's id, its `cause` the ask's cause, and `what` the act's name (`say`, `move.nod`, `set_reminder`).
  - Its `outcome` is `did`, `dropped`, `failed` or `cut`. `why` is a short code, and `by` names who cut or outranked it.
  - Not two outcomes, and not none. A higher claim ends the act it takes over as `cut`.
- **What the lamp starts by itself is a wish of the thinking,** not an act on a timer.
  - `pai-thought` asks for it on `act/request`, and `pai-act` gives it a turn when its part of the body is free ([act.md](act.md)). A skill says in one sentence when it is right, and the thinking picks it.
  - A wish to speak carries no words for the person: `pai-mind` finds them.
  - Something owed, a timer or a job's result, is offered again until it was heard, so it is never lost and never said twice.

## 5. The scene clock

The acceptance scenes ([brain-v3-acceptance.md](brain-v3-acceptance.md)) play on the laptop with a clock that `pai-sim scene-clock` moves.

- **A program whose topics a scene reads takes `--clock-file FILE --boot-id ID`.** It then stamps what it reads and publishes with the scene's time, as `pai-posture` does. Its test checks that a clock file with no boot id is refused.
- **Only topics follow the scene's clock.** Every ask, claim and deadline stays on the host's monotonic clock with the kernel's boot id. Actors judge claims on their own clock, and a server drops a request from another boot's clock unseen.
- **`pai-sim` hands the clock to the parts on `SCENE_CLOCK_PARTS`** (`os/crates/sim/src/brain.rs`). Adding yours is a line in the laptop team's program, so name them in your draft.
- **The checker** (`os/tools/brain-v3-acceptance/check.py`) fails `one-clock` when any topic in a scene is on the wall clock.

## 6. On a lamp: the B arm and the live test

- **What a program needs to reach a lamp:**
  - its unit in `os/deploy/product`;
  - its binary in the package;
  - the updater's lists;
  - the reports' `UNITS`.

  [brain-v3-first-program.md](brain-v3-first-program.md) has the full table.
- **The B arm** ([`os/tools/brain-v3-arm`](../tools/brain-v3-arm/README.md)) puts a Brain v3 build beside today's on a test lamp. It puts on the build's own units, whole, with their programs, and stops the ones the build no longer has. `back` returns the lamp to today's build, and so does a reboot.
  - A new program joins B by its product unit, and one that is gone leaves it by the updater's `RETIRED`. There is no list to keep beside them.
- **B is built from the branch's tip.** It goes on the main test lamp from a script whose SHA-256 a reviewer has read.
- **The live test** (`os/tools/brain-v3-bench`, `live`) plays real lines aloud every 20 minutes. It records whether each was answered, cut or held, and whether its act was done. It also compares the design's links with the lamp's.
- **To watch your program think on your own lamp,** run `pai monitor lamp-XXXX` in a checkout: Robot Monitor ([`monitor/`](../../monitor/README.md)). The last 10 minutes are a strip across the top, a cell for each step of its thought. One of them is open below, whole: what it had, what it made of it, and what came of it. It installs nothing on the lamp, and it listens on the lamp's bus as `pai-bus tap` does, so it waits while another holds the lamp under `lamp-lock.sh`. It shows the camera's pictures and the words heard and said, on your own computer alone, for at most 10 minutes.
- **You don't install on a lamp yourself.** A test on a real lamp goes through the PM.
- **"It works" means the three proofs** in [brain-v3-first-program.md](brain-v3-first-program.md): the scenes on the virtual lamp, the voice's old rules accounted for, and the A/B bench on the main test lamp.

## 7. Your draft

- **A pull request into `first/brain-v3`**, one piece, small enough to read at once, with its tests and docs:
  - your program's page;
  - its row in [brain-v3.md](brain-v3.md);
  - a Vietnamese copy where that page has one.
- **It is joined by first-hey once it is read and its own checks are green:**
  - formatting and clippy, every crate and target;
  - the ARM64 build and tests;
  - no orphans and the lanes;
  - the name and path checks;
  - the doc links.

  The review gate meant for `main` isn't one of them.
- **One read at its head,** by someone who isn't its author: `READ-OK <full commit>` or `HOLD <full commit>`, saying what they ran. Post your READ ASK on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006). A HOLD stops the merge until a new head answers it. Read one draft that isn't yours for each one you open.
- **A change to when the lamp answers, speaks or moves** is tried with real people before it ships. Unprompted behaviour must look like something alive, not a machine.

## What never to do

- **No switches.** Never add a setting that turns behaviour on or off. Two builds are compared on one lamp instead (decision 5 in [brain-v3.md](brain-v3.md)). CI refuses a new on/off `PAI_` setting in product code ([switches.md](switches.md)). A behaviour goes in the program that owns it, in a skill, or is deleted.
- **No monoliths.** One program does one job. Something new is a program of its own or a skill, never one more mode in a program that has another job.
- **No private sockets.** A new exchange between programs goes on the bus, as a topic or a service, never through a socket of its own. Today's sockets only shrink: each caller moves to the bus, and the socket goes with its last caller ([bus.md](bus.md), "Moving from sockets"). Only secrets, locks, device access and read-only settings stay off the bus.
- **Never write into another team's program.** Ask its team for what you need on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006).
- **Never read another program's files, processes or kept state behind the bus.** What it means for others, it publishes.
- **Never put a person's words on a topic.** Never send them where nobody named the reader.
- **Never weigh a hold yourself, and never hold what a person asked or what is owed.**
- **Never end an ask with no outcome, or with two.**
- **Never give the product a path that only a test made.** Test seams sit behind the bus's `test-seam` feature, and the virtual lamp's `sim-paths` never reaches a lamp's build.
- **Never a rule that isn't in the contract** or in [brain-v3.md](brain-v3.md).
