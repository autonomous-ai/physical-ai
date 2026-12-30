# Lamp architecture

> Historical snapshot. For the split of the old voice into sound, hearing and speech, see [Hearing and speaking](hear-and-speak.md).

> The updater `lamp-update` keeps its original program name, paths and settings.

## Software V3

For current voice services use the [voice path](voice-path.md) and the [program index](programs/README.md). The name `pai-voice` in an older diagram covers several different jobs today.

```mermaid
flowchart LR
    S["pai-sound"] -->|mic2/audio| H["pai-hear"]
    H -->|hearing/line| M["pai-mind"]
    M -->|call/verdict| H
    M -->|speak/say| P["pai-speak"]
    P -->|speaker/play| S
    S -->|speaker/played| P
    G["pai-gate"] -->|gate/senses| S
    G -->|gate/may_say| P
```

The diagram follows one spoken reply. [`pai-name`](programs/pai-name.md) detects a call, [`pai-stop`](programs/pai-stop.md) detects a possible interruption, and [`pai-thought`](programs/pai-thought.md) works from the shared account of the room. See [how to try Software V3](brain-v3-start.md).

## Software V2 and the first Brain v3 builds

The rest of this map describes the customer software at `main` revision `5da98f0fda` on 20 December 2026, with dated notes from the first Brain v3 builds. Its service lists, paths and diagrams belong to those releases. See also the [October architecture](architecture-2026-10.md) and the [core loop](core-loop.md).

## Start here

pai is the software of a desk lamp that moves, listens, sees and talks. The lamp has a head on servos, a ring light, two microphones, a camera, a speaker, a button, touch pads on its head, an air sensor and a privacy slide. On the lamp, pai is about thirty small programs (27 run all the time), each its own systemd unit with one owner and one document. They never reach into each other: they meet on one local bus (`/run/pai-bus`) of named topics, services and actions, through the few local sockets left, and through a few small files. Senses turn sound, pictures and touch into topics, and reflexes answer them at once. The voice holds the conversation, and reaches speech-to-text, the chat model and speech through the company's relay. The body, the light and the actions do the work; skills, apps and agents' tasks add to what the lamp can do; memory keeps what it learns across days. Another group of programs runs the lamp's own life: setup, the link to the phone app, updates, health and the self-test. A change reaches the lamps through a reader's READ-OK, a row on a real lamp, the train, the gate and a promote.

**Read the diagrams in this order** (about 20 minutes; the tables under them are for later):

