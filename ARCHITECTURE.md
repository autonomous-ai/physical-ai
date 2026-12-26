# How PhysicalAI works

This page explains how the robot works inside, and why we built it that way. You don't need to know robotics or Rust. It helps if you've done the [half hour in the README](README.md#get-started), because you'll recognise the messages.

We use Lamp as the example. Lamp is a desk lamp with a head on five motors, a ring of light, microphones, a camera, a speaker and touch pads.

## The one idea

**A robot is a group of small programs that send each other messages.**

About thirty of them run on Lamp. Each has one job. `pai-eyes` runs the camera, `pai-body` runs the motors, and `pai-voice` holds the conversation. None of them may reach inside another. If a program wants something, it asks with a message. That's the rule we're building towards: a few older private connections are still there, and we're moving them over.

We could have written one big program, and it would have been easier at first. Here is why we didn't:

- **Failures stay small.** If the camera program crashes, Lamp goes blind, but it can still hear you and answer. It restarts the eyes on its own.
- **You can see everything.** All the important facts travel as messages, so you can watch the robot think with one command: `pai topic sub`.
- **You can join in.** Your program uses the same kind of messages as ours.

The price is that the messages have to be designed with care. When something behaves strangely on a robot, the cause is often between two programs, not inside one.

## Two kinds of message

### Topics: telling

A topic is a named stream of news, such as `room/presence`. One program publishes, and anyone can listen. The publisher never waits, and never learns who listened.

Topics come in two kinds, and mixing them up is the most common beginner's mistake:

| | A state | An event |
|---|---|---|
| It says | how things are | that something happened |
| Example | `room/presence`: someone is here | `ears/sudden`: there was a loud clap |
| If you start listening late | you get the newest value at once | you missed it |
| If you react to every message | you'll react over and over | that's usually right |

The nodding robot in the README treated a state like an event.

A state can also be old. If the eyes stop working, the last thing they said is still there: "someone is here", ten minutes after everyone went home. So before you trust a state, ask how you would know if it had stopped being true.

### Services: asking

A service is a question with one answer. You ask `voice/say` to say "Hi", and it answers `spoken`.

Read the answer closely, because it only promises what it says. When you ask the body to nod, you first get `sent`: your request was delivered. It doesn't mean the robot nodded. The body may refuse because someone is holding its head. To know that the nod happened, listen to `body/gesture`, which says `began` and then `over`.

## The five layers

```text
  1  ROBOT       camera · microphones · touch · air · motors · light · speaker
        │  pictures and sound
        ▼
  2  SENSES      pai-eyes · pai-ears · pai-name · pai-controls · pai-air
        │  facts
        ▼
  3  KNOWLEDGE   pai-world: what's happening now                      ◀──┐
        │        pai-memory: what it remembers                           │
        │  one shared picture                                            │ what it did,
        ▼                                                                │ and how it went
  4  BRAIN       reflexes    ·   quick thinking   ·   slow thinking      │
        │        at once         a second or two      minutes            │
        │        in each part    pai-voice            pai-tasks          │
        │  requests                                                      │
        ▼                                                                │
  5  ACTIONS     pai-body: motors · pai-expression: posture and light  ──┘
                 pai-voice: speech
```

`pai-voice` is there twice because today it does several jobs: it hears the words, holds the conversation and speaks.

### 1. The robot

This is the hardware. Lamp is the first. Other robots have other bodies, and [their profile](robots/) tells the layers above what they can do. A robot without a head can't nod, but it can still say hello.

### 2. The senses report facts

`pai-eyes` says "a face, on the left". It doesn't say "greet them". That's an opinion, and it belongs to the brain. Many senses use small models that run on the robot itself, so they're fast and work without the internet.

### 3. Knowledge puts the facts together

One fact doesn't mean much alone. A face, a quiet room and a late hour together mean something. `pai-world` joins what the senses report into one picture of right now, on a topic called `world/state`. `pai-memory` keeps what happened before.

**Why one picture?** Imagine that every program worked out for itself whether someone is home. Sooner or later, two of them would disagree, and the robot would say goodnight to an empty chair.

### 4. The brain decides, at three speeds

People have quick reactions, quick thoughts and slow, careful ones. The robot has the same three:

- **Reflexes** are programmed, and nothing waits for the internet. Lamp looks up at its name. It stops talking when you tap it. If this had to wait for a model far away, Lamp would feel dead.
- **Quick thinking** is a fast language model. It answers you and picks small actions, such as a warmer light.
- **Slow thinking** is an agent, such as Claude Code or Codex. It gets a longer task, uses skills and tools, and reports back. You can keep talking to Lamp while it works.

Quick thinking hands over what it can't do itself. "What's the weather?" is quick. "Plan my evening" is slow.

### 5. Actions do it, and report back

`pai-body` moves the motors and refuses anything that could damage them, whoever asks. Then the last arrow in the picture matters most: **what the robot did goes back into what it knows.** Without it, Lamp would ask you the same question twice, or nod at you while it's already nodding.

### What runs today, and what's next

The picture above is the design. On Dec 26, 2026, this is how far we are:

| | Today | What we're building |
|---|---|---|
| **Knowledge** | One picture of the room, and a memory across days. The conversation uses both. | Every part of the brain reads the same picture. |
| **Slow thinking** | Agents do tasks when you ask, and report back. | Proposed, not decided: the robot can also start one when it sees a need. |
| **Deciding** | Many small rules and timers are still in the code. | Only reflexes and safety are programmed. The brain judges the rest. |
| **Actions** | Several programs can ask for the light or the head. | One program gives turns, so a stop always comes first and nothing is fought over. |

If you're looking for something meaningful to work on, look at the right-hand column.

## Follow one "Hey Lamp"

You say: "Hey Lamp, what's on today?"

1. **The sound arrives.** `pai-voice` owns the main microphone. It removes Lamp's own voice from the sound and publishes the rest on `mic2/audio`, 50 small pieces a second.
2. **The name is heard.** `pai-name` listens to those pieces with a small model that runs on the lamp. It recognises "Hey Lamp" and publishes one event, `name/heard`.
3. **Several programs react at the same moment,** without talking to each other. `pai-body` turns towards you. `pai-expression` perks up. The voice treats your sentence as meant for Lamp. This is why Lamp looks up *while* you're still talking.
4. **Your words are understood.** While you speak, the voice streams your sentence to a speech-to-text service on the internet. When you stop, it waits a moment to be sure you've finished, then sends the words to a chat model.
5. **The model gets more than your words.** It also gets the shared picture from `pai-world`, so it knows what Lamp knows about the room.
6. **The answer comes back** and is turned into speech. Lamp says it, and its light moves with the words.
7. **The conversation stays open.** For 20 seconds you can ask something else without saying the name.

Notice what step 3 needed: nothing. No program was told about the others. If you wrote a program tomorrow that plays a chime on `name/heard`, you wouldn't change a line of ours.

**Try to answer these before you read on.** Why is `name/heard` an event and not a state? What would go wrong if a program that started late were given the last one?

## Where your code fits

```text
   YOUR COMPUTER                              THE ROBOT

   your program  ┐                        ┌──▶ topics    what it notices
   pai           ├──  Wi-Fi  ──▶  bridge ─┤
   the browser   ┘                        └──▶ services  what it can do
```

The **bridge** connects the robot's messages to the outside. Python, JavaScript and the `pai` command all go through it, and so can [any language that speaks WebSocket](sdk/reference/wire.md). Anyone on the robot's network can use it, so choose a network you trust.

There are three ways to add behaviour:

- **A program** is your code. Run it on your laptop while you work on it, and send it to the robot when it's ready.
- **A skill** is two text files and no code. `pai-skills` reads them and does what they say. Use one when the behaviour is "when this happens, do that".
- **A change to the system** is for what neither can do: a new sense, a new motor, a new message. That's Rust, in [`os/`](os/README.md).

A **virtual robot** replaces the hardware and runs the same messages, so your program can't tell the difference. It can't teach you about real motors, real noise or real people. For those you need a robot.

## How we decide things

These rules shape every review. They'll save you a rewrite.

**Fix the cause, not the scene.** Say Lamp talks over someone. It's tempting to add "wait two more seconds". That fixes the evening you saw it, and makes every other evening slower. Ask instead what Lamp didn't know. Often a fact was missing, or a message that should have been sent. The full version is in the [design rules](os/docs/design-rules.md).

**Only reflexes and safety are programmed.** Everything else is a judgment, and the brain makes it. Here's a good test: would someone in the room ever ask "why did it do that?" If so, it shouldn't be a fixed rule.

**A judgment is made in one place.** If two programs both decide whether to greet you, you'll be greeted twice.

**It should feel alive.** A lamp that looks left, looks right and lets it go is alive. A lamp that scans the room in 18 steps is a security camera. We watch the robot, not only the test.

**People come first.** A slide on the lamp cuts the microphones and the camera. Face and voice prints stay on the lamp. Today, some things do leave it, such as what's said near it, to be understood, a picture when you ask Lamp to look at something, and an encrypted picture of the desk to notice breaks and meals, which you can turn off by saying "stop looking at my desk". [The full list is here](os/docs/architecture.md#privacy-and-data). A change that sends something new off the robot needs a very good reason.

## Where to read next

| If you want to | Read |
|---|---|
| See each idea here with a picture and a command | [Key concepts](sdk/guide/concepts.md) |
| Look up a message | [Topics](sdk/reference/topics.md) and [services](sdk/reference/services.md) |
| Read a small, complete piece of the robot | The [head pat skill](skills/head-pat/) |
| Learn how messages work inside the robot | [The bus](os/docs/bus.md) |
| Compare the robot's brain with yours | [The brain map](os/docs/brain.md) |
| See every program and today's exact state | [The full system map](os/docs/architecture.md). It's long and meant for looking things up. |
