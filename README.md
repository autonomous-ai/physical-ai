<p align="center">
  <a href="https://www.autonomous.ai/lamp-hackathon"><img src="robots/lamp/images/hackathon-banner.webp" alt="#1 Lamp Hackathon: win a real Lamp" width="100%"></a>
</p>

> **Hack a robot & win a real robot ($1,000 value).** We're running an online hackathon for Lamp, our little robot, from Dec 26 to Jan 10. No Lamp needed. You'll build in the Lamp Simulator. **[Sign up](https://www.autonomous.ai/lamp-hackathon)** · **[How it works](#the-hackathon)**

---

https://github.com/user-attachments/assets/c3d3083c-ef1f-4012-be53-89b2b9959f87

AI agents have a mind but no body. Robots have a body but no mind.

**PhysicalAI** is the open-source operating system that brings them together. **Give any agent a body**: eyes, ears, voice, and joints. **Give any robot a mind**: it sees, hears, talks, thinks, and acts.

Welcome to the age of agentic robotics.

Our first robot is Lamp, a desk lamp that looks up when you say its name. You don't need one to start. A virtual Lamp runs on your computer.

<p><b>Supported agents</b> · <a href="agents">Bring your own</a></p>
<p>
  <a href="https://claude.com/claude-code"><img src="sdk/media/cards/agent-claude-code.webp" alt="Claude Code" width="24%"></a>
  <a href="https://github.com/openai/codex"><img src="sdk/media/cards/agent-codex.webp" alt="Codex" width="24%"></a>
  <a href="https://github.com/openclaw/openclaw"><img src="sdk/media/cards/agent-openclaw.webp" alt="OpenClaw" width="24%"></a>
  <a href="https://nousresearch.com"><img src="sdk/media/cards/agent-hermes.webp" alt="Hermes" width="24%"></a>
</p>

<p><b>Supported robots</b> · <a href="robots/_template">Bring your own</a></p>
<p>
  <a href="robots/lamp"><img src="sdk/media/cards/robot-lamp.webp" alt="Lamp, a white desk lamp on a jointed arm" width="24%"></a>
  <a href="https://autonomous.ai/intern"><img src="sdk/media/cards/robot-intern.webp" alt="Intern, a black pyramid with a glowing tip" width="24%"></a>
  <a href="robots/reachy-mini"><img src="sdk/media/cards/robot-reachy-mini.webp" alt="Reachy Mini, a small white robot with two antennas" width="24%"></a>
  <a href="robots/unitree-go2w"><img src="sdk/media/cards/robot-go2-w.webp" alt="Unitree Go2-W, a four-legged robot on wheels" width="24%"></a>
</p>

**On this page:** [How it works](#how-it-works) · [Get started](#get-started) · [Build something of your own](#build-something-of-your-own) · [The hackathon](#the-hackathon) · [Contribute](#contribute)

## How it works

A friend walks into your room. You notice them. You remember they've been travelling. You look up, smile, and ask how the trip was. Then you watch their face to see if it was the right thing to say.

A robot running PhysicalAI works the same way, in five layers:

```text
  1  ROBOT       a camera, microphones, touch, motors, a light
        │  pictures and sound
        ▼
  2  SENSES      "there's a face"   "someone clapped"   "Hey Lamp"
        │  facts
        ▼
  3  KNOWLEDGE   what's happening now, and what it remembers    ◀──┐
        │  one shared picture                                      │
        ▼                                                          │ what it did,
  4  BRAIN       reflexes   ·   quick thinking   ·   slow thinking │ and how it went
        │  "nod", "say hello"                                      │
        ▼                                                          │
  5  ACTIONS     the body, the light and the voice  ───────────────┘
```

**Senses only report.** They say "a face, on the left". They never decide what to do about it.

**Knowledge joins the facts together.** Everything the senses notice becomes one picture of right now. Beside it is a memory of people and days gone by. Every part of the brain looks at the same picture, so they don't disagree about whether you're in the room.

**The brain works at three speeds:**

- **Reflexes** are instant and need no internet. Lamp looks up when it hears its name.
- **Quick thinking** takes a second or two. A fast model talks with you and picks small actions.
- **Slow thinking** takes minutes. An agent, such as Claude Code or Codex, does a longer task and reports back.

**Actions carry it out,** within what the motors can safely do. Then they report what happened, so the robot knows what it just did.

**Models do the seeing, hearing and thinking.** Small ones run on the robot. Bigger ones run on servers.

**We don't write a rule for every situation.** Only reflexes and safety are programmed. Everything else is for the brain to judge, because a rule that's right in one room is wrong in the next.

### How the parts talk

Each layer is made of small programs with one job each. If the one that sees crashes, the robot can still hear you. They don't reach inside each other. They send messages, in two ways:

- A **topic** is news. The eyes announce "someone is here" on a topic called `room/presence`. Any program can listen. The eyes don't know or care who does.
- A **service** is a request. Your program asks the voice to say "Hi" and waits to hear that it was said.

Your own program is one more small program. It listens to topics and asks for services, just like the ones we wrote.

This is the design we're building towards. [The architecture page](ARCHITECTURE.md) shows all of it in one drawing.

<a id="1-set-up"></a>

## Get started

You'll make a robot, say hello through it, and then write a reflex: when someone arrives, the robot nods. It's only a few lines, and the first version will be wrong in an interesting way. Give it half an hour, and type the code yourself.

### Make a robot

You need Python 3.10 to 3.13, ideally in a [virtual environment](sdk/guide/python-setup.md).

```sh
pip install physical-ai-sdk
pai robot new lamp my-lamp         # a virtual lamp, on your computer
pai robot use my-lamp              # every command now talks to it
pai env open home-office-night     # puts it on a desk, and shows it
```

Your browser shows the lamp on a desk at night. If it doesn't open by itself, open the address after `Viewer:`. A folder called `home-office-night` appears too. Leave it for now.

### Write your first program

You can talk to the robot from the terminal:

```sh
pai say "Hello, world"
```

Or from a program. In Python, save this as `hello.py` and run `python hello.py`:

```python
import pai

robot = pai.connect()              # the robot you chose
robot.say("Hello, world")
robot.gesture("nod")
```

<details>
<summary>The same in JavaScript</summary>

You need Node.js 22 or newer. Run `npm install @autonomous-ai/physical-ai`, save this as `hello.mjs` and run `node hello.mjs`:

```js
import * as pai from "@autonomous-ai/physical-ai";

const robot = await pai.connect();
await robot.say("Hello, world");
await robot.gesture("nod");
robot.close();
```

</details>

### Watch what it notices

Before you write anything bigger, listen in. Leave this running in a terminal of its own:

```sh
pai topic sub room/presence
```

A message arrives about twice a second, even though nothing in the room has changed:

```text
someone: true
nobody_s: 0
by: face
```

`someone` says whether anyone is there. `nobody_s` says for how many seconds nobody has been. To see everything else the robot can tell you, run `pai topic ls`.

### Write a reflex

Save this as `reflex.py`:

```python
import pai

robot = pai.connect()

for message in pai.listen("room/presence"):
    if message["someone"]:
        robot.gesture("nod")
```

**Before you run it, write down what you think the robot will do.** Then run `python reflex.py`.

Watch its head, and the small **See** picture, which shows what the lamp sees. It nods. Then it nods again, and it won't stop. Press Ctrl-C and look at those messages once more. Why does it happen?

### Fix it

The topic tells you how things *are*, again and again. You wanted to know when something *changed*. Try to fix the program yourself before you open this.

<details>
<summary>One way to fix it</summary>

```python
import pai

robot = pai.connect()
was_here = None                    # we don't know yet

for message in pai.listen("room/presence"):
    here = message["someone"]
    if here and was_here is False:
        robot.gesture("nod")
    was_here = here
```

</details>

In the virtual room someone is always there, so play the part of the eyes yourself. With your program running, send these from another terminal. The person leaves, then comes back:

```sh
pai topic pub room/presence '{"someone": false, "nobody_s": 90}'
pai topic pub room/presence '{"someone": true, "nobody_s": 0}'
```

One nod. Only do this with a virtual robot. A real one has its own eyes.

### Break it again

Each of these teaches something you'll need later. Guess first, then try.

1. Start `was_here` as `False` instead of `None`. What changes when the program starts, and would you want that in your home?
2. Run `pai topic sub body/gesture` while it nods. How does the robot say that a nod has begun, and that it's over?
3. Someone turns away for two seconds and turns back. Should the robot greet them again? Use `nobody_s` to decide.
4. Add `robot.say("Welcome back")` after the nod. Then put it before the nod. Which feels more alive?

You now know the pattern behind most of what runs on the robot. The [tutorials](sdk/guide/tutorials/README.md) continue from here.

## Build something of your own

There are five things you can build. Start near the top if you're new.

| You want to | You build | You'll learn | Start here |
|---|---|---|---|
| React to the room | A **program** | Topics, services and timing | [Tutorials](sdk/guide/tutorials/README.md) |
| Give the robot a habit, without code | A **skill** | When a robot should act, and when it should leave people alone | [Physical Skills](#part-2-physical-skills) |
| Make a place to practise in | An **environment** | How to test behaviour and score it fairly | [Create an environment](sdk/guide/create-environment.md) |
| Bring a different AI | An **agent** | How long tasks start, report and stop | [Agents](agents/README.md) |
| Bring a different body | A **robot** | Motors, limits and safety | [Porting guide](os/docs/porting.md) |

No idea yet? Here are [20 things to build](sdk/guide/ideas.md), from a magic 8-ball to two lamps that call each other.

<a id="part-2-physical-skills"></a>

### Physical Skills

A skill is two small text files. One says what it does, and the other says when it starts. *A sip of water*, for example, starts when someone has sat a long while without a drink: the lamp turns to them, its light breathes a slow, cool blue, and it says one short, friendly line. Read [its files](skills/sip-of-water/), then [write your first one](sdk/guide/tutorials/skills/02-first-skill.md).

Skills need a real robot or the [full virtual lamp](os/crates/sim/README.md#without-a-build-or-docker). The virtual lamp from `pai robot new` can check and store a skill, but it can't run one yet.

<a id="part-4-build-full-programs"></a>

### Full programs

The [examples](sdk/examples/README.md) go from a [nod when you sit down](sdk/examples/hello-nod/README.md) to a [focus timer](sdk/examples/focus-buddy/README.md) that runs all day. Read one, change one thing, and see if you guessed the result.

You can also write in [JavaScript](sdk/js/README.md) or in [any language](sdk/reference/wire.md) that speaks WebSocket.

<a id="deploy-on-your-robot"></a>

### Put it on the robot

While you're building, your program runs on your laptop and talks to the robot over Wi-Fi. When it's ready, send it over. It then runs without your laptop.

```sh
pai program deploy reflex.py
pai program logs reflex
pai program stop reflex
```

With a real robot, first choose it by its network name, such as `pai robot use lamp-1a2b`. That adds it too. Use a network you trust: anyone on it can control the robot.

https://github.com/user-attachments/assets/08a8f109-a165-4604-be5f-39e5ec9e8d11

## The hackathon

The hackathon is a good reason to learn all this. You write a program for a room full of people, watch how they react, and work out what to change. **It runs from Dec 26 to Jan 10 (PST), and the highest total wins a real Lamp.**

There are two ways to take part. You can **play a room**, or **make one for others to play**.

### Play a room

Start with FILAMENT, a club where your robot is the DJ:

```sh
pai env open dj-club
cd dj-club
```

1. **Read `PROBLEM.md`.** It says what the night asks of you. `TOPICS.md` lists every message in the room.
2. **Read `main.py` before you change it.** It plays the songs in order and pays no attention to the dancers. That's your first problem.
3. **Change one thing, and guess what it will do.** Then run `pai env test` and watch the whole night.
4. **When the guess is wrong, find out why.** That's where the points are.

When you're ready for an official run, run `pai login`, then `pai env submit` inside the `dj-club` folder. It sends in your program. Keep secrets out of it. Your terminal gives you a link, not a score: you watch your run first, and then the site shows how it did.

FILAMENT is one of the rooms that count for your total:

| Room | Open it |
|---|---|
| FILAMENT | `pai env open dj-club` |
| A day with Margaret | `pai env open a-day-with-margaret --trust` |
| Home Gym | `pai env open my-home-gym --trust` |
| Shadow Story | `pai env open shadow-theatre --trust` |
| Undertow | `pai env open undertow --trust` |
| Night Hatch | `pai env open night-hatch --trust` |

**Have Chrome ready for every room but FILAMENT.** `--trust` lets a room's own code run on your computer. Run `cd ..` before you open another room. More rooms can open until the hackathon ends: [robot.autonomous.ai](https://robot.autonomous.ai) has them all, with the rules and the leaderboard.

**Can I use a coding agent?** Yes. But an agent can only fix what you can describe. People who watch their runs and know what `music/now` tells them ask better questions. Do the half hour above by hand first.

### Make a room for others

You can also build an environment of your own and publish it, so that everyone else can try to solve it. Think of a moment where a robot could help, or could easily get it wrong: a shy guest at a party, a child who won't go to bed, a shop at closing time. Then, outside the `dj-club` folder:

```sh
pai env new my-room
pai env open my-room
```

This makes two folders. `environments/my-room/` is the room itself, and `my-room/` is where you play it, like anyone else would.

1. **Decide what doing well means.** Write the problem and its goals in `challenge.json`. This is the hard part. If you can't say what a good evening looks like, no robot can aim for it.
2. **Bring it to life.** The people and what they do are in `scene.json`. The furniture is in `room/my-room.ts`.
3. **Prove that it's fair.** Write a good program and a weak one in `examples/`. Then run the check below. If the weak one does as well as the good one, your goals are measuring the wrong thing.
4. **Give it to a friend** before you publish it. They'll do something you never thought of.

```sh
pai env check environments/my-room --require-score
pai env submit environments/my-room --dry-run      # see what would be sent
pai login
pai env submit environments/my-room                # publish it
```

The site checks your room and tells you what to fix. At first only you can see it. Once our team approves it, anyone can play it, and it gets its own leaderboard with your name on the room.

Rooms made by the community are for fun. They don't add to your hackathon total. But making one teaches you more than playing ten, and a good one lives on after the hackathon. The [environment guide](sdk/guide/create-environment.md) has the details, and [Discussions](https://github.com/autonomous-ai/physical-ai/discussions) is the place to invite people to play yours.

### After the hackathon

The rooms stay open, and so does the project. Many of the best things to work on are the ones you'll have been annoyed by.

## Contribute

PhysicalAI is young, and there's a lot to do. A first contribution can be small: a skill, an example, a room, or a page that confused you.

- **[How to contribute](CONTRIBUTING.md)** takes you from an idea to a merged change.
- **Brain v3, the robot's next brain,** is being built on its own branch, `first/brain-v3`. **[Start here](https://github.com/autonomous-ai/physical-ai/blob/first/brain-v3/os/docs/brain-v3-start.md)** to run it, put it on your lamp, and build with us.
- **[Discussions](https://github.com/autonomous-ai/physical-ai/discussions)** is where people ask questions, show what they made and argue about how a lamp should behave.
- **Something broken?** [Open an issue](https://github.com/autonomous-ai/physical-ai/issues). For a security problem, [report it privately](.github/SECURITY.md).

### Find your way around

| Folder | What's in it |
|---|---|
| [`sdk/`](sdk/README.md) | The `pai` command, the Python and JavaScript libraries, tutorials and examples |
| [`environments/`](environments/README.md) | The rooms you practise in |
| [`skills/`](skills/) | The skills that come with the robot. Good short reading. |
| [`os/`](os/README.md) | What runs on the robot, in Rust: voice, vision, motion and light |
| [`robots/`](robots/) | One folder for each kind of robot |
| [`agents/`](agents/README.md) | How AI agents connect |
| [`models/`](models/) | Small models that run on the robot, and how they were trained |

**Look something up:** [key concepts](sdk/guide/concepts.md) · [`pai` commands](sdk/guide/cli.md) · [Python](sdk/python/README.md) · [topics and services](sdk/reference/README.md) · [notes for coding agents](sdk/AGENTS.md)

PhysicalAI is open source under the [Apache 2.0 license](LICENSE).
