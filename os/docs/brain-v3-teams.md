# Brain v3: building your own program

For a team that builds on Brain v3. The foundation is set so that a team joins it and builds its own programs only. This page lists every rule a program meets: how it joins the others, how it acts, how it is proven, and what it must never do.

- **To see one program built,** read [brain-v3-first-program.md](brain-v3-first-program.md). It walks through `pai-posture` from its topics to its unit on a lamp.
- **The design** is [brain-v3.md](brain-v3.md).
- **The messages** are in [the contract](brain-v3-contract.md).
- **Who owns which program** is [brain-v3-owners.md](brain-v3-owners.md).

The request path and first pull request were checked on `first/brain-v3` on 28 December 2026. New here? Begin with [brain-v3-start.md](brain-v3-start.md).

## The shape of a program

A program is one process with one job. For example, `pai-posture` reads joint angles and reports whether the lamp is standing. `pai-world` includes that fact in the state other programs read. `pai-mind` can now answer a question about the arm.

When the lamp initiates something, `pai-thought` asks for an action. `pai-act` decides when it can use the part it needs. Programs such as `pai-body`, `pai-light` and `pai-speak` operate the arm, ring and voice.

It meets the other programs only on the bus, in three ways:

- **It reads topics,** usually the world view, `world/state`.
- **It publishes its own topics.**
- **It calls a service** when the contract calls for a direct request and reply.

A program that keeps to these can be added, replaced or removed without touching any other. Put its logic in a library with no bus in it, and keep the program around it thin.

## 1. The contract row first

Nothing is built to a shape that isn't written down.

- **A topic, a service or a field you need that the contract lacks:** say so on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080) and get a number from first-hey. Your pull request brings the page, `contract/0.NNN.md`, whose first line names who writes it and who reads it, together with the code of both ends. No rule lives only in code.
- **Its type goes in `pai_msgs`.** It has its `TYPE`, its `TOPIC` or `SERVICE`, its declaration and a `check()`. The declaration says its kind, how often it is said and how long it lasts: kept (latest) or event. Your program checks what it reads and says against that type, and never keeps a copy of the shape.
- **A topic that grows keeps its type's name and its kind.** The bus refuses a publisher that names another type or kind for a topic.
- **Your program's row in [brain-v3.md](brain-v3.md)'s programs table** says what it reads and publishes. The design check ([`brain-v3-design`](../tools/brain-v3-design/README.md)) reads its links from that table and the contract. The live test compares those links with what the lamp did. A link the lamp doesn't make yet is marked "not yet" in the row.

## 2. Topics and services, with named callers

- **Declare the publisher** with `Bus::publisher_declared`. Check the type’s allowed writers. Most topics have one. [`act/request`](act.md#actrequest) has five.
- **When a topic's writer matters,** its reader names the units it takes it from: `Bus::subscribe_from` with a list compiled in (a type's `WRITERS`), never read from the bus's folders. The kernel names each message's sender, and anyone else's message is passed over. See [bus.md](bus.md), "Writers checked".
- **A service has one server.**
  - **The server lists its callers,** each a unit and its user (`Writer::new("pai-mind.service", "pai")`). An actor knows its sender by its unit, never by what a message says about itself.
  - **Check each service’s own caller list** before you use it. Permission to publish on a topic does not give a program access to a service.
- **A service is private** (`Server::bind_private`, `Client::new_private_from`) when either side carries a person's words, who they are, or what the lamp remembers. A private caller also names the server it takes answers from. Requests and answers then go only between the two; observers see a receipt with no content. See [bus.md](bus.md), "Private calls".
- **Keep personal words private.** Existing topics such as `hearing/line` and `world/state` can contain them. Send only the codes or counts a new topic needs. Use private calls for the words.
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

## 4. Follow a request to the ring