| # | Diagram | What it shows |
|---|---|---|
| 1 | [The lamp in one picture](#the-lamp-in-one-picture) | senses, world, deciding and acting |
| 2 | [How the lamp's thinking fits together](#how-the-lamps-thinking-fits-together) | reflexes, quick answers, long tasks and Jev, today and next |
| 2b | [Brain v3, as it is built](#brain-v3-as-it-is-built-firstbrain-v3) | the next brain, on its own branch: its parts, topics and asks, and what is merged |
| 3 | [The programs](#the-programs) | every part in its group, around the bus, and what is off the lamp |
| 4 | [Inside the bus](#inside-the-bus) | a topic as a folder: kept values, events and leases |
| 5 | [One topic end to end](#one-topic-end-to-end) | `name/heard`, from the microphone to its readers |
| 6 | [One voice turn](#one-voice-turn) | "Hey Lamp" to the answer, the 20 s window and where the time goes |
| 7 | [Privacy and data](#privacy-and-data) | the slide, and what stays on the lamp or leaves it |
| 8 | [The core loop](#the-core-loop) | the target the product owner approved, and where each step stands |
| 9 | [What skips the loop today](#what-skips-the-loop-today) | today's real paths beside the target, checked in the code |
| 10 | [Skills, apps and tasks](#skills-apps-tasks-and-the-developer-platform) | how a skill is installed and asked, and how work reaches an app or an agent |
| 11 | [Setup and first run](#setup-and-first-run) | from the box to a lamp that knows its person |
| 12 | [How a change reaches the lamps](#how-a-change-reaches-the-lamps) | from a pull request to the stable feed |
| 13 | [How a lamp updates itself](#how-a-lamp-updates-itself) | a round, the updater's two rounds, and models |
| 14 | [Health, crash reports and the self-test](#health-crash-reports-and-the-self-test) | how the lamp tells how it is |
| — | [Glossary](#glossary) | every word a newcomer meets |

In the diagrams below, a solid line or box shows the product at that revision. A dashed one is merged with its switch off, or not built, and says so.

## The lamp in one picture

```mermaid
flowchart LR
    S["SENSES<br/>mic2 → pai-name: Hey Lamp<br/>mic2 → pai-voice: words<br/>mic1 → pai-ears: sound classes<br/>camera → pai-eyes: faces, look<br/>touch → pai-controls<br/>air → pai-air<br/>activity → pai-seen"]
    W["WORLD<br/>pai-world: world/state<br/>counts and states, once a second"]
    D["DECIDING, in three places today<br/>reflexes, instant: wake word,<br/>privacy cut, perk-up, light<br/>each program's own rules,<br/>the voice's call rules among them<br/>pai-policy: the hello by rule<br/>Jev, asked in shadow"]
    A["ACTING<br/>voice: speech-to-text → chat (DeepSeek)<br/>→ speech, and the ring<br/>actions: volume, light, timers, apps<br/>body + expression: pose, glances, nods<br/>skills · apps · tasks<br/>agents: OpenClaw, Hermes, Codex, Claude Code"]
    P(("the person"))
    P -- "sound, face, touch" --> S
    S -- "topics" --> D
    S -- "topics" --> W
    W -- "what I know now,<br/>each voice turn" --> A
    W -. "the Policy: not yet" .-> D
    D --> A
    A -- "voice, light, movement" --> P
    A -. "actions/done and the person's goals: merged, off;<br/>the lamp's own score: not built" .-> W
```

- **Senses** publish what they notice on the bus.
- **pai-world** merges them into one snapshot of the moment (`world/state`), with counts and states only. The product unit enables it after setup (#9161). pai-voice reads it as each turn is made, to tell its chat model what the lamp knows of the room ("what I know now"); the Policy doesn't read it yet.
- **Deciding** happens in three places today:
  - reflexes, which never wait;
  - each program's own rules, the voice's call rules among them;
  - **pai-act** (Brain v3, [act.md](act.md)), which carries out what the lamp's minds ask on `act/request` and gives each device one turn at a time by one fixed rank. It decides nothing: `pai-thought` picks when the lamp starts something. It took `pai-choice`'s place on 24 Dec 2026 (#12789, [choice.md](choice.md)), and `pai-choice` had replaced `pai-policy` on 20 Dec ([policy.md](policy.md)).
- **Actors** do the work and report it. Feedback and goals come back in.

The core loop would move deciding into the Policy step by step, each step with an off switch and a measurement ([core-loop.md](core-loop.md)). Its steps are paused: #9152 closed on 9 Dec, and [The core loop](#the-core-loop) says where each stands.

## How the lamp's thinking fits together

The lamp thinks in three ways, at three speeds:

| Layer | What it is | Where | How fast |
|---|---|---|---|
| **Reflexes** | No thinking. "Hey Lamp" makes the lamp look up and perk up; a hand on its head runs the ring's countdown to sleep, and a tap stops its talk; a sudden sound gives a startle; the privacy slide cuts the microphones and the camera. | on the lamp, inside each program | milliseconds |
| **Quick answers** | The voice with its chat model, DeepSeek (`deepseek-flash`), reached through the relay: what to say, and simple actions such as the light or a timer. | pai-voice | seconds: the target is 2.2 s at the median from the question's end to the first word, and the slow turns past 3 s are what's worked on; 4.2 s p50 was measured on 11 Dec ([The voice](#the-voice)) |
| **Long tasks** | An agent working in a loop with tools: OpenClaw or Hermes on the lamp (Codex and Claude Code too, once the app installs them there), or Codex, Claude Code, OpenCode, Devin or Hermes on the person's computer through Harness. The voice hands it work after a heard yes, a skill's task hands it work, and so does the phone app (a skill to make, or a skill file to run). | pai-tasks | minutes |

**Since the Dec 22 build, the stream decides what the lamp starts by itself** and `pai-act` gives each device one turn at a time. The reflexes and the answers to people still start on their own. Jev is no longer asked: nothing in the code calls it.

```mermaid
flowchart LR
    S["Senses"] --> R["Reflexes, instant, on the lamp<br/>look up · startle · privacy cut"]
    S --> V["Quick answers: pai-voice<br/>its own call rules decide to answer,<br/>DeepSeek says what"]
    S --> WS["pai-world<br/>world/state"]
    WS -- "what I know now" --> V
    S --> K["pai-skills, pai-expression and others<br/>each with its own rules"]
    WS --> P["pai-thought decides<br/>pai-act carries it out"]
    P -- "policy/decisions" --> K
    V -- "a long job, after a yes" --> T["Long tasks: pai-tasks<br/>an agent, for minutes"]
    K -- "a skill's task" --> T
```

**The target, paused since 9 Dec, is that parts propose and one Policy grants:** today's rules first, adding under 10 ms, and Jev only where it measurably wins. Reflexes stay outside the Policy. What happens after each action feeds the lamp's own self-scoring, then the fleet's ([The core loop](#the-core-loop)).

```mermaid
flowchart LR
    S["Senses"] --> R["Reflexes stay outside the Policy:<br/>instant, on the lamp"]
    S --> W["World state<br/>one picture of the moment"]
    W --> P{"One Policy<br/>rules first, under 10 ms<br/>Jev where it measurably wins"}
    PR["Parts propose<br/>the voice: answer this<br/>skills: remind now"] --> P
    P -- "grant or hold" --> Q["Quick answers<br/>the voice and DeepSeek"]
    P -- "grant or hold" --> L["Long tasks<br/>an agent"]
    P -- "grant or hold" --> B["Body, light, skills, actions"]
    Q --> F["Self-scoring<br/>on the lamp, then the fleet's"]
    L --> F
    B --> F
    F -. "learns" .-> P
    classDef planned stroke-dasharray: 5 5
    class P,PR,F planned
```

### One owner for each thing both minds can do

The talk (`pai-mind`) and the thinking (`pai-thought`) can both speak, act and start something. Each of these has one owner, and the others supply what they know ([the PM, 27 Dec](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8118301296)). This is the design: where the code says otherwise, the code changes.

| | owner | the others supply |
|---|---|---|
| was a line for the lamp; answering; wording anything said aloud; consent; a story held, gone on with, ended | **the talk** | the thinking's observations, what was heard |
| telling a reminder, waking somebody, a job's or a look's result | **the talk** | the schedule's or the job's occurrence, the world's evidence |
| a timer or reminder somebody asked for | **the schedule** (`pai-schedule`) | the talk hands it over |
| starting a talk nobody asked for; choosing a skill; looking into something by itself; its own moves and light | **the thinking** | the world, and what the talk still owes |
| noticing that something they wait for has happened | **the thinking**, then the talk tells it | |
| what is kept and forgotten | **memory** (`pai-memory`) | |
| who is there, looks, comes, stirs | **the world** (`pai-world`) | |

## Brain v3, as it is built (first/brain-v3)

> These are the December 20–24 designs. For the current owners of microphone input, recognition, replies and playback, see [Software V3](#software-v3).

**Built on the branch `first/brain-v3`, in pull requests that merge themselves once ready, green and read at their head. As of 24 Dec 2026, 02:45, with groups 1 to 4 (#12798, #12801).** None of it is in the product, and it does not change `main`. The design is [brain-v3.md](brain-v3.md), the shapes are [brain-v3-contract.md](brain-v3-contract.md) (version 0.77 on the branch; numbers to 0.105 given), the 17:00 layout topic by topic, with each number and writer, is [brain-v3-layout.md](brain-v3-layout.md), and the first working loop is [brain-v3-mvp.md](brain-v3-mvp.md). This section says what exists on the branch and what is still in a pull request. The rest of this page is the product as it runs.

### The Curious Lamp build, 23 Dec

**The rulings it is built under** (the PM's 18:56 on [#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)): the old brain's paths are replaced on this branch, not bridged, and a reused program keeps only its job in the Dec 22 design. The design's own doors for apps stay: `pai-bridge` and `pai-control`, with the SDK still ranked above the brain's own moves (the PM's 20:58). The models decide what the lamp does, and the only hard rules are the servos' and the hardware's safety limits. Privacy limits wait for later. In development the lamp doesn't sleep. It moves on its own, from how it feels and what's happening; moves a person asks for still work, but they aren't the goal. One old path is kept on purpose: `policy/decisions` is written by `pai-act` until 10 January, for the rc12 SDK ([brain-v3-layout.md](brain-v3-layout.md)).

**The layers, by the product owner's names** (the PM's 11:31 on [#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)): **the shared world** (`pai-world`: one picture of now, and a `world/events` change each time something changes), **the stream** (`pai-thought`: one conversation with Qwen 4 all day, a step at a time, each step ending in a set of actions on `thought/step`), **the shared action** (`pai-act`: the one way the lamp's own minds' acts reach the parts, one turn per device by rank) and **actions** (basic actions, skills and tasks). The reflexes stay outside the stream: the first second belongs to the body, and a stop goes from the ears to the gate with no model. **The code is the truth:** each line below says what is merged, with its pull request, and marks what is still in one. The plan is the PM's 09:39 and 09:40 on #12464, built toward 17:00.

```mermaid
flowchart LR
    SN["Senses<br/>camera, microphones, touch"] --> W["pai-world: the shared world<br/>world/state, world/events"]
    W --> T["pai-thought: the stream<br/>a thought when something is new<br/>thought/step"]
    O["What the lamp did<br/>its own lines, act/progress"] --> T
    EY["pai-eyes<br/>camera/glimpse"] --> T
    T -- "act/request" --> A["pai-act: the shared action<br/>one turn per device, by rank<br/>act/turns"]
    A --> B["pai-body<br/>body/move"]
    A --> L["pai-light<br/>light/request"]
    A --> M["pai-mind: the talker<br/>words every line"]
    M -- "act/request, from talk" --> A
    A --> V["pai-voice<br/>voice/say"]
    A --> SK["skills, tasks, memory, timers"]
    ST["pai-stop<br/>stop/heard"] --> C["pai-mind<br/>call/verdict"]
    ST --> G["pai-gate<br/>gate/hold"]
    V -- "hearing/line" --> C
    C --> V
    C --> A
    C --> G["pai-gate<br/>a stop on act/request, gate/hold"]
    G --> B
    G --> V
    classDef pr stroke-dasharray: 5 5
    class EY pr
```

The 17:00 layout. A box with a dashed edge is a program still in a pull request; the table says what of each arrow is merged. `pai-act` is in, and `pai-choice` is gone ([choice.md](choice.md)).

| Piece | What it does | Merged, or in a pull request |
|---|---|---|
| The stream steps when something is new | A step begins for something new, or for something a thought said it waits for, carrying all that is new since (30 December, #13196; until then the next one started as soon as the last ended). A rest leaves only a count, a mute doesn't stop it, and each wake starts a fresh conversation ([thought.md](thought.md)) | merged #12525 (contract 0.49) |
| Sleep and the feeling, in the stream | **Sleep is parked while the lamp is in development: it stays awake** (the PM's 18:56). The rule is kept for later, with no clock: asleep after 15 minutes with nobody seen or heard, at any hour; a face, its name, a touch or a reminder coming due wakes it, and a voice alone doesn't. The feeling a step names, one of twelve, is held 90 s; `calm` ends it once it has shown for 20 s. Held and shown by `pai-expression` since 0.175, and said as `world/state`'s `self.mood` ([mood.md](mood.md)) | merged #12537 (0.54, 0.55) and #12577 (0.61: `mood/state` from `pai-thought` in its same shape; `pai-mood`, the needs and `mood/impulses` are out). Sleep parked: merged #12733. In a PR: the twelve feelings, each with its height and light, #12770 (0.84, 0.87, 0.89) |
| The moment: what the lamp said | Every moment tells the lamp's own lines of the last 10 minutes, oldest first, how long ago and whether each was cut short, so it doesn't repeat itself | merged #12595 |
| The moment: what the lamp did, and what people did after | What the lamp did, each act once and how it went, for as long as there is room (`act/progress`). What people did after its acts stands in the same list, in order. Both are information, not rules: neither starts a step, holds or slows anything | merged #12602 (what it did) and, in order, #12831 |
| What it sees | `pai-thought` asks `pai-eyes` for the newest frame as a small JPEG three times a second while awake (`camera/glimpse`, a private call), and shows the model the last five when something moves or someone spoke, else the newest alone. The frames go to the relay's model and on no topic | #12667 and #12676, in #12773 (0.73) |
| The shared action, `pai-act` | **The one writer of the parts' asks for the lamp's own minds.** The stream sends each action of a step as `act/request` `{id, at_us, cause, from, action}`, one per action in the record's order (#12568). `pai-act` alone reads it, gives one turn per device (the head, the voice, skills, tasks, memory, timers) by the sender's rank, sends a higher rank at once and answers a lower one `busy`, and says each turn on `act/turns`. The light takes every request. Its only holds are safety and privacy (#12573). The talker takes its asks on `mind/moment` (merged #12543), its worded lines go through it as `from: talk` (#12603), the body takes the lamp's minds' moves from it alone (#12544), memory's notes and timers come from it (#12563), and `pai-choice` retires in the same switch (#12548). People's apps keep their own paths: `pai-control`, `pai-bridge` and `pai-cloud` still write `light/request` | merged #12543. In PRs: #12568, #12573, #12603, #12544, #12563, #12548 (0.52, 0.58) |
| The rank | 1 a stop and safety, 2 the SDK (a developer's program), 3 turning to you, 4 speaking, 5 the brain's moves and a running skill, 6 breathing. **Every lease follows it:** the SDK keeps the head, the light or the rest while someone talks, speaking takes only the voice, and only a stop cuts the SDK ([brain-v3-layout.md](brain-v3-layout.md)) | the light: merged #12594 (a paired computer's light stays over the lamp's own, below safety). In PRs: #12570 (`body/lease`, 0.59), #12580 (`pai-control`), #12634 (only `pai-control` may name a paired computer's light) |
| `pai-stop` | The stop model as its own sense: `stop/heard` `{score, ago_ms, word?}` from `mic2/audio` at a score of 0.9, or 0.7 while the lamp speaks and 0.8 while a skill or an act such as a dance moves it, once a word, on the name's own listener code with nothing new to fetch. `word` is left out for now: one score covers "stop", "wait" and "hold on". The lamp's own "wait" is placed by its words and their sound, and not said | in, #12621 with #12796 (0.50). It is on the arm's list with #12798 (#12625) |
| A stop, and the hold | A recognised stop is met with quiet (merged #12596). A `stop/heard` with no word: `pai-gate` reads it itself and holds `move` on `gate/hold` (`maybe_stop`) at once; the voice goes on until it is known (0.403). The words then decide, by `pai-mind`: "stop" makes it a stop on `act/request`; "wait" or any other ask lifts it; no words lift it after 3 s. With no `pai-mind` there to take it back it counts as a stop. **A hold stills the lamp's own moves**, which pause where they are, and the head stops following a face. The SDK's, a person's and safety's moves play on (the PM's 13:35) | merged #12596. In PRs: #12554 (`gate/stop`, `call/verdict`'s `kind`, 0.56 and 0.57), #12617 (the unsure stop, 0.67), #12619 (the body) |
| The body, lively | The curious moves `peek`, `tilt`, `perk_up` and `bob`, each at the asker's `level` from 1 to 5 (0.64). The product's energy setting takes pose speed from 300 to 800 counts per second. Servo acceleration starts at 60. An empty sight no longer wipes the face `look_at_face` turns to, and a head a paired computer holds isn't moved by the lamp's asks or its gaze | merged #12592, #12587, #12582, #12557, #12576, and v1's recorded moves by v1's names #12606 (0.65). the range #12600 and the base to 42° #12607. In a PR: v1's `goodbye` and `playful` #12640 |
| The talker | `pai-mind` words every line in the lamp's character. It speaks like a curious kid: plain everyday words and one concrete question | merged #12589 |
| Looking things up | `search/ask`, served by `pai-search` through the loopback cloud proxy, for the mind's `web_search` (the weather, the news) | in, #12578 with #12801 (0.60), as a unit of the product |
| Memory | Plain pages, the stream's notes, and a person's `## Routines` section on `memory/routines`, a private ask `pai-tasks` alone calls | plain pages merged earlier (#12380, #12407), and a note's whole path on the virtual lamp (#12431, #12432). In PRs: #12563 (`memory/note` from `pai-act`, 0.58), #12584 (`memory/routines`, 0.62) |

### The parts as merged by 20 Dec, and the Dec 22 build

**The night of 22 Dec: the Dec 22 build.** One stream on Qwen 4, `pai-thought`, thinks all day and ends each step in a set of actions on `thought/step` (contract 0.33, merged in #12371; `pai-thought` merged in #12374, [thought.md](thought.md)). `pai-choice` then carried out the actions and no longer decided when (`pai-act` does since 24 Dec, #12789), `pai-world` decides nothing, and the skills keep their how while the stream picks when. What is answered doesn't change: its name, a tap, and the 20 s after its own words. **Merged by 05:3x:** the stream with its opening files, the owner's page and yesterday's from memory, asked again each hour (#12386, #12430), and the skills' list (#12376); `pai-choice` carrying out each step's actions, one act an output and a step's moves one after another, with only what is owed still going by impulse (#12370, #12383, #12395, #12401); the talker wording the stream's `talk` in the same character as the stream (#12413, which landed #12365's code); `pai-world`'s `here` and `turn` in place of `open` (#12372); memory's plain pages (#12380, #12407); `pai-mood` sleeping by the clock and holding the feeling the stream names (#12382); and the first second's faster head, look and light, with a folded lamp turning once it has risen (#12364, #12366, #12388, #12398, #12434). The first build went on the main test lamp at 04:30. The build and each program's part in it are [brain-v3.md §0](brain-v3.md#0-the-dec-22-build-one-stream); the table below is what was merged as of 20 Dec, and it follows the pieces as they land.

**The idea in one line (20 Dec; since 24 Dec the stream decides and `pai-choice` is gone, [choice.md](choice.md)):** there is no conductor. Many parts decide at once on the lamp, with no model. One choice, `pai-choice`, lets through what the lamp would start by itself. One mind, `pai-mind`, finds the words. Every actor reports how its act went.

```mermaid
flowchart LR
    J["pai-body<br/>body/joint_states, body/limits"] --> PO["pai-posture<br/>body/posture"]
    PO --> W["pai-world<br/>world/state, grown<br/>world/events"]
    T["today's actors<br/>voice/*, actions/done"] -- "outcomes built<br/>from today's topics" --> W
    B["pai-body<br/>its own act/progress"] --> W
    A["pai-attention<br/>attention/focus"] --> W
    W --> C["pai-thought decides, pai-act carries it out<br/>act/request, policy/decisions"]
    SK["pai-skills<br/>offers its runs"]
    C -. "skills/run (ask)" .-> SK
    C -. "mind/moment (ask)" .-> M["pai-mind<br/>mind/decision"]
    V["pai-voice<br/>hears and speaks"] -. "each line, on hearing/line" .-> M
    M -. "the answer, clause by clause" .-> V
    M -. "body/move (ask)" .-> B
    W --> M
```

Every box is merged on the branch. Solid arrows are topics; dashed arrows are asks (services).

| Part | What it does in Brain v3 | On the branch |
|---|---|---|
| The contract in `pai_msgs` | Every type, topic and ask of the contract, with its check, chained into `declaration_of()` ([msgs.md](msgs.md#the-brain-v3-contract)). 0.3: an impulse's `plain` is a yes or no and people carry no `doing`. 0.5: `renews` on an actor's ask, `world/doing` (on the lamp only), `memory/ahead` (only for a known person). 0.6: a tasks act's setting is one code, and `cancel` is a tasks verb. 0.7 to 0.32 are listed at the head of [brain-v3-contract.md](brain-v3-contract.md). 0.33: `thought/step`, the stream's one message a step (`ThoughtStep`, #12371). 0.35: `world/state` loses `open` and gains `here` and `turn`, and `world/events` says each change (#12372). 0.38: a laugh in the room as a hint (#12369). 0.39: `lean` among the body's named moves (#12389). 0.40: `memory/page`, memory's plain pages for the stream's opening (#12380). 0.41: the step's mood answer is closed, and `pai-mood` reads it (#12382). 0.34, 0.36 and 0.37 are other drafts | merged #11811, #11837, #11855, #11872, #11887, and with each version since |
| `pai-posture` (new) | The lamp feels its body: `body/posture` (`folded`, `rising`, `standing`, `folding`, how far up, where the head points, since when, whether a hand left it there, and the stand a person asked, which the body holds in place of its own) from the joints, the body's own poses, `body/hand` and the kept `body/stand_asked`. Its unit is in `deploy/product`. On the virtual lamp it can read a scene's clock and keeps its last good reading | merged #11807, #11848, #11859 |
| `pai-world` | `world/state` grows `people`, `here`, `turn`, `self` (what the lamp is doing, its last 8 outcomes with their ids, its mood, needs, health and posture, what it waits on), `touch`, `air`, `hold` and `focus`, beside today's fields, all read with `pai_msgs`' contract types. It publishes `world/events`, one for each change in the picture, and judges no moment. Until the actors and the voice say them, it says `act/progress` (today's voice and actions) and `hearing/turn` and `hearing/line` (from today's voice topics). What a person is doing never shows in either; while fresh and under the seen-activity yes, its kind goes on `world/doing` for the mind alone. What the lamp felt stays out ([world.md](world.md#brain-v3-what-it-adds-firstbrain-v3-only)) | merged #11805, #11818, #11826, #11830, #11858, #11862, #11873, #11874 |
| `pai-choice`: the choice ([choice.md](choice.md)) | **Gone in #12789:** `pai-thought` decides and `pai-act` carries it out. What it did: one function decides `go`, `wait` or `dropped` for each impulse at the opening `world/state` shows. A reminder that is owed is said in plain words when the mind is late | merged (#11808 in Brain train 1), split out of `pai-policy` into its own program; `learn/notes` read #12017; `mind/moment` a private door #12053 |
| `pai-skills` | The reminder skill raises impulses (`skills/impulses`), and it serves `skills/run`. With `pai-tasks`, each ends its acts with its own end on `act/progress` | merged #11808; outcomes #11888; `skills/call` off `call.sock` #12219; `memory/person` for a made skill's read #12163 |
| `pai-mind` (new) | It hears each line on `hearing/line`, starts on `pai-call`'s settled verdict, and has its words said by `voice/say`, a piece at a time as they are written. A note nobody said comes by the private `mind/hear`. It reads the world view and memory, makes one model call, acts through `body/move`, `skills/run` and the settings `pai-actions` offers, and publishes `mind/decision`. It serves `mind/moment`: the hello and the lamp's own line are worded in one call and said through `voice/say`. Its ids carry its start's tag, its side of the twelve rules is in code, and it reads the gate's holds before each act ([mind.md](mind.md)). Starting an agent's task only on a later yes is draft #11875; memory recalled ahead of the turn is draft #11841. Its eval cases are in, and the runner that scores them is draft #11892 | merged #11810, #11834, #11840, #11847, #11856, #11867, #11870, #11889, #11890 |
| `pai-body` | Serves `body/move`: it checks the caller's unit, the claim's priority, cause, clock and lifetime, queues named moves, renews a live move on `renews`, and reports its moves and reflexes on `act/progress`, keeping a move's result through rest. Its socket and safety checks stay. It frees every claim slot in a pose wait and an unplug, and reports interrupted moves | merged #11816, #11824, #11842, #11846, #11863, #11873 |
| `pai-gate` (new) | `gate/senses` starts shut and opens only on a reading that says open (`no_slide` on a lamp built without one). `gate/hold` holds the lamp's own acts while it sleeps, never a person's ask or anything owed. It has its unit, and the virtual lamp starts it | merged #11815, #11825, #11828; a person's mute kept by the gate #12171, following `voice/mute` #12198 |
| `pai-attention` (new) | One focus, who the lamp attends to, from `world/state` alone, said on `attention/focus` (a face's passing track id, never a name) and read into the world view as `focus` | merged #11817, #11843, #11852 |
| `pai-expression` | The feeling shows in the head's height (a happy lamp holds it higher, a sad one lower) and in the light, while resting, listening or speaking. It reads the person's turn from `hearing/turn` as it reads `voice/activity` today, once the voice says it | merged #11819, #11823 |
| `pai-learn` (new) | The list of what the lamp has learned about each person, updated between conversations and kept by `pai-memory` ([learn.md](learn.md)) | merged #11836, #12803; its notes of what a person did after an act went on 25 Dec (contract 0.181) |
| `pai-voice` | It hands its final line to `pai-mind` through the local-agent hand-over it already has, and takes `pai-mind.service` as a `voice/say` caller. A whole-turn test runs a recorded turn and a cut-in through both workers. A `voice/say` goal may carry an ask's `cause` and `claim`, checked as the body checks them, and each such ask ends with the voice's own end on `act/progress` ([speaking-first.md](speaking-first.md#asking-on-the-bus-10152)); today's goals are told as before | merged #11796, #11870; outcomes #11909; it says `hearing/turn` and `hearing/line` itself, and `pai-world` reads its turn #12196 |
| The test rig and the views | `pai-sim` plays a desk on a clock the scene moves, runs the real `pai-world` and a scripted model, and plays scene words for talk, the lamp's pose, `--mind` and `remind AT TEXT`. `pai-bus record-all` keeps every topic in arrival order, `pai-world replay` feeds a recording back through the world view, and the why tool (`tools/brain-v3-why`) prints one act's chain by id from a recording. The first loop's acceptance scenes (six now) and their checker are in. The whole loop runs in one command, `pai-sim run DIR --brain`, with `pai-posture`, `pai-mind`, `pai-mood` and `pai-expression` beside the lamp. Mirror's Brain pane shows the view's `self`, the impulses held, the decisions with their reasons and the outcomes | merged #11795, #11797, #11798, #11799, #11801, #11802, #11804, #11806, #11809, #11813, #11831, #11838, #11860, #11866, #11869, #11877, #11883, #11891 |
| The checks on every draft | The no-orphans check: each new topic has a reader and each new service a caller (`tools/no-orphans`), with the contract's promised ends in `awaited.tsv`. The lanes check: a draft names each other team whose programs it changes. The updater knows the brain's new units | merged #11800, #11814, #11833, #11868, #11881, #11884, #11885 |
| `pai-mind` (new) | **The one judge of a line, since 24 Dec (contract 0.114): was it for the lamp, and was it a "stop"?** The voice hands every line's words over on `hearing/line` and judges none itself. `pai-mind` may say a verdict early on `call/verdict`, by a tap, the window or the name, and settles each line once: from its words, or by the stream's word that it is for the lamp ([call.md](call.md)). `pai-voice` asks for an answer only on that verdict. **One exception, and it is meant: a line with words of self-harm is asked whatever the verdict, and waits for none** ([call.md](call.md)). `pai-gate`, `pai-act`, `pai-tasks`, `pai-attention`, `pai-learn`, `pai-thought` and `pai-mind` go by the verdict too. While it is down the lamp answers nobody but such a line, and systemd starts it again for as long as it takes | merged #12115; the one judge #12829 |
| `pai-memory` | Recalls ahead of the turn for a line placed on one known person, said on `memory/ahead` with no words, fetched by the private `memory/recall {ahead}`; serves `memory/person`, the owner's name for a made skill's read, to `pai-skills` alone | merged #11841, #11998, #12020, #12163 |
| `pai-light` (new) | It takes `light/command` and `light/request`, settles which light the ring shows at rest, and says it on `light/show`. The voice draws it, and takes `light/command` itself while `pai-light` is down; once the voice is gone, `pai-light` draws the ring ([light.md](light.md)) | merged #12231, #12277, #12317; the ring itself moves with the old voice's end (0.285) |
| Habits | Later than the first loop ([brain-v3.md](brain-v3.md), piece 8) | not started |

**What Brain v3 adds on the bus.** Topics: `body/posture`, `act/progress`, `hearing/turn`, `hearing/line`, `skills/impulses`, `mind/decision`, `world/events`, `attention/focus`, `gate/senses`, `gate/hold`, and with 0.5 `world/doing` (kept for the mind alone, never off the lamp) and `memory/ahead`, and with 0.33 `thought/step` (one writer, `pai-thought`; on the lamp only, never read by a skill). Two existing topics grow: `world/state` and `policy/decisions`, each keeping its type name and kind. Asks: `mind/hear` (private: a note nobody said, to be worded; a person's words are on `hearing/line`, every line heard while awake, on the lamp only), `mind/moment` (served), `skills/run` and `body/move` (served). Each ask to an actor carries an id, its cause and today's `Claim`, and ends with exactly one end on `act/progress`; a renewal names the ask it extends (`renews`) and has no outcome of its own. An id is never made twice, across its maker's restarts too, because a bus server answers a repeated call id from what it kept. Every actor takes `pai-mind.service` as a caller (0.4). Every type is listed in [msgs.md](msgs.md#the-brain-v3-contract), and how they travel in [bus.md](bus.md#brain-v3-two-kinds-on-the-bus).

**Two kinds on the bus.** Brain v3 uses topics (news, which nobody answers) and services (an ask, which is answered). A long job such as `voice/say` or `tasks/run` is two services and three topics under one name (the bus library's *action*), not a third kind, and no new v3 part makes one.

## The kinds of part

| Kind | What it is | Examples |
|---|---|---|
| Hardware | a physical part | two microphones, camera, servos, speaker, ring light, button, head touch pads, air sensor, the NPU |
| Driver | the one program that owns a piece of hardware | pai-voice (mic2, speaker, ring), pai-ears (mic1), pai-eyes (camera), pai-body (servos), pai-controls (button, pads), pai-air, pai-npu (the NPU) |
| Topic | a named stream on the bus that any part may read | `voice/state`, `humans/faces/tracked`, `world/state` |
| Consumer | reads topics, works something out, publishes a new topic | pai-name (hears "Hey Lamp"), pai-world, pai-seen, pai-health |
| Behaviour | continuous local code that turns topics into movement or light | pai-expression |
| Service | something asked on the bus (a private service or an action) or on one of the few sockets left, that answers done or not | pai-schedule (`schedule/call`), pai-tasks (`tasks/*`), the voice's `voice/say` action, pai-memory (`memory.sock`), pai-services (the person's linked services) |
| Model | intelligence off the lamp, called over the network | speech-to-text (Deepgram), chat (DeepSeek), speech (ElevenLabs), Jev (the Policy's judge) |
| Agent | a worker that takes a task and does it over minutes | OpenClaw, Hermes, Codex and Claude Code on the lamp, and more on a computer through Harness, through pai-tasks |

## The programs

**One folder is one component, builds one program, runs as one service, and has one document and one owner.** Programs run as separate processes and meet only over the bus, a direct call (a local socket) or a small file. Code is shared as libraries: the libraries listed below this table, and often a program's own crate for its client and types (pai-voice builds with pai-actions', pai-schedule's and pai-body's crates, for example). On 20 Dec `deploy/product/` declares 68 systemd unit files: 51 services, 6 sockets, 3 timers, 2 paths, 1 target and 5 slices (two of them, `lampos.slice` and `lampos-parts.slice`, are the updater's original slices, kept as real files; [deploy/product/README.md](../deploy/product/README.md)). The table groups them by what they do.

```mermaid
flowchart TB
    subgraph LAMP["On the lamp"]
        senses["SENSES<br/>pai-name · pai-ears · pai-eyes<br/>pai-controls · pai-seen · pai-air<br/>pai-npu · pai-voice's capture half"]
        bus{{"THE BUS<br/>/run/pai-bus"}}
        deciding["WORLD AND DECIDING<br/>pai-thought · pai-act<br/>pai-world"]
        acting["ACTING<br/>pai-voice · pai-phonon · pai-body<br/>pai-expression · pai-waking · pai-play<br/>pai-schedule · pai-skills · apps (pai-app@, one per app)<br/>pai-tasks · pai-services"]
        memory["MEMORY AND IDENTITY<br/>pai-memory<br/>known faces, in pai-eyes<br/>voice prints, in pai-voice"]
        life["THE LAMP'S OWN LIFE<br/>pai-setup · pai-cloud · lamp-update<br/>pai-health · pai-selftest · pai-records<br/>pai-control · pai-bridge<br/>systemd keeps them all: pai.target"]
    end
    relay(["The company relay<br/>speech-to-text · chat · speech · Jev"])
    broker(["The company broker<br/>and the phone app"])
    feed(["The update feed<br/>signed builds"])
    senses -- "publish" --> bus
    bus -- "subscribe" --> deciding
    deciding -- "publish" --> bus
    bus -- "subscribe" --> acting
    acting -- "direct calls" --> memory
    bus -- "diagnostics" --> life
    acting <--> relay
    deciding -.-> relay
    life <--> broker
    feed --> life
```

- **Each box is a group of programs, each its own unit.** Most parts are `PartOf=pai.target`, restart on failure, and start only once setup's marker exists ([Setup and first run](#setup-and-first-run)). There is no keeper program on a product lamp: systemd starts, watches and stops the parts.
- **Off the lamp:** the voice and the Policy reach their models through the company's relay, which holds the provider accounts; pai-cloud keeps the lamp on the company's broker, where the phone app sees it; lamp-update reads signed builds from the update feed.

**Senses**

| Program | What it does | Doc |
|---|---|---|
| pai-voice (its capture half) | mic2 with echo cancelling; publishes `mic2/audio` for the wake word and the voice's own state | [second-voice.md](second-voice.md) |
| pai-name | hears the call in `mic2/audio` ("Hey Lamp"; "Hi Lamp" and "Hello Lamp" are calls too, by the product owner's rule) and publishes `name/heard` | [name.md](name.md) |
| pai-ears | mic1: sound classes, sudden sounds, the room's sound; `microphone.stream` for developer access | [ears.md](ears.md) |
| pai-eyes (+ camera helper) | the camera: faces, where they are, turned to the lamp or not, mouth moving, known faces; the picture for a look | [eyes.md](eyes.md) |
| pai-controls | the button and the head's touch pads: taps, holds, strokes; and the privacy slide's position, on `controls/state` | [controls.md](controls.md), [privacy-switch.md](privacy-switch.md) |
| pai-seen | activity at the desk and sitting time; posture, off in the product since 30 Nov | [seen.md](seen.md) |
| pai-air (+ its bus clock) | the air sensor | [air.md](air.md) |
| pai-npu | the only owner of the board's NPU (`/dev/vipcore`), with its models fetched from the Skills Store's model folder; its private services on the bus (`npu/infer`, `npu/look`, `npu/activity`, `npu/asd`, `npu/body`, `npu/app`) are asked by the eyes, but `npu/app` by pai-control for an app's pictures | [npu.md](npu.md) |

**World and deciding**

| Program | What it does | Doc |
|---|---|---|
| pai-world | one snapshot of the moment, `world/state`, from 17 topics, once a second and on change, each value good for 3 s. Counts and closed states only. Run by the product unit | [world.md](world.md) |
| pai-act | Carries out what the lamp's minds ask on `act/request`: one turn at a time for each device, by one fixed rank, holding only for safety and privacy. No model. It took `pai-choice`'s place on 24 Dec 2026 ([choice.md](choice.md)) | [act.md](act.md) |

**Acting**

| Program | What it does | Doc |
|---|---|---|
| pai-voice | the conversation: whose turn it is and whom to answer (the call rules), speech-to-text, chat, speech, and the say service (its socket and the `voice/say` action on the bus) | [second-voice.md](second-voice.md), [switches.md](switches.md) |
| pai-phonon | the voice that runs on the lamp, for a person who chose it in the app: Phonon 31m on the CPU, one sentence at a time for pai-voice, with no key and no cloud. Started only once it is chosen | [phonon.md](phonon.md) |
| pai-body (+ body-port) | the servos: standing, turning, gestures and their limits; the lean check before a pose | [body.md](body.md), [lean.md](lean.md) |
| pai-expression | posture, glances, nods and the light's face, on one clock with the voice | [expression.md](expression.md) |
| pai-waking | the waking face on the ring, until the voice takes it | [ring-choreography.md](ring-choreography.md) |
| pai-play | an inert unit kept for existing installations; it exits at once | — |
| pai-schedule | reminders and timers: kept, made due, delivered | [schedule.md](schedule.md) |
| pai-skills (+ manage helper) | runs installed skills: their triggers, their asks to the Policy, their steps | [skills.md](skills.md), [skill-format.md](skill-format.md) |
| pai-apps (folders, start, manage, one unit per app) | apps: programs a developer writes with the SDK, published to the Skills Store and installed from the phone app; each runs as its own unprivileged unit (`pai-app@<name>`) with its grants | [apps.md](apps.md) |
| pai-tasks | long tasks handed to an agent: OpenClaw, Hermes, Codex or Claude Code, through their gateways | [tasks.md](tasks.md) |
| pai-services | the services a person links in the app (Gmail, Calendar, Drive, Slack, GitHub and others). In the product whoever speaks is taken as the owner (`PAI_PRIVATE_ROOM=on` in pai-voice and pai-skills, the lamp as a private room); the owner-only checks stay in the code, off | [services.md](services.md) |

**Memory and identity**

| Program | What it does | Doc |
|---|---|---|
| pai-memory | what the lamp remembers across days: remember, recall, forget, scoped to a person or the room. It also keeps the day's record: what the lamp did, who asked and why, on the lamp only, for a day at most, until a forget (contract 0.124) | [memory.md](memory.md) |
| (in pai-eyes) | known faces, kept on the lamp only | [eyes.md](eyes.md) |
| (in pai-voice) | the same voice: voice prints, kept on the lamp only | [same-voice.md](same-voice.md) |

**The lamp's life**

| Program | What it does | Doc |
|---|---|---|
| pai-setup (+ wifi, keys, change, reset, recover) | first-time setup (hotspot, page, the home's Wi-Fi) and every change after it, including the restarts the app asks for. `pai-setup meeting` then keeps what a new lamp has met, and the lamp leads its first talk itself ([Setup and first run](#setup-and-first-run)) | [setup.md](setup.md), [brain-v3-first-talk.md](brain-v3-first-talk.md), [own-keys.md](own-keys.md) |
| pai-cloud | the lamp on the company broker: the app sees it and can ask it things; account state | [cloud.md](cloud.md) |
| lamp-update (+ apply, back, and region with its path unit) | over-the-air updates: signed builds from a channel, a switch that can go back, the region's servers | [updates.md](updates.md), [install.md](install.md) |
| pai-health | one answer to "how is the lamp", from every part's report and the board's | [health.md](health.md) |
| keeper (systemd, and the keeper crate's code) | how the parts are started, watched, paused and stopped as one. A product lamp runs no keeper program: systemd does it with `pai.target` and the pai slices, and the restart units `pai-keeper-restart.*` are left out of the install (#2193). The app's restart and shutdown go to setup's change helper, which answers with the keeper crate's code | [keeper.md](keeper.md) |
| pai-records (+ timer) | keeps the lamp's own records within a bound | [records.md](records.md) |
| pai-selftest (+ timer) | a passive check five minutes after start and every six hours | [selftest.md](selftest.md) |
| pai-control | the developer door: paired computers, grants and leases | [control.md](control.md), [develop.md](develop.md) |
| pai-bridge | the developer bridge for the PhysicalAI SDK, on after setup unless the owner turns the developer setting off in the app or CLI | [control.md](control.md) |

The code has 74 folders under `crates/`. Besides these programs it holds libraries: `msgs` (every bus message, defined once), `bus`, `ipc`, `audio`, `ring` (one frame for the ring of light), `ring-loop` (the ring's faces and the loop that draws them, which `pai-voice` runs until `pai-light` does), `camera`, `gemini` (the first route's link), `turn-end` (Smart Turn) with `turn-end-wire`, `turn-owner`, `agent-gateway`, `local-time`, `care` (the check for words of self-harm and its line, for the voice and the mind), `environment`, `checked-replace`, `pai-env` (settings read under their new and old names), `robot-file` (robot.toml and ROBOT.md), `lean` (the balance arithmetic), `near-call`, `same-voice`, `voice-processes`, `weather-skill`. There are also tools that no lamp runs as a service: `vision-eval`, `sim` (the virtual lamp), `sound-fixtures`, `observer`, `memory-bench`, `memory-tiers`, `station`, `settings`, `surround`, and `test-support`.

## How the parts talk

**Three ways, and only these:**
1. **The bus,** for anything others may want to know.
   - A publisher posts a message on a topic without knowing who reads it.
   - A topic either keeps its latest value (a state, such as `voice/state`) or carries events (such as `name/heard`).
   - Every message type is declared once in `crates/msgs` with its own check.
   - A publisher holds a lease and renews it; when it stops, readers get a "source gone" notice.
   - Each subscriber has a bounded queue, and a full queue counts drops rather than blocking the publisher. A failing reader never freezes a writer.
   - A message may carry a lifetime (`expires_ms`, from the publisher's declared `lifespan_ms`) and, when the publisher declares it, the boot its time was taken on (`clock`). A reader can tell a stale or foreign value only where these are given; a kept value without a lifespan stays the latest until its publisher replaces it.
   - See [bus.md](bus.md), [msgs.md](msgs.md).
2. **A direct call,** for "do this and tell me". A local socket under `/run/pai-*`, one per service: actions, memory, schedule, the body's gaze and mood, say, skills' and apps' manage helpers, setup's changes, and others. They are leaving for the bus's private services, one caller at a time (#10152): on 20 Dec the path guard (`tools/private-path-check`, `paths.tsv`) counts 22 product service sockets, and of the 49 private paths between programs 18 have moved and 31 are still to move. Ten stay by ruling: the root helpers' sockets and marks, memory's forget socket, the eyes' permit socket and the camera picture's file.
3. **A small file,** for what must outlive a restart: settings, the goals file, the schedule, the face store. Each file has one owner.

**On 20 Dec the message crate (`crates/msgs`) declares 160 distinct topic names (its `TOPIC` constants and its `TOPICS` lists).** The live picture, which topics had a publisher and readers at a moment on a lamp, is [Topics on the bus](#topics-on-the-bus).

**Rule: a part never reaches into another part's process or files.** Raw sound and pictures move only on explicit paths (`mic2/audio`, pai-eyes' gated readers). Everything else another part sees is a summary. The full list of what leaves the lamp, and when, is in [core-loop.md, Communication](core-loop.md).

### Inside the bus

There is no broker, so no single process all the others need. A topic is a folder under `/run/pai-bus`, which is in memory and empty after a restart ([bus.md](bus.md), `crates/bus`):
- each reader has its own socket in the topic's `subs/`;
- each publisher keeps a lease file in `pubs/` and renews it about once a second. Silent for 3 s, it is taken as gone, and its readers get a "source gone" notice;
- a **kept** topic (`voice/state`) also has a `latest` file with the newest value, so a reader that starts late knows the state at once. An **event** topic (`name/heard`) keeps nothing: a reader that wasn't listening doesn't get it.

A publisher sends a copy of each message to every socket it finds and never waits. A reader that is slow or stopped loses messages, and the next one it gets says how many it missed. `pai-bus topics` and `pai-bus info` show all of this on a lamp.

```mermaid
flowchart LR
    V["pai-voice"]
    N["pai-name"]
    subgraph ROOT["/run/pai-bus"]
        subgraph K["voice/state/ (kept)"]
            kp["pubs/voice.PID.BOOT<br/>the publisher's lease"]
            kl[("latest<br/>the newest value")]
            ks["subs/<br/>a socket per reader:<br/>expression, policy, skills, …"]
        end
        subgraph E["name/heard/ (event)"]
            ep["pubs/name.PID.BOOT"]
            es["subs/<br/>second, body,<br/>expression, policy, …"]
        end
    end
    V -- "renews it each second" --> kp
    V -- "replaces" --> kl
    V -- "a copy to each socket,<br/>never waits" --> ks
    N --> ep
    N -- "a copy to each socket" --> es
    L["a reader that starts late"] -. "reads latest at once" .-> kl
```

### One topic end to end

`name/heard`, "the lamp's name was heard", from the microphone to its readers:

```mermaid
flowchart LR
    mic(["mic2"]) --> V["pai-voice<br/>echo cancel"]
    V -- "mic2/audio · event<br/>20 ms blocks, 50 a second" --> N["pai-name<br/>the name model"]
    N -- "name/heard · event<br/>its first sign" --> VR["pai-voice<br/>holds the line's end<br/>up to 2 s for the rest"]
    N -- "name/heard · event<br/>score 0 to 1, ago_ms" --> T{{"name/heard"}}
    T --> C["pai-voice: the call rules<br/>a call if heard at the line's start"]
    T --> B["pai-body<br/>turns to the call"]
    T --> X["pai-expression<br/>perks up"]
    T --> P["pai-policy<br/>attention, in shadow"]
    T --> D["pai-control<br/>a paired computer's watch"]
    T --> S["pai-skills<br/>a skill's trigger"]
    T --> W["pai-world<br/>the moment's snapshot"]
```

1. **Declared once,** as `NameHeard` in `crates/msgs`: type `pai_msgs/NameHeard` v1, an event, with a score from 0 to 1 and `ago_ms`, how long before sending the name began. Its check refuses a score outside 0 to 1, and a reader asks for that type when it subscribes.
2. **The sound:** pai-voice publishes mic2's echo-cancelled sound on `mic2/audio`, 16 kHz mono in 20 ms blocks, about 50 a second (`PAI_BUS_AUDIO`, on in the product). pai-name reads it, and so does pai-eyes, for whether someone is talking (`PAI_EYES_SPEECH_OWN=on` in the product unit; [eyes.md](eyes.md)).
3. **The hearing:** pai-name scores the sound with the name model. It publishes `name/heard` from the first sign, while the name is still being said, again as it gets surer, and once more when it is over, with the highest score. The first sign lets the voice wait up to 2 s for the rest after a bare "Hey Lamp" (`--call-wait-ms 2000`).
4. **The readers,** each with its own copy on its own socket: pai-voice's call rules (as `second` and `second_wordless`), pai-body, pai-expression, pai-policy, pai-mood, pai-control, pai-skills, pai-world and the voice's first walk (`onboarding`), by the code on 20 Dec.
5. **Nothing is kept,** which is right for "the name was just said": a late reader must not take an old call for a new one. What a late reader must know, such as whether the voice is listening, is a kept topic (`voice/state`).

## The voice

The product runs the **second route** (`PAI_VOICE_ROUTE=second`). Speech-to-text (Deepgram `nova-3-general`), the chat (DeepSeek `deepseek-flash`, with thinking off) and speech (ElevenLabs `eleven_v4_turbo`, in the voice Piper by default for English since 23 Dec 2026, #12794) are reached through the company's relay, which holds the provider accounts; the lamp holds only its own relay key, unless the person gave their own keys ([own-keys.md](own-keys.md)).

### One voice turn

> This sequence is for Software V2. [Follow a Software V3 answer](voice-path.md).

```mermaid
sequenceDiagram
    autonumber
    actor P as Person
    participant V as pai-voice
    participant N as pai-name
    participant B as pai-body, pai-expression
    participant R as The relay (Deepgram, DeepSeek, ElevenLabs)
    P->>V: "Hey Lamp, what's on today?"
    V->>N: mic2/audio: echo-cancelled, 20 ms blocks, all the time
    Note over V: its speech detector opens a line
    V->>R: the line's sound, streamed from its start (speech-to-text)
    N-->>V: name/heard, from its first sign
    B-->>P: reflexes: it looks up and perks up
    V-->>P: the ring shows listening
    Note over N,B: reflexes stay local and instant: no Policy, no network
    Note over V: the person stops: Smart Turn on the lamp confirms<br/>600 ms of silence (longer if it's unsure)
    R-->>V: the final words, about 1.0 s after that
    Note over V: the call rules: the name was heard at the line's start, so answer it.<br/>The call rules alone decide; the Policy isn't asked.<br/>Jev stays off this path; the world's picture is read, never waited on.
    V->>R: the words and their context to the chat (DeepSeek), with tools
    R-->>V: the first text, about 1.0 s
    V->>R: the answer's text to speech (ElevenLabs)
    R-->>V: the first audio, about 0.8 s, then a stream
    V-->>P: the answer plays on the speaker
    Note over P,V: the 20 s window: a follow-up begun within 20 s of the lamp's last words<br/>needs no name, and each answer renews it
```

- **The call** (`PAI_SIMPLE_CALL`, the product owner's rule of 27 Nov):
  - a line is answered when it opens with the name: pai-name heard "Hey Lamp" (or "Hi Lamp", "Hello Lamp") at its start, or its words begin "Hey Lamp" (#10612, 15 Dec); or when it follows a tap on the head, or is the lamp's own turn;
  - a line begun within 15 s of a call belongs to that call;
  - after any answer, and after the lamp's own reminders, a 20 s window lets a follow-up in without the name, and each answer renews it;
  - "OK Lamp" isn't a call.
- **Where the time goes,** from the person's last word to the answer's first sound (lamp-dbda, 11 Dec, played calls, the product's settings, medians; #9658):
  - deciding the person has finished: 600 ms (Smart Turn v3.2, run fast, confirms 600 ms of silence; an unsure verdict waits 1.2 s and an unfinished one 1.5 s);
  - the final words from speech-to-text: about 1.0 s after that, and the chat can't start until they're in;
  - the chat's first words: about 1.0 s after it's sent, about 0.6 s of it before the relay's first reply;
  - first words to the first answer audio: about 0.8 s.
  - **Total:** 4.2 s p50 and 6.2 s p90 on 24 replies; the stage medians sum to about 3.1 s, and the tails are long. Timed from the final words alone, the release gates of 15–16 Dec measured 1.0–1.25 s p50 on 100–200 calls each.
  - **Target:** 2.2 s at the median (the goals page); the work is on the slow turns, not on a faster median.
- **The core loop keeps off this path, by design:**
  - reflexes stay local and instant: the wake word, the privacy cut, the perk-up, the light;
  - the voice's own call rules decide whether to answer. The comparison trial (#9146) ended without handing that choice to the Policy, and it was removed on 13 Dec;
  - Jev is never on the answer's critical path: its decisions took about 0.35–0.51 s on one lamp on 1 Dec (its own `took_ms`), and it's asked only in shadow;
  - the world's picture, published once a second, is read as each turn's message is made and never waited on.
- **The say service:** other parts ask the voice to say something, on its bus action `voice/say` or, until each caller moves, its socket `say.sock`. The SDK bridge asks on the bus; pai-skills, pai-seen, pai-body's seat line, pai-cloud's onboarding page, pai-setup and pai-control still use the socket, and the moves of seen, body and cloud are in review (#11752, #11755, #11757). A due reminder is said by the mind, through `pai-act`, as any talk ([schedule.md](schedule.md#how-a-due-one-is-said)).
- **The first route** (Gemini Live) was removed from `pai-voice` on 23 Dec: the second route is its only one, and the voice does not start without it. The client in `crates/gemini` followed on 24 Dec; the crate stays for the shape of a function, the bounds on notes and pictures, and the checks on the provider file.

## Privacy and data

**The privacy slide stops sound and pictures at the source** ([privacy-switch.md](privacy-switch.md)):

```mermaid
flowchart LR
    slide["The privacy slide"] --> controls["pai-controls<br/>reads its pin"]
    controls -- "controls/state" --> voice["pai-voice<br/>closes mic2"]
    controls -- "controls/state" --> gate["pai-gate"]
    gate -- "gate/senses: open is good for 1.5 s,<br/>a shut holds at once" --> ears["pai-ears<br/>drops mic1"]
    voice -- "voice/privacy" --> others["pai-seen: no frames"]
    gate -- "gate/senses" --> eyes["pai-eyes<br/>closes the camera"]
    voice -- "the ring" --> ring["a red breath"]
```

- pai-controls reads the slide and publishes its position on `controls/state`. pai-gate turns that into `gate/senses`, good for 1.5 s and said twice a second: the room's microphone and the camera work only while a fresh word says open. pai-voice does the same for its own microphone and says `voice/privacy` (50 ms, every 10 ms).
- With the slide closed, pai-voice closes mic2, pai-ears drops mic1, pai-eyes closes the camera, pai-seen takes no frames, pai-control refuses a computer's camera and microphone, and pai-bridge reads and sends no frame. The ring shows a red breath; the owner can pick red, dim or off, which changes only the light.
- **The mute is not the slide.** `voice/mute` is the voice's own: asleep (a hold, or "Lamp, go to sleep"), or the guard after a fault. A tap or a press wakes it. In the product a sleeping lamp doesn't listen for its name.

**What stays on the lamp, and what leaves it, each for one job:**

```mermaid
flowchart LR
    subgraph LAMP["The lamp"]
        faces[("known faces: names and<br/>face prints, no pictures")]
        prints[("voice prints")]
        memory[("memory: pai-memory<br/>has no network")]
        voice["pai-voice"]
        policy["pai-policy"]
        seen["pai-seen"]
        cloud["pai-cloud"]
        tasks["pai-tasks"]
        control["pai-control"]
        services["pai-services"]
    end
    relay(["The company relay"])
    providers(["The speech and chat providers,<br/>with the person's own keys"])
    linked(["The person's linked services<br/>(Gmail, Calendar and others)"])
    perception(["The company's<br/>perception service"])
    broker(["The company broker"])
    agent(["An agent and its model"])
    computer(["A paired computer"])
    voice -- "a line's sound · the words it answers and their context<br/>· a picture when asked to look · once a day, a known person's day as text" --> relay
    policy -- "heard lines as text, and the end of the lamp's<br/>own last words, for Jev, in shadow" --> relay
    seen -- "a desk frame, encrypted" --> perception
    cloud -- "health and crash reports:<br/>numbers from fixed lists" --> broker
    tasks -- "a task's words" --> agent
    control -- "camera pictures,<br/>with developer access on" --> computer
    voice -.->|"the same as to the relay,<br/>on the own-keys route"| providers
    services -- "a request the person's words need" --> linked
```

- **Never leaves the lamp:** known faces (names and face prints, no pictures), voice prints, and memory's store (pai-memory runs with no network).
- **Leaves, each for one job** (the full list with each path's switch is [core-loop.md, Communication](core-loop.md) and each program's own doc):
  - speech-to-text gets the sound of each line the voice transcribes: every line its detector opens, since the call is decided from the words afterwards. Limiting it to called lines (#9151) was closed on 9 Dec, not built;
  - the chat model gets the line it answers with its context, and one picture when the person asks the lamp to look, only while the camera is open. It may search the web with the words a question needs. The nightly memory pass (`PAI_NIGHTLY_ANY_QUIET`: once a day has ended, at the first 20 quiet minutes, slide open) sends each known person's day before, as text;
  - Jev's service gets each heard line as text, in shadow;
  - pai-seen sends a desk frame, encrypted, for activity labels (eating, drinking, a break). Noticing is on by default, and "stop looking at my desk" keeps a no. The ring shows its mark before any frame goes out, as it does for a paired computer's camera ([seen.md](seen.md));
  - health and crash reports hold numbers, yes-or-no values and names from fixed lists, never words, sound or pictures. They are on by default, and the person's no stops them ([Health](#health-crash-reports-and-the-self-test));
  - a task's words go to its agent and the agent's model ([tasks.md](tasks.md));
  - the public SDK bridge accepts unpaired computers on the same network by default after setup. The privacy slide and the lamp's mute block camera access ([developer kit lifecycle](developer-kit-product.md));
  - the paired control service listens by default after setup and gives a paired computer on the local network the camera's pictures, and the microphone only with `PAI_CONTROL_MICROPHONE=on`, off by default ([control.md](control.md));
  - pai-services sends the services the person linked in the app (Gmail, Calendar, Drive, Slack, GitHub and others) the requests their words ask for: reading the calendar, sending a mail;
  - on the own-keys route, with the person's own provider keys, the voice reaches the speech, chat and voice providers directly instead of through the relay. What it sends is the same as on the relay's line above;
  - with Phonon chosen ([phonon.md](phonon.md), off until the person picks it), the lamp makes its speech on the lamp, and the answer's text doesn't go to a speech provider.
- **The private room** (`PAI_PRIVATE_ROOM=on` in pai-voice and pai-skills): the lamp is a private room between it and its owner, so whoever speaks to it is taken as the owner. The linked services read and write for any spoken line, and each line hears and changes every reminder. Memory's scopes don't change, and the owner's typed name is still told only to the owner's own known face ([switches.md](switches.md)).

## The core loop

The architecture the product owner approved on 30 Nov ([core-loop.md](core-loop.md), parent #9152): **senses → world state → one Policy → actors → `actions/done` and feedback → goals.**

```mermaid
flowchart LR
    S["Senses<br/>topics"] --> W["World state<br/>pai-world → world/state"]
    S --> R["Reflexes stay outside:<br/>wake word · privacy cut<br/>perk-up · light follows voice"]
    W -.-> P{"One Policy<br/>pai-policy: rules first,<br/>Jev where it wins"}
    PR["Proposals<br/>the voice: answer this<br/>skills: remind now"] --> P
    G["Goals<br/>goals/set · goals/state"] --> P
    P -- "policy/decisions:<br/>grant or hold" --> A["Actors<br/>the voice and DeepSeek: what to say<br/>an agent: long tasks<br/>body · light · actions"]
    A -. "actions/done" .-> F["Self-scoring<br/>from what happens next"]
    F -. "on the lamp first,<br/>then the fleet" .-> P
    classDef planned stroke-dasharray: 5 5
    class PR,G,F planned
```

- **Reflexes stay outside the Policy** and never wait on it.
- **Feedback is the lamp judging itself, never a person asked to judge it** (#9147, re-scoped by the product owner on 1 Dec). Each lamp scores its own actions from what happens next: the action completed (`actions/done`), or the person repeated, rephrased or cut in, went quiet, left or said "stop". It learns on the lamp first; then the fleet learns from what each lamp learned, sharing only statistics or weights, never audio, frames, faces, voice prints or words. Every learning change goes through a fair interleaved A/B before it becomes the default.
- **Teaching isn't feedback:** "remember that I…" is the person telling the lamp something, and what it asked of the light reaches the skills on `memory/rules`.
- The dashed boxes and lines are merged with their switches off (the proposals beyond today's Welcome back ask, and goals) or not built (the Policy reading the world, and self-scoring).
- **The steps are paused:** #9152 and #9147 closed on 9 Dec, and nothing below is being climbed now.

| Step | Piece | State on 20 Dec, in the code on `main` |
|---|---|---|
| 1. Actions visible | `actions/done` (#9145) | merged 2 Dec, off: every server starts its reporter without a queue, so no part publishes it ([actions-done.md](actions-done.md)) |
| 2. World state | pai-world (#9154, #9161); the voice told the room (#9164) | on in the product after setup; pai-voice reads `world/state` as each turn is made ("what I know now"); the Policy doesn't read it |
| 3. Propose and grant | skills ask the Policy by rule | merged 2 Dec, off: the product passes `--gate`, not `--gate-by-rule`; only the Welcome back hello asks |
| 4. The voice proposes | Jev beside the voice's verdict, in shadow (#9146) | the comparison was removed on 13 Dec; the voice's simple-call rule decides |
| 5. Feedback | the lamp's own score of each action from what happens next (#9147); implicit signals from the journals (#9158) | not built: #9147 and #9158 closed on 9 Dec, and no feedback topic is on `main` |
| 6. Goals | `goals/set`, `goals/state` | merged 2 Dec, off: kept only with `--gate-by-rule`; the voice sets them only with `PAI_VOICE_GOALS`, which no unit sets |

### What skips the loop today

Checked in the code on `main` and the product units on 20 Dec: each reader below is a subscriber in a part's code (tests left out), with the product's switches as the units set them. The first version, from one lamp's live `pai-bus` data on 1 Dec, is in this file's history.

```mermaid
flowchart LR
    subgraph TARGET["The target"]
        direction LR
        gS["Senses"] --> gW["World state"] --> gP["One Policy"] --> gA["Actors"]
        gA -- "what happened next" --> gF["Self-scoring"] --> gP
    end
    subgraph TODAY["Today, on one lamp"]
        direction LR
        tS["Senses"] -- "most topics go<br/>straight to the actors" --> tA["Actors<br/>voice · body · expression · skills"]
        tS -- "faces, name, voice, room" --> tP["pai-policy"]
        tP -- "policy/decisions" --> tA
        tS --> tW["pai-world<br/>world/state, once a second"]
        tW -- "pai-voice: what I know now" --> tA
    end
```

- **World state reaches the voice, not the Policy.** The product publishes `world/state` after setup, and pai-voice reads it as each turn's message is made, never waiting on it. No switch turns that off.
- **The Policy reads the senses directly, not the world:** `humans/faces/tracked`, `name/heard`, `room/state`, `voice/heard`, `voice/said`, `voice/state` and `attention/addressed`. With the product's options (`--hello --gate --rules`) it also reads `voice/arrival`, `skills/ask` and `memory/rules`; `tasks/status`, `voice/turn` and `goals/set` only with options the product doesn't pass.
- **Its decisions reach few actors.** In the product only pai-skills acts on `policy/decisions`, for the Welcome back hello. pai-voice reads them only behind a switch that is off in the product. Jev's answers are shadow: nothing acts on them.
- **The voice decides for itself** whether to answer, by its own call rules (`PAI_SIMPLE_CALL`). A comparison with Jev's verdict (#9146) kept it that way, and its observer was removed on 13 Dec.
- **The actors listen to the senses themselves:**

| Sense topic (from) | Read directly by | What it does for the person |
|---|---|---|
| `name/heard` (pai-name) | pai-body, pai-expression, pai-voice's call rules | the lamp looks up and perks up at "Hey Lamp", and the line is answered |
| `controls/touch`, `controls/touch_state` (pai-controls, about 10 a second) | pai-expression, pai-voice's hand controls and its first walk, pai-body (standing up after its strain guard), pai-setup (the reset hold) | a touch on the head gets a reaction; a hold puts the lamp to sleep, and a tap wakes it or stops its talk; petting ends the walk's touch step |
| `controls/state` (pai-controls, about 49 a second) | pai-voice (the privacy slide, the button) | closing the slide cuts the microphones and the camera at once; the button stops the lamp talking |
| `humans/faces/tracked` (pai-eyes, about 4 a second) | pai-expression, pai-skills, pai-voice | the lamp looks at the person; a skill speaks only with someone there |
| `ears/sudden` (pai-ears) | pai-expression | a startle at a sudden sound |
| `ears/classes` (pai-ears, 2 a second) | pai-world (`heard`) | the thinking knows of a laugh and of music |
| `room/activity` (pai-eyes), `humans/doing` (pai-seen) | pai-skills (posture), pai-expression, pai-world (`signals.desk`) | a nudge to sit back, and the mind knows how long the person has been at the desk |
| `air/state` (pai-air) | pai-world | the voice can say what the air is like when asked; Stuffy air is a core skill in the product's install again (the PM, 30 Dec, #13165 c8205931251); Smoky air waits for its measurement |

pai-skills reads only the topics its installed skills' triggers name, so its rows change with the skills; the rows above name the skills the product installs by default.

- **Nothing closes the loop:** no part publishes `actions/done`, and there is no feedback topic.

**The plan to close it** (#9152, paused since 9 Dec), and where each step stands:
1. **Every action is visible:** each direct call publishes `actions/done` (#9145). Merged, off: no part publishes it.
2. **The Policy reads only the world:** pai-world gives one picture of the moment (#9154). pai-world runs and the voice reads it; the Policy doesn't yet.
3. **The actors act on the Policy's grants, not on raw senses,** for the lamp's own initiative and for answers: skills ask by rule, and the voice proposes "answer this" (#9146). Merged, off for skills (`--gate-by-rule`); the voice's proposal was dropped.
4. **Self-scoring closes the loop:** what happens after each action is scored on the lamp, then across lamps (#9147). Not built.

Reflexes stay direct by design: the look-up at "Hey Lamp", the privacy cut, the perk-up and the light following the voice never wait on the Policy ([core-loop.md](core-loop.md), rule 2).

## Skills, apps, tasks and the developer platform

- **Skills** ([skills.md](skills.md)): a folder in the open `SKILL.md` format plus `skill.toml` (triggers on bus topics, steps that call services, its own moves and lights). pai-skills runs them. On Brain v3 a skill's trigger starts nothing by itself: the stream (`pai-thought`) asks its model whether a skill fits the moment, from the skill's own sentence, and asks for it on `skills/run`. Three things keep their own clock: a reminder the person set, said in its own words when it's due; a warning (Smoky air); and the lamp's own sleep. A run a person asks for is never weighed. A skill is data and steps. A script step (a task's script, or a `run` step) runs under the skill's own grants in either format; format 2 changes only how `look` and `camera` are read ([skills.md](skills.md), [skill-format.md](skill-format.md)).
- **Apps** ([apps.md](apps.md)): programs written with the SDK, from the Skills Store, each running as its own unprivileged unit (`pai-app@<name>`, or `pai-app-net@<name>` when it asks for the network) with the grants the owner gave it.
- **Tasks** ([tasks.md](tasks.md)): the voice hands a long job to an agent through pai-tasks, and the lamp says the result when it's done. On the lamp that is OpenClaw or Hermes, and Codex or Claude Code once the app installs them; on the person's computer through Harness, Codex, Claude Code, OpenCode, Devin or Hermes.
- **The developer platform** ([develop.md](develop.md), [control.md](control.md), [cheat-sheet.md](cheat-sheet.md)):
  - `pai-bridge` serves the public SDK on port 8765 after setup. Any computer on the robot's own network can connect and deploy programs without pairing or approval.
  - `pai-control` serves a separate WebSocket over TLS on port 7731. It still uses a pairing code, spoken PIN, grants and leases. The person can always take control back.
  - Both listeners start by default. The app's **Connect SDK** switch closes or reopens them together.
  - Clients: the PhysicalAI CLI (`pai`), the Python and JavaScript SDKs, an MCP server (`pai-mcp`) and an agent skill. A virtual lamp (pai-sim, with the real pai-control and pai-body) runs on a computer.
- **Memory** ([memory.md](memory.md)): pai-memory keeps what the lamp remembers across days. The voice asks it by a direct call (`/run/pai-memory/memory.sock`, one JSON line a request) to remember, recall or forget, scoped to a known person or to everyone in the room. pai-memory runs with no network. A forget is said on `memory/forgot`, and the rules a person teaches reach the Policy on `memory/rules`.

**A skill, from the app to a run:**

```mermaid
sequenceDiagram
    participant App as Phone app
    participant C as pai-cloud
    participant M as pai-skills-manage
    participant S as pai-skills
    participant P as pai-thought, through pai-act
    participant V as pai-voice
    App->>C: install a skill (skills.install)
    C->>M: the package, on the manage socket
    Note over M: fetch it, check its SHA-256 and signature,<br/>put it in the skills folder
    Note over S: loads it, and subscribes to the topics its triggers name
    Note over S: a trigger fires, for example someone sits at the desk
    opt a trigger starts the run (a warning runs at once instead)
        Note over S: the run is offered and waits
        P->>S: skills/run: now, when the stream picks the moment
    end
    S->>V: its steps call services, for example the voice's voice/say
    Note over S,V: a run a person asks for (the model's use_skill) is never weighed
```

**Work handed to an app or an agent:**

```mermaid
sequenceDiagram
    actor P as Person
    participant V as pai-voice and its model
    participant C as pai-control
    participant A as An app (pai-app@name)
    participant T as pai-tasks
    participant G as An agent
    A->>C: its tools, on the apps socket
    C-->>V: apps/tools (kept)
    P->>V: a request one of the app's tools can do
    V->>C: apps/call: the tool and its checked arguments
    C->>A: the call
    A-->>C: the result
    C-->>V: apps/called
    V-->>P: the answer
    P->>V: "Hey Lamp, plan my week"
    V->>T: start_agent_task, then confirm_agent_task on a heard yes
    T->>G: the task: OpenClaw, Hermes, Codex or Claude Code on the lamp,<br/>or an agent on a computer through Harness
    G-->>T: progress, then the result
    T-->>V: tasks/status
    V-->>P: the result, said when it's ready
```

- **An app gives Lamp's model tools.** The person talks to one Lamp, and Lamp's model holds the conversation ([app-tools.md](app-tools.md)); the voice's side of both, an app's tools and its spoken trigger, is always on, as is pai-control's side. An app reaches the lamp only through pai-control's apps socket.
- **Work reaches an agent three ways:** from the voice, after the person's heard yes; from a skill's task (`do.task`); and from the phone app, which can ask the lamp to make a skill or upload a skill file that runs through the lamp's Hermes. The task-news skill tells the result through the voice's `voice/say` action, and the voice tells it itself if no skill asks within 10 s.

## Setup and first run

A new lamp is set up by its person with a phone, with no engineer ([setup.md](setup.md), [brain-v3-first-talk.md](brain-v3-first-talk.md)):

```mermaid
flowchart TB
    on(["Power on, no setup marker"]) --> hs["pai-setup<br/>the hotspot lamp-xxxx and the setup page"]
    phone(["The person's phone"]) -- "the home Wi-Fi, a name, the time zone,<br/>health reports yes or no, the voice's key" --> hs
    hs --> join["The lamp joins the home Wi-Fi<br/>and writes the setup marker"]
    join -- "pai-setup-done.path" --> target["pai.target starts the parts<br/>each waits for the marker"]
    target --> TALK
    subgraph TALK["The first talk, led by the lamp itself"]
        direction LR
        m["pai-setup meeting<br/>what it hasn't met yet: somebody seen,<br/>a face kept, its head patted, its name called"] -- "setup/meeting" --> w["pai-world"] -- "world/state" --> t["pai-thought and pai-talk<br/>say and do what they choose"]
    end
```

- **pai-setup runs only while the marker is missing** (`/var/lib/pai-setup/done`): it raises the hotspot, serves the setup page, joins the home's Wi-Fi and writes the marker. After that its helpers make the changes: the app asks through pai-cloud for a new Wi-Fi network (wifi), the person's own keys (keys) and other changes (change); recover raises the hotspot again when the saved network is gone; and holding the reset button for 5 s takes the lamp back to setup and wipes the person's data (reset).
- **The marker starts the lamp:** `pai-setup-done.path` starts `pai.target`, and each part waits for the marker.
- **The first talk** ([brain-v3-first-talk.md](brain-v3-first-talk.md)): the lamp is told what it doesn't know yet, as its own curiosity, and has the conversation. There are no steps, no fixed lines and no time limit. An update waits until that talk is over, for at most eight rounds.
- **A face is kept only when the person agrees.** The product owner's rule of 28 Nov (#8971), that setup doesn't end without a face, isn't enforced: what the lamp still doesn't know stays open, and it may ask on another day. While it doesn't know who is there, it keeps nothing about a person in memory (`PAI_MEMORY_PERSONAL_NEEDS_FACE`).

## How a change reaches the lamps

```mermaid
flowchart LR
    PR["A builder's<br/>pull request"] --> R["A READ-OK at its head<br/>from someone not its author,<br/>and no HOLD"]
    R --> T["Pipeline cuts a train;<br/>the first builder merges it<br/>whole onto main once green"]
    T --> B["ARM64 build and tests,<br/>signed: build N,<br/>published by itself"]
    B --> GATE["Fifth's gate<br/>tests the newest build"]
    GATE --> PRO["The PM promotes<br/>within 15 min of Fifth's<br/>GATE PASS, 07:00 to 21:00"]
    PRO --> ST["The stable feed:<br/>the same signed bytes"]
    ST --> L["Lamps update<br/>themselves"]
```

1. A builder's branch, then a PR with one `READ-OK <sha>` at its head from someone other than its author, on any team, and no `HOLD` ([joining.md](joining.md)). Reads run beside tests and never hold one up.
2. Pipeline cuts trains from every team's PRs that are ready, and the first builder merges each train whole onto `main` once it is green, with the train bot.
3. Every merged build is built, tested, signed and published as an ARM64 release by itself.
4. Fifth's gate tests the newest build against stable.
5. The PM promotes within 15 minutes of Fifth's own GATE PASS line, 07:00–21:00. A changed updater needs two rounds: stable's updater taking the candidate, and the candidate's updater taking a later build.
6. Lamps update over the air ([updates.md](updates.md)).

No step is waived ([joining.md](joining.md)).

### How a lamp updates itself

```mermaid
sequenceDiagram
    participant U as lamp-update
    participant F as The stable feed
    participant P as The parts
    participant H as pai-health
    participant B as lamp-update-back
    loop every 15 min, or at once when the app asks (update/check)
        U->>F: read the signed manifest
        Note over U: check the key, the signature, the updater it needs<br/>and a higher build number, or stop here
        U->>F: fetch what changed, and the models it lists
        Note over U: each file checked by its SHA-256,<br/>installed beside the old build
        Note over U: wait until the lamp has neither heard<br/>nor said anything for 45 s
        U->>P: switch each part's current link and unit, restart them in order
        H-->>U: a minute's watch: systemd and robot/health
        opt a part is not well
            U->>P: put the old build back, refuse the new one
        end
    end
    Note over U,B: a changed lamp-update switches itself last, then confirms with a dry round
    B->>U: still unconfirmed and failed, or 10 min gone: the old updater back
```

- **A round** ([updates.md](updates.md)): lamp-update reads the stable feed every 15 minutes, or at once when the app asks (`update/check`). The feed is on the company's CDN, with GitHub's `lampos-stable` release as its fallback. lamp-update checks the manifest's key and Ed25519 signature, fetches only what changed, checks every file's SHA-256 and installs each part beside the old one. It switches at a quiet moment (45 s with nothing heard or said), watches each part for a minute, and puts the old build back by itself if a part isn't well. A switch moves each part's `current` link; it isn't an A/B partition.
- **The updater's two rounds:** lamp-update switches itself only after the round's parts already run the new build, and the new updater then confirms itself with a dry round. lamp-update-back puts the old updater back if the new one fails first or 10 minutes pass. So a build that changes the updater is proven in two rounds: stable's updater taking the candidate, then the candidate's updater taking a later build. The gate runs both.
- **Models are published as releases.** A model isn't built into a program. `deploy/product/models.json` names each model file's release URL, size and SHA-256 (the `models-YYYY-MM-DD` releases of this repository), a build's signed manifest lists them, and a round fetches what is missing, checks it and puts it beside its part. The name model, for example, is `name.onnx` from the `models-2026-12-01` release; on 20 Dec `models.json` lists 22 models.

## Health, crash reports and the self-test

```mermaid
flowchart LR
    parts["Every part<br/>reports on diagnostics"] --> H["pai-health"]
    board["The board<br/>heat, CPU, memory"] --> H
    ST["pai-selftest<br/>5 min after start,<br/>then every 6 h"] -- "robot/selftest" --> H
    H -- "robot/health · board/state<br/>board/heat · robot/online" --> R["skills and the voice"]
    H -- "the kept values" --> C["pai-cloud"]
    X["systemd: each stop of a part,<br/>its exit note"] --> C
    C -- "a health report every 15 min,<br/>crash reports, at most 12 an hour" --> CO(["The company,<br/>over the broker"])
```

- **pai-health** ([health.md](health.md)) gives one answer to "how is the lamp". It reads every part's reports on `diagnostics`, the board from the kernel, and the self-test's verdict, and publishes `robot/health`, `board/state`, `board/heat` and `robot/online`.
- **The self-test** ([selftest.md](selftest.md)) runs five minutes after the lamp starts and every six hours after. It checks whether each part works and says pass, fail, not fitted or not checked, each with one plain reason, on `robot/selftest`.
- **Crash reports:** each part's unit runs `pai-cloud exit-note` when it stops, which records systemd's result: the unit, how it ended, its run time and its restarts.
- **Reports to the company** ([cloud.md](cloud.md)): pai-cloud sends a health report every 15 minutes, and crash reports, at most 12 an hour, over its broker connection. They hold numbers, yes-or-no values and names from fixed lists, never words, sound or pictures. They are on by default; the person's no, in setup or by voice, stops them.
- **pai-records** ([records.md](records.md)) runs hourly and keeps the voice's session records under 2 GB and 14 days.

## How quality is measured

- **The scorecard:** eight rows with targets, for the fleet and for each lamp, on a local dashboard (`os/tools/fleet-health`).
  - "Hey Lamp" works
  - quiet when not called
  - answers right
  - answers fast
  - knows you
  - setup works
  - never sees ghosts
  - ships
- **The experience eval** (`os/tools/experience-eval/kit-9199`): a played set of scenes on any team lamp (`LAMP=`), or the last 24 hours of real use with nothing played (`--real-use 24`), scored from the lamp's journals in counts and times only:
  - calls;
  - "Hey Lamp" and its question said as one line (a bare call is silent by design);
  - follow-ups in the window;
  - room talk with a timer;
  - room questions.
- **The core loop's measure:** bad moments per hour, and the target the current loop's count ÷ the new loop's ≥ 100, each change kept only if it improves the score and no one-person row gets worse. The steps are paused (#9152 closed 9 Dec); the A/B tool stays in kit-9199 (`ab_report.py`).

## Glossary

| Word | What it means here |
|---|---|
| **part** | One component: a folder under `crates/` that builds one program, runs as one unit, and has one document and one owner. pai-eyes is a part. |
| **unit** | A systemd unit file in `deploy/product/`: a service, socket, timer, path, target or slice (68 on 20 Dec). |
| **topic** | A named stream on the bus, such as `voice/state`: a folder under `/run/pai-bus` that any part may read. |
| **kept** | A topic whose newest message stays in its `latest` file and replaces the one before: a state, such as `voice/state`. `pai-bus` calls this kind `latest`. |
| **event** | A topic of things that happened and are over, such as `name/heard`. Nothing is kept: a reader that wasn't listening misses it. |
| **direct call** | "Do this and tell me": a request with an answer. Most are now on the bus, as a service or an action; a few are still on a local socket under `/run/pai-*`, each listed in `os/tools/private-path-check/paths.tsv` until it moves. |
| **service** | A request and its one answer on the bus, such as `schedule/call`. A private one names who may ask and who may answer, by unit and user ([bus.md](bus.md)). |
| **action** | A goal on the bus with progress, a result and a way to cancel it, such as `voice/say` or `tasks/run` ([bus.md](bus.md)). |
| **lease** | A publisher's sign of life on a topic, renewed about once a second. After 3 s without it, its readers hear "source gone". |
| **reflex** | An instant reaction inside one program that never waits on the Policy: the look-up at "Hey Lamp", the privacy cut, the perk-up, the light following the voice. |
| **world** | `world/state`, from pai-world: one picture of the moment, counts and closed states only. Enabled after setup (#9161). |
| **Policy** | pai-policy, removed on 20 Dec 2026: it decided whether and when the lamp acts, never what it says, rules first and Jev where it wins. Its choice went to `pai-choice`, which is gone too since 24 Dec 2026: the stream decides ([choice.md](choice.md)). |
| **Jev** | A decision model (TypeSafe `jev-1.13`), not a language model. Given a situation and a small multiple-choice question, it returns a choice with a probability. The Policy asks it through the relay; today only in shadow. |
| **shadow** | Run and logged beside the real decider, and never acted on. |
| **actor** | A part that does the work: the voice, the body, expression, the ring, skills, an agent. |
| **self-scoring** | The core loop's feedback: each lamp scoring its own actions from what happens next. Not built; #9147 closed on 9 Dec with the core loop's steps paused. |
| **the call** | "Hey Lamp", "Hi Lamp" or "Hello Lamp", heard by pai-name at a line's start, or "Hey Lamp" at the start of its words, or a tap on the head. "OK Lamp" isn't one. |
| **the window** | The 20 s after the lamp's last words, when a follow-up needs no name. Each answer renews it. |
| **the slide** | The privacy slide on the lamp. Closed, the microphones and the camera are off at the source. |
| **the private room** | `PAI_PRIVATE_ROOM=on`: whoever speaks to the lamp is taken as its owner. |
| **switch** | A `PAI_…` setting in a product unit that turns one behaviour on or off. Each has its row in [switches.md](switches.md). |
| **skill** | A folder in the open `SKILL.md` format plus `skill.toml`: triggers on topics, and steps that call services. pai-skills runs it ([skills.md](skills.md)). |
| **app** | A program a developer writes with the SDK, from the Skills Store, running as its own unprivileged unit (`pai-app@<name>`) with the grants the owner gave it. It gives Lamp's model tools ([apps.md](apps.md)). |
| **task** | A long job handed to an agent through pai-tasks. The lamp says the result when it's done ([tasks.md](tasks.md)). |
| **agent** | A worker that takes a task and works on it for minutes, with tools: OpenClaw, Hermes, Codex or Claude Code on the lamp, or Codex, Claude Code, OpenCode, Devin or Hermes on a computer through Harness. |
| **the relay** | The company's server between the lamp and its cloud models (Deepgram, DeepSeek, ElevenLabs, Jev). It holds the provider accounts; the lamp holds only its own relay key. |
| **A/B** | Some parts of a lamp running a pull request's build and switches, to compare with the product. The core loop's A/B ran on one lamp in early December. |
| **builder** | An agent session that builds pai, with a role file in `team/builders/`. |
| **pai-voice** | The Software V2 voice program, called `lamp-voice` on its signed update channel. [Software V3 service map](voice-path.md). |
| **READ-OK** | A reader's sign-off on a pull request: a comment whose first line is `READ-OK <sha>` for the head it read. The reader is never the builder, and one such READ-OK at the head is enough. `HOLD <sha>` is the opposite. |
| **ROW** | A lamp row: the builder's proof on a real lamp before the train, a comment `ROW #<pull request> <sha> on lamp-xxxx build N: PASS …` with the journal lines that show the behaviour. A docs, tests or switched-off change needs none, and a reader writes "no row needed". |
| **train** | A batch of ready pull requests that the train bot rebase-merges onto `main` after one ARM64 run. |
| **carry** | A pull request's change landed by a train as its own `Carry #N` commit, the same diff as the pull request's. |
| **build N** | A signed ARM64 build of `main`, numbered by its workflow run and published as the release `lampos-lamp-voice-N`. |
| **gate** | The promote gate: build N on the release-gate lamp, against stable on the core rows, through the updater's two rounds. Each builder also posts `PASS N` from its own lamp. |
| **promote** | Putting a gated build's same signed bytes on the stable feed, between 07:00 and 21:00 GMT+7. |
| **stable** | The feed product lamps update from: GitHub's `lampos-stable` release, mirrored to the company's CDN. |
| **round** | One pass of lamp-update: read the feed, fetch, wait for quiet, switch, watch, then keep or put back. Every 15 minutes. |
| **Connect SDK** | The app's switch that closes or reopens the lamp's two developer listeners, pai-bridge and pai-control, together. |
| **the PhysicalAI CLI** | `pai`, the developer's command line: it finds lamps, checks them (`pai robot doctor`) and runs programs on them ([develop.md](develop.md)). |
| **Phonon** | Speech made on the lamp, by pai-phonon, instead of by a speech provider: off until the person chooses it ([phonon.md](phonon.md)). |
| **the virtual lamp, pai-sim** | A lamp that runs on a computer: `pai-sim` runs the real pai-body on a simulated servo bus, the ring, the voice and the volume, and the real pai-control, so the SDKs and pai-mcp see a lamp ([simulator-lamp.md](simulator-lamp.md)). |

## Keeping this document current

**This document describes what runs, so it changes with the code:**
- **A PR that adds, removes or renames a program, a product unit, a topic family or a direct call updates this document in the same PR.** A reader of that PR checks it.
- **The diagrams are part of the document:** a PR that changes what a diagram shows (a part, a topic, a path or a step) updates the diagram in the same PR, and a planned box stays dashed until it lands.
- **The first builder re-reads it against the lamp** (the unit list, the bus's topics) at least once a week and after each promote that adds a part. The date at the top says when.
- [Topics on the bus](#topics-on-the-bus) is generated from `pai-bus topics` and `pai-bus info` on a lamp, or from a script that mirrors them field for field (the product doesn't install `pai-bus`), never written by hand.

## Topics on the bus

From lamp-dbda on the feed build 22656 (`b4d2d6b3b4`) on 20 Dec 2026 at 11:03 GMT+7, **read from the bus root by a script that mirrors `pai-bus topics` and `pai-bus info`** field for field (#11763). The product doesn't install the `pai-bus` binary. The script reads names, declarations and headers only, never a message's body.
- **278 topic folders:**
  - **143 topics,** listed below; 73 of them had a live publisher.
  - **135 private-call plumbing folders:** the `request`, `reply` and `done` of 41 private services, and the `goal`, `cancel`, `feedback`, `result` and `status` of 2 actions (`tasks/run`, `voice/say`). The services are `camera/reauthorize`, `eyes/known`, `eyes/permit`, `eyes/photo`, `eyes/who`, `memory/forget`, `memory/recall`, `memory/remember`, `npu/activity`, `npu/app`, `npu/asd`, `npu/body`, `npu/expression`, `npu/faces`, `npu/infer`, `npu/look`, `schedule/call` and 23 of pai-tasks' (`tasks/status`, `tasks/targets`, …).
- **"Published by"** is a publisher whose lease was renewed within the bus's 3 s; older entries, left by restarts, are not counted. **"Read by"** is a subscriber socket that was listening, by its bus name. "—" means none.
- A topic can be declared by a reader before any writer, so a topic with no publisher isn't necessarily unused.
- On a lamp moved from the old names, `/run/pai-bus` is a link to the bus's original folder, which the move keeps.

| Topic | Published by | Read by | Kind |
|---|---|---|---|
| `account/state` | cloud | — | kept value |
| `agent/step` | cloud, skills, tasks | control, Robot Monitor | events |
| `air/state` | air | control, mood | kept value |
| `apps/call` | — | control | events |
| `apps/called` | — | mind, voice | events |
| `apps/context` | — | — | events |
| `apps/help` | — | mind | kept value |
| `apps/installed` | — | — | kept value |
| `apps/remember` | — | voice | — |
| `apps/remembered` | — | — | events |
| `apps/took` | — | mind | events |
| `apps/tools` | control | control | kept value |
| `apps/trigger` | mind | control | events |
| `apps/triggers` | — | mind | kept value |
| `attention/addressed` | — | policy | — |
| `board/heat` | health | — | kept value |
| `board/state` | health | control | kept value |
| `body/gaze_command` | — | body | kept value |
| `body/gesture` | — | control | events |
| `body/hand` | body | control, onboarding, skills | kept value |
| `body/joint_states` | body | control, expression, onboarding | kept value |
| `body/limits` | — | control | kept value |
| `body/mood_command` | — | body | — |
| `body/stand_asked` | — | — | kept value |
| `body/unplug_state` | — | — | kept value |
| `camera/image` | eyes | — | kept value |
| `character/energy` | cloud | — | kept value |
| `consent/state` | setup | eyes_consent, seen_consent, skills_consent | kept value |
| `controls/gesture` | controls | control, expression, mood, voice_hand | events |
| `controls/pet` | — | control, skills | events |
| `controls/state` | controls | mood, skills, voice_hand, voice_privacy | kept value |
| `controls/touch` | controls | control, expression, setup, voice, voice_hand, voice_onboarding | events |
| `controls/touch_state` | controls | expression, voice_hand | kept value |
| `diagnostics` | actions, air, body, controls, ears, expression, eyes, health, lamp_seen, lamp_world, memory, mood, name, policy, schedule, tasks, voice, voice_keys | control, health, voice_body_ask | events |
| `ears/classes` | ears | control, skills, world | kept value |
| `ears/level` | ears | onboarding | kept value |
| `ears/sudden` | ears | expression, mood | events |
| `expression/body` | expression | body | kept value |
| `expression/light` | — (Brain v3: no longer published) | — | kept value |
| `expression/rest_request` | — | expression | events |
| `expression/rest_state` | expression | — | kept value |
| `expression/sleep_claim` | — | — | kept value |
| `expression/state` | expression | lamp_seen, skills | kept value |
| `eyes/light` | eyes | world | kept value |
| `eyes/near` | — | — | kept value |
| `humans/bodies/tracked` | — | eyes_presence | kept value |
| `humans/doing` | — | — | kept value |
| `humans/doing_more` | — | skills | — |
| `humans/doing_now` | — | — | kept value |
| `humans/doing_seen` | — | — | events |
| `humans/faces/tracked` | eyes | control, expression, lamp_seen, mood, policy, skills, world | kept value |
| `humans/familiar` | eyes | mood, world | kept value |
| `humans/gestures` | — | — | events |
| `humans/hands/tracked` | — | control | events |
| `humans/hands/wanted` | — | eyes_hands | kept value |
| `humans/posture` | — | skills | — |
| `humans/seems` | — | mood | kept value |
| `lamp/did` | — | — | events |
| `lamp/health` | health | skills | kept value |
| `lamp/online` | health | — | kept value |
| `lamp/pause` | — | control | — |
| `lamp/selftest` | — | health | kept value |
| `lamp/shutdown_request` | — | setup | events |
| `light/command` | — | expression, light, ring | kept value |
| `light/drawn` | ring | control | kept value |
| `light/mark` | — | voice_ring_mark | events |
| `light/mark_drawn` | — | lamp_seen | events |
| `light/outranked` | light | — | events |
| `light/reached` | — | — | events |
| `light/request` | — | light | events |
| `light/show` | light | ring | kept value |
| `light/state` | ring | control | kept value |
| `light/test` | — | ring | — |
| `memory/forgot` | — | lamp_seen, voice | — |
| `memory/rules` | memory | skills | kept value |
| `messages/out` | — | cloud | — |
| `mic2/audio` | voice | eyes_speech, name | events |
| `mood/nudge` | — | mood | — |
| `name/heard` | name | body, control, expression, mood, onboarding, policy, second, second_wordless, world | events |
| `output/caps` | actions | — | kept value |
| `policy/decisions` | policy | skills | events |
| `relay/near` | cloud | hear, mind, speak | kept value |
| `reports/request` | — | cloud_reports | — |
| `reports/state` | cloud | — | kept value |
| `robot/did` | — | — | events |
| `robot/health` | health | skills | kept value |
| `robot/online` | health | — | kept value |
| `robot/pause` | — | control | — |
| `robot/selftest` | — | health | kept value |
| `robot/shutdown_request` | — | setup | events |
| `room/activity` | eyes | lamp_seen, skills | kept value |
| `room/presence` | eyes | lamp_seen, world | kept value |
| `room/state` | voice | expression, policy, world | kept value |
| `room/stood_up` | — | control, lamp_seen, skills | events |
| `schedule/due` | schedule | act, expression, mind, skills, thought, voice, world | kept value |
| `seen/opt_in` | lamp_seen | eyes_visits | kept value |
| `selftest/speaker` | — | — | kept value |
| `selftest/speaker/request` | — | voice | — |
| `skills/ask` | — | policy | events |
| `skills/events` | skills | — | events |
| `skills/holds` | — | — | kept value |
| `skills/tasks` | — | — | events |
| `skills/tools` | — | — | kept value |
| `speaker/audio` | — | — | events |
| `speaker/state` | actions | — | kept value |
| `speaker/volume` | — | control | kept value |
| `tasks/engines` | tasks | — | kept value |
| `tasks/status` | tasks | control, skills, voice, world | kept value |
| `update/check` | — | update | — |
| `update/engine_install` | — | update | — |
| `update/status` | — | — | kept value |
| `voice/activity` | voice | expression | kept value |
| `voice/arrival` | — | policy, world | — |
| `voice/camera_permit` | voice | eyes_permit | kept value |
| `voice/decision` | — | — | events |
| `voice/exchange` | — | — | events |
| `voice/heard` | voice | control, expression, mood, policy, skills, skills_reads, update, update_hermes, world | events |
| `voice/line` | voice | control, world | events |
| `voice/link` | voice | — | kept value |
| `gate/muted` | gate | body, cloud, selftest, skills, update, world | kept value |
| `voice/mute` | voice | no program | kept value |
| `voice/playout` | voice | world | events |
| `voice/privacy` | voice | lamp_seen | kept value |
| `voice/progress` | voice | expression | kept value |
| `voice/said` | voice | expression, policy, update, update_hermes, world | events |
| `voice/sound` | voice | expression | events |
| `voice/state` | voice | control, expression, mood, onboarding, policy, skills, update, update_hermes, world | kept value |
| `voice/timing` | voice | — | kept value |
| `voice/turn` | — | eyes_presence, world | events |
| `voice/turn_record` | — | — | retired |
| `world/state` | lamp_world | — | kept value |
