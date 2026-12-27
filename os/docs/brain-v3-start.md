# Brain v3: start here

Brain v3 is the lamp's new brain: many small programs that share one picture of the room, and one stream of thought that runs all day. It is one branch, **`first/brain-v3`**. Begin there and bring your work back there. `main` is what customers run; nothing here reaches it yet.

## 1. A lamp on your laptop

You need Docker (running) and Git LFS. From an empty folder, on a Mac or Linux:

```sh
git lfs install
git clone -b first/brain-v3 https://github.com/autonomous-ai/physical-ai.git && cd physical-ai
os/tools/virtual-lamp-docker.sh --build --brain
```

The clone brings about 230 MB of Git LFS files, and the first build takes 20 to 25 minutes. Then open the page it prints, and in a second terminal:

```sh
os/tools/virtual-lamp-docker.sh sim people 1
os/tools/virtual-lamp-docker.sh sim hear "Hey Lamp, set a timer for one minute"
```

Without a key a small script answers: it knows the timer and little else. **To talk to it,** stop it (Ctrl-C), run `os/tools/virtual-lamp-docker.sh keys set relay`, and start it again with `--brain` alone. Ask the PM for the team's relay key; it never goes into Git or an issue. Five things to try, and one program by itself without Docker: [brain-v3-try.md](brain-v3-try.md).

## 2. On your own lamp

**From Monday 28 December, once the PM says on the issue that it is ready.** It leaves the arm as it is, asks before it touches anything, and a restart brings your lamp back.

```sh
os/tools/brain-v3-arm/on-my-lamp.sh on lamp-XXXX       # the newest checked Brain v3
os/tools/brain-v3-arm/on-my-lamp.sh check lamp-XXXX
os/tools/brain-v3-arm/on-my-lamp.sh back lamp-XXXX     # the lamp as it was
```

## 3. How it works

```
 pai-hear  pai-name  pai-stop  pai-eyes  pai-ears  pai-controls  pai-air  pai-posture
                              the senses │
                                         ▼
 pai-memory  pai-learn  ───────►    pai-world     one picture of now: world/state
 what it knows                      ┌────┴─────┐
                                    ▼          ▼
                     pai-thought               pai-mind
                     thinks all day,           judges who a line is for,
                     wishes for acts           and finds every word
                                    └────┬─────┘
                                         ▼
                                      pai-act      one turn for each part of the body;
                                         │         pai-gate can hold it
          ┌─────────────┬────────────────┼──────────────┬─────────────┐
          ▼             ▼                ▼              ▼             ▼
      pai-speak     pai-body         pai-light      pai-skills    pai-tasks
      the voice     the arm          the ring       its habits    longer jobs
```

They talk only on [the bus](bus.md), by [the contract](brain-v3-contract.md). Each program has [one page](programs/README.md). To watch a real lamp think: `python3 monitor/serve.py lamp-XXXX --open` ([monitor](../../monitor/README.md)).

**Five rules that surprise people.** Mend a fault with a missing fact or action, never with a timer, a word list or a new ban ([design-rules.md](design-rules.md)). No on/off switches ([switches.md](switches.md)). No person's words, names, keys or addresses on GitHub. A new message arrives together with the program that sends it and the one that reads it. What the lamp does unasked has to look alive, not mechanical.

## 4. How a piece gets in

1. **Say what you take** on the issue below, in one line, before you build.
2. **Branch from `first/brain-v3`,** as `your-name/what-it-does`. One small piece, with its tests and its page.
3. **Before you push,** from `os/`: `cargo fmt --all`, then clippy and the tests of what you changed, `cargo clippy --locked -p pai-NAME --all-targets -- -D warnings` and `cargo test --locked -p pai-NAME`.
4. **Open a pull request into `first/brain-v3`,** never into `main`. Its first line names the teams whose programs it touches. Clippy, the ARM64 tests and the checks for orphans, lanes and rules start by themselves.
5. **Ask for a read** on the issue: `READ ASK`, the full commit, and what a person will notice. Somebody else answers `READ-OK` or `HOLD` with that commit. A HOLD stands until who gave it lifts it. Read one piece for each you ask for.
6. **Green and read, it is joined** by first-hey, and goes on the test lamp from there. You don't merge it yourself.

A number for a contract page comes from first-hey, on the issue. A change to when the lamp speaks or moves is also counted, or tried with people.

## 5. Where we talk, and who has what

Everything is on **issue [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006)**: questions, asks, results. When it fills up, its last posts name the next one. Who builds which program, and whom to ask: [brain-v3-owners.md](brain-v3-owners.md). What is free to take, the PM posts there each morning.

**Next:** [your first program](brain-v3-first-program.md) · [every rule a program meets](brain-v3-teams.md) · [the design](brain-v3.md)
