# Brain v3: who says that someone is here?

**A proposal for the product owner's review, 24 December 2026. Nothing here is built.** Part of [Brain v3](brain-v3.md). It names the one cause under two faults found that morning.

**The proposal:** `pai-world` stops deciding whether someone is here. It tells the model what the lamp last saw, heard and felt, and how long ago. The model judges, as a person in the room would.

## What goes wrong today

| What happened | Why |
|---|---|
| **A person it hears but can't see is "nobody".** 24 Dec, 10:09, a guessing game played by voice from a speaker: seven times in 40 s the lamp said that it is here, that it can't see the person, and asked if they are back at the desk. Someone on the phone, behind the lamp or across the room would most likely get the same | Only a face can begin "someone is here". With no face and its name called every 10 s for two minutes, `pai-world` said "nobody" the whole time |
| **When someone walks off just after the lamp did something, it learns that they stayed** | "They left" is told about 80 s after they were last seen. `pai-learn` looks only at the 10 s after each act |

Both faults are in the 08:00 build of that day too. That the first one is why the game went wrong is likely, not proven: the lamp's own record of it hasn't been read.

## The rules today

| | Rule | Where |
|---|---|---|
| 1 | Someone is present until 20 s after a face was last seen | `room/presence`, from `pai-eyes` |
| 2 | They are still here for 60 s more (`STAY_US`). A call or a touch starts the 60 s again, but never begins a stay | `pai-world` |
| 3 | Someone who comes back within 10 s is the same arrival (`ARRIVED_US`) | `pai-world` |
| 4 | What a person did in the 10 s after an act is their answer to it (`WATCH_US`), told in one of a few fixed words | `pai-learn` |

Rule 2 was added on 23 Dec, because the lamp told the product owner "you're back" while he sat at his desk. It cured that by hiding from the model that nobody had been seen for a minute.

The model then reads the verdict as a plain fact: "Nobody has been here for 12 min", at every step of the stream, beside a picture of an empty chair.

## The proposal

**1. The picture holds facts, one for each sense, with its age.** No "someone" and no "nobody".

| Moment | Today the stream reads | It would read |
|---|---|---|
| The guessing game | Nobody has been here for 12 min. | You see nobody now; you last saw someone 12 min ago. You heard a voice 2 s ago, talking to you. |
| He looks down at his desk | Someone has been here with you for 40 min. | You see nobody now; you last saw someone 30 s ago, and on and off for 40 min before that. |
| He walked off | the same, for 80 s; then nobody | You see nobody now; you last saw someone 70 s ago, walking out to the left. You've heard nothing since. |
| A hand on its head in the dark | Nobody has been here for 2 h. | You see nobody. Someone touched you 3 s ago. |

**2. What happens is told as what happened:** a face came into view, a face went out of view, a voice, a touch. `world/events` has these already. `arrived` and `left` are verdicts, and would go.

**3. The model judges:** whether this is someone new, someone back, someone who only looked down, or a television.

**4. What people did after the lamp's acts** comes the same way: the stream sees what it did and what it saw and heard next, each with its time. It needs no fixed word for it.

**What could go:** rules 2, 3 and 4. **What stays:** the eyes' own hold (rule 1) for the programs outside the mind that use `room/presence`, such as the light's and the skills'.

**What is there already:** how long ago a person's words were heard (`heard.spoke_ms_ago`), how long ago it was touched, and each face with how long it has been in view. **What is missing:** when a face was last seen once it's gone, and which way it went.

## What it costs, and what nobody knows yet

- **"You're back" may return.** This is the main risk. The model would have to see that 40 s of looking down is no leaving. It hasn't been measured.
- **A television is a voice too.** The lamp may think that someone is there. Today it can't make that mistake.
- **Two places want a yes or no, not words:** `pai-mind` opens its connection to the model early when someone has just come, and the decision record kept for apps until 10 January names an "opening". The first can go by a face or a voice in the last seconds. That is for speed only: it decides nothing the lamp says or does.
- **It changes the contract:** `world/state`'s `here`, and two kinds of `world/events`. `pai-thought`, `pai-mind`, `pai-act` and `pai-learn` read them today.

## How to find out, with no code on a lamp

1. **Words only, through the stream's model,** today's words beside the proposed ones, 24 tries of each row above, and of someone who comes back after 40 s and after 2 hours. Count: "you're back" said to someone who never left, and a person who is talking told that nobody is there. **If "you're back" comes more than now and then after 40 s, the proposal is wrong as it stands.**
2. **Then on the virtual lamp:** the same moments as scenes. A person who only talks and is never seen has no scene today.
3. **Then on the test lamp:** the guessing game again, once from a speaker and once with a person in view.

## For the product owner

1. **Should the model judge who is here,** from what the lamp last saw, heard and felt? Or should code go on deciding, and count a voice or a touch as someone?
2. **When it hears a voice but sees nobody, what should it do:** talk as usual, or look for the person first?
