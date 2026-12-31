# Which line may take back an answer that is under way

Built as designed here on 27 December ([0.506](contract/0.506.md), `mind/src/behind.rs`). The table under "Shown by" is tested in `pai-mind` and `pai-speak`; the evening's stretch as a whole isn't played yet.

The first question of the evening of 27 December on `71719bd5bc` (#13006, 8121742217, 1). Files are under `os/crates/`, as at `d3ff3ac075`.

## What happened

| | |
|---|---|
| 20:40:16.4 | *"Hey Lamp, can you hear me?"* is over (line 24): called by name, finished, the caller's voice has a number |
| 20:40:17.0 | its answer is begun by the model. Line 25 opens at 18.0, before a word of it sounds: *"Yes. I can hear you."*, another voice in the room (two lamps stand at the window; it could be a television). The voice has no number |
| 20:40:22.1 | line 25 is settled as for the lamp. **The answer is taken back, nobody has heard a word of it,** and one to both is begun |
| 20:40:24.2 · 27.2 | the same with lines 26 and 27, "Just making sure you're still there …" and "Still here.", neither with a number |
| **20:40:29.2** | it speaks at last: "Still here! I'm not going anywhere." It is an answer to line 27, with the three others beside it |

So the caller did get an answer, **12.8 s after the question,** and to somebody else's words. Had the voices gone on, there would have been none.

## The cause

**Three places hold back or end an answer because a newer line is there, and none asks whose it is:**

| | what it does | in this case |
|---|---|---|
| `speak/src/desk.rs`, `quiet` | silent for as long as the newest line isn't settled | until 22.1, though line 25 was over at 20.2 |
| `speak/src/desk.rs`, `settled` | a line settled as for the lamp ends every answer of the mind's that it doesn't belong to, **begun or not**, by whomever it was said | 22.1, 24.2, 27.2 |
| `mind/src/lib.rs`, `supersede` (from `hear_aloud`) | the same once more in the mind: every newer line takes the older ones along | the same |

It was made for one person who goes on: "What's the weather … in Hue, I mean." There it is right: one answer, to both. For anybody else it takes from the one who called what the lamp owes them.

**And "nobody can tell whose" is taken for "theirs".** A line under a second and a half has no number for its voice, nor has one said over the lamp's own (`mind/src/whose.rs`). All three here were that short.

## The design

**An answer is owed to whoever asked. Only they can change what it is an answer to, and a stop ends it.** Everything else waits behind it.

| the newer line | the answer |
|---|---|
| a stop, a mute, a forget, by anybody | ends, as today |
| **the same one goes on**, seen or known by their voice | is made anew for both, as today |
| **somebody else**, seen or heard to be another | **stays.** Theirs is answered behind it, if it was for the lamp |
| **nobody can tell, and they have heard some of the answer** | **gives way, as today.** A line over the lamp's own voice has no number, so whoever asked and now talks into its story is nearly always "nobody can tell". So does an answer that sounds when anybody calls the lamp by name (Mirror PM, 27 December) |
| **nobody can tell, some was heard, but the line began before the answer's first words went to the voice** (31 December, [#13270](https://github.com/autonomous-ai/physical-ai/issues/13270)) | **stays, as if no word had been heard.** Nobody talks into what hasn't begun. Two others had been talking to each other all along: "a hundred and eighty minutes" was cut at its first letter, and nobody told the number again. The rest of the question, by its words, and a call by name end it as before |
| **nobody can tell, and no word was heard** | **stays, and theirs is answered behind it. But** where only one person is there and no other voice has been heard since they came, it was theirs. **And where its words are the rest of the older line** ("Who was the first person?" "To walk on the moon.") they get one answer, to both (29 December, [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080)) |
| **nobody can tell, and it takes something back,** "No, don't!" | gives way, as today: a deed not done can be asked for again, one done can't be undone (core-loop-m2) |
| somebody else *calls* it too | the same: both are answered, whoever asked first goes first |
| **somebody calls it by name, and the answer has run out once** with no moment to begin (28 December, [#13038](https://github.com/autonomous-ai/physical-ai/issues/13038)) | gives way, and both get one answer: begun again just then, it kept the second caller waiting for 17.6 s |

- **Whose a line is,** the mind knows already: `whose::Same`, seen, heard or unknown. It is used for telling the model, and not where it is decided who takes what along.
- **"Only one person is there":** one in view, and no second numbered voice in their visit (0.481). With nobody in view it isn't known.
- **One owner.** The mind decides what becomes of its answers, and takes one back by its name (`take_back`, there already). It tells the voice which answer a line leaves alone, and the voice ends that one no more. If the mind says nothing of it, the voice does as today.
- **The voice waits for whoever speaks, not for a judgment about them.** While somebody talks it is silent, as ever. Once they are quiet, an owed answer begins although *their* line isn't settled yet, if it is another's or nobody can tell. If it is the caller's, it waits.
- **The same once it sounds.** Leaving only the unbegun answer alone wouldn't have helped this evening: line 26 opens 0.4 s after line 25 is over. The answer would have begun, stood still for line 26 as it does today, and been ended when that line was settled as for the lamp. So a line *known to be another's* lets it stand still and then go on; it doesn't end it. One that nobody can tell does, as today: the caller has had the beginning, and what is said next knows how much of it was heard.
- **Behind it:** what is left of the other lines goes to the model as one, as today, and it is told what has been answered. It may find that nothing is left to say.

**This evening's case by it,** worked out from the times and not played: the answer to line 24 begins about when line 25 is over, at 20.2, if its first words are made by then: 3.8 s after the question and not 12.8. Line 26 has no number either, so from 20.6 on it stands still, and gives way once line 26 is taken for the lamp's. The caller has heard that they were heard, and one answer to the rest follows.

- **The rest of a question, by its words.** A question ended at a pause has a rest of 1 to 1.5 s, too short for a number. Its half was answered once the whole had been heard, "Hm, the first one what?", and the real answer came 7.6 s after the question. So the judge is asked one short question at the newer line's pause (`goes_on.md`). How soon the line came is no sign: a neighbour begins as soon. A yes counts for those words alone, and only while nobody can tell whose they are: known by the end to be another's voice, the line takes nothing along. Nobody waits for it: not known by the end of the line, the answer stays as before, and one of which anybody has heard a word is never taken back by it.

## What could get worse

- **A television in the room, and the caller goes on in two words,** "in Hue": too short for a number, and there has been another voice. The lamp answers the first half, and then the second. Two answers in place of one, and the first of them wrong.
- **It begins, and the open line turns out to be the caller's "no, tomorrow".** Then it breaks off, as it does today when somebody talks into it.
- **It says a few words and breaks off for a line of the television's,** as today. With a television talking on without a pause it still never gets a word in: that is the judge's half ("a voice that was there already"), not this one's.
- Two people who both ask wait for each other. Today the first gets nothing.

## Shown by

**The test is this evening's stretch,** played with its own times: first sound no later than a second after line 25 is over, of its answer to line 24 alone, and at most one more behind it. It must fail on `d3ff3ac075`.

| beside it | |
|---|---|
| the same voice goes on, "in Hue, I mean" | one answer, to both |
| two words with no number, one person there, no other voice so far | one answer, to both |
| the same, with another voice heard before | the first is answered, then the second |
| two people call, one behind the other | both, in their order |
| a stop by the second voice | nothing is said |
| the caller's own line still open as the answer is ready | it waits |

**From the lamp's records, all lists of 27 December** (`took_along.py`, branch `brain-loop/answered-count`): 36 answers were taken along unheard. The newer line was the same voice in 2, another in 8, and nobody can tell in 26. Eight of the 36 had called by name.
