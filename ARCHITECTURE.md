# Architecture

**The goal: robots as curious as Curious George, that find the world around them interesting, ask questions, and learn from their person. Lamp first, then other robots.**

🟩 works well · 🟨 average · 🟥 bad or not built · Updated 26 Dec, 14:58

![The whole design. Boxes are programs and models, pills are topics, six-sided shapes are services. Green works well, yellow is average or hardly tested, red is bad or not built](os/docs/images/architecture.webp)

*The whole design. Boxes are programs and models, pills are topics, six-sided shapes are services. Green works well, yellow is average or hardly tested, red is bad or not built.*

The rest of this page explains the messages in the drawing, and where your own code joins in.

## The one idea

**A robot is a group of small programs that send each other messages.**

About thirty of them run on Lamp. Each has one job. `pai-eyes` runs the camera, `pai-body` runs the motors, and `pai-memory` remembers. None of them may reach inside another. If a program wants something, it asks with a message. That's the rule we're building towards: a few older private connections are still there, and we're moving them over.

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
- **A skill** is a folder with a `SKILL.md` that says what to do. `pai-skills` manages them. Use one when the behaviour is "when this happens, do that".
- **A change to the system** is for what neither can do: a new sense, a new motor, a new message. That's Rust, in [`os/`](os/README.md).

A **virtual robot** replaces the hardware and runs the same messages, so your program can't tell the difference. It can't teach you about real motors, real noise or real people. For those you need a robot.

## How we decide things

These rules shape every review. They'll save you a rewrite.

**Fix the cause, not the scene.** Say Lamp talks over someone. It's tempting to add "wait two more seconds". That fixes the evening you saw it, and makes every other evening slower. Ask instead what Lamp didn't know. Often a fact was missing, or a message that should have been sent. The full version is in the [design rules](os/docs/design-rules.md).

**Only reflexes and safety are programmed.** A rule stays programmed only if it must act in under about 0.1 s, protects a person or the lamp, must work with no network, or is a person's own control. Everything else is a judgment, and the brain makes it.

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
