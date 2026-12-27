# Brain v3: your first program

For a team that builds its first program on Brain v3. It walks through the smallest real program on the branch, `pai-posture`, from what it reads to how it is started on a lamp. Then it lists the rules every team's program meets before it merges.

Read against `first/brain-v3` at `b22ab5d7b8` (20 Dec). The design is [brain-v3.md](brain-v3.md), the messages are [brain-v3-contract.md](brain-v3-contract.md), who owns what is [brain-v3-owners.md](brain-v3-owners.md), and how to run the whole brain is [brain-v3-try.md](brain-v3-try.md).

Every rule a program meets, in one list, is [brain-v3-teams.md](brain-v3-teams.md).

## 1. `pai-posture`, walked through

### What it is for

The mind is asked "are you standing?", and the world view must know. The joints' angles are raw counts that mean nothing to a reader. `pai-posture` turns them into one plain fact: the lamp is folded, rising, standing or folding, how far up it is, where it aims, and whether it moves. It reports and never decides. It has no servo, camera, microphone or speaker of its own.

That is the shape of a good first program: one job, a few topics in, one topic out, and no service.

### What it reads and what it publishes

| | Topic | From or to | Why |
|---|---|---|---|
| In | `body/joint_states` | `pai-body` | The joints' raw angles, 10 to 25 times a second |
| In | `body/limits` | `pai-body` | The folded and stand poses, and where the body found home. Said every 10 s and kept, so `pai-posture` reads the kept one at start (`bus.latest`) |
| Out | `body/posture` | `pai-world` | `{stand, share, aim: {yaw_rad, pitch_rad}, moving, at_us}`, kept, on a change and once a second |
| Out | `diagnostics` | `pai-health` | How it is, once a second, and that it stops on purpose when it stops |

The contract's line is the one in [brain-v3-contract.md](brain-v3-contract.md) for `body/posture`. The type is `pai_msgs::BodyPosture` (`os/crates/msgs/src/brain_v3.rs`). It carries the topic's name, its declaration (kept, every 1 s, lasting 3 s) and a `check()` that refuses a share over 100 or an angle that isn't finite. The program checks what it reads and what it says against that type. It never writes its own copy of the shape.

### How the code is laid out

`os/crates/posture`, about 900 lines:

- **`src/lib.rs`: the detector, with no bus in it.** `Posture` takes `limits()` and `joints()`, and `take(now_us)` gives the posture when it is due: at once when the stand changes, within 100 ms when anything else changes, and once a second when nothing does. Every threshold is a named constant with its reason, such as `RATE` and `SETTLE_US`. `silent()` says why nothing is said: no limits, no poses, no reading of the joints, or a stale one. A posture is never guessed.
- **`src/main.rs`: the program.**
  - It subscribes to the two body topics and declares its publishers under one bus name, `posture`.
  - It loops: it takes what is waiting without blocking, feeds the detector, publishes what `take()` gives, and rests 20 ms when nothing came.
  - It stops on SIGTERM or SIGINT and says so on `diagnostics`.
- **`--clock-file FILE --boot-id ID`: a scene's clock.** With these, it runs on the virtual lamp's scene clock instead of the host's, so a scripted scene can drive its time. Without its boot id the clock file is refused.

Keeping the logic in a library with no bus makes it testable without one. The program around it stays thin.

### How it is tested

`cargo test --locked -p pai-posture` (from `os/`) runs three layers:

1. **The detector alone** (`src/tests.rs`, 6 tests): the share between the poses, the aim from home, a shift while standing that stays standing, the cadence of what is said, silence without limits or fresh joints, and the shape the contract has.
2. **A replay of recorded joints** (`tests/replay.rs`). `fixtures/fc4b-stand-fold.jsonl` is the real `pai-body` driving the virtual lamp's servos. It stands up, shifts at rest and folds. The detector is fed each message at its own time and must say folded, rising, standing, folding and folded, in that order and at the right cadence.
3. **The program itself on a bus of its own** (`tests/program.rs`):
   - every name it takes on the bus is one the bus takes;
   - started as its unit starts it and fed the body's topics, it says the posture, and it stops cleanly on SIGTERM;
   - on the scene clock it says the posture on the scene's time;
   - a clock file with no boot id is refused.

Then on the virtual lamp: `pai-sim` starts the real `pai-posture` beside the real `pai-body`, as the product unit starts it (`os/crates/sim/src/kit_parts.rs`, `posture`), whenever its binary is beside `pai-sim`. `os/tools/virtual-lamp-docker.sh --build --brain` runs it with the rest of the brain, and `pai-bus tap body/posture --root BUS` shows what it says. Acceptance scene 2 ("Are you standing?", [brain-v3-acceptance.md](brain-v3-acceptance.md)) checks that the answer came from it.

### How it gets onto a lamp

A program reaches a lamp as a binary, a unit and a few lines in the updater's and the reports' lists. For `pai-posture`, each of these is in the repository:

