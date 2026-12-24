# Brain v3: what should the lamp's stream of thought see of its own past?

Part of [Brain v3](brain-v3.md), for the product owner's review. Words only: nothing here is built. How it works today is in [thought.md](thought.md).

## The fault

The stream of thought answers a new moment about every two seconds. With each moment, it's shown the moments before it, each with **its own old answer** beside it. A language model copies the answers it sees. So:

- **Alone, it does almost nothing.** Its last answer was "no action", so the next one is too.
- **Or it does one thing over and over.** With livelier words in its opening, it repeated one move up to 36 times.

Each time we changed what it copies, another habit took its place. When only its actions were kept, it acted all the time: it rested in 4% of its steps, against 99% with its rests kept.

## The rules this has cost us

All of these are in the product today, and each one decides what the model may see of itself:

| Rule | Number in it |
|---|---|
| A run of quiet answers is folded into one | — |
| What happened and what was heard is cut short in the old moments | 300 characters |
| Past a set length, the old moments become a summary | 24,000 characters; the last 4 stay |
| The summary's length | 150 words |

Quiet's fix for the still lamp, now withdrawn, added a fifth: an answer to a moment with nothing new isn't shown at all.

## The proposal

**Show the stream what happened, as plain facts, and never its own old answers.**

Each moment already tells it, freshly, what it said, what its body and light did, what people did after that, its notes, and what it saw a moment ago. It answers from those.

**One thing is missing, and has to be added first:** what people said, and what happened earlier. Today a person's line is told once. After that it stands only in the old moments, beside the lamp's old answers. Without it the stream would forget the talk it's in.

So the stream would keep **one record of the day, in order**: what happened, what was heard, what it said, did and noted. The folding rule and the cut then go. A long day still needs a summary, written from that record.

**What it doesn't settle:** how far back the record is shown. Today each kind of fact has its own window (one minute for the body, ten for words and notes, 12 of each at most). One record needs one answer to that, not none.

## What we know

Off the lamp, with the stream's own model and invented scenes. Forty steps, two seconds apart, four runs each. Here nobody speaks, so leaving out the old answers is the whole change.

| Nobody speaking | It does something, one every | Longest same move in a row |
|---|---|---|
| Today, empty room | 107 s | 3 |
| Today, beside a busy person | 29 s | 3 |
| Livelier words, old answers shown, as today | froze, or repeated | 36 |
| Livelier words, old answers left out, empty room | 3 s | 3 |
| Livelier words, old answers left out, busy person | 13 s | 2 |

- **The words then do what they say.** With the old answers left out, changing only the wording brought the empty room from an act every 3 s to one about every 11 s.
- **It varies a lot from run to run,** so the direction is surer than the seconds.

**Not counted yet:** a conversation, with what people said told as facts. That's the one that matters most, and it's next.

## The risks

- **It may lose the thread of a talk,** if the record leaves out something the old moments held.
- **It may talk more.** Its old "no action" answers also keep it quiet.
- **It may cost more time.** Facts told afresh at each step can't be read once and kept by the model's server, as old moments can.

## Three questions for the product owner

1. Should the stream ever see its own old answers, or only what happened?
2. Should all it knows of the day be one record in order, in place of a list for each kind?
3. How far back should it see in full, before the day is summed up?
