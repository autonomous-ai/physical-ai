# Which line may take back an answer that hasn't begun (a design; nothing of it is built)

The first question of the evening of 27 December on `71719bd5bc` (#13006, 8121742217, 1). Files are under `os/crates/`, as at `d3ff3ac075`.

## What happened

| | |
|---|---|
| 20:40:16.4 | *"Hey Lamp, can you hear me?"* is over (line 24): called by name, finished, the caller's voice has a number |
| 20:40:18.6 | its answer is there. Line 25 has been open since 18.0: *"Yes. I can hear you."*, said by the lamps at the window. No number for the voice |
| 20:40:22.1 | line 25 is settled as for the lamp. **The answer is taken back, nobody has heard a word of it,** and one to both is begun |
| 20:40:24.2 · 27.2 | the same with lines 26 and 27, "Just making sure you're still there …" and "Still here.", neither with a number |
| **20:40:29.2** | it speaks at last: "Still here! I'm not going anywhere." It is an answer to line 27, with the three others beside it |

So the caller did get an answer, **12.8 s after the question,** and to somebody else's words. Had the voices gone on, there would have been none.

## The cause

**Three places hold back or end an answer because a newer line is there, and none asks whose it is:**

| | what it does | in this case |
|---|---|---|
| `speak/src/desk.rs`, `quiet` | silent for as long as the newest line isn't settled | 18.6 to 22.1, though line 25 was over at 20.2 |
| `speak/src/desk.rs`, `settled` | a line settled as for the lamp ends every answer of the mind's that hasn't begun, by whomever it was said | 22.1, 24.2, 27.2 |
| `mind/src/lib.rs`, `supersede` (from `hear_aloud`) | the same once more in the mind: every newer line takes the older ones along | the same |

It was made for one person who goes on: "What's the weather … in Hue, I mean." There it is right: one answer, to both. For anybody else it takes from the one who called what the lamp owes them.

**And "nobody can tell whose" is taken for "theirs".** A line under a second and a half never has a number for its voice, and a quarter of all lines have none (Hearing).

## The design

**An answer is owed to whoever asked. Only they can change what it is an answer to, and a stop ends it.** Everything else waits behind it.

| the newer line | an answer that hasn't begun |
|---|---|
| a stop, a mute, a forget, by anybody | ends, as today |
| **the same one goes on**, seen or known by their voice | is made anew for both, as today |
| **somebody else**, seen or heard to be another | **stays.** Theirs is answered behind it, if it was for the lamp |
| **nobody can tell** | **stays, and theirs is answered behind it. But** where only one person is there and no other voice has been heard since they came, it was theirs |
| somebody else *calls* it too | the same: both are answered, whoever asked first goes first |

- **Whose a line is,** the mind knows already: `whose::Same`, seen, heard or unknown. It is used for telling the model, and not where it is decided who takes what along.
- **"Only one person is there"** is the fact Rooms A builds for "voice A and voice B". Nothing of my own beside it.
- **One owner.** The mind decides what becomes of its answers, and takes one back by its name (`take_back`, there already). The voice no longer ends an unbegun answer by itself. If the mind is gone, it does as today.
- **The voice waits for whoever speaks, not for a judgment about them.** While somebody talks it is silent, as ever. Once they are quiet, an owed answer begins although *their* line isn't settled yet, if it is another's or nobody can tell. If it is the caller's, it waits.
- **Behind it:** what is left of the other lines goes to the model as one, as today, and it is told what has been answered. It may find that nothing is left to say.

**This evening's case by it:** the answer to line 24 begins as line 25 is over, at 20.2: 3.8 s after the question and not 12.8. Lines 25 to 27 get one answer at most, behind it, or none if the judge knows them for others' (core-loop-m2's half).

## What could get worse

- **A television in the room, and the caller goes on in two words,** "in Hue": too short for a number, and there has been another voice. The lamp answers the first half, and then the second. Two answers in place of one, and the first of them wrong.
- **It begins, and the open line turns out to be the caller's "no, tomorrow".** Then it breaks off, as it does today when somebody talks into it.
- Two people who both ask wait for each other. Today the first gets nothing.

## Shown by

**The test is this evening's stretch,** played with its own times: first sound no later than a second after line 25 is over, its answer to line 24 alone, and at most one more behind it. It must fail on `d3ff3ac075`.

| beside it | |
|---|---|
| the same voice goes on, "in Hue, I mean" | one answer, to both |
| two words with no number, one person there, no other voice so far | one answer, to both |
| the same, with another voice heard before | the first is answered, then the second |
| two people call, one behind the other | both, in their order |
| a stop by the second voice | nothing is said |
| the caller's own line still open as the answer is ready | it waits |

**Before it is built, a number from the lamp's records:** of the answers of today's lists that ended unheard as a newer line came, how many times was that line the same voice, another, or nobody's? That says how much this mends, and how often the first row under "worse" would come.
