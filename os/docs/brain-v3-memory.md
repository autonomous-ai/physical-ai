# Brain v3: who decides what the lamp remembers in a talk?

**A proposal for the product owner's review, 24 December 2026. Nothing here is built.** Part of [Brain v3](brain-v3.md).

**The proposal:** the lamp always has in mind a short list of what matters about the people it lives with. Anything else it looks up itself, when it wants to. Code no longer searches its memory at every line and puts the finds in front of it.

## What goes wrong today

At every line a person says, code searches memory by the words of that line. It puts up to six old lines in front of the model, whether they fit or not.

| What happened | Why |
|---|---|
| **An old subject came back after "Hey Lamp, are you there?"** On 24 Dec at 08:32 the lamp asked about a drink from an earlier talk | "Hey Lamp" was searched for too, so it found old lines that began the same way. Off the lamp, 7 of 16 answers then went to the old drink; without the name, 0 of 16. That this is what happened at 08:32 is likely, not proven |
| **The lamp forgot what it had been told** when the same question was asked again and again | The old questions matched best and took all six places |
| **What an earlier lamp kept under a person's name isn't found** | The search looks only in the list the whole room shares |

Each was mended, or nearly, with one more rule about the search. That is the sign that the search is in the wrong place.

## The rules today

| | Rule | State |
|---|---|---|
| 1 | Every line is searched for by its own words | on the lamp |
| 2 | At most 6 old lines and 1,500 bytes, and at most 0.4 s to find them | on the lamp |
| 3 | A list of common words that find nothing ("what", "my") | on the lamp |
| 4 | What was told goes before what was asked | on the lamp, a stopgap |
| 5 | The lamp's name is left out of the search | written, and held back |

## The proposal

**1. A short list, always in mind.** `pai-learn` keeps it already: up to 40 sentences about the people, and every answer is given with it. What could hurt someone, like an allergy, must be on it.

**2. A look-up the model calls itself,** `recall`, beside `remember` and `forget`, which it calls already. It says in its own words what it is looking for. A greeting, a timer or a joke needs none.

**What could go:** all five rules, for a talk. **What stays:** the limit on how much one look-up brings back, as a page has a size.

| A person says | Today | Proposed |
|---|---|---|
| "Hey Lamp, are you there?" | six old lines, none of use | nothing old |
| "Where did I park my bike?" | the right line, among others | it looks up "bike", and answers a little later |
| "Can I eat this peanut bar?" | the allergy, if the words match | the allergy, from the list |
| "I'm so nervous about Monday." | the interview, if the words match | the interview, only if it is on the list or the model thinks to look |

## What it costs

Two small counts, off the lamp and on invented lines.

**The model, by core-loop-m2.** Right answers:

| | Asked for a memory | Needs one, but doesn't ask | Brought up an old thing nobody asked about |
|---|---|---|---|
| Today: a search at every line | 66 of 66 | 16 of 18 | 5 of 48 |
| The model looks | 33 of 56 | 0 of 8 | 0 of 64 |
| The same, and its words show one such moment | 65 of 66 | 3 of 18 | 0 of 48 |
| **The same, and the short list** | **61 of 66** | **13 of 18** | **0 of 48** |

**Today's search, on the real `pai-memory`.** For ten lines that needed no memory, it put 30 old lines in front of the model. For six where a friend would remember without being asked, it found the right one for five.

- **Slower when it looks:** the whole answer takes 1.3 to 1.7 s, not 0.7 s, and the search comes on top (about 0.01 s on a Mac; a lamp is slower). Lines that need no memory stay as fast as now.
- **It misses more of what nobody asks about.** This is the main risk. A friend remembers your interview without being asked. With the list, 12 of 12 were right for things on it, and 1 of 6 for things that weren't. So the lamp is only as thoughtful as its list.
- **A fault to mend first:** in 6 of 132 answers it said nothing, or only wrote "[recall]".

**What these counts can't show:** the lines are few and invented, and in the model's count a simple word search stood in for `pai-memory`. Nothing ran on a lamp. How good the list is after weeks with real people isn't known.

## How to find out, with no code on a lamp

1. **The same count with the real `pai-memory`,** and the words the model itself chose to look up. The 24 lines are ready, on `brain-loop/recall-count`; the short list has to be added to them.
2. **The list:** give `pai-learn` a week of invented talk, then ask what a friend would know. **If the list misses what matters, the proposal is wrong as it stands.**
3. **Then one build on the test lamp,** and the same evening of talk on both.

## For the product owner

1. **Should the lamp look things up itself,** with a short list always in mind? Or should code go on searching at every line?
2. **When it looks, may it take about a second longer to answer?**
3. **Whose memory may it open for whom?** Today everything told to this lamp is shared by the room, so a guest can be told what you said. If it knows who is speaking, should some things be only for them? That also decides what happens to what earlier lamps kept under a person's name.
