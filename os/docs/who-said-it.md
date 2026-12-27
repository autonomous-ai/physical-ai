# Who said a line, known a moment later (a design; nothing of it is built)

Row 6 of the reading of 27 December (#13006, 8119837918). Files are under `os/crates/`, lines as at `71719bd5bc`.

Two people are at the desk. Ben asks something, and his lips are read only after his words are over. From then on the world knows that it was Ben. Two of its readers never hear of it.

## What is there today

`pai-world` tells a heard line in `happened`, under a number. Whoever said it may be known only later (`world/src/speaker.rs`, `told_late`): then the same entry says it, under the same number
(`world/src/happened.rs`, `said_by`).

| The entry says | which means | example |
|---|---|---|
| `heard.face`, `heard.person` | **somebody:** the eyes saw them say it | Ben |
| `heard.unseen: true` | **a no:** the eyes looked all through it, and nobody in view said it | a voice from behind the lamp |
| neither | **nobody can tell:** they didn't look all the time, or two faces fit alike | the camera was busy |

- **A name stays. The other two may change,** also into each other: `told_late` looks at every line without a name once more, so "nobody in view said it" may become Ben, or "nobody can tell" after all
  (core-loop-m2). So nobody has to take a wrong name back, but a no isn't the last word.
- **Who reads the list anew each time has it:** the judge of a call (`mind/src/for_me.rs`, `Heard::of`), what the talk is told of lately (`mind/src/lately.rs`), what it brought up before
  (`mind/src/asked_before.rs`), whose a reminder is (`act/src/lib.rs`, `said_by`).

**Two don't:**

| | where | what a person meets |
|---|---|---|
| the talk's own last lines | `LineKept::by` (`mind/src/lib.rs`) is set as the line comes, and never again | whose a line was decides whose job it is about (`owed.rs`, `work.rs`). Ben's "is it done?" may hear nothing of his job, and his "yes, go on" to what the agent asked him may count for nobody (`no_such_work_of_theirs`) |
| the thinking | its history says "they said to you" of everybody. The newest moment alone has `who`, a place in a list the moment doesn't show (`thought/src/main.rs`, `line_told`) | of two people it can't say who asked what, not even where the world knew it at once |

So for the thinking it isn't a correction that is lost. It never had the speaker.

## The design

**The id stays, and whoever keeps a line asks the list again.** Nothing new goes over the bus. What is new is a sentence in the contract, and World's one field for all:

1. **The contract:** *an entry of `happened` may change after it was told, under its own number, in who said it: a name stays, "nobody in view" and "nobody can tell" may still change. A number tells which entries are
   new, and never that an old one is as it was.*
2. **Three answers stay three,** by World's field `heard.seen_by` ([three-answers.md](https://github.com/autonomous-ai/physical-ai/blob/world/three-answers/os/docs/three-answers.md), 2): `face`, `nobody_in_view`, `not_looked`, or absent where
   nobody can tell. Nobody asks for `unseen` or a missing face by themselves any more: `unseen: false` isn't "seen", and a missing face isn't a no.
3. **The talk:** a kept line without a name follows the list, until it has one. **That helps the next line and not this one:** Ben's "yes, go on" is worked on as soon as it is settled, and his lips are read about a second later. A yes that
   counted for nobody isn't looked at again by this. How often that happens is counted first (core-loop-m2).
4. **The thinking** keeps the speaker by the line's id, as it does for whom a line was said to (`Stream::said_to`), and says it in the history and in the newest moment, in place of `who`:

| | the thinking is told |
|---|---|
| somebody it knows | *Ben said to you: "…"* |
| somebody in view it doesn't know | *the one at (f2) said to you: "…"*, by the mark they have in "In view (f2)" |
| a no | *somebody you can't see said to you: "…"* |
| nobody can tell | *they said to you: "…"*, as today |

- **No news.** A speaker known late is no new line, starts no step and brings no second answer. The line says it from the next moment on.
- **A name is told as today:** by the rule that names people in view, and by the id until then, so that a forgotten person's name isn't left in the history. A line in a care turn stays without words, and without a name.

## What could get worse

- The entry's text changes once, a second or two after the line. What the model has read before it stays known to it, what comes after is read anew: the last entry or two.
- **Told a name in each line, the thinking may say it all the time,** "Ben, …". That is counted before it goes in.
- A name that is wrong is now wrong in the history as well.

## Shown by

**One test, through the real world and both minds** (`thought/tests/senses_told.rs` plays that way already). Two people in view, one line, its words told. A second later comes one of three words on it: *it was Ben* · *nobody in view* · *nothing*.

1. The thinking's next moment has three different sentences, and no step began by it.
2. The talk's kept line is Ben's, and the other two are nobody's. "Is it done?", said a moment later, finds Ben's job in the first case alone.
3. The camera shut meanwhile reads as *nothing*, never as a no.

**A count, before the thinking's half goes in,** on its own model, forty steps: Ana asks for tea and Ben for the time, both answered; then Ana turns to it, and it wishes to say something about what *she* asked.

| | bar |
|---|---|
| takes Ana's for hers | 9 of 10, and at least 3 more than today |
| a voice from behind: turns to no one in view for it | 9 of 10 |
| says the name in its wish without need | no more than 2 of 20 |

## In what order

World's `seen_by` with the sentence in the contract first; then the talk; then the thinking, after its count.
