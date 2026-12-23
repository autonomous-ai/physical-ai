# Brain v3: try the first loop

Five minutes with the first working loop of [Brain v3](brain-v3.md) on the virtual lamp: one command, what to try, and what to look for. What the loop is meant to do is in [brain-v3-mvp.md](brain-v3-mvp.md). The shapes on the bus are in [brain-v3-contract.md](brain-v3-contract.md). The scenes the team checks on Monday are in [brain-v3-acceptance.md](brain-v3-acceptance.md).

It runs from `first/brain-v3`, never from `main`. It is not the product. Nothing here reaches a customer.

## The one command

From the repository root, on a Mac (Docker Desktop) or a Linux computer:

```sh
os/tools/virtual-lamp-docker.sh --build --brain
```

`--build` builds the image from this checkout (20 to 25 minutes the first time, a few minutes after that). `--brain` starts `pai-mind` beside the lamp and hands it the voice's lines. The rest of Brain v3 runs on every virtual lamp. Open the page it prints. To speak to the lamp with the real voice, set the team's relay key once before you start: `os/tools/virtual-lamp-docker.sh keys set relay`. Wear headphones the first time.

Without Docker, on a computer with Rust (Linux or macOS):

```sh
cd os
cargo build --locked -p pai-sim -p pai-body -p pai-control -p pai-controls -p pai-skills -p pai-actions -p pai-expression \
  -p pai-world -p pai-posture -p pai-gate -p pai-attention -p pai-mind -p pai-mood -p pai-choice -p pai-memory -p lamp-bridge
mkdir -p -m 700 ~/.lampsim
target/debug/pai-sim run ~/.lampsim/brain --kit --full --brain
```

### What runs

