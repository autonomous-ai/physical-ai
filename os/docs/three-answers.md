# Three answers stay three

For Monday's build, 27 December. **Built, not yet on a lamp, and the judge's words not yet counted.** (#13006, rows 1, 4 and 8 of "What the senses find out and nobody is told".)

A sense has three answers: **yes**, **no**, and **I couldn't tell**. Where the next program has room for two, the third becomes a "no" that nobody saw. The lamp then acts on something its own eyes never said.

This page gives each of the three facts a place for its third answer. It adds no number, no clock and no list of words. Whoever reads the old fields goes on reading them with the same meaning.

## 1. Which way somebody is turned

**Today.** The eyes leave `facing` and `looking` out of a face that is too small, cut by the picture's side, or turned so that its marks can't be read. `pai-world` makes `facing: false` of that, tells `facing_away` a moment later, and the judge of "was it for me?" reads "The one who spoke is turned away from you."

| `world/state` | meaning |
|---|---|
| `people[].turned: "to"` | seen turned to the lamp |
| `people[].turned: "away"` | seen turned away |
| *absent* | the eyes couldn't tell |
| `people[].facing` | as today for every reader: true only with `"to"` |

- **`world/events`:** `facing` and `facing_away` come only from a turn that was seen, from the one to the other. Losing sight of which way they are turned is no event, and neither is finding the same again.
- **A new face** that is turned away was never turned to the lamp: no event, as today.
- **The judge** is told "turned away" only of `"away"`. With nothing known it gets no line about it: that is the form it has today for a voice without a face. What was seen *before* the eyes lost it isn't told as so while they spoke.

## 2. Whether the eyes saw who said a line

**Today.** `pai-world` knows four things of each line (`SaidBy`): this face said it; the eyes looked all through, and nobody in view did; they didn't look; they looked and can't tell. On the line itself only the first arrives. The second, `unseen`, stands in `happened` and is left behind when a line is read together with it. The judge then takes the face that voice was last heard with, and somebody who calls from behind the lamp is told as the guest in front of it.

| on `signals.line` and `happened.entries[].heard` | meaning |
|---|---|
| `seen_by: "face"` | with `face`, as today |
| `seen_by: "nobody_in_view"` | looked all through, and no mouth in view said it. `unseen: true` is this, and stays |
| `seen_by: "not_looked"` | the eyes were shut, or didn't look all through |
| *absent* | looked and couldn't tell, or not known yet |

- `HearingLine::as_seen_in` takes it along, so everybody who reads a line with its face has it.
- **`"nobody_in_view"` beats a voice.** Whose face this voice had on another line may still say *who* it is. It never says that they are the one in view: told is somebody the lamp doesn't see.
- It can change once: lips are read a second at a time, so the word may come after the line's end. Then the same entry is corrected, as `face` is today. How a mind hears of a corrected entry is row 6, Brain Loop's.

## 3. For how long it couldn't look

**Today.** `pai-seen` knows of each look whether it was answered, busy or failed. `humans/doing` says only since when it has been looking. So "You have not seen them drink or eat in the last 3 h" is said over two hours in which every look failed, or the slide was shut.

| | meaning |
|---|---|
| `humans/doing.seen.missed_s` | of `looked_s`, the seconds in which planned looks came to nothing: from the last answered look before to the next answered one after, or to now |
| `signals.desk.last_seen.missed_s` | the same, passed on |
| *absent* | it could look all the time, or an older `pai-seen` that doesn't say |

- **Told** beside the sentence it belongs to: "You have not seen them drink or eat in the last 3 h, and for 2 h of that you couldn't look."
- Before the first look that was answered the sentence isn't said at all, as today.
- The kind of failure stays in `pai-seen`. What was agreed about who may know what somebody does there isn't touched: this says something about the lamp, nothing about the person.

## The one test

It goes from the sense's message to the text that the decision reads, not to a field in between. Each time the same person, the same line and three observations:

| | yes | no | couldn't tell | corrected |
|---|---|---|---|---|
| turned | "was facing you" | "is turned away from you" | no word about it | from couldn't tell to away: the new one, once |
| who said it | the person in view | somebody it doesn't see | today's words for a voice alone | the face named after the line's end: that person |
| drinking | "You last saw them drink 5 min ago" | "You have not seen them drink …" | "… and for 2 h of that you couldn't look" | a look answered again: the time stops growing |

It stands in `crates/mind/tests/three_answers.rs`. Laid over `71719bd5bc` all four of its parts are red, each by the sentence this page names.

## What could get worse

- **The judge loses a hint** where it was right by chance: a small face at the other end of the room, mostly turned away. It then hears one line less. To count before it goes in, on the judge's own set: the lines for others that it leaves alone, no fewer than today.
- **`facing_away` comes less often.** Who reads it: the judge, by the turn before the line, and `news`, where it is told in words. It begins no step of the thinking. But `facing` does: one that the eyes had only lost and found again won't begin one any more, and that is meant so.
- **"Somebody I don't see"** for a person whose mouth was hidden by a cup all through. That is why `"nobody_in_view"` needs every face in view read and denied, as `Unseen` does today.

## Whose

World: the fields, `pai-seen`'s count, and the test. core-loop-m2: how the judge puts 1 and 2 into words. Rows 2 (Radio) and 5 (Touch) have their own pages. They follow the same form: a kind that was heard, one that wasn't, and "I couldn't listen".