| What | Where |
|---|---|
| The crate in the workspace | `os/Cargo.toml`, the members line |
| The binary in the package | `os/deploy/package-binaries.json` |
| The unit | `os/deploy/product/pai-posture.service` |
| The unit written by the install | `os/crates/update/src/install.rs`: `embedded!("pai-posture.service")`, and its line in `EXIT_NOTE_UNITS` |
| The unit added by the move to the new names | `os/crates/update/src/migration/catalog.rs` (`ADDED` and `BRAIN_V3_ADDED`), and its pair `lamp-posture.service pai-posture.service` in `original-units.txt`. No lamp has the unit, so the move adds it. |
| The unit's bytes, pinned | `os/crates/update/tests/stable_writes.rs` |
| The unit in the reports | `UNITS` in `os/crates/cloud/src/reports.rs` |
| The virtual lamp | `os/tools/native-sim-bundle.sh` and `os/tools/virtual-lamp/Dockerfile` build it beside `pai-sim` |

The unit runs it as the `pai` user in `pai-parts.slice`, after setup has finished and after `pai-body`, with the filesystem read-only except the bus (`ReadWritePaths=/run/pai-bus`). It restarts on failure, at most 5 times in 10 minutes. A detector asks for nothing more.

Brain v3 reaches no customer lamp. Nothing on this branch reaches `main` until the migration is released. It is tried on the main test lamp as a build beside today's: the A/B bench, proof three below, whose tool is open as #11934. A team doesn't install on a lamp itself; tests on a real lamp go through the lead.

## 2. The rules your program meets

### The contract first

A program meets the others only through [the contract](brain-v3-contract.md). It reads topics, publishes its own, and asks another program only at that program's one entrance.

When you need a rule the contract or [brain-v3.md](brain-v3.md) doesn't have, say so on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) first and get a number for its page from first-hey. The page comes in the same pull request as the code. No rule lives only in code. The product never takes a path that only a test made.

A new message comes in the same draft as the program that sends it and the one that reads it. The no-orphans check refuses a topic with only one end.

### The owners page

[brain-v3-owners.md](brain-v3-owners.md) says which team owns each program.

- **Your own programs only.** A draft changes one team's programs: its author's.
- **When a draft must touch another team's program,** for example a caller added to its list, say so in the draft's first line and keep that part small. That team reads it before it merges. The lanes check holds every draft to this.
- **Four shared lists take one line each from your draft:**
  - the workspace's members line;
  - `os/tools/no-orphans/awaited.tsv`;
  - `os/deploy/package-binaries.json`;
  - `pai-cloud`'s `UNITS`.

  The lanes check counts these as shared lines, not as a change to their owners' programs.

### The merge bar

Every Brain v3 piece is a pull request into `first/brain-v3`, never `main`, and small enough to read at once. It merges only when it is proven, not only read:

- **One read at its head,** by someone who isn't its author. They post `READ-OK <full commit>` or `HOLD <full commit>` and say what they ran. Post your READ ASK on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006). After a HOLD, fix the problem and ask the same reader to lift it on the new commit.
- **Its own checks green:**
  - clippy: the whole workspace formatted (`cargo fmt --all --check`), then `cargo clippy --locked --workspace --all-targets -- -D warnings`;
  - the ARM64 build and tests, on GitHub's ARM64 machines. This is where a draft's tests run: the lamp's own architecture, where timing and clocks differ from a laptop's;
  - the no-orphans check;
  - the lanes check.

  The only red passed over is main's review gate, which refuses every draft for being a draft.
- **Its docs in the same draft:** the page of the part it changes, and its row in [brain-v3.md](brain-v3.md)'s programs table.
- **Stacked drafts:** a draft stacked on another open draft merges after the one under it.

first-hey joins it, and it goes on a test lamp from there.

A change to when the lamp answers, speaks or moves is also tried with real people before it ships. Unprompted behaviour has to read as a living thing, not a machine.

### The three proofs

"It works" means three proofs, in this order. Your program counts toward the brain's three; know which one shows yours working.

1. **The six acceptance scenes pass on the virtual lamp,** by [brain-v3-acceptance.md](brain-v3-acceptance.md)'s own steps. `pai-posture`'s scene is 2, "Are you standing?". For it, the scene's body must stand, and fold for the second run, and the scene's joints must reach the real `pai-posture` (item 7 of "What the scenes need"). A program in a scene runs on the scene's clock (`--clock-file`, `--boot-id`), as `pai-posture` does.
2. **Every one of the voice's 171 old rules is accounted for** in [brain-v3-mind-checklist.md](brain-v3-mind-checklist.md): a test the mind passes, one of the twelve kept in code, or dropped with a reason. Each rule's end is in draft #11930.
3. **The A/B bench on the main test lamp:** today's build against Brain v3, with the real voice, including what each answer said. The rig's recorder (`pai-bus record-all`) runs on the lamp, so nothing leaves it. The bench also covers the due reminder said once.

## Your first draft, in order

1. Read the contract and the owners page. Run the brain on the virtual lamp with the one command in [brain-v3-try.md](brain-v3-try.md).
2. Find your program's row in [brain-v3.md](brain-v3.md)'s programs table. What it reads and publishes there is the design. Where a link says "not yet", it is still to be built.
3. If a topic or a field you need isn't in the contract, ask on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) for a number and write its page.
4. Branch from `first/brain-v3`. Put the logic in a library with no bus, and keep the program thin, as `pai-posture` does. Test the detector alone, on a recording, and as a program on a bus of its own.
5. Add your lines to the four shared lists, and to the unit and the updater's lists if it runs on a lamp.
6. Open a pull request into `first/brain-v3`, wait for its checks, and post a READ ASK with the full commit on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006). Read one draft that isn't yours for each one you open.
