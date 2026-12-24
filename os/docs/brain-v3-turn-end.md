# Brain v3: who decides that a person has finished?

**A proposal for the product owner's review, 24 December 2026. Nothing here is built.** Part of [Brain v3](brain-v3.md). It names the shared fault under three fixes made that morning, each of which needed one more fixed rule.

**The proposal:** the voice stops guessing. It gives the mind every piece of speech as soon as the piece ends, with what it knows about it. The model decides whether to answer or to wait for the rest.

## What goes wrong today

People pause. "Hey Lamp … what's the date today?" often comes as two lines, and the lamp answers "Hey Lamp" and then the question. On the test lamp that morning, 6 of 24 calls came as two lines. A sentence with a pause in it can also lose its first half (08:15).

The voice ends a line at a pause, by sound. Then other rules put lines back together. None of them knows what the person means, so each case that slips through has needed another rule.

## The rules today

All are in the product, in `os/crates/voice/src/` unless named.

| | Rule | Fixed numbers |
|---|---|---|
| 1 | A line ends at a pause, by a model that listens to the sound, else by quiet (`--endpoint`, `--end-silence-ms`) | 400 ms if the model is sure, 1.2 s if unsure, 1.5 s if it sounds unfinished; 600 ms with no verdict |
| 2 | A line that ends on "and", "the", "um" waits longer (`unfinished_words`) | a word list, 1.3 s |
| 3 | A line that is only "Lamp" waits for the rest (`--call-wait-ms`) | 2 s |
| 4 | The name alone waits for the next line (`NAME_CARRIES_FOR`) | 2.5 s, 5 s at night |
| 5 | A sound just after the bare name joins it (`open_name`) | 2.5 s |
| 6 | Speech just after a turn the lamp ended goes on with it (`goes_on_in`) | 1 s |
| 7 | Words cut short by the next line are asked with it, if one voice or face said both (`joined_with_cut`) | 3 s apart, a score for the voice, 0.3 s to wait for it |

**The three new fixes, one more rule or change each:** `aac29c2cfb` (when rule 4's wait counts as over), `250d71623e` (one misheard word waits like the name; held back) and `c0b4b9008e` (a sentence with a pause is joined, by rule 7's check).

## The proposal

**1. The voice hears.** It still ends a piece at a pause, by sound (rule 1). That is hearing, and it must be quick. It decides nothing after that.

**2. The mind gets each piece at once, as facts.** For each: the words, when it began and ended, how sure the ear was that it heard "Hey Lamp" in it, how alike its voice is to the piece before, and whether it came over the lamp's own voice. A piece with no words is told as that.

**3. The model decides, with the whole talk in front of it.** It answers, or it writes that it is waiting for the rest. For example:

| The pieces | What we'd hope for |
|---|---|
| "Hey Lamp" | "Yes?", or a moment's wait |
| "Hey Lamp", then 1 s later "what's the date today?" | the date, once |
| "Eleven", which sounded like "Hey Lamp", then "are you there?" | "I'm here" |
| "I was thinking about" | it waits |
| "Dance", which sounded like "Hey Lamp, …" | it dances |

**4. A new piece replaces an answer that hasn't been heard yet.** The model is asked again with both pieces. If the lamp has begun to speak, the person is talking over it and it yields, as today.

**5. If the model waits and nothing more comes,** the stream sees it: "he said 'I was thinking about' 8 s ago, and nothing since". It may ask, or let it go. No timer is needed.

**What could go:** rules 2 to 7 and the three fixes. **What stays:** rule 1, "stop", mute, and yielding when a person talks.

**What is there already:** the contract's `mind/hear` carries `cut` (the answer cut last, and how much of it was heard) and `goes_on` (the line this one goes on from). The mind already stops an old answer when a newer line comes.

## What it costs, and what nobody knows yet

- **Speed should improve for a bare "Hey Lamp",** which waits at least 2.5 s today. For a line in two pieces, the first ask is wasted and the answer starts from the second.
- **The lamp may say "Yes?" just as the person goes on.** People do that too, but too often would be tiresome.
- **More asks of the model:** one for each piece.
- **The model may wait when it should answer, or the reverse.** This is the main risk, and it isn't measured.
- **An act must not run on half a sentence:** "turn off the light … in an hour". The contract holds an answer's acts only once a newer line is under way. An act asked before that has already run.

## How to find out, with no code on a lamp

1. **Words only, through the talker's model:** 24 tries each of the five rows above and of ten ordinary one-piece questions. Count the right choice, and how often an ordinary question is made to wait. **If ordinary questions wait more than now and then, the proposal is wrong.**
2. **Then on the virtual lamp:** the same with real timing. Count answers heard twice, and the time to the first word.
3. **Then on the test lamp,** beside today's build, with the same recorded lines.

## For the product owner

1. **Should the model decide when a person has finished,** with the voice only hearing? Or is this a reflex that stays in code, like "stop"?
2. **When someone says only "Hey Lamp", should it answer at once** ("Yes?") and be talked over now and then, or look at them and wait?
3. **May it do something, not just talk, before it is sure the person has finished?**
