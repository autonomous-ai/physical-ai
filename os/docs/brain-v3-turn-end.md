# Brain v3: who decides that a person has finished?

**A proposal for the product owner's review, 24 December 2026. Nothing here is built.** Part of [Brain v3](brain-v3.md). It names the shared fault under three fixes made that morning, each of which needed one more fixed rule.

**The proposal:** the voice stops guessing. It gives the mind every piece of speech as soon as the piece ends, with what it knows about it. The model decides whether to answer or to wait for the rest.

## What goes wrong today

People pause. "Hey Lamp … what's the date today?" often comes as two lines, and the lamp answers "Hey Lamp" and then the question. On the test lamp that morning, 6 of 24 calls came as two lines. A sentence with a pause in it can also lose its first half (08:15).

The voice ends a line at a pause, by sound. Then other rules put lines back together. None of them knows what the person means, so each case that slips through has needed another rule.

## The rules today

All are in the product, in `os/crates/voice/src/` unless named. Hearing found 8 to 11.

| | Rule | Fixed numbers |
|---|---|---|
| 1 | A line ends at a pause, by a model that listens to the sound, else by quiet (`--endpoint`, `--end-silence-ms`) | 400 ms if the model is sure, 1.2 s if unsure, 1.5 s if it sounds unfinished; 600 ms with no verdict |
| 2 | A line that ends on "and", "the", "um" waits longer (`unfinished_words`) | a word list, 1.3 s |
| 3 | A line that is only "Lamp" waits for the rest (`--call-wait-ms`) | 2 s |
| 4 | The name alone waits for the next line (`NAME_CARRIES_FOR`) | 2.5 s, 5 s at night |
| 5 | A sound just after the bare name joins it (`open_name`) | 2.5 s |
| 6 | Speech just after a turn the lamp ended goes on with it (`goes_on_in`) | 1 s |
| 7 | Words cut short by the next line are asked with it, if one voice or face said both (`joined_with_cut`) | 3 s apart, a score for the voice, 0.3 s to wait for it |
| 8 | A line begun just after an unanswered one gets the end of that one's sound in front (`CARRY_AFTER_END`, `KEPT_SAMPLES`, `KEEP_AFTER_END`) | begun within 1.5 s; only the last 1.5 s of sound; let go after 2 s |
| 9 | Pieces joined by rule 7 are dropped when there are many (`CHAIN_MOST_WORDS`, `CHAIN_MOST_FOR`) | 60 words, 20 s |
| 10 | An answer's acts wait for a newer line (`crates/mind/src/lib.rs`, `NEWER_LINE_WORDS_WITHIN`, `NEWER_LINE_WAIT_MOST`) | 4 s for its words, 15 s at most |
| 11 | How sure rule 1's model must be (`coordinator/endpoint.rs`) | "unfinished" under a score of 0.5; 0.5 s of speech before a quick end |

**Rule 8 is the one that loses a sentence's first half.** Hearing counted it in four stretches of the test lamp's journals that morning, about 53 minutes: 25 of 193 lines were glued to the one before, and 20 of the 25 had reached the 1.5 s limit, so their earlier sound was left behind. How many lost words that mattered isn't counted.

**A sound with no words also holds up a finished answer.** Each opens a new line, and the answer is said only once that line is over. In hear-m2's run on group 8, four of eight calls had one: the first sound came after 6.3 to 11.7 s, against 2.9 to 4.1 s for the other four.

**The three new fixes, one more rule or change each:** `aac29c2cfb` (when rule 4's wait counts as over), `250d71623e` (one misheard word waits like the name; held back) and `c0b4b9008e` (a sentence with a pause is joined, by rule 7's check).

## The proposal

**1. The voice hears.** It still ends a piece at a pause, by sound (rule 1). That is hearing, and it must be quick. It decides nothing after that.

**2. The mind gets each piece at once, as facts.** For each: the words, when it began and ended, how sure the ear was that it heard "Hey Lamp" in it, and whether it came over the lamp's own voice. Whether it's the same voice as the piece before comes as a second fact, 0.2 to 0.3 s later or, in a busy room, not at all. No piece waits for it.

**A sound with no words is not a piece.** It never asks the model and never holds up an answer; there were about 50 in five minutes in the office that morning. The stream can be told of them. If one has cut the lamp off, the model is asked whether to go on (`81282323cf`).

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

**What could go:** rules 2 to 9 and the three fixes; rule 8 only once the next point is answered. **What stays:** rules 1 and 11, "stop", mute, and yielding when a person talks. **Rule 10** depends on the product owner's third question.

**Rule 8 hides a hearing problem.** A very short piece, such as "Lamp,", is written down worse when it's heard alone. One way round it is to keep the speech-to-text open across the pause, so it hears one talk. Nobody has tested that, and it changes the cost.

**What is there already:** the contract's `mind/hear` carries `cut` (the answer cut last, and how much of it was heard) and `goes_on` (the line this one goes on from). The mind already stops an old answer when a newer line comes.

## What it costs, and what nobody knows yet

- **Speed should improve for a bare "Hey Lamp",** which waits at least 2.5 s today. For a line in two pieces, the first ask is wasted and the answer starts from the second.
- **The lamp may say "Yes?" just as the person goes on.** People do that too, but too often would be tiresome.
- **More asks of the model:** one for each piece.
- **The model may wait when it should answer, or the reverse.** This is the main risk, and it isn't measured.
- **An act must not run on half a sentence:** "turn off the light … in an hour". The contract holds an answer's acts only once a newer line is under way. An act asked before that has already run. Hearing's advice: only words until the person has surely finished, no acts.

## How to find out, with no code on a lamp

1. **What the ear writes:** the same split recordings, written down piece by piece and as one open stream. If single pieces come out much worse, the model gets wrong words, however well it decides. Hearing can write this test.
2. **Words only, through the talker's model:** 24 tries each of the five rows above and of ten ordinary one-piece questions. Count the right choice, and how often an ordinary question is made to wait. **If ordinary questions wait more than now and then, the proposal is wrong.**
3. **Then on the virtual lamp:** the same with real timing. Count answers heard twice, and the time to the first word.
4. **Then on the test lamp,** beside today's build, with the same recorded lines.

## For the product owner

1. **Should the model decide when a person has finished,** with the voice only hearing? Or is this a reflex that stays in code, like "stop"?
2. **When someone says only "Hey Lamp", should it answer at once** ("Yes?") and be talked over now and then, or look at them and wait?
3. **May it do something, not just talk, before it is sure the person has finished?**
