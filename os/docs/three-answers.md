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

- **Both models are told what this is: whether they look at the lamp.** `turned` goes by the eyes where those were read, else by the head, so somebody who sits before the lamp and reads their screen is `"away"`, and faces it all the same. The picture has `looks_at_you` and `look_at_you` for it (`facing_for_model`), and `news` says "someone looked at you", "someone looked away".
- **What the lamp itself reads, `news` and `happened`:** both kinds come only from a turn that was seen, from the one to the other. Losing sight of which way they are turned is none, and neither is finding the same again.
- **`world/events`, which programs read:** as today, by `facing`. Released programs pause at `facing_away`, and the event says there what the state says.
- **A new face** that is turned away was never turned to the lamp: no event, as today.
- **The judge** is told "turned away" only of `"away"`. With nothing known it gets no line about it: that is the form it has today for a voice without a face. What was seen *before* the eyes lost it isn't told as so while they spoke, also of somebody who has left the picture since: the turn itself says since when they couldn't tell (`unsure_us`, [0.509](contract/0.509.md)).

## 2. Whether the eyes saw who said a line

**Before.** `pai-world` knows four things of each line: this face said it; the eyes looked all through, and nobody in view did; they didn't look; they looked and can't tell. On the line itself only the first arrived. The second, `unseen`, stood in `happened` and was left behind when a line was read together with it. The judge then took the face that voice was last heard with, and somebody who calls from behind the lamp was told as the guest in front of it.

| on `signals.line` and `happened.entries[].heard` | meaning |
|---|---|
| `seen_by: "face"` | with `face`, as before |
| `seen_by: "nobody_in_view"` | looked all through, and no mouth in view said it. `unseen: true` is this, and stays |
| `seen_by: "not_looked"` | the eyes were shut, or didn't look all through it |
| *absent* | looked and couldn't tell, or not known yet |
| `not_by: [n, …]` | with `nobody_in_view`: the numbers of the faces that were there while it was said, and didn't say it |

- **It is asked in one way:** `HappenedLine::said_by()`, and `HearingLine::said_by()` for a line read with what the world has of it. Its answer is *somebody* (the face, and who it is where known), *nobody in view*, or *can't tell*; `not_looked` and absent are both the last. Nobody reads `unseen` or a missing face by themselves: `unseen: false` isn't "seen", and a missing face isn't a no.
- **An entry may change after it was told, under its own number, in who said it.** A name stays. "Nobody in view" and "can't tell" may still change, also into each other, as lips are read a second at a time. A number tells which entries are new, and never that an old one is as it was. How a mind hears of it is row 6 ([who said a line](https://github.com/autonomous-ai/physical-ai/blob/3b93477b3f1100925f9f39b7ef3bd65e3fa17083/os/docs/who-said-it.md), Brain Loop).
- **Whose voice it resembles.** With no face seen saying it, the judge takes the face that voice was last heard with: mostly they have walked behind the lamp. That holds also for a face in `not_by`, which was there and silent: told as another's voice, it won 3 of 8 lines from the hall and lost 2 of 10 calls from behind the lamp (core-loop-m2, 27 December). About 40 of each kind decide it. The fact stands on the line either way, and is the same at every later line, also once the guest has left (Rooms A).

## 3. For how long it could look

**Before.** `humans/doing` said only since when `pai-seen` had been looking. So "You have not seen them drink or eat in the last 3 h" was said over hours in which every look failed, or the slide was shut.

That is settled by contract [0.465](contract/0.465.md): `watched_s`, for how many of those seconds its eyes were on them. A busy or failed look counts for nothing. "You have not seen them drink in the last 3 h, in which your eyes were on them for 25 min in all." It says how much was seen, not how much was missed, so it needs no third value: a minute in three hours says by itself how little that is.

## The one test

It goes from the sense's message to the text that the decision reads, not to a field in between. Each time the same person, the same line and three observations:

| | yes | no | couldn't tell | corrected |
|---|---|---|---|---|
| turned | "was facing you" | "is turned away from you" | no word about it | from couldn't tell to away: the new one, once |
| who said it (on the line; the judge's words wait for the count) | `face` | `nobody_in_view`, and who it wasn't | absent | the lips read after the line's end: the new one |
| drinking | "You last saw them drink 5 min ago" | "You have not seen them drink …, in which your eyes were on them for 25 min in all" | "… for 1 min in all" | – |

It stands in `crates/mind/tests/three_answers.rs`. Laid over `71719bd5bc` all four of its parts are red, each by the sentence this page names.

## What could get worse

- **The judge loses a hint** where it was right by chance: a small face at the other end of the room, mostly turned away. It then hears one line less. To count before it goes in, on the judge's own set: the lines for others that it leaves alone, no fewer than today.
- **`facing_away` comes less often in `news` and `happened`.** Who reads it there: the judge, by the turn before the line, and both models, in words. A step of the thinking begins on `facing` from `world/events`, as today, so also on one that the eyes had only lost and found again.
- **`"nobody_in_view"`** of a person whose mouth was hidden by a cup all through. That is why it needs every face in view read and denied, as `Unseen` does today.

## Whose

World: the fields, the one way to ask, and the test. core-loop-m2: how the judge puts 1 and 2 into words. Rows 2 (Radio) and 5 (Touch) have their own pages. They follow the same form: a kind that was heard, one that wasn't, and "I couldn't listen".
