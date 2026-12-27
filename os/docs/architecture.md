# pai architecture

> The updater `lamp-update` keeps its original program name, paths and settings.

**The system as it runs, as of 20 Dec 2026** (`main` at `5da98f0fda`; the candidate for Monday 21 Dec's decision is build 22656). Each section below gives the date its own figures were taken.

This is the map: what the parts are, how they talk, and where each one's own document is. It's kept up to date (see [Keeping this document current](#keeping-this-document-current)). The October design record, from before the second voice route, skills, tasks, setup, updates and the core loop, is [architecture-2026-10.md](architecture-2026-10.md). The core loop has its own document, [core-loop.md](core-loop.md), with the terms, the target and the rules each step is judged by.

## Start here

pai is the software of a desk lamp that moves, listens, sees and talks. The lamp has a head on servos, a ring light, two microphones, a camera, a speaker, a button, touch pads on its head, an air sensor and a privacy slide. On the lamp, pai is about forty small programs, each its own systemd unit with one owner and one document. They never reach into each other: they meet on one local bus (`/run/pai-bus`) of named topics, services and actions, through the few local sockets left, and through a few small files. Senses turn sound, pictures and touch into topics, and reflexes answer them at once. `pai-hear`, `pai-mind` and `pai-speak` hold the conversation, and reach speech-to-text, the chat model and speech through the company's relay. The body, the light and the actions do the work; skills, apps and agents' tasks add to what the lamp can do; memory keeps what it learns across days. Another group of programs runs the lamp's own life: setup, the link to the phone app, updates, health and the self-test. A change reaches the lamps through a reader's READ-OK, a row on a real lamp, the train, the gate and a promote.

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

In the diagrams, a solid line or box is how the product runs on `main` today. A dashed one is merged with its switch off, or not built, and says so.

## The lamp in one picture

```mermaid
flowchart LR
    S["SENSES<br/>mic2 → pai-name: Hey Lamp<br/>mic2 → pai-hear: words<br/>mic1 → pai-ears: sound classes<br/>camera → pai-eyes: faces, look<br/>touch → pai-controls<br/>air → pai-air<br/>activity → pai-seen"]
    W["WORLD<br/>pai-world: world/state<br/>counts and states, once a second"]
    D["DECIDING, in three places today<br/>reflexes, instant: wake word,<br/>privacy cut, perk-up, light<br/>each program's own rules,<br/>the call's judge in pai-mind among them<br/>pai-thought: what the lamp starts by itself<br/>pai-act: one turn for each device"]
    A["ACTING<br/>voice: speech-to-text → chat (DeepSeek)<br/>→ speech, and the ring<br/>actions: volume, light, timers, apps<br/>body + expression: pose, glances, nods<br/>skills · apps · tasks<br/>agents: OpenClaw, Hermes, Codex, Claude Code"]
    P(("the person"))
    P -- "sound, face, touch" --> S
    S -- "topics" --> D
    S -- "topics" --> W
    W -- "what I know now,<br/>each voice turn" --> A
    W -- "every step of pai-thought" --> D
    D --> A
    A -- "voice, light, movement" --> P
    A -. "actions/done and the person's goals: merged, off;<br/>the lamp's own score: not built" .-> W
```

- **Senses** publish what they notice on the bus.
- **pai-world** merges them into one snapshot of the moment (`world/state`), with counts and states only. The product unit enables it after setup (#9161). `pai-mind` reads it as each turn is made, to tell its chat model what the lamp knows of the room, and `pai-thought` reads it at every step.
- **Deciding** happens in three places today:
  - reflexes, which never wait;
  - each program's own rules, the call's judge in `pai-mind` among them;
  - **pai-act** (Brain v3, [act.md](act.md)), which carries out what the lamp's minds ask on `act/request` and gives each device one turn at a time by one fixed rank. It decides nothing: `pai-thought` picks when the lamp starts something. It took `pai-choice`'s place on 24 Dec 2026 (#12789, [choice.md](choice.md)), and `pai-choice` had replaced `pai-policy` on 20 Dec ([policy.md](policy.md)).
- **Actors** do the work and report it. Feedback and goals come back in.

The core loop would move deciding into the Policy step by step, each step with an off switch and a measurement ([core-loop.md](core-loop.md)). Its steps are paused: #9152 closed on 9 Dec, and [The core loop](#the-core-loop) says where each stands.

## How the lamp's thinking fits together

The lamp thinks in three ways, at three speeds:

| Layer | What it is | Where | How fast |
|---|---|---|---|
| **Reflexes** | No thinking. "Hey Lamp" makes the lamp look up and perk up; a hand on its head runs the ring's countdown to sleep, and a tap stops its talk; a sudden sound gives a startle; the privacy slide cuts the microphones and the camera. | on the lamp, inside each program | milliseconds |
| **Quick answers** | The talk (`pai-mind`) with its chat model, DeepSeek (`deepseek-flash`), reached through the relay: what to say, and simple actions such as the light or a timer. | pai-mind | seconds: the target is 2.2 s at the median from the question's end to the first word, and the slow turns past 3 s are what's worked on; 4.2 s p50 was measured on 11 Dec ([The voice](#the-voice)) |
| **Long tasks** | An agent working in a loop with tools: OpenClaw or Hermes on the lamp (Codex and Claude Code too, once the app installs them there), or Codex, Claude Code, OpenCode, Devin or Hermes on the person's computer through Harness. The talk hands it work when a person asks: the asking is the yes, a skill's task hands it work, and so does the phone app (a skill to make, or a skill file to run). | pai-tasks | minutes |

**Since the Dec 22 build, the stream decides what the lamp starts by itself** and `pai-act` gives each device one turn at a time. The reflexes and the answers to people still start on their own. Jev is no longer asked: nothing in the code calls it.

```mermaid
flowchart LR
    S["Senses"] --> R["Reflexes, instant, on the lamp<br/>look up · startle · privacy cut"]
    S --> V["Quick answers: pai-hear, pai-mind, pai-speak<br/>pai-mind judges whom a line was for,<br/>DeepSeek says what"]
    S --> WS["pai-world<br/>world/state"]
    WS -- "what I know now" --> V
    S --> K["pai-skills, pai-expression and others<br/>each with its own rules"]
    WS --> P["pai-thought decides<br/>pai-act carries it out"]
    P -- "skills/run, act/progress" --> K
    V -- "a long job somebody asked for" --> T["Long tasks: pai-tasks<br/>an agent, for minutes"]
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

### What a sense found out, and who is told (coming, Monday 28 Dec)

Nothing of this but row 8 is in a build yet. It is the one drawing for the ten facts (13 rows) that a sense knows and the next program loses ([the PM, 27 Dec](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8119837918)). When a row's piece lands, the same commit takes "coming" off it; a row whose count fails goes out.

**Five things hold for every row:**

- **"Yes", "no" and "couldn't tell" are three answers.** An absent field is never read as a no.
- **One writer.** A sense says what it found on its own topic. `pai-world` puts it into `world/state`, and both minds read it there. No mind asks a sense a second time.
- **A correction keeps its number.** An entry of `happened` may change after it was told: a name stays, "nobody in view" and "nobody can tell" may still become something else. A number says which entries are new, and never that an old one is as it was.
- **The judge of a call compares once,** as the line ends: its answer from the pause is kept if nothing that it went by has changed. The line settles some 0.3 s later. What comes after that (lips, a late voice) reaches the next line, or the second look where nobody has answered, and not this one.
- **An observation starts nothing by itself** but where the row says so.

| | the fact | carried by | written by → read by | yes · no · couldn't tell | state |
|---|---|---|---|---|---|
| **1** | which way somebody is turned | **new field** `world/state` `people[].turned`; `facing` stays, true only with `to` (0.486) | `pai-eyes` (`humans/faces/tracked`) → `pai-world` → the judge of a call in `pai-mind`; the picture of both minds | `to` · `away` · absent | coming: built, the judge's words not counted. World; words, core-loop-m2 |
| **2** | for whom a line was, in what the room is like | **no new field:** `world/state` `talking_to` and `room` go by the settled `call/verdict`: whether it was for the lamp, and `said_to` (0.458) | `pai-mind` → `pai-world` → `pai-act`, `pai-expression`, both minds | a person or the phone · a radio, themselves, a pet · `not_known` makes `talking_to` `unknown` and the room neither busy nor quiet | coming: built, waits for how often the judge says `radio` rightly. Radio |
| **3** | a voice known only after the words | **new** on `hearing/line`: why it has no voice; **new topic** `hearing/late`, one message after each line whose voice is still to come. No contract number yet | `pai-hear` → `pai-mind` (its one comparison, if it comes before the line settles), `pai-world` (puts the voice right under the same number) | another voice, or the same · – · nobody can tell | coming **only if** most of the lines without a voice's number (about 1 in 4, 27 Dec) lack it because it came late. A design. Hearing |
| **3b** | in which words the caller's voice was compared | **new field** `name_in_line.after_words` on `hearing/line`. No contract number yet | `pai-hear` → the judge in `pai-mind` | another voice · the same · not known yet, for the words after those | coming: built, its sentence for the judge not counted. Hearing |
| **4** | whether the eyes saw who said a line | **new field** `seen_by` on `world/state` `signals.line` and `happened.entries[].heard`; `unseen` stays and is its `nobody_in_view`; and `not_by`, the faces that were there and didn't say it (0.486) | `pai-eyes` → `pai-world` → the judge, and row 6 | `face` · `nobody_in_view` · `not_looked`, or absent: looked, and can't tell | coming: built, the judge's words not counted. World; words, core-loop-m2 |
| **5a** | whether it could tell sounds at all | **new field** `world/state` `signals.listening` (0.370) | `pai-ears` (`ears/classes`) → `pai-world` → both minds; it starts no step | – · listening since then, and no sound told · `cannot`, with why | coming: built, on a head of its own. Touch |
| **5b** | what a sound was like | **new topic** `ears/head_classes`, by the microphone in the head beside the one at the base, which keeps loudness, sudden sounds and laughter; **new field** `world/state` `signals.sounds`, the last eight with a name (0.494) | `pai-ears` → `pai-world` → **the talk alone, and only when somebody asks** (`status`, `of: sounds`) | the name and how sure · it listened, and none had a name · `cannot`, with why | coming: built, held for one line, its answers not counted. Radio, on what Sounds and Touch built |
| **6** | who said a line, known a moment later | **no new field:** the entry in `happened`, changed under its number, read through one function, `HappenedLine::said_by()`, which stands on `seen_by` of row 4 | `pai-world` → the talk's kept lines; the thinking's history | somebody · nobody in view · nobody can tell | coming: a design; the talk's half first, the thinking's by its count. Brain Loop |
| **7** | one picture, its time, and how the lamp stood as it was taken | **new fields** on the private call `camera/glimpse`: `larger` in the ask, `larger` and `pose` in the answer; `at_us` is there already (0.488) | `pai-eyes` → `pai-thought` alone uses them | what is new there · nothing new, nothing is told · "You tried to look again, and got no picture" | coming: built. Later, not Monday: `since`, whether anything changed since the picture of a given time. Moves |
| **8** | for how long it could look | `seen.watched_s` on `humans/doing`, passed on as `world/state` `signals.desk.last_seen.watched_s` (0.465) | `pai-seen` → `pai-world` → both minds, beside "You have not seen them drink …" | last seen so long ago · not seen, and how much of that time its eyes were on them · absent: nobody says | in the build of 27 Dec, 20:30 (`d3ff3ac075`). World |
| **9** | for whom the line before was | `said_to` in `happened` (0.425), and **new field** `to_the_lamp` beside it: whether the line was for the lamp, also of a stop, which opens nothing. Read through one function, `WorldHappened::to_the_lamp`, which takes the last word on the line. No contract number yet | `pai-mind` → `pai-world` → the judge's next question, the talk's history | for the lamp · not, and for whom · absent: nobody has said | coming: the field built, Bus; the judge's and the talk's words wait for their counts, Rooms A |
| **10a** | since when the air is stuffy | `world/state` `air.since_us` (0.326), and **new field** `air.stuffy_since_us` (0.490): since when it is stuffy or worse | `pai-air` → `pai-world` → the talk; the thinking's skill question | stuffy for 40 min · not stuffy for 2 min · stuffy, since when isn't known | coming: built, not counted. Stage |
| **10b** | which touch place has failed | **no new field:** the sentence of `pai-controls` in `world/state` `self.unwell` names the places | `pai-controls` → `pai-health` (`robot/health`) → `pai-world` → both minds | – · "nothing is felt by the pads on the head" · – | coming: built, together with 5a. Touch |

## Brain v3, as it is built (first/brain-v3)

**Built on the branch `first/brain-v3`, in pull requests that merge themselves once ready, green and read at their head. As of 24 Dec 2026, 02:45, with groups 1 to 4 (#12798, #12801).** On this branch it is the product: every program of it has its unit in `deploy/product/`, and the updater installs them. The design is [brain-v3.md](brain-v3.md), the shapes are [brain-v3-contract.md](brain-v3-contract.md) (version 0.77 on the branch; numbers to 0.105 given), the 17:00 layout topic by topic, with each number and writer, is [brain-v3-layout.md](brain-v3-layout.md), and the first working loop is [brain-v3-mvp.md](brain-v3-mvp.md). This section says how the parts came in, piece by piece.

### The Curious Lamp build, 23 Dec

**The rulings it is built under** (the PM's 18:56 on [#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)): the old brain's paths are replaced on this branch, not bridged, and a reused program keeps only its job in the Dec 22 design. The design's own doors for apps stay: `pai-bridge` and `pai-control`, with the SDK still ranked above the brain's own moves (the PM's 20:58). The models decide what the lamp does, and the only hard rules are the servos' and the hardware's safety limits. Privacy limits wait for later. In development the lamp doesn't sleep. It moves on its own, from how it feels and what's happening; moves a person asks for still work, but they aren't the goal. One old path is kept on purpose: `policy/decisions` is written by `pai-act` until 10 January, for the rc12 SDK ([brain-v3-layout.md](brain-v3-layout.md)).

**The layers, by the product owner's names** (the PM's 11:31 on [#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)): **the shared world** (`pai-world`: one picture of now, and a `world/events` change each time something changes), **the stream** (`pai-thought`: one conversation with Qwen 4 all day, a step at a time, each step ending in a set of actions on `thought/step`), **the shared action** (`pai-act`: the one way the lamp's own minds' acts reach the parts, one turn per device by rank) and **actions** (basic actions, skills and tasks). The reflexes stay outside the stream: the first second belongs to the body, and a stop goes from the ears to the gate with no model. **The code is the truth:** each line below says what is merged, with its pull request, and marks what is still in one. The plan is the PM's 09:39 and 09:40 on #12464, built toward 17:00.

```mermaid
flowchart LR
    SN["Senses<br/>camera, microphones, touch"] --> W["pai-world: the shared world<br/>world/state, world/events"]
    W --> T["pai-thought: the stream<br/>nonstop while awake<br/>thought/step"]
    O["What the lamp did<br/>its own lines, act/progress"] --> T
    EY["pai-eyes<br/>camera/glimpse"] --> T
    T -- "act/request" --> A["pai-act: the shared action<br/>one turn per device, by rank<br/>act/turns"]
    A --> B["pai-body<br/>body/move"]
    A --> L["pai-light<br/>light/request"]
    A --> M["pai-mind: the talk<br/>whom a line was for, and the words"]
    M -- "act/request, from talk" --> A
    A --> V["pai-speak<br/>speak/say"]
    A --> SK["skills, tasks, memory, timers"]
    ST["pai-stop<br/>stop/heard"] --> C["pai-mind<br/>call/verdict"]
    ST --> G["pai-gate<br/>gate/hold"]
    H["pai-hear"] -- "hearing/line" --> C
    C --> V
    C --> A
    C --> G["pai-gate<br/>a stop on act/request, gate/hold"]
    G --> B
    G --> V
    classDef pr stroke-dasharray: 5 5
    %% every box is merged
```

The 17:00 layout. Every box is in the product. `pai-act` is in, and `pai-choice` is gone ([choice.md](choice.md)).

| Piece | What it does | Merged, or in a pull request |
|---|---|---|
| The stream steps nonstop | While awake, the next step starts as soon as the last ends, carrying all that is new since. A rest leaves only a count, a mute doesn't stop it, and each wake starts a fresh conversation ([thought.md](thought.md)) | merged #12525 (contract 0.49) |
| Sleep and the feeling, in the stream | **Sleep is parked while the lamp is in development: it stays awake** (the PM's 18:56). The rule is kept for later, with no clock: asleep after 15 minutes with nobody seen or heard, at any hour; a face, its name, a touch or a reminder coming due wakes it, and a voice alone doesn't. The feeling a step names, one of twelve, is held 90 s; `calm` ends it once it has shown for 20 s. Held and shown by `pai-expression` since 0.175, and said as `world/state`'s `self.mood` ([mood.md](mood.md)) | merged #12537 (0.54, 0.55) and #12577 (0.61: `mood/state` from `pai-thought` in its same shape; `pai-mood`, the needs and `mood/impulses` are out). Sleep parked: merged #12733. The feelings, each with its height, are in |
| The moment: what the lamp said | Every moment tells the lamp's own lines, as many as there is room for, oldest first, how long ago and whether each was cut short, so it doesn't repeat itself | merged #12595 |
| The moment: what the lamp did, and what people did after | What the lamp did, each act once and how it went, for as long as there is room (`act/progress`). What people did after its acts stands in the same list, in order. Both are information, not rules: neither starts a step, holds or slows anything | merged #12602 (what it did) and, in order, #12831 |
| What it sees | `pai-thought` asks `pai-eyes` for the newest frame as a small JPEG three times a second while awake (`camera/glimpse`, a private call), and shows the model the last ten when something moves or someone spoke, else the newest alone. The frames go to the relay's model and on no topic | #12667 and #12676, in #12773 (0.73) |
| The shared action, `pai-act` | **The one writer of the parts' asks for the lamp's own minds.** The stream sends each action of a step as `act/request` `{id, at_us, cause, from, action}`, one per action in the record's order (#12568). `pai-act` alone reads it, gives one turn per device (the head, the voice, skills, tasks, memory, timers) by the sender's rank, sends a higher rank at once and answers a lower one `busy`, and says each turn on `act/turns`. The light takes every request. Its only holds are safety and privacy (#12573). The talker takes its asks on `mind/moment` (merged #12543), its worded lines go through it as `from: talk` (#12603), the body takes the lamp's minds' moves from it alone (#12544), memory's notes and timers come from it (#12563), and `pai-choice` retires in the same switch (#12548). People's apps ask here too: `pai-control`, `pai-bridge` and `pai-cloud` send `act/request`, and only `pai-act` writes `light/request` | merged #12543. The rest is in too: #12568, #12573, #12603, #12544, #12563, #12548 (0.52, 0.58) |
| The rank | 1 a person's stop, 2 a person's own app, 3 turning to you, 4 the talk, 5 the brain's own acts, a skill, an agent, a paired computer and a developer's program, 6 the reflexes of `pai-expression`. **Every lease follows it:** the SDK keeps the head, the light or the rest while someone talks, speaking takes only the voice, and only a stop cuts the SDK ([brain-v3-layout.md](brain-v3-layout.md)) | the light: merged #12594 (a paired computer's light stays over the lamp's own, below safety). In PRs: #12570 (`body/lease`, 0.59), #12580 (`pai-control`), #12634 (only `pai-control` may name a paired computer's light) |
| `pai-stop` | The stop model as its own sense: `stop/heard` `{score, ago_ms, word?}` from `mic2/over_voice` at a score of 0.9, or 0.7 while the lamp speaks and 0.8 while a skill or an act such as a dance moves it, once a word, on the name's own listener code with nothing new to fetch. `word` is left out for now: one score covers "stop", "wait" and "hold on". The lamp's own "wait" is placed by its words and their sound, and not said | in, #12621 with #12796 (0.50). It is on the arm's list with #12798 (#12625) |
| A stop, and the hold | A recognised stop is met with quiet (merged #12596). A `stop/heard` with no word: `pai-gate` reads it itself and holds `move` on `gate/hold` (`maybe_stop`) at once; the voice goes on until it is known (0.403). The words then decide, by `pai-mind`: "stop" makes it a stop on `act/request`; "wait" or any other ask lifts it; the hold stays until `pai-mind` says what it was (`stop/settled`), however long that takes; with no mind there, it was a stop. With no `pai-mind` there to take it back it counts as a stop. **A hold stills the lamp's own moves**, which pause where they are, and the head stops following a face. The SDK's, a person's and safety's moves play on (the PM's 13:35) | merged #12596. `call/verdict`'s `kind`, the unsure stop and the body's part are in too |
| The body, lively | The curious moves `peek`, `tilt`, `perk_up` and `bob`, each at the asker's `level` from 1 to 5 (0.64). The product's energy setting takes pose speed from 300 to 800 counts per second. Servo acceleration starts at 60. An empty sight no longer wipes the face `look_at_face` turns to, and a head a paired computer holds isn't moved by the lamp's asks or its gaze | merged #12592, #12587, #12582, #12557, #12576, and v1's recorded moves by v1's names #12606 (0.65). the range #12600 and the base to 42° #12607. v1's `goodbye` and `playful` are in too |
| The talker | `pai-mind` words every line in the lamp's character. It speaks like a curious kid: plain everyday words and one concrete question | merged #12589 |
| Looking things up | `search/ask`, served by `pai-search` through the loopback cloud proxy, for the mind's `web_search` (the weather, the news) | in, #12578 with #12801 (0.60), as a unit of the product |
| Memory | Plain pages, the stream's notes, and a person's `## Routines` section on `memory/routines`, a private ask `pai-tasks` alone calls | plain pages merged earlier (#12380, #12407), and a note's whole path on the virtual lamp (#12431, #12432). `memory/note` from `pai-act` and `memory/routines` are in too |

### The parts as merged by 20 Dec, and the Dec 22 build

**The night of 22 Dec: the Dec 22 build.** One stream on Qwen 4, `pai-thought`, thinks all day and ends each step in a set of actions on `thought/step` (contract 0.33, merged in #12371; `pai-thought` merged in #12374, [thought.md](thought.md)). `pai-choice` then carried out the actions and no longer decided when (`pai-act` does since 24 Dec, #12789), `pai-world` decides nothing, and the skills keep their how while the stream picks when. What is answered doesn't change: its name, a tap, and the 20 s after its own words. **Merged by 05:3x:** the stream with its opening files, the owner's page and yesterday's from memory, asked again each hour (#12386, #12430), and the skills' list (#12376); `pai-choice` carrying out each step's actions, one act an output and a step's moves one after another, with only what is owed still going by impulse (#12370, #12383, #12395, #12401); the talker wording the stream's `talk` in the same character as the stream (#12413, which landed #12365's code); `pai-world`'s `here` and `turn` in place of `open` (#12372); memory's plain pages (#12380, #12407); `pai-mood` sleeping by the clock and holding the feeling the stream names (#12382); and the first second's faster head, look and light, with a folded lamp turning once it has risen (#12364, #12366, #12388, #12398, #12434). The first build went on the main test lamp at 04:30. The build and each program's part in it are [brain-v3.md §0](brain-v3.md#0-the-dec-22-build-one-stream); the table below is what was merged as of 20 Dec, and it follows the pieces as they land.

**The idea in one line (20 Dec; since 24 Dec the stream decides and `pai-choice` is gone, [choice.md](choice.md)):** there is no conductor. Many parts decide at once on the lamp, with no model. One choice, `pai-choice`, lets through what the lamp would start by itself. One mind, `pai-mind`, finds the words. Every actor reports how its act went.

```mermaid
flowchart LR
    J["pai-body<br/>body/joint_states, body/limits"] --> PO["pai-posture<br/>body/posture"]
    PO --> W["pai-world<br/>world/state, grown<br/>world/events"]
    T["the actors<br/>act/progress"] -- "each act's own end" --> W
    B["pai-body<br/>its own act/progress"] --> W
    A["pai-attention<br/>attention/focus"] --> W
    W --> C["pai-thought decides, pai-act carries it out<br/>act/request, policy/decisions"]
    SK["pai-skills<br/>serves skills/run"]
    C -. "skills/run (ask)" .-> SK
    C -. "mind/moment (ask)" .-> M["pai-mind<br/>mind/decision"]
    V["pai-hear and pai-speak<br/>hear and speak"] -. "each line, on hearing/line" .-> M
    M -. "the answer, clause by clause" .-> V
    M -- "act/request" --> C
    W --> M
```

Every box is merged on the branch. Solid arrows are topics; dashed arrows are asks (services).

| Part | What it does in Brain v3 | On the branch |
|---|---|---|
| The contract in `pai_msgs` | Every type, topic and ask of the contract, with its check, chained into `declaration_of()` ([msgs.md](msgs.md#the-brain-v3-contract)). 0.3: an impulse's `plain` is a yes or no and people carry no `doing`. 0.5: `renews` on an actor's ask, `world/doing` (on the lamp only), `memory/ahead` (only for a known person). 0.6: a tasks act's setting is one code, and `cancel` is a tasks verb. 0.7 to 0.32 are listed at the head of [brain-v3-contract.md](brain-v3-contract.md). 0.33: `thought/step`, the stream's one message a step (`ThoughtStep`, #12371). 0.35: `world/state` loses `open` and gains `here` and `turn`, and `world/events` says each change (#12372). 0.38: a laugh in the room as a hint (#12369). 0.39: `lean` among the body's named moves (#12389). 0.40: `memory/page`, memory's plain pages for the stream's opening (#12380). 0.41: the step's mood answer is closed, and `pai-mood` reads it (#12382). 0.34, 0.36 and 0.37 are other drafts | merged #11811, #11837, #11855, #11872, #11887, and with each version since |
| `pai-posture` (new) | The lamp feels its body: `body/posture` (`folded`, `rising`, `standing`, `folding`, how far up, where the head points, since when, whether a hand left it there, and the stand a person asked, which the body holds in place of its own) from the joints, the body's own poses, `body/hand` and the kept `body/stand_asked`. Its unit is in `deploy/product`. On the virtual lamp it can read a scene's clock and keeps its last good reading | merged #11807, #11848, #11859 |
| `pai-world` | `world/state` grows `people`, `here`, `turn`, `self` (what the lamp is doing, its last 8 outcomes with their ids, its mood, needs, health and posture, what it waits on), `touch`, `air`, `hold` and `focus`, beside today's fields, all read with `pai_msgs`' contract types. It publishes `world/events`, one for each change in the picture, and judges no moment. The actors say `act/progress` themselves, and `pai-hear` says `hearing/turn` and `hearing/line`. What a person is doing never shows in either; while fresh and under the seen-activity yes, its kind goes on `world/doing` for the mind alone. What the lamp felt stays out ([world.md](world.md#brain-v3-what-it-adds-firstbrain-v3-only)) | merged #11805, #11818, #11826, #11830, #11858, #11862, #11873, #11874 |
| `pai-choice`: the choice ([choice.md](choice.md)) | **Gone in #12789:** `pai-thought` decides and `pai-act` carries it out. What it did: one function decides `go`, `wait` or `dropped` for each impulse at the opening `world/state` shows. A reminder that is owed is said in plain words when the mind is late | merged (#11808 in Brain train 1), split out of `pai-policy` into its own program; `learn/notes` read #12017; `mind/moment` a private door #12053 |
| `pai-skills` | It serves `skills/run`, which `pai-act` asks; no skill raises impulses. With `pai-tasks`, each ends its acts with its own end on `act/progress` | merged #11808; outcomes #11888; `skills/call` off `call.sock` #12219; `memory/person` for a made skill's read #12163 |
| `pai-mind` (new) | It hears each line on `hearing/line`, judges itself whom the line was for (`call/verdict`), and has its words said by `speak/say`, a piece at a time as they are written. A note nobody said comes by the private `mind/hear`. It reads the world view and memory, makes one model call, acts through `act/request` and `act/ask`, and publishes `mind/decision`. It serves `mind/moment`: the hello and the lamp's own line are worded in one call and said through `speak/say`. Its ids carry its start's tag, its side of the twelve rules is in code, and it reads the gate's holds before each act ([mind.md](mind.md)). An agent's task starts as a person asks for it, with no second yes; memory is recalled ahead of the turn. Its eval cases are in, and the runner that scores them is draft #11892 | merged #11810, #11834, #11840, #11847, #11856, #11867, #11870, #11889, #11890 |
| `pai-body` | Serves `body/move`: it checks the caller's unit, the claim's priority, cause, clock and lifetime, queues named moves, renews a live move on `renews`, and reports its moves and reflexes on `act/progress`, keeping a move's result through rest. Its socket and safety checks stay. It frees every claim slot in a pose wait and an unplug, and reports interrupted moves | merged #11816, #11824, #11842, #11846, #11863, #11873 |
| `pai-gate` (new) | `gate/senses` starts shut and opens only on a reading that says open (`no_slide` on a lamp built without one). `gate/hold` holds the lamp's own acts while it sleeps, never a person's ask or anything owed. It has its unit, and the virtual lamp starts it | merged #11815, #11825, #11828; a person's mute kept by the gate #12171, following `voice/mute` #12198 |
| `pai-attention` (new) | One focus, who the lamp attends to, from `world/state` alone, said on `attention/focus` (a face's passing track id, never a name) and read into the world view as `focus` | merged #11817, #11843, #11852 |
| `pai-expression` | The feeling shows in the head's height (a happy lamp holds it higher, a sad one lower) and in the light, while resting, listening or speaking. It reads the person's turn from `world/state` | merged #11819, #11823 |
| `pai-learn` (new) | The list of what the lamp has learned about each person, updated between conversations and kept by `pai-memory` ([learn.md](learn.md)) | merged #11836, #12803; its notes of what a person did after an act went on 25 Dec (contract 0.181) |
| `pai-voice` | It hands its final line to `pai-mind` through the local-agent hand-over it already has, and takes `pai-mind.service` as a `voice/say` caller. A whole-turn test runs a recorded turn and a cut-in through both workers. A `voice/say` goal may carry an ask's `cause` and `claim`, checked as the body checks them, and each such ask ends with the voice's own end on `act/progress` ([speaking-first.md](speaking-first.md#asking-on-the-bus-10152)); today's goals are told as before | merged #11796, #11870; outcomes #11909; it says `hearing/turn` and `hearing/line` itself, and `pai-world` reads its turn #12196 |
| The test rig and the views | `pai-sim` plays a desk on a clock the scene moves, runs the real `pai-world` and a scripted model, and plays scene words for talk, the lamp's pose, `--mind` and `remind AT TEXT`. `pai-bus record-all` keeps every topic in arrival order, `pai-world replay` feeds a recording back through the world view, and the why tool (`tools/brain-v3-why`) prints one act's chain by id from a recording. The first loop's acceptance scenes (six now) and their checker are in. The whole loop runs in one command, `pai-sim run DIR --brain`, with `pai-posture`, `pai-mind`, `pai-mood` and `pai-expression` beside the lamp. Mirror's Brain pane shows the view's `self`, the impulses held, the decisions with their reasons and the outcomes | merged #11795, #11797, #11798, #11799, #11801, #11802, #11804, #11806, #11809, #11813, #11831, #11838, #11860, #11866, #11869, #11877, #11883, #11891 |
| The checks on every draft | The no-orphans check: each new topic has a reader and each new service a caller (`tools/no-orphans`), with the contract's promised ends in `awaited.tsv`. The lanes check: a draft names each other team whose programs it changes. The updater knows the brain's new units | merged #11800, #11814, #11833, #11868, #11881, #11884, #11885 |
| `pai-mind` (new) | **The one judge of a line, since 24 Dec (contract 0.114): was it for the lamp, and was it a "stop"?** `pai-hear` hands every line's words over on `hearing/line` and judges none itself. `pai-mind` may say a verdict early on `call/verdict`, by a tap or the name, and settles each line once: from its words, or by the stream's word that it is for the lamp ([call.md](call.md)). It answers only on that verdict. **One exception, and it is meant: a line with words of self-harm is asked whatever the verdict, and waits for none** ([call.md](call.md)). `pai-gate`, `pai-act`, `pai-tasks`, `pai-attention`, `pai-learn`, `pai-thought` and `pai-mind` go by the verdict too. While it is down the lamp answers nobody but such a line, and systemd starts it again for as long as it takes | merged #12115; the one judge #12829 |
| `pai-memory` | Recalls ahead of the turn for a line placed on one known person, said on `memory/ahead` with no words, fetched by the private `memory/recall {ahead}`; serves `memory/person`, the owner's name for a made skill's read, to `pai-skills` alone | merged #11841, #11998, #12020, #12163 |
| `pai-light` (new) | It takes `light/command` and `light/request`, settles which light the ring shows at rest, and says it on `light/show`. It draws the ring itself ([light.md](light.md)) | merged #12231, #12277, #12317; it draws the ring since the old voice went (0.285) |
| Habits | Later than the first loop ([brain-v3.md](brain-v3.md), piece 8) | not started |

**What Brain v3 adds on the bus.** Topics: `body/posture`, `act/progress`, `hearing/turn`, `hearing/line`, `skills/impulses`, `mind/decision`, `world/events`, `attention/focus`, `gate/senses`, `gate/hold`, and with 0.5 `world/doing` (kept for the mind alone, never off the lamp) and `memory/ahead`, and with 0.33 `thought/step` (one writer, `pai-thought`; on the lamp only, never read by a skill). Two existing topics grow: `world/state` and `policy/decisions`, each keeping its type name and kind. Asks: `mind/hear` (private: a note nobody said, to be worded; a person's words are on `hearing/line`, every line heard while awake, on the lamp only), `mind/moment` (served), `skills/run` and `body/move` (served). Each ask to an actor carries an id, its cause and today's `Claim`, and ends with exactly one end on `act/progress`; a renewal names the ask it extends (`renews`) and has no outcome of its own. An id is never made twice, across its maker's restarts too, because a bus server answers a repeated call id from what it kept. Every actor takes `pai-mind.service` as a caller (0.4). Every type is listed in [msgs.md](msgs.md#the-brain-v3-contract), and how they travel in [bus.md](bus.md#brain-v3-two-kinds-on-the-bus).

**Two kinds on the bus.** Brain v3 uses topics (news, which nobody answers) and services (an ask, which is answered). A long job such as `voice/say` or `tasks/run` is two services and three topics under one name (the bus library's *action*), not a third kind, and no new v3 part makes one.

## The kinds of part

| Kind | What it is | Examples |
|---|---|---|
| Hardware | a physical part | two microphones, camera, servos, speaker, ring light, button, head touch pads, air sensor, the NPU |
| Driver | the one program that owns a piece of hardware | pai-sound (mic2, speaker), pai-light (the ring), pai-ears (mic1), pai-eyes (camera), pai-body (servos), pai-controls (button, pads), pai-air, pai-npu (the NPU) |
| Topic | a named stream on the bus that any part may read | `voice/state`, `humans/faces/tracked`, `world/state` |
| Consumer | reads topics, works something out, publishes a new topic | pai-name (hears "Hey Lamp"), pai-world, pai-seen, pai-health |
| Behaviour | continuous local code that turns topics into movement or light | pai-expression |
| Service | something asked on the bus (a private service or an action) or on one of the few sockets left, that answers done or not | pai-schedule (`schedule/call`), pai-tasks (`tasks/*`), pai-speak (`speak/say`), pai-memory (`memory.sock`), pai-services (the person's linked services) |
| Model | intelligence off the lamp, called over the network | speech-to-text (Deepgram), the talk's chat (DeepSeek), the stream (Qwen 4), speech (ElevenLabs) |
| Agent | a worker that takes a task and does it over minutes | OpenClaw, Hermes, Codex and Claude Code on the lamp, and more on a computer through Harness, through pai-tasks |

## The programs

**One folder is one component, builds one program, runs as one service, and has one document and one owner.** Programs run as separate processes and meet only over the bus, a direct call (a local socket) or a small file. Code is shared as libraries: the libraries listed below this table, and often a program's own crate for its client and types (pai-light builds with pai-ring-loop's crate, for example). On 20 Dec `deploy/product/` declares 68 systemd unit files: 51 services, 6 sockets, 3 timers, 2 paths, 1 target and 5 slices (two of them, `lampos.slice` and `lampos-parts.slice`, are the updater's original slices, kept as real files; [deploy/product/README.md](../deploy/product/README.md)). The table groups them by what they do.

```mermaid
flowchart TB
    subgraph LAMP["On the lamp"]
        senses["SENSES<br/>pai-name · pai-ears · pai-eyes<br/>pai-controls · pai-seen · pai-air<br/>pai-npu · pai-sound · pai-hear · pai-stop"]
        bus{{"THE BUS<br/>/run/pai-bus"}}
        deciding["WORLD AND DECIDING<br/>pai-thought · pai-mind · pai-act<br/>pai-world · pai-attention · pai-gate"]
        acting["ACTING<br/>pai-speak · pai-light · pai-phonon · pai-body<br/>pai-expression · pai-waking · pai-play<br/>pai-schedule · pai-skills · apps (pai-app@, one per app)<br/>pai-tasks · pai-services"]
        memory["MEMORY AND IDENTITY<br/>pai-memory<br/>known faces, in pai-eyes<br/>voices told apart for a while, in pai-same-voice"]
        life["THE LAMP'S OWN LIFE<br/>pai-setup · pai-cloud · lamp-update<br/>pai-health · pai-selftest · pai-records<br/>pai-control · pai-bridge<br/>systemd keeps them all: pai.target"]
    end
    relay(["The company relay<br/>speech-to-text · chat · speech"])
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
- **Off the lamp:** `pai-hear`, `pai-mind`, `pai-speak`, `pai-thought` and `pai-learn` reach their models through the company's relay, which holds the provider accounts; pai-cloud keeps the lamp on the company's broker, where the phone app sees it; lamp-update reads signed builds from the update feed.

**Senses**

| Program | What it does | Doc |
|---|---|---|
| pai-sound, pai-hear | pai-sound: mic2 with echo cancelling, on `mic2/audio` and `mic2/over_voice`; pai-hear: speech into words, on `hearing/turn` and `hearing/line` | [hear-and-speak.md](hear-and-speak.md) |
| pai-name | hears the call in `mic2/audio` ("Hey Lamp"; "Hi Lamp" and "Hello Lamp" are calls too, by the product owner's rule) and publishes `name/heard` | [name.md](name.md) |
| pai-ears | mic1: sound classes, sudden sounds, the room's sound; `microphone.stream` for developer access | [ears.md](ears.md) |
| pai-eyes (+ camera helper) | the camera: faces, where they are, turned to the lamp or not, mouth moving, known faces; the picture for a look | [eyes.md](eyes.md) |
| pai-controls | the button and the head's touch pads: taps, holds, strokes; and the privacy slide's position, on `controls/state` | [controls.md](controls.md), [privacy-switch.md](privacy-switch.md) |
| pai-seen | activity at the desk and sitting time; posture, off in the product since 30 Nov | [seen.md](seen.md) |
| pai-air (+ its bus clock) | the air sensor | [air.md](air.md) |
| pai-npu | the only owner of the board's NPU (`/dev/vipcore`), with its models fetched from the Skills Store's model folder; its private services on the bus (`npu/look`, `npu/activity`, `npu/asd`, `npu/body`, `npu/app`) are asked by the eyes, but `npu/app` by pai-control for an app's pictures | [npu.md](npu.md) |

**World and deciding**

| Program | What it does | Doc |
|---|---|---|
| pai-world | one snapshot of the moment, `world/state`, from more than forty topics, once a second and on change, each value good for 3 s. Counts and closed states only. Run by the product unit | [world.md](world.md) |
| pai-act | Carries out what the lamp's minds ask on `act/request`: one turn at a time for each device, by one fixed rank, holding only for safety and privacy. No model. It took `pai-choice`'s place on 24 Dec 2026 ([choice.md](choice.md)) | [act.md](act.md) |

**Acting**

| Program | What it does | Doc |
|---|---|---|
| pai-mind, pai-speak, pai-light | pai-mind: whom a line was for, and the answer; pai-speak: words into speech, asked on `speak/say`; pai-light: the ring | [mind.md](mind.md), [hear-and-speak.md](hear-and-speak.md), [light.md](light.md) |
| pai-phonon | the voice that runs on the lamp, for a person who chose it in the app: Phonon 31m on the CPU, one sentence at a time for pai-speak, with no key and no cloud. Started only once it is chosen | [phonon.md](phonon.md) |
| pai-body (+ body-port) | the servos: standing, turning, gestures and their limits; the lean check before a pose | [body.md](body.md), [lean.md](lean.md) |
| pai-expression | posture, glances, nods and the light's face, on one clock with the voice | [expression.md](expression.md) |
| pai-waking | the waking face on the ring, until the voice takes it | [ring-choreography.md](ring-choreography.md) |
| pai-play | an inert unit kept for existing installations; it exits at once | — |
| pai-schedule | reminders and timers: kept, made due, delivered | [schedule.md](schedule.md) |
| pai-skills (+ manage helper) | runs installed skills: their triggers, their steps | [skills.md](skills.md), [skill-format.md](skill-format.md) |
| pai-apps (folders, start, manage, one unit per app) | apps: programs a developer writes with the SDK, published to the Skills Store and installed from the phone app; each runs as its own unprivileged unit (`pai-app@<name>`) with its grants | [apps.md](apps.md) |
| pai-tasks | long tasks handed to an agent: OpenClaw, Hermes, Codex or Claude Code, through their gateways | [tasks.md](tasks.md) |
| pai-services | the services a person links in the app (Gmail, Calendar, Drive, Slack, GitHub and others). In the product whoever speaks is taken as the owner (`PAI_PRIVATE_ROOM=on` in pai-mind, pai-thought, pai-act, pai-skills and pai-services, the lamp as a private room); the owner-only checks stay in the code, off | [services.md](services.md) |

**Memory and identity**

| Program | What it does | Doc |
|---|---|---|
| pai-memory | what the lamp remembers across days: remember, recall, forget, scoped to a person or the room. It also keeps the day's record: what the lamp did, who asked and why, on the lamp only, for a day at most, until a forget (contract 0.124) | [memory.md](memory.md) |
| (in pai-eyes) | known faces, kept on the lamp only | [eyes.md](eyes.md) |
| pai-same-voice | whether two lines were the same voice, by prints held in memory only and never a name | [same-voice.md](same-voice.md) |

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

The code has 75 folders under `crates/`. Besides these programs it holds libraries: `msgs` (every bus message, defined once), `bus`, `ipc`, `audio`, `ring` (one frame for the ring of light), `ring-loop` (the ring's faces and the loop that draws them, which `pai-light` runs), `camera`, `gemini` (the first route's link), `turn-end` (Smart Turn) with `turn-end-wire`, `turn-owner`, `agent-gateway`, `local-time`, `care` (the check for words of self-harm and its line, for the voice and the mind), `environment`, `checked-replace`, `pai-env` (settings read under their new and old names), `robot-file` (robot.toml and ROBOT.md), `lean` (the balance arithmetic), `near-call`, `same-voice`, `voice-processes`. There are also tools that no lamp runs as a service: `vision-eval`, `sim` (the virtual lamp), `sound-fixtures`, `observer`, `memory-bench`, `memory-tiers`, `station`, `settings`, `surround`, and `test-support`.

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
    V["pai-speak"]
    N["pai-name"]
    subgraph ROOT["/run/pai-bus"]
        subgraph K["voice/state/ (kept)"]
            kp["pubs/speak.PID.BOOT<br/>the publisher's lease"]
            kl[("latest<br/>the newest value")]
            ks["subs/<br/>a socket per reader:<br/>expression, world, skills, …"]
        end
        subgraph E["name/heard/ (event)"]
            ep["pubs/name.PID.BOOT"]
            es["subs/<br/>hear, mind,<br/>attention, world, …"]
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
    mic(["mic2"]) --> V["pai-sound<br/>echo cancel"]
    V -- "mic2/audio · event<br/>20 ms blocks, 50 a second" --> N["pai-name<br/>the name model"]
    N -- "name/heard · event<br/>its first sign" --> VR["pai-hear<br/>the line it is in"]
    N -- "name/heard · event<br/>score 0 to 1, ago_ms" --> T{{"name/heard"}}
    T --> C["pai-mind: the call's judge<br/>the name settles the call"]
    T --> B["pai-attention<br/>turns the head to the caller"]
    T --> X["pai-act<br/>its own turns"]
    W --> P["pai-expression<br/>perks up, from world/state"]
    T --> D["pai-control<br/>a paired computer's watch"]
    T --> S["pai-skills<br/>a skill's trigger"]
    T --> W["pai-world<br/>the moment's snapshot"]
```

1. **Declared once,** as `NameHeard` in `crates/msgs`: type `pai_msgs/NameHeard` v1, an event, with a score from 0 to 1 and `ago_ms`, how long before sending the name began. Its check refuses a score outside 0 to 1, and a reader asks for that type when it subscribes.
2. **The sound:** pai-sound publishes mic2's echo-cancelled sound on `mic2/audio`, 16 kHz mono in 20 ms blocks, about 50 a second. pai-name reads it, and so does pai-eyes, for whether someone is talking (`PAI_EYES_SPEECH_OWN=on` in the product unit; [eyes.md](eyes.md)).
3. **The hearing:** pai-name scores the sound with the name model. It publishes `name/heard` from the first sign, while the name is still being said, again as it gets surer, and once more when it is over, with the highest score. The first sign turns the head to the caller before the name is over.
4. **The readers,** each with its own copy on its own socket: pai-hear, pai-mind, pai-attention, pai-act, pai-control, pai-skills and pai-world.
5. **Nothing is kept,** which is right for "the name was just said": a late reader must not take an old call for a new one. What a late reader must know, such as whether the voice is listening, is a kept topic (`voice/state`).

## The voice

Three programs carry a talk: `pai-hear`, `pai-mind` and `pai-speak`. Speech-to-text (Deepgram `nova-3-general`), the chat (DeepSeek `deepseek-flash`, with thinking off) and speech (ElevenLabs `eleven_v4_turbo`, in the voice Piper by default for English since 23 Dec 2026, #12794) are reached through the company's relay, which holds the provider accounts; the lamp holds only its own relay key, unless the person gave their own keys ([own-keys.md](own-keys.md)).

### One voice turn

```mermaid
sequenceDiagram
    autonumber
    actor P as Person
    participant V as pai-sound, pai-hear, pai-mind, pai-speak
    participant N as pai-name
    participant B as pai-attention, pai-body, pai-expression
    participant R as The relay (Deepgram, DeepSeek, ElevenLabs)
    P->>V: "Hey Lamp, what's on today?"
    V->>N: mic2/audio: echo-cancelled, 20 ms blocks, all the time
    Note over V: its speech detector opens a line
    V->>R: the line's sound, streamed from its start (speech-to-text)
    N-->>V: name/heard, from its first sign
    B-->>P: reflexes: it looks up and perks up
    V-->>P: the ring shows listening
    Note over N,B: reflexes stay local and instant: no Policy, no network
    Note over V: the person stops: Smart Turn on the lamp confirms<br/>400 ms of silence (longer if it's unsure)
    R-->>V: the final words, about 1.0 s after that
    Note over V: pai-mind judges whom the line was for: its name was heard, so it answers.<br/>A line with no name and no tap is asked of the model.<br/>The world's picture is read, never waited on.
    V->>R: the words and their context to the chat (DeepSeek), with tools
    R-->>V: the first text, about 1.0 s
    V->>R: the answer's text to speech (ElevenLabs)
    R-->>V: the first audio, about 0.8 s, then a stream
    V-->>P: the answer plays on the speaker
    Note over P,V: a follow-up needs no name: the model judges from the talk so far<br/>whether it was for the lamp
```

- **The call** ([call.md](call.md)), judged by `pai-mind` once for each line:
  - a line is answered when it opens with the name: pai-name heard "Hey Lamp" (or "Hi Lamp", "Hello Lamp") at its start, or its words begin "Hey Lamp" (#10612, 15 Dec); or when it follows a tap on the head or a press of the button;
  - any other line is asked of the model once its words are in: was it said to the lamp?
  - how long ago the lamp spoke or was called is told to the model, and calls nothing by itself;
  - "OK Lamp" isn't a call.
- **Where the time goes,** from the person's last word to the answer's first sound (lamp-dbda, 11 Dec, played calls, the product's settings, medians; #9658):
  - deciding the person has finished: 400 ms when Smart Turn v3.2 says the person is done (1.5 s when it says no, 1.2 s in between, 600 ms with no judgement; what `pai-mind` says of the pause comes first);
  - the final words from speech-to-text: about 1.0 s after that, and the chat can't start until they're in;
  - the chat's first words: about 1.0 s after it's sent, about 0.6 s of it before the relay's first reply;
  - first words to the first answer audio: about 0.8 s.
  - **Total:** 4.2 s p50 and 6.2 s p90 on 24 replies; the stage medians sum to about 3.1 s, and the tails are long. Timed from the final words alone, the release gates of 15–16 Dec measured 1.0–1.25 s p50 on 100–200 calls each.
  - **Target:** 2.2 s at the median (the goals page); the work is on the slow turns, not on a faster median.
- **The core loop keeps off this path, by design:**
  - reflexes stay local and instant: the wake word, the privacy cut, the perk-up, the light;
  - `pai-mind` decides whether to answer. The comparison trial (#9146) ended without handing that choice to the Policy, and it was removed on 13 Dec;
  - Jev is never on the answer's critical path: its decisions took about 0.35–0.51 s on one lamp on 1 Dec (its own `took_ms`), and it is no longer asked;
  - the world's picture, published once a second, is read as each turn's message is made and never waited on.
- **The say service:** other parts ask `pai-act`, the one door to the lamp's voice, which has `pai-speak` say the line on `speak/say` once its turn comes. The SDK bridge's `voice/say`, pai-seen, pai-cloud's onboarding page and pai-setup all go that way; nothing serves `say.sock` any more. A due reminder is said by the mind, through `pai-act`, as any talk ([schedule.md](schedule.md#how-a-due-one-is-said)).
- **The first route** (Gemini Live) was removed from `pai-voice` on 23 Dec: the second route is its only one, and the voice does not start without it. The client in `crates/gemini` followed on 24 Dec; the crate stays for the shape of a function, the bounds on notes and pictures, and the checks on the provider file.

## Privacy and data

**The privacy slide stops sound and pictures at the source** ([privacy-switch.md](privacy-switch.md)):

```mermaid
flowchart LR
    slide["The privacy slide"] --> controls["pai-controls<br/>reads its pin"]
    gate -- "gate/senses" --> voice["pai-sound<br/>stops mic2"]
    controls -- "controls/state" --> gate["pai-gate"]
    gate -- "gate/senses: open is good for 1.5 s,<br/>a shut holds at once" --> ears["pai-ears<br/>drops mic1"]
    gate -- "gate/senses" --> others["pai-seen: no frames"]
    gate -- "gate/senses" --> eyes["pai-eyes<br/>closes the camera"]
    gate -- "gate/senses: pai-light" --> ring["a red breath"]
```

- pai-controls reads the slide and publishes its position on `controls/state`. pai-gate turns that into `gate/senses`, good for 1.5 s and said twice a second: the room's microphone and the camera work only while a fresh word says open. pai-sound does the same for the microphone it owns.
- With the slide closed, pai-sound stops mic2, pai-ears drops mic1, pai-eyes closes the camera, pai-seen takes no frames, pai-control refuses a computer's camera and microphone, and pai-bridge reads and sends no frame. The ring shows a red breath; the owner can pick red, dim or off, which changes only the light.
- **The mute is not the slide.** `gate/muted` is `pai-gate`'s: asleep (a hold, or "Lamp, go to sleep"), or muted by a person or a paired computer. A tap or a press wakes it. In the product a sleeping lamp doesn't listen for its name.

**What stays on the lamp, and what leaves it, each for one job:**

```mermaid
flowchart LR
    subgraph LAMP["The lamp"]
        faces[("known faces: names and<br/>face prints, no pictures")]
        prints[("voices of the last lines:<br/>pai-same-voice, in memory only")]
        memory[("memory: pai-memory<br/>has no network")]
        voice["pai-hear, pai-mind, pai-speak"]
        policy["pai-thought"]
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
    policy -- "the moment as text, heard lines among it,<br/>and the camera's newest pictures, for the stream" --> relay
    seen -- "a desk frame, encrypted" --> perception
    cloud -- "health and crash reports:<br/>numbers from fixed lists" --> broker
    tasks -- "a task's words" --> agent
    control -- "camera pictures,<br/>with developer access on" --> computer
    voice -.->|"the same as to the relay,<br/>on the own-keys route"| providers
    services -- "a request the person's words need" --> linked
```

- **Never leaves the lamp:** known faces (names and face prints, no pictures), the voices `pai-same-voice` tells apart (held in memory only), and memory's store (pai-memory runs with no network).
- **Leaves, each for one job** (the full list with each path's switch is [core-loop.md, Communication](core-loop.md) and each program's own doc):
  - speech-to-text gets the sound of each line `pai-hear` transcribes: every line its detector opens, since the call is decided from the words afterwards. Limiting it to called lines (#9151) was closed on 9 Dec, not built;
  - the chat model gets the line it answers with its context, and a picture when the person asks the lamp to look; and the stream's model gets the camera's newest pictures all day while the lamp is awake and the camera is open. It may search the web with the words a question needs. The nightly pass of `pai-learn` (once a day is over, in the lamp's quiet, slide open) sends each known person's day before, as text;
  - the stream's model (Qwen 4, through the relay) gets the lines heard as text, in each step; Jev's service gets nothing any more;
  - pai-seen sends a desk frame, encrypted, for activity labels (eating, drinking, a break). Noticing is on by default, and "stop looking at my desk" keeps a no. The ring shows its mark before any frame goes out, as it does for a paired computer's camera ([seen.md](seen.md));
  - health and crash reports hold numbers, yes-or-no values and names from fixed lists, never words, sound or pictures. They are on by default, and the person's no stops them ([Health](#health-crash-reports-and-the-self-test));
  - a task's words go to its agent and the agent's model ([tasks.md](tasks.md));
  - the public SDK bridge accepts unpaired computers on the same network by default after setup. The privacy slide and the lamp's mute block camera access ([developer kit lifecycle](developer-kit-product.md));
  - the paired control service listens by default after setup and gives a paired computer on the local network the camera's pictures, and the microphone only with `PAI_CONTROL_MICROPHONE=on`, off by default ([control.md](control.md));
  - pai-services sends the services the person linked in the app (Gmail, Calendar, Drive, Slack, GitHub and others) the requests their words ask for: reading the calendar, sending a mail;
  - on the own-keys route, with the person's own provider keys, `pai-hear`, `pai-mind` and `pai-speak` reach the speech, chat and voice providers directly instead of through the relay. What it sends is the same as on the relay's line above;
  - with Phonon chosen ([phonon.md](phonon.md), off until the person picks it), the lamp makes its speech on the lamp, and the answer's text doesn't go to a speech provider.
- **The private room** (`PAI_PRIVATE_ROOM=on` in pai-mind, pai-thought, pai-act, pai-skills and pai-services): the lamp is a private room between it and its owner, so whoever speaks to it is taken as the owner. The linked services read and write for any spoken line, and each line hears and changes every reminder. Memory's scopes don't change, and the owner's typed name is still told only to the owner's own known face ([switches.md](switches.md)).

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
        tS["Senses"] -- "most topics go<br/>straight to the actors" --> tA["Actors<br/>speak · body · expression · skills"]
        tW -- "world/state, world/events" --> tP["pai-thought and pai-mind"]
        tP -- "act/request, through pai-act" --> tA
        tS --> tW["pai-world<br/>world/state, once a second"]
        tW -- "what is there now" --> tA
    end
```

- **World state reaches the minds and most actors.** The product publishes `world/state` after setup; `pai-mind` reads it as each turn's message is made, `pai-thought` at every step, and body, expression, light and others follow it. No switch turns that off.
- **There is no Policy program any more.** `pai-thought` decides what the lamp starts by itself, from `world/state` and `world/events`.
- **What the minds want goes by `pai-act`.** It gives each device one turn at a time. It still writes `policy/decisions` for the rc12 SDK, and no program on the lamp reads it. Jev is not asked.
- **`pai-mind` judges** whether a line was for the lamp ([call.md](call.md)). A comparison with Jev's verdict (#9146) kept it that way, and its observer was removed on 13 Dec.
- **The actors listen to the senses themselves:**

| Sense topic (from) | Read directly by | What it does for the person |
|---|---|---|
| `name/heard` (pai-name) | pai-attention, pai-mind, pai-hear, pai-act (pai-expression has it from `world/state`) | the lamp looks up and perks up at "Hey Lamp", and the line is answered |
| `controls/touch`, `controls/touch_state` (pai-controls, about 10 a second) | pai-gate (a stop), pai-mind (a tap calls the lamp), pai-light, pai-body (standing up after its strain guard), pai-setup (the reset hold); pai-expression has it from `world/state` | a touch on the head gets a reaction; a hold puts the lamp to sleep, and a tap wakes it or stops its talk; petting ends the walk's touch step |
| `controls/state` (pai-controls, about 49 a second) | pai-gate (the privacy slide, the button) | closing the slide cuts the microphones and the camera at once; the button stops the lamp talking |
| `humans/faces/tracked` (pai-eyes, about 4 a second) | pai-attention, pai-skills, pai-seen (pai-expression has it from `world/state`) | the lamp looks at the person; a skill speaks only with someone there |
| `ears/sudden` (pai-ears) | pai-world, whose picture pai-expression reads | a startle at a sudden sound |
| `ears/classes` (pai-ears, 2 a second) | pai-world (`heard`) | the thinking knows of a laugh and of music |
| `room/activity` (pai-eyes), `humans/doing` (pai-seen) | pai-skills (sit-back), pai-expression, pai-world (`signals.desk`) | a nudge to sit back, and the mind knows how long the person has been at the desk |
| `air/state` (pai-air) | pai-world | the voice can say what the air is like when asked; the air-nudge skills are optional, installed by choice (#10573) |

pai-skills reads only the topics its installed skills' triggers name, so its rows change with the skills; the rows above name the skills the product installs by default.

- **Nothing closes the loop:** no part publishes `actions/done`, and there is no feedback topic.

**The plan to close it** (#9152, paused since 9 Dec), and where each step stands:
1. **Every action is visible:** each direct call publishes `actions/done` (#9145). Merged, off: no part publishes it.
2. **The Policy reads only the world:** pai-world gives one picture of the moment (#9154). pai-world runs, and `pai-thought` and `pai-mind` read it; the Policy is gone.
3. **The actors act on the Policy's grants, not on raw senses,** for the lamp's own initiative and for answers: skills ask by rule, and the voice proposes "answer this" (#9146). Merged, off for skills (`--gate-by-rule`); the voice's proposal was dropped.
4. **Self-scoring closes the loop:** what happens after each action is scored on the lamp, then across lamps (#9147). Not built.

Reflexes stay direct by design: the look-up at "Hey Lamp", the privacy cut, the perk-up and the light following the voice never wait on the Policy ([core-loop.md](core-loop.md), rule 2).

## Skills, apps, tasks and the developer platform

- **Skills** ([skills.md](skills.md)): a folder in the open `SKILL.md` format plus `skill.toml` (triggers on bus topics, steps that call services, its own moves and lights). pai-skills runs them. On Brain v3 a skill's trigger starts nothing by itself: the stream (`pai-thought`) asks its model whether a skill fits the moment, from the skill's own sentence, and asks for it on `skills/run`. Three things keep their own clock: a reminder the person set, said in its own words when it's due; a warning (Smoky air); and the lamp's own sleep. A run a person asks for is never weighed. A skill is data and steps. A script step (a task's script, or a `run` step) runs under the skill's own grants in either format; format 2 changes only how `look` and `camera` are read ([skills.md](skills.md), [skill-format.md](skill-format.md)).
- **Apps** ([apps.md](apps.md)): programs written with the SDK, from the Skills Store, each running as its own unprivileged unit (`pai-app@<name>`, or `pai-app-net@<name>` when it asks for the network) with the grants the owner gave it.
- **Tasks** ([tasks.md](tasks.md)): the talk hands a long job to an agent through pai-tasks, and the lamp says the result when it's done. On the lamp that is OpenClaw or Hermes, and Codex or Claude Code once the app installs them; on the person's computer through Harness, Codex, Claude Code, OpenCode, Devin or Hermes.
- **The developer platform** ([develop.md](develop.md), [control.md](control.md), [cheat-sheet.md](cheat-sheet.md)):
  - `pai-bridge` serves the public SDK on port 8765 after setup. Any computer on the robot's own network can connect and deploy programs without pairing or approval.
  - `pai-control` serves a separate WebSocket over TLS on port 7731. It still uses a pairing code, spoken PIN, grants and leases. The person can always take control back.
  - Both listeners start by default. The app's **Connect SDK** switch closes or reopens them together.
  - Clients: the PhysicalAI CLI (`pai`), the Python and JavaScript SDKs, an MCP server (`pai-mcp`) and an agent skill. A virtual lamp (pai-sim, with the real pai-control and pai-body) runs on a computer.
- **Memory** ([memory.md](memory.md)): pai-memory keeps what the lamp remembers across days. `pai-mind` asks it by private calls on the bus (`memory/remember`, `memory/recall`, `memory/forget`), scoped to a known person or to everyone in the room. pai-memory runs with no network. A forget is said on `memory/forgot`, and the rules a person teaches are said on `memory/rules`.

**A skill, from the app to a run:**

```mermaid
sequenceDiagram
    participant App as Phone app
    participant C as pai-cloud
    participant M as pai-skills-manage
    participant S as pai-skills
    participant P as pai-thought, through pai-act
    participant V as pai-speak
    App->>C: install a skill (skills.install)
    C->>M: the package, on the manage socket
    Note over M: fetch it, check its SHA-256 and signature,<br/>put it in the skills folder
    Note over S: loads it, and subscribes to the topics its triggers name
    Note over S: a trigger fires, for example someone sits at the desk
    opt a trigger starts the run (a warning runs at once instead)
        Note over S: the run is offered and waits
        P->>S: skills/run: now, when the stream picks the moment
    end
    P->>V: what its steps have to say, asked of pai-act (act/ask), on speak/say
    Note over S,V: a run a person asks for (the model's use_skill) is never weighed
```

**Work handed to an app or an agent:**

```mermaid
sequenceDiagram
    actor P as Person
    participant V as pai-mind and its model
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
    V->>T: tasks/request (start_agent_task): the asking is the yes
    T->>G: the task: OpenClaw, Hermes, Codex or Claude Code on the lamp,<br/>or an agent on a computer through Harness
    G-->>T: progress, then the result
    T-->>V: tasks/progress
    V-->>P: the result, said when it's ready
```

- **An app gives Lamp's model tools.** The person talks to one Lamp, and Lamp's model holds the conversation ([app-tools.md](app-tools.md)); `pai-mind`'s side of both, an app's tools and its spoken trigger, is always on, as is pai-control's side. An app reaches the lamp only through pai-control's apps socket.
- **Work reaches an agent three ways:** from the talk, as a person asks for it; from a skill's task (`do.task`); and from the phone app, which can ask the lamp to make a skill or upload a skill file that runs through the lamp's Hermes. `pai-mind` tells the result; there is no task-news skill any more.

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
        m["pai-setup meeting<br/>what it hasn't met yet: somebody seen,<br/>a face kept, its head patted, its name called"] -- "setup/meeting" --> w["pai-world"] -- "world/state" --> t["pai-thought and pai-mind<br/>say and do what they choose"]
    end
```

- **pai-setup runs only while the marker is missing** (`/var/lib/pai-setup/done`): it raises the hotspot, serves the setup page, joins the home's Wi-Fi and writes the marker. After that its helpers make the changes: the app asks through pai-cloud for a new Wi-Fi network (wifi), the person's own keys (keys) and other changes (change); recover raises the hotspot again when the saved network is gone; and holding the reset button for 5 s takes the lamp back to setup and wipes the person's data (reset).
- **The marker starts the lamp:** `pai-setup-done.path` starts `pai.target`, and each part waits for the marker.
- **The first talk** ([brain-v3-first-talk.md](brain-v3-first-talk.md)): the lamp is told what it doesn't know yet, as its own curiosity, and has the conversation. There are no steps, no fixed lines and no time limit. An update waits until that talk is over, for at most eight rounds.
- **A face is kept only when the person agrees.** The product owner's rule of 28 Nov (#8971), that setup doesn't end without a face, isn't enforced: what the lamp still doesn't know stays open, and it may ask on another day. While it doesn't know who is there, it keeps nothing about a person in memory.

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
| **reflex** | An instant reaction inside one program that never waits on a model: the look-up at "Hey Lamp", the privacy cut, the perk-up, the light following the voice. |
| **world** | `world/state`, from pai-world: one picture of the moment, counts and closed states only. Enabled after setup (#9161). |
| **Policy** | pai-policy, removed on 20 Dec 2026: it decided whether and when the lamp acts, never what it says, rules first and Jev where it wins. Its choice went to `pai-choice`, which is gone too since 24 Dec 2026: the stream decides ([choice.md](choice.md)). |
| **Jev** | A decision model (TypeSafe `jev-1.13`), not a language model. Given a situation and a small multiple-choice question, it returns a choice with a probability. Nothing on the lamp asks it any more: the program that did, `pai-policy`, is gone. |
| **shadow** | Run and logged beside the real decider, and never acted on. |
| **actor** | A part that does the work: the voice, the body, expression, the ring, skills, an agent. |
| **self-scoring** | The core loop's feedback: each lamp scoring its own actions from what happens next. Not built; #9147 closed on 9 Dec with the core loop's steps paused. |
| **the call** | "Hey Lamp", "Hi Lamp" or "Hello Lamp", heard by pai-name at a line's start, or "Hey Lamp" at the start of its words, or a tap on the head. Any other line is asked of the model: was it said to the lamp? "OK Lamp" isn't one. |
| **the window** | The 20 s after the lamp's last words, once a rule by which a follow-up needed no name. Now `pai-mind` asks the model whom each line was for, and the time since it spoke calls nothing by itself. |
| **the slide** | The privacy slide on the lamp. Closed, the microphones and the camera are off at the source. |
| **the private room** | `PAI_PRIVATE_ROOM=on`: whoever speaks to the lamp is taken as its owner. |
| **switch** | A `PAI_…` setting in a product unit that turns one behaviour on or off. Each has its row in [switches.md](switches.md). |
| **skill** | A folder in the open `SKILL.md` format plus `skill.toml`: triggers on topics, and steps that call services. pai-skills runs it ([skills.md](skills.md)). |
| **app** | A program a developer writes with the SDK, from the Skills Store, running as its own unprivileged unit (`pai-app@<name>`) with the grants the owner gave it. It gives Lamp's model tools ([apps.md](apps.md)). |
| **task** | A long job handed to an agent through pai-tasks. The lamp says the result when it's done ([tasks.md](tasks.md)). |
| **agent** | A worker that takes a task and works on it for minutes, with tools: OpenClaw, Hermes, Codex or Claude Code on the lamp, or Codex, Claude Code, OpenCode, Devin or Hermes on a computer through Harness. |
| **the relay** | The company's server between the lamp and its cloud models (Deepgram, DeepSeek, Qwen, ElevenLabs). It holds the provider accounts; the lamp holds only its own relay key. |
| **A/B** | Some parts of a lamp running a pull request's build and switches, to compare with the product. The core loop's A/B ran on one lamp in early December. |
| **builder** | An agent session that builds pai, with a role file in `team/builders/`. |
| **pai-voice** | The old voice program: no unit runs it since `pai-sound`, `pai-hear`, `pai-mind`, `pai-speak` and `pai-light` took its work. The signed update channel keeps the name `lamp-voice`. |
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

From a lamp running the build `a3a77b0dc8` on 27 Dec 2026 at 16:20 GMT+7, **one look, read from the bus root by a script that mirrors `pai-bus topics` and `pai-bus info`** field for field (#11763). The product doesn't install the `pai-bus` binary. The list holds names, declarations and headers only, never a message's body. There were:
- **488 topic folders:**
  - **219 topics,** listed below; 71 of them had a live publisher at that moment. A program that says something only now and then may show none.
  - **268 private-call plumbing folders:** the `request`, `reply` and `done` of 82 private services, and the `goal`, `cancel`, `feedback`, `result` and `status` of 3 actions (`speak/say`, `tasks/run`, `voice/say`).
  - **1 of a person's own** (below `memory/people`), which no list names.
- **"Published by"** is a publisher whose lease was renewed within the bus's 3 s; older entries, left by restarts, are not counted. **"Read by"** is a subscriber socket that was listening, by its bus name: `call` is `pai-mind`'s, `ring` and `light_ring` are `pai-light`'s, `replies` is `pai-control`'s. A program that looks at a kept value now and then holds no socket and isn't in it. A recorder that was running for a count is left out. "—" means none.
- A topic can be declared by a reader before any writer, so a topic with no publisher isn't necessarily unused. Most of the `voice/*` topics with nobody on either side were the old voice's, which ran on this lamp earlier.
- On a lamp moved from the old names, `/run/pai-bus` is a link to the bus's original folder, which the move keeps.

| Topic | Published by | Read by | Kind |
|---|---|---|---|
| `account/state` | — | world | kept value |
| `act/holds` | — | — | — |
| `act/holds/act` | — | — | kept value |
| `act/holds/body` | — | — | kept value |
| `act/holds/light` | light | — | kept value |
| `act/holds/mind` | — | — | kept value |
| `act/holds/schedule` | — | — | kept value |
| `act/holds/skills` | — | — | kept value |
| `act/holds/sound` | — | — | kept value |
| `act/holds/speak` | — | — | kept value |
| `act/holds/tasks` | — | — | kept value |
| `act/library` | act | expression, mind, thought | kept value |
| `act/now` | act | call, expression, stop | kept value |
| `act/progress` | — | act, call, mind, replies, thought, world | events |
| `act/request` | thought | act, bridge, call, light, mind, skills_stop, speak, thought, world | events |
| `act/turns` | act | bridge, world | events |
| `actions/done` | — | — | — |
| `agent/step` | cloud, skills, tasks | control | events |
| `air/state` | air | control, world | kept value |
| `apps/call` | — | bridge, control | events |
| `apps/called` | — | — | events |
| `apps/context` | — | — | events |
| `apps/help` | control | — | kept value |
| `apps/installed` | control | — | kept value |
| `apps/remember` | — | — | — |
| `apps/remembered` | — | — | events |
| `apps/took` | — | — | events |
| `apps/tools` | control | control | kept value |
| `apps/trigger` | — | control | events |
| `apps/triggers` | control | — | kept value |
| `attention/addressed` | — | — | — |
| `attention/focus` | attention | world | kept value |
| `board/heat` | health | — | kept value |
| `board/state` | health | control | kept value |
| `body/gaze_command` | attention | — | kept value |
| `body/gesture` | — | world | events |
| `body/hand` | — | control, posture, world | kept value |
| `body/joint_states` | — | control, expression, posture | kept value |
| `body/lease` | — | act, call, stop | kept value |
| `body/limits` | — | control, posture | kept value |
| `body/mood_command` | — | — | — |
| `body/motors` | — | world | kept value |
| `body/now` | — | act, call, stop, world | kept value |
| `body/posture` | — | act, call, stop, world | kept value |
| `body/request` | — | — | events |
| `body/stand_asked` | — | — | kept value |
| `body/unplug_state` | — | — | kept value |
| `brain/calls` | — | — | events |
| `brain/config` | — | — | kept value |
| `brain/cut` | — | — | events |
| `brain/events` | — | — | events |
| `brain/reply` | — | — | events |
| `brain/run` | — | — | events |
| `brain/turn` | — | — | events |
| `call/pause` | — | hear, speak | events |
| `call/verdict` | — | act, control, gate, hear, mind_answers, mind_pause, speak, tasks, tasks_starts, thought, world | kept value |
| `camera/image` | eyes | — | kept value |
| `character/energy` | — | — | kept value |
| `cloud/model_calls` | — | — | events |
| `consent/state` | setup | eyes_consent, eyes_glimpse_consent, mind, seen_consent, skills_consent, world | kept value |
| `control/skills_waiting` | — | mind_skills | kept value |
| `controls/gesture` | controls | control, world | events |
| `controls/health` | — | — | — |
| `controls/pet` | — | control, ring_head, world | events |
| `controls/state` | controls | gate, world | kept value |
| `controls/touch` | controls | call, control, gate, setup, world | events |
| `controls/touch_state` | controls | ring_touch, world | kept value |
| `ears/classes` | ears | control, world | kept value |
| `ears/level` | ears | hear | kept value |
| `ears/somebody` | — | — | — |
| `ears/sudden` | ears | world | events |
| `ears/voice` | — | — | — |
| `expression/body` | expression | — | kept value |
| `expression/light` | — | — | kept value |
| `expression/rest_request` | — | expression | events |
| `expression/rest_state` | expression | — | kept value |
| `expression/sleep_claim` | — | — | kept value |
| `expression/state` | expression | lamp_seen, world | kept value |
| `eyes/camera_closed` | — | — | kept value |
| `eyes/light` | eyes | world | kept value |
| `eyes/near` | — | — | kept value |
| `gate/hold` | gate | act, call, light, speak, tasks_starts, world | kept value |
| `gate/may_say` | gate | act, mind, speak | kept value |
| `gate/muted` | gate | bridge, control, world | kept value |
| `gate/senses` | gate | bridge, control, ears_privacy, eyes_permit, hear, lamp_seen, learn, light_ring, same_voice, sound, thought, world | kept value |
| `hearing/heard` | hear | call | kept value |
| `hearing/line` | hear | act, bridge, call, control, memory, mind, mind_harm, skills, skills_reads, thought, world | events |
| `hearing/turn` | — | bridge, call, light_ring, speak, world | kept value |
| `hearing/word` | — | call | events |
| `humans/bodies/tracked` | eyes | eyes_presence, world | kept value |
| `humans/doing` | — | world | kept value |
| `humans/doing_more` | — | world | — |
| `humans/doing_now` | — | world | kept value |
| `humans/doing_seen` | — | — | events |
| `humans/faces/tracked` | eyes | control, lamp_seen, skills, world | kept value |
| `humans/familiar` | eyes | world | kept value |
| `humans/gestures` | — | world | events |
| `humans/hands/tracked` | — | control | events |
| `humans/hands/wanted` | — | eyes_hands | kept value |
| `humans/posture` | — | world | — |
| `humans/seems` | — | — | kept value |
| `light/command` | — | light, ring, world | kept value |
| `light/drawn` | — | control, world | kept value |
| `light/mark` | — | — | events |
| `light/mark_drawn` | — | — | events |
| `light/outranked` | — | — | events |
| `light/reached` | — | light | events |
| `light/request` | — | light | events |
| `light/show` | light | act, ring, world | kept value |
| `light/state` | ring | act, control, light, world | kept value |
| `light/test` | — | ring | — |
| `memory/ahead` | memory | — | kept value |
| `memory/forgot` | — | lamp_seen, mind, tasks, thought, world | — |
| `memory/forgot_one` | — | mind, tasks, thought, world | events |
| `memory/pages` | memory | mind, thought | kept value |
| `memory/rules` | — | — | kept value |
| `memory/today` | — | mind | kept value |
| `memory/week` | — | mind | kept value |
| `messages/out` | — | cloud | — |
| `mic1/audio` | — | — | events |
| `mic2/audio` | sound | eyes_speech, hear, name | events |
| `mic2/over_voice` | sound | hear, stop | events |
| `mind/decision` | mind | act, bridge, replies, speak, thought, world | events |
| `mind/state` | thought | world | kept value |
| `mind/turn` | — | — | — |
| `mood/nudge` | — | — | — |
| `mood/state` | — | — | kept value |
| `name/heard` | name | act, call, control, hear, world | events |
| `name/near` | — | — | events |
| `name/nearing` | — | — | events |
| `name/rising` | — | — | events |
| `onboarding/pending` | — | — | kept value |
| `output/caps` | volume | — | kept value |
| `peek/monitor` | — | — | kept value |
| `policy/decisions` | — | — | events |
| `relay/near` | — | hear, mind_near, speak | kept value |
| `reports/request` | — | cloud_reports | — |
| `reports/state` | cloud | — | kept value |
| `robot/did` | — | — | events |
| `robot/health` | health | world | kept value |
| `robot/online` | health | light_ring | kept value |
| `robot/outcome` | — | — | events |
| `robot/pause` | — | control | — |
| `robot/selftest` | — | health | kept value |
| `robot/shutdown_request` | — | setup | events |
| `room/activity` | eyes | lamp_seen, skills, world | kept value |
| `room/presence` | eyes | lamp_seen, world | kept value |
| `room/state` | — | — | kept value |
| `room/stood_up` | — | control, lamp_seen, skills, world | events |
| `schedule/due` | schedule | mind_due, tasks_due, world | kept value |
| `schedule/list` | — | — | — |
| `schedule/next` | schedule | world | kept value |
| `seen/doing` | — | — | — |
| `seen/opt_in` | lamp_seen | eyes_visits | kept value |
| `selftest/speaker` | — | — | kept value |
| `selftest/speaker/request` | — | sound | — |
| `setup/character` | — | thought | kept value |
| `setup/language` | — | hear | kept value |
| `setup/meeting` | — | world | — |
| `setup/place` | — | — | kept value |
| `setup/voice` | — | — | kept value |
| `setup/zone` | — | world | kept value |
| `skills/ask` | — | — | events |
| `skills/changed` | skills | mind, schedule, thought | kept value |
| `skills/events` | skills | call, stop | events |
| `skills/holds` | — | — | kept value |
| `skills/impulses` | — | — | kept value |
| `skills/tasks` | — | — | events |
| `skills/tools` | — | — | kept value |
| `speaker/audio` | — | — | events |
| `speaker/play` | speak | sound | events |
| `speaker/played` | sound | call, ears_own, expression, hear, light_ring, name, speak, stop, world | events |
| `speaker/state` | volume | — | kept value |
| `speaker/volume` | — | control | kept value |
| `stop/heard` | stop | call, gate, hear, world | events |
| `stop/settled` | call | gate | kept value |
| `talk/state` | mind | world | kept value |
| `tasks/approvals` | — | — | events |
| `tasks/engines` | tasks | — | kept value |
| `tasks/progress` | tasks | act, control, mind, mind_work, world | kept value |
| `tasks/request` | — | tasks_starts | events |
| `tasks/request/done` | — | — | — |
| `tasks/result` | — | — | — |
| `tasks/sign_in` | — | thought, world | kept value |
| `tasks/status` | tasks | control, world | kept value |
| `tasks/step` | — | — | — |
| `thought/listening` | — | — | events |
| `thought/step` | thought | — | events |
| `update/check` | — | — | — |
| `update/engine_install` | — | — | — |
| `update/status` | — | — | kept value |
| `voice/activity` | — | — | kept value |
| `voice/arrival` | — | — | — |
| `voice/camera_permit` | — | — | kept value |
| `voice/care` | — | mind | kept value |
| `voice/decision` | — | — | events |
| `voice/exchange` | — | — | events |
| `voice/heard` | — | — | events |
| `voice/line` | — | act, call, control, mind, name, replies, stop, thought, world | events |
| `voice/link` | — | — | kept value |
| `voice/mute` | — | bridge | kept value |
| `voice/now` | speak | act, expression, lamp_seen, light_ring, world | kept value |
| `voice/phrase` | — | act | events |
| `voice/playout` | — | name, stop, world | events |
| `voice/privacy` | — | — | kept value |
| `voice/progress` | — | expression | kept value |
| `voice/said` | — | name, stop | events |
| `voice/say` | — | — | — |
| `voice/saying` | — | call, name, stop | events |
| `voice/sentence` | — | name, stop | events |
| `voice/sound` | — | expression | events |
| `voice/state` | speak | call, control, expression, gate, light_ring, stop, world | kept value |
| `voice/stt` | — | — | events |
| `voice/timing` | — | — | kept value |
| `voice/turn` | — | — | events |
| `voice/turn_record` | — | control | — |
| `world/doing` | lamp_world | — | kept value |
| `world/events` | — | thought | events |
| `world/state` | lamp_world | act, attention, control, expression, eyes_presence, hear, learn, light, replies, skills, tasks_starts | kept value |
