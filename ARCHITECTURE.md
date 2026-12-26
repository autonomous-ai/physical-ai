# How PhysicalAI works

This page explains how the robot works inside, and why we built it that way. You don't need to know robotics or Rust. It helps if you've done the [half hour in the README](README.md#get-started), because you'll recognise the messages.

We use Lamp as the example. Lamp is a desk lamp with a head on five motors, a ring of light, microphones, a camera, a speaker and touch pads.

## The one idea

**A robot is a group of small programs that send each other messages.**

About thirty of them run on Lamp. Each has one job. `pai-eyes` runs the camera, `pai-body` runs the motors, and `pai-voice` holds the conversation. None of them can reach inside another. If a program wants something, it has to send a message, like everyone else.

We could have written one big program, and it would have been easier at first. Here is why we didn't:

- **Failures stay small.** If the camera program crashes, Lamp goes blind, but it can still hear you and answer. It restarts the eyes on its own.
- **You can see everything.** All the important facts travel as messages, so you can watch the robot think with one command: `pai topic sub`.
- **You can join in.** Your program sends and receives the same messages as ours. There is no special door for insiders.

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

## Sense, decide, act

```text
   SENSE                     DECIDE                       ACT

   pai-eyes    faces         reflexes      at once        pai-body        motors
   pai-ears    sounds   ──▶  pai-voice     seconds   ──▶  pai-expression  posture, light
   pai-name    "Hey Lamp"    pai-tasks     minutes        pai-voice       speech
   pai-controls  touch       pai-skills    its habits     pai-actions     volume, timers
        │                         ▲
        └──▶  pai-world  ─────────┘
              one picture of right now
```

**Senses report facts and decide nothing.** The eyes say "a face, on the left". They don't say "greet them". That's an opinion, and it belongs to someone else.

**Actors do what they're asked, within safe limits.** `pai-body` will refuse a move that could hurt the motors, whoever asks.

**Everything in between is a decision,** and decisions happen at three speeds:

- **Reflexes** take milliseconds and use no AI. Lamp looks up when it hears its name. If this had to wait for a model on the internet, Lamp would feel dead.
- **Conversation** takes seconds. The voice sends what you said to a chat model and speaks the answer.
- **Long tasks** take minutes. `pai-tasks` hands work to an agent such as Claude Code or Codex, and Lamp tells you when it's done.

## Follow one "Hey Lamp"

You say: "Hey Lamp, what's on today?"

1. **The sound arrives.** `pai-voice` owns the main microphone. It removes Lamp's own voice from the sound and publishes the rest on `mic2/audio`, 50 small pieces a second.
2. **The name is heard.** `pai-name` listens to those pieces with a small model that runs on the lamp. It recognises "Hey Lamp" and publishes one event, `name/heard`.
3. **Several programs react at the same moment,** without talking to each other. `pai-body` turns towards you. `pai-expression` perks up. The voice treats your sentence as meant for Lamp. This is why Lamp looks up *while* you're still talking.
4. **Your words are understood.** While you speak, the voice streams your sentence to a speech-to-text service on the internet. When you stop, it waits a moment to be sure you've finished, then sends the words to a chat model.
5. **The answer comes back** and is turned into speech. Lamp says it, and its light moves with the words.
6. **The conversation stays open.** For 20 seconds you can ask something else without saying the name.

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

**A judgment is made in one place.** If two programs both decide whether to greet you, you'll be greeted twice.

**It should feel alive.** A lamp that looks left, looks right and lets it go is alive. A lamp that scans the room in 18 steps is a security camera. We watch the robot, not only the test.

**People come first.** A slide on the lamp cuts the microphones and the camera. Face and voice prints stay on the lamp. Some things do leave it, such as what's said near it, to be understood, a picture when you ask Lamp to look at something, and an encrypted picture of the desk to notice breaks and meals, which you can turn off by saying "stop looking at my desk". [The full list is here](os/docs/architecture.md#privacy-and-data). A change that sends something new off the robot needs a very good reason.

## Where to read next

| If you want to | Read |
|---|---|
| See each idea here with a picture and a command | [Key concepts](sdk/guide/concepts.md) |
| Look up a message | [Topics](sdk/reference/topics.md) and [services](sdk/reference/services.md) |
| Read a small, complete piece of the robot | The [head pat skill](skills/head-pat/) |
| Learn how messages work inside the robot | [The bus](os/docs/bus.md) |
| See every program and today's exact state | [The full system map](os/docs/architecture.md). It's long and meant for looking things up. |
