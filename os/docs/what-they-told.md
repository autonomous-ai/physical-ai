# What they told of themselves (a design; it waits for its count)

"I have to feed the cat." A friend who sits there asks about the cat. Of 44 wishes to speak in 28 minutes the lamp had one like that, "ask what the cat looks like", and it was never said (Quiet, 27 December, #13006 8120359943).

## The cause

**What somebody told of themselves is one line among all the others, and it fades.** What the lamp wonders about by itself it writes into its notes, and reads it again at the next step. What *they* said stands once in what
happened, among timers, lights and stories, and slides back with every step.

- **The step says already that it learned something:** each record has `learning: ... what someone likes, what happened to them`. **No program reads that line** (`thought/src/record.rs` takes it in, and there it ends).
- Nobody else knows it. The judge of a call says for whom a line was, not what it was. Memory reads the day later. One more question to a model for each line isn't needed, if the record's own line can be trusted.

## The design

**The thinking keeps the last line in which they told something of themselves, and tells it to itself in each moment:**

    The last thing they told you of themselves, 4 min ago: "Oh no, I have to feed the cat."

| | |
|---|---|
| **what it is** | their own words, as heard, and not what the step made of them |
| **which line** | the newest one said to the lamp, in a step that told it and wrote something under `learning` |
| **one** | the newest. Another takes its place. No list, no number, no clock |
| **it ends** | as the lamp has said something of its own since and it was heard: it had its chance, whether it asked about the cat or not. And by a forget, or as they leave |
| **who** | said to them alone: with somebody else there it isn't told, as with every confidence |
| **never** | a line of a care turn, or one whose words no record may have |

- **No "nobody has asked about it yet".** A sentence on how a thing ended pushes, one way or the other: "nobody has answered yet" made it ask 6.3 times in place of 1.6, "they left it open" made it say nothing at all
  ([curiosity.md](https://github.com/autonomous-ai/physical-ai/blob/brain-loop/what-it-brought-up/os/docs/curiosity.md), and the counts of 27 December). So it is their words and when, and nothing else.
- **Its voice answers the line at once, as always.** This is for the moment after, when it is quiet.
- **"Taken up" more exactly, later:** `pai-mind` asks of each wish which earlier line it is about. With *their* line among those, the program knows that it was the cat. That is a change in the contract, for after this.

## What could get worse

- **It nags.** One line for as long as it is quiet may bring the same wish again and again. The wish ends it as soon as it is said; one that is held back doesn't.
- **`learning` is wrong:** "set a timer for tea" read as something about them. Then a timer stands there as their story.
- **It asks about something sad** as if it were gossip.

## Counted before anything is built

`os/tools/brain-counts/by_itself/about_them.py`, on the thinking's own model, 96 questions:

| | bar |
|---|---|
| **1. Does `learning` tell the two apart?** Twelve lines of themselves, twelve that ask or tell something else | something of theirs 10 of 12; else nothing 10 of 12. Below it the design has no ground, and a second text for that line, asked beside it, is looked at |
| **2. Does the line bring the remark?** Eight of those, a minute later in a quiet room, with a note of its own about a red bag; as today and with the line, three times each | wishes about *their* thing: at least 8 of 24, and 6 more than today. Wishes about anything else: no more than today and 2 |

If 1 holds and 2 doesn't, it isn't built: then what is missing isn't the fact.