| Program | What it does in the loop | How it is started |
|---|---|---|
| `pai-world` | The world view. It now holds the lamp itself: its posture, what it is doing and how its last act went | On every virtual lamp, `--brain` or not |
| `pai-posture` | Turns the body's joint angles into folded or standing (`body/posture`) | On every virtual lamp, as its unit does |
| `pai-choice`, the choice | Lets an impulse (a due reminder, the hello, the lamp's own needs from `pai-mood`) through at an opening | With `--full` (or in the container), as its unit does: `--zone system --bus-root BUS`, on the scene's clock on a scene. `--brain` without `--full` has no choice, so nothing the lamp would start by itself goes |
| `pai-gate` | The hard stops: `gate/senses` shuts for a closed slide (or one it can't read), and `gate/hold` holds the lamp's own acts while it sleeps | On every virtual lamp, as its unit does |
| `pai-attention` | One focus, where the lamp looks: `attention/focus`, from the faces, its name heard and the world view | On every virtual lamp, as its unit does |
| `pai-mind` | Takes a heard line, reads the world view and memory, makes one model call and streams the answer back. Its rules are checked in code before each act: a stop or a newer line ends the acts, `gate/hold` holds them, and only the lamp's own settings are offered | Only with `--brain`: `--bus-root BUS --listen ADDR --second-config FILE`, as its unit does. ADDR is a free loopback port of this lamp's own, printed at start (or `--mind-listen`) |
| `pai-mood` | Feelings and needs: `mood/state` with `needs: {company, rest, curiosity}`, and the lamp's own lean, look and line for company on `mood/impulses` | With `--brain`: `serve --zone system --bus-root BUS`, as its unit does, plus the sim's clock id |
| `pai-expression` | The listening signs (it reads the person's turn, `hearing/turn`) and the feeling in the head: glad lifts it a little, low lowers it | With `--kit`, or with `--brain` alone. The container runs its own |

Each program starts only if its binary is beside `pai-sim`. If one is missing, the start says so in one line and the lamp runs without it.

**The mind's model.** With the relay key, it is the voice's own fast model: `pai-mind` reads the voice's second-route settings and the voice's private copy of the key. With no key, it is the scripted model, so the answers come from a script and not from a real model. Use `--mind-script FILE` for a script of your own (the format is in `os/crates/model-standin/README.md`). Every request the mind made is in `DIR/brain/model.asked.jsonl`.

### How a line reaches the mind

- **With the relay key** (the real voice, `--real-voice=second`, which the container always asks for): the voice hears you through the page's microphone, and its chat route is the hand-over: `PAI_SECOND_CHAT=agent` with `PAI_SECOND_AGENT_URL=bus:mind/hear` (this lamp's mind, on this lamp's bus). Each final line goes to `pai-mind` by `mind/hear`, and its answer comes back by `mind/words` as it is written, and the voice speaks it. Speech to text and text to speech stay the relay's.
- **With no key** (the stand-in voice): each finished line on `voice/heard` is said on `hearing/line` with its words, and one that is called goes to `pai-mind` the same way, by `mind/hear` and `mind/words`. As with the real voice, a line is called by the lamp's name, a touch in the 10 s before it, or the 20 s after the lamp's own words; any other is heard and not answered. That covers `sim hear "..."` and the page's phrase box. A scene's `say` reaches the mind when the lamp runs on the scene's clock: make it first with `pai-sim scene-clock DIR`, then start `pai-sim run DIR --brain`, then play the scene with `pai-sim scene FILE DIR` (the acceptance's steps, [brain-v3-acceptance.md](brain-v3-acceptance.md)). The answer is then told as the voice tells a reply (`voice/said`, then `voice/line`), and `pai-world` writes the voice's outcome. The answer is spoken once it is whole. The start log gives the time to its first piece and to the whole.
- **On your own keys** (DeepSeek, Deepgram and a voice of your own), the voice keeps its own chat, because it refuses a local agent beside them. The start says so. Use the relay key to try the mind with the real voice.

The start prints one line with the bus to watch:

```
pai-sim: Brain v3: the voice hands its lines to pai-mind by bus:mind/hear; watch it with `pai-bus tap world/state --root BUS`
```

In the container, watch with `docker exec lampos-virtual pai-bus tap world/state --root BUS`, using the BUS from that line.

## Five minutes: what to try

With the relay key, say each line to the page and start it with "Hey Lamp". With no key, send the same words with `os/tools/virtual-lamp-docker.sh sim hear "..."`, or `pai-sim hear "..." ~/.lampsim/brain` without Docker. With no key the answers come from the script, so for steps 1 and 2 check the bus and `DIR/brain/model.asked.jsonl`: whether the world view reached the mind's request, not whether the words are true.

1. **A line, answered by the new mind (1 min).** Ask anything: "Hey Lamp, what's a good name for a cat?"
   *Look for:* an answer. `pai-mind`'s log shows the line it took and the model call. One `mind/decision` is on the bus, then one `robot/outcome` from the voice whose `cause` is that decision. A sign of listening comes within half a second, the first word at about two seconds, and never later than three.
2. **It knows its own body (1 min).** Ask "Are you standing?" right after an answer, while it is up. Then leave it alone until the page shows it folded down (about a minute with nothing to do), and ask again.
   *Look for:* two true answers, one standing and one folded. `pai-bus latest body/posture` and the `self.posture` field of `world/state` agree with the page.
3. **A reminder that waits for its moment (1 min).** "Remind me in one minute to stretch." When the minute is nearly up, keep talking to it.
   *Look for:* the reminder is not said over you. It comes at the next opening, once. On the bus: a `skills/impulses` entry of kind `owed`, a `policy/decisions` line `wait` while you speak, then `go`, then one `robot/outcome` with `outcome: did` and the impulse as its cause. The impulse is gone after that.
4. **Leave and come back (1 min).** Leave the camera's view and come back, or run `sim people 0`, wait 30 s, then `sim people 1`.
   *Look for:* `world/state.open` goes `away`, then `arrived`, then `settled`. One hello comes at `arrived` or `settled`, never while you speak, with one `policy/decisions` `go` for it.
5. **Why did it do that? (1 min).** Pick any act from the steps above and follow it back.
   *Look for:* every act has exactly one `robot/outcome`. Its `ask` and `cause` lead to the `policy/decisions` line or the `mind/decision` that started it, and that leads to the impulse or the heard line.

## Also running: what you can see of it today

- **Needs:** `pai-bus latest mood/state --root BUS` shows `needs`. `world/state`'s `self.needs` and `self.mood` show the same. Company builds over four waking hours and is met by a talk. A touch meets part of company and curiosity.
- **The lamp's own lean, look and line for company:** `pai-mood` raises them on `mood/impulses` once company is at least 0.75 and someone has been settled for 30 s. They reach the lamp only through the choice: `pai-bus tap policy/decisions --root BUS` shows each one let through or not, and why.
- **The feeling in the head:** with `pai-expression` running, a glad mood lifts and tilts the head a little while it rests or listens. A low one lowers it. While the lamp speaks the head holds it still.
- **The listening signs:** `pai-expression` reads `hearing/turn` and nods at your pause. The voice doesn't publish `hearing/turn` yet, so nothing shows until it does.
- **The gate:** `pai-bus latest gate/senses --root BUS`. The virtual lamp has no slide, so with `pai-controls` running it says open (`no_slide`). Without it, it says shut (`unknown`), and the choice holds every impulse with words.
- **Attention:** `pai-bus latest attention/focus --root BUS` says where the lamp would look.

## What to look for, in short

- **It answers.** Every line gets an answer from `pai-mind`, inside three seconds to the first word.
- **It tells the truth about itself.** Its posture, what it is doing and how its last act went come from `world/state`, not from a guess.
- **What it owes you is never lost.** A reminder waits for an opening, is said once, and is said in plain words if the mind is late.
- **One trace for every act.** Each act ends with one outcome that points back to its cause.
- **Words stay off the bus.** No contract topic carries what a person said, or a name.

Something wrong? Write on the Queue what you did, what you expected and what happened, with the relevant lines from `pai-bus tap`. Never post a person's words.

## Not in this loop yet

Every skill through the choice, needs, quick reactions, attention, the light and the gate as programs of their own, learning, and the comparisons on test lamps. [brain-v3-mvp.md](brain-v3-mvp.md) has the list, under "What it leaves for the days after".
