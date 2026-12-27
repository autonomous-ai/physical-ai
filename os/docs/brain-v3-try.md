# Brain v3: try it on the virtual lamp

One command, five things to try, and what to look for. New here? Begin with [brain-v3-start.md](brain-v3-start.md). The shapes on the bus are in [brain-v3-contract.md](brain-v3-contract.md), and the scenes the team checks are in [brain-v3-acceptance.md](brain-v3-acceptance.md).

It runs from `first/brain-v3`, not from `main`. Nothing here reaches a customer.

## The one command

From the repository root, on a Mac (Docker Desktop) or a Linux computer:

```sh
os/tools/virtual-lamp-docker.sh --build --brain
```

`--build` builds the image from this checkout (20 to 25 minutes the first time, a few minutes after that). `--brain` starts the thinking and the talking beside the lamp. The rest runs on every virtual lamp. Open the page it prints. To speak to the lamp with the real voice, stop it, set the team's relay key once (`os/tools/virtual-lamp-docker.sh keys set relay`), and start it again with `--brain` alone. Wear headphones the first time.

Without Docker, on a computer with Rust (Linux or macOS), the brain's programs with a stand-in for the voice:

```sh
os/tools/program-pages/alone.sh pai-act pai-attention pai-expression pai-gate pai-light pai-mind pai-posture \
  pai-thought pai-world pai-controls pai-memory pai-schedule pai-skills
```

It builds them, starts them, and prints the bus and where `pai-bus` is; `pai-sim` lies in the same folder. Name fewer and only those run. Ctrl-C ends it.

### What runs

| Program | What it does |
|---|---|
| `pai-hear`, `pai-speak`, `pai-sound` | the ears for words, the voice and the loudspeaker. In the container with the relay key; without it a stand-in takes their place |
| `pai-world` | the picture of now: who is there, what was said, and the lamp itself |
| `pai-thought` | the thinking: a step at a time, all day, each ending in what it wishes to do |
| `pai-mind` | was that line for the lamp? And every word it says |
| `pai-act` | gives each wish its turn, and tells how it ended |
| `pai-gate` | what holds the lamp: a closed slide, a mute, "stop" |
| `pai-attention`, `pai-expression` | where it looks; its idle life and its feelings |
| `pai-posture`, `pai-light`, `pai-body` | standing or folded; the ring; the arm |
| `pai-memory`, `pai-schedule`, `pai-skills`, `pai-controls` | what it knows; what is due; its habits; the touch pads |

Each program starts only if its binary is beside `pai-sim`. If one is missing, the start says so in one line and the lamp runs without it.

**The model.** With the relay key or your own keys the lamp thinks and talks with the real models. With no key, `pai-mind` has a scripted one ([desk.json](../crates/model-standin/scripts/desk.json)): it knows a timer and asks you to say anything else again. Without Docker, every request it made is in `brain/model.asked.jsonl` in the lamp's folder, and `--mind-script FILE` takes a script of your own ([the format](../crates/model-standin/README.md)).

### How a line reaches the mind

- **With the relay key,** the lamp hears you through the page's microphone. `pai-hear` says each line on `hearing/line`.
- **With no key,** `sim hear "..."` or the page's phrase box puts a line there.

`pai-mind` says on `call/verdict` whether it was for the lamp, and answers one that was. The start prints the bus: watch it with `pai-bus tap world/state --root BUS`, in the container with `docker exec lampos-virtual` in front.

## Five minutes: what to try

With the relay key, say each line to the page. With no key send it with `os/tools/virtual-lamp-docker.sh sim hear "..."`; then only the start of 1, and 4, show something.

1. **A timer.** "Hey Lamp, set a timer for one minute."
   *Look for:* an answer at once, and a minute later it tells you, once. Talk while it is due: it waits for a pause.
2. **It knows its own body.** "Hey Lamp, are you standing?", now and again when the page shows it folded.
   *Look for:* two true answers. `body/posture` agrees with them.
3. **It knows what was said.** Tell it something, talk of something else, and ask about the first thing.
4. **Leave and come back.** `sim people 0`, half a minute, `sim people 1`.
   *Look for:* `world/events` says that somebody went and came. With a key, it may greet you, once, and never while you speak.
5. **Why did it do that?** Pick anything it did and follow it back.
   *Look for:* one end on `act/progress`. Its `cause` leads to a line that was heard (`mind/decision`) or to a step of its thinking (`thought/step`).

## What to look for, in short

- **It answers** what is said to it, with the first word in about two seconds with the real voice, and lets people talk to each other.
- **It tells the truth about itself.** What it says it did, it did.
- **What it owes you is never lost,** and never told twice.
- **It looks alive.** Small and natural when nobody asked for anything.

Something wrong? Write on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) what you did, what you expected and what happened, with the lines from `pai-bus tap` that show it. **Never a person's words:** `hearing/line`, `voice/line`, `world/state` and `thought/step` can carry them, so read before you paste.