1. **A request.** A skill describes when it would help. When the lamp wants to start it, `pai-thought` can publish an [`ActRequest`](../crates/msgs/src/brain_thought.rs) on `act/request`. It carries an id, its cause, the time, who it comes from and the action. There is no `claim` field here. The permitted writers are `pai-thought`, `pai-mind`, `pai-attention`, `pai-expression` and `pai-gate` (for a stop).
2. **A turn.** [`pai-act`](act.md#the-rank-and-the-turns) weighs competing requests. For example, a turn toward someone calling takes precedence over an idle gesture. A hold can keep the lamp from starting a greeting during someone else's conversation. A wish to speak goes to `pai-mind` for the words.
3. **A claim on an output.** Follow a light action. When `pai-act` asks `pai-light` on `light/request`, that later request includes a claim with the source, priority, clock and expiry. The ring uses it to decide which light to show. Read [the light's contract](light.md) for the fields.
4. **An outcome.** Follow the original id as `ask` on `act/progress`. Look for one end (`did`, `dropped`, `failed` or `cut`). If the action stopped, read `why` and `by`. [Trace a recorded action](../tools/brain-v3-why/README.md).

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
- **To watch your program think on your own lamp,** run `pai monitor lamp-XXXX` in a checkout: Robot Monitor ([`monitor/`](https://github.com/autonomous-ai/physical-ai/blob/first/brain-v3/monitor/README.md)). The last 10 minutes are a strip across the top, a cell for each step of its thought. One of them is open below, whole: what it had, what it made of it, and what came of it. It installs nothing on the lamp, and it listens on the lamp's bus as `pai-bus tap` does, so it waits while another holds the lamp under `lamp-lock.sh`. It shows the camera's pictures and the words heard and said, on your own computer alone, for at most 10 minutes.
- **The PM coordinates tests on shared lamps.** For your own lamp follow the [optional trial](brain-v3-start.md#3-on-your-own-lamp-optional).
- **"It works" means the three proofs** in [brain-v3-first-program.md](brain-v3-first-program.md): the scenes on the virtual lamp, the voice's old rules accounted for, and the A/B bench on the main test lamp.

## 7. Your first pull request

[Look at a merged example](https://github.com/autonomous-ai/physical-ai/pull/13014). It added the missing `pai-bus` program to the virtual lamp image and checked that it was there.

**Start at the repository root.** Claim the piece on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080). Substitute your name and change for `sam/posture-example`. The example uses the real package `pai-posture`. [Rustup](https://rustup.rs/) installs Cargo and reads [the pinned toolchain](../rust-toolchain.toml) inside `os/` to install rustfmt and Clippy.

```sh
git fetch origin first/brain-v3
git switch -c sam/posture-example origin/first/brain-v3
```

Make one change, add a test, and update its page. For a new program include its row in [the design](brain-v3.md). Update the Vietnamese copy where there is one. For a new message or field get the number from first-hey on the issue, then add `os/docs/contract/0.NNN.md` with both ends in this PR.

**Before review**, commit only your files, bring in the latest base, then test the result. Replace the package and branch with yours. If the merge conflicts, resolve and finish it before testing.

```sh
git status --short
git fetch origin first/brain-v3
git merge --no-edit origin/first/brain-v3
cd os
cargo fmt --all --check
cargo clippy --locked -p pai-posture --all-targets -- -D warnings
cargo test --locked -p pai-posture
cd ..
```

**When those pass**, push your branch and copy the full commit printed last.

```sh
git push -u origin sam/posture-example
git rev-parse HEAD
```

On GitHub open a pull request with base **`first/brain-v3`**. Name each affected team in the first line. For example, “PM's builders · pai-posture reports the folded position.” Say what changed for a person, how you tested it and what you could not try. For a behaviour change give a count, such as “answered 8 of 10 before and 10 of 10 after,” with the same cases both times. Changes to when the lamp answers, speaks or moves also need a trial with people before shipping.

| Check | What it checks |
|---|---|
| Format and Clippy | Rust formatting and warnings across the workspace |
| ARM64 | Build and tests for the processor architecture in the lamp |
| [No orphans](../tools/no-orphans/README.md) | Each new topic has a reader and each service has a caller |
| [Lanes](../tools/lanes/README.md) | The PR names the teams whose files it changes |
| [Rules](../tools/rules-check/README.md) | New rules are accounted for and do not hard-code a judgment |
| Names and paths | The change uses the expected names and files |

The **lampOS review gate** is for `main` only. Brain v3 has a separate read. Ask another builder to check the change on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080), using your actual commit and PR link.

```text
READ ASK <full commit>
<reader>, please check <PR link>. A folded lamp can now say it is folded.
I ran the posture tests. I haven't tried a physical lamp.
```

The reader says what they checked and posts `READ-OK <full commit>` or `HOLD <full commit>`. After a HOLD, fix the problem, push and ask **the same reader** to lift it on the new commit. A push alone leaves the HOLD in place. Read one other piece for each request you make. Once the latest commit has its read and the required checks pass, **first-hey** joins it into Brain v3. Leave the merge to them.

## What never to do

- **No switches.** Never add a setting that turns behaviour on or off. Two builds are compared on one lamp instead (decision 5 in [brain-v3.md](brain-v3.md)). CI refuses a new on/off `PAI_` setting in product code ([switches.md](switches.md)). A behaviour goes in the program that owns it, in a skill, or is deleted.
- **No monoliths.** One program does one job. Something new is a program of its own or a skill, never one more mode in a program that has another job.
- **No private sockets.** A new exchange between programs goes on the bus, as a topic or a service, never through a socket of its own. Today's sockets only shrink: each caller moves to the bus, and the socket goes with its last caller ([bus.md](bus.md), "Moving from sockets"). Only secrets, locks, device access and read-only settings stay off the bus.
- **Never write into another team's program.** Ask its team for what you need on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080).
- **Never read another program's files, processes or kept state behind the bus.** What it means for others, it publishes.
- **Never put a person’s words on a new topic** or send them to an unnamed reader.
- **Never weigh a hold yourself, and never hold what a person asked or what is owed.**
- **Never end an ask with no outcome, or with two.**
- **Never give the product a path that only a test made.** Test seams sit behind the bus's `test-seam` feature, and the virtual lamp's `sim-paths` never reaches a lamp's build.
- **Never a rule that isn't in the contract** or in [brain-v3.md](brain-v3.md).
