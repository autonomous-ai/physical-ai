# Brain v3: what should the lamp do at a sudden sound?

**A proposal for the product owner's review, 24 December 2026. Nothing here is built.** Part of [Brain v3](brain-v3.md). It is the design question behind the scorecard's row "A sudden sound", at 3 of 5.

**The proposal:** the ears tell the stream what they heard: how loud, how long, and what it sounded like. The stream decides whether to look, wonder or carry on. One reflex stays in code: a small start at a really loud bang.

## What goes wrong today

At 08:08:28 a loud, sharp sound was played beside the test lamp. The head moved, but the ears had reported nothing, so the move was not an answer to the sound. What moved it isn't known.

A sound has to pass five fixed rules before the lamp does anything:

| | Rule | Fixed number | Where |
|---|---|---|---|
| 1 | It is this much over the room's quiet, and this loud | 30 dB; -40 dB | `crates/ears/src/lib.rs` |
| 2 | It comes out of quiet | the 200 ms before it, under 10 dB over the quiet | the same |
| 3 | It is short | loud for under 200 ms | the same; read by `pai-expression` and `pai-world` |
| 4 | It isn't heard while a gesture of the lamp's own plays | | `crates/world/src/view.rs` |
| 5 | It isn't just after another | 1 s for the ears; 3 s for the stream; 30 s for the start | `lib.rs`; `view.rs`; `skills/startle/skill.toml` |

Nothing is told while the lamp speaks, or for half a second after. That one is needed: the lamp would hear itself.

## What the records show

The test lamp's own levels, 24 December, 05:53 to 06:10, about 11 minutes of them with the lamp not speaking. The quiet was -53 dB.

- **Six clicks, knocks and claps were played on purpose. None was told.** They rose only 4 to 12 dB over the quiet, averaged over 100 ms.
- **Fifteen sounds were told, and none was short.** Most look like speech. So the stream and the start got nothing.
- **A louder bang is less likely to be "short".** The room's echo keeps it over the bar. By calculation, with an ordinary echo, a bang at -15 dB lasts 240 ms.

**A lower bar isn't the answer.** Counted on the same records:

| Over the quiet, 100 ms average | Played sounds heard, of 6 | All sounds told, a minute |
|---|---|---|
| 6 dB | 4 | 6.9 |
| 10 dB | 2 | 6.0 |
| 15 dB | 0 | 4.8 |

To hear most of the knocks, the lamp would be told of about seven sounds a minute. Loudness can't say which one is a knock.

## The proposal

**1. The ears say what it sounded like.** They already run a sound model on the lamp, twice a second, that scores 521 kinds of sound, among them a knock, a slam and a door. It tells only five things today: speech, music, laughter, a door and footsteps. It could give the names it scores highest for each sudden sound.

**2. The stream is told each as a fact,** in its picture of the moment: "3 s ago, a sound like a knock, 12 dB over the quiet, 60 ms long; your head was moving". Rules 3 to 5 become facts in that line.

**3. The stream decides.** It thinks about every 2.5 s already, so it needs no extra asks. Someone typing is let go. A knock in a silent room may get a look. A person who drops something may get a word.

**4. The start stays a reflex,** as it's too quick for a model: a really loud bang gets one small start of the head. Today the ears listen for 0.3 s before they tell of a sound, so it can't come sooner than that. It needs a bar, and "how loud for how long" is a hearing question to settle on recordings.

## What it costs, and what nobody knows yet

- **Whether the sound model can name a knock across a room.** Not measured. It is the first thing to find out: if it can't, the stream gets "a sound" and no more. The model also skips sound within 6 dB of the quiet, so the faintest knocks get no name.
- **A twitchy lamp.** Told of seven sounds a minute, the stream may look too often.
- **A look comes 2 to 5 s after the sound,** by its thinking time. The start covers only the loudest.
- **Its own motors.** Told as a fact, the stream could still take one for a knock.
- **Speech.** Most sudden sounds are someone beginning to talk. The voice hears those already, so the line should say "a voice".

## How to find out, with no code on a lamp

1. **Can the model name them?** Knocks, claps, something dropped, typing and talk, recorded by the lamp's room microphone at one and three metres. Count the right names.
2. **What does the stream do with the fact?** Words only, through its model: 24 tries each of a knock in a quiet room, typing, a slam while two people talk, and its own motor. Count looks, words and nothing.
3. **Then the virtual lamp,** and then one clap, one knock and one dropped book on the test lamp.

## For the product owner

1. **Should the stream decide what to do at a sound,** told what it was?
2. **Should the start at a loud bang stay a reflex,** or go too?
3. **May the lamp name what it heard** ("was that the door?")? The sound itself never leaves the lamp or is kept; the name would go to the stream's model.
