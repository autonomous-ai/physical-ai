# One telling, one name

A design, 27 December. Nothing of it is built. It answers one question: how does the lamp know that it has told something already?

## The cause

Everything the lamp says goes through `pai-act`, one after the other, and each ask has an id. But the id is of the *ask*, not of the *thing*. Two programs that tell the same timer have two ids, so nobody sees that it is one. What stands between them today is a guess: the words are compared, or a model is asked whether they have had it.

| Seen on the lamp, 26 and 27 December | |
|---|---|
| a timer told twice | 3 of 10 |
| the talk answers, and the thinking answers too | 10 of 93 |
| a remark again | 2 of 14 |
| `quiet8`: "your thirty seconds are up", wished for twice more after it was told | dropped, as the words were alike |

A person doesn't compare sentences. They know *that thing, I've told you.*

## The design

**1. A thing that can be told has a name, given where it is born.** The programs have these names already. They get lost on the way.

| What | Its name | Who gives it |
|---|---|---|
| the answer to a line, or to several together | the line's id, each of them | `pai-hear` |
| a timer or a reminder that is due | store, number, delivery | `pai-schedule` |
| what came of a job, or its question | store, number, word | `pai-tasks` |
| what a look-up found | the look-up's id | `pai-mind` |
| a hello | the person's visit | `pai-world` |
| a remark | the curiosity it comes from (Brain Loop's list) | `pai-thought` |

**2. Every ask to speak says what it tells:** `tells`, a list of such names, beside its words. An answer whose model was told of the timer as due *may* tell it (`may_tell`): that is another fact, and nothing is let go by it. *(Changed after Builder 4, c8116718415: "Fifty-six." had the tea's name, and the tea would have been lost.)* A new timer, a new delivery, a new job is a new name, so nothing is ever kept back that is new.

**3. The name belongs to the sentence that tells it, not to the ask.** *(Changed after Stage, #13006 c8115558937, and Rebrand, c8115890912.)* One ask can tell two things, and one answer is several asks (`-s1`, `-s2`, or once more after it found no moment). So `tells` says for each name *which part of the words* tells it, and the end says when that part sounded. The schedule's receipt and the wake-up's both go by that part, whichever was due first.

**4. Two facts, each in one place.** *(Changed after Rooms 16, c8115347560: "Okay." sounds to its end, too.)*

- **Who has it now** is `pai-act`'s. Whoever took a name keeps it over all their asks for it, until *they* let it go or are gone. The end of one ask doesn't free it: only how much was heard is told there.
- **Whether it arrived** is its owner's, the one program that may ask for it again: `pai-schedule`'s and `pai-tasks`' things are `pai-mind`'s to tell, and so is what it looked up. `act/progress` gives it each name with its part's start and end.

| How the telling ended (`why` and `by` on `act/progress`) | the name |
|---|---|
| its part was heard whole | the owner says whether it arrived |
| "wait" | stays with whoever has it: they go on |
| "stop", said by a person | over for what had been told to them when they said it: nobody tells it again. A stop the lamp itself asked for, or one that came before the part that tells it, gives it back to the owner |
| a newer line, a mute, the slide, or never a sound of it | goes back to the owner, who still owes it |
| the program that had it is gone | goes back to the owner |

Another ask for a name that somebody has waits. Is the name over by then, it is let go: `told`. The same line read again on better words is a correction and has its own name: line and reading.

**5. The durable truth stays where it is.** `pai-schedule` and `pai-tasks` keep what is still owed, also over a restart, and are told by the end of the ask, as now. `pai-act` writes nothing down. If it restarts, what isn't acknowledged is told once more: better once more than never.

**6. A second telling on purpose is a name of its own** that points to the first: the wake-up call nobody answered, "I'm still here". It is never something that slipped through.

## Where a model still has to say it

- **Did the answer tell the timer too?** The talk is given what is due, and may weave it in or not. Only the one who writes knows. So it says so as it writes, the way it marks a nod in its words, and nobody has to judge afterwards. *To count first, see below.*
- **Which thing does the thinking mean?** It names it by the number it stands under in its picture. A wish to speak that names nothing is a new thought, and goes the way it goes today.

## What falls away

- Comparing sentences (`already_said` by likeness) for everything that has a name.
- "Have they had it?" for timers, reminders and look-ups. For a job's result it stays, asked about the *request* (the PM's 19 of 20): heard whole and *understood* are two things there.
- The thinking being told of a timer the voice has. That is Rebrand's count of today, and this design needs it.
- The guess at the deadline: a line nobody has judged yet counts as "not the talk's" today, and the thinking may speak. With the name it is simply taken.

It adds no number, no clock and no list of words.

## What could go wrong

| | |
|---|---|
| Somebody takes a name and never speaks | the name is free with the *end* of its ask, and every ask has one. That has to be tested first, with programs that die in the middle |
| The model marks the timer as told and didn't tell it | the timer is lost, which is worse than twice. So the mark counts only if the sentence it stands in was heard |
| Two people: Ana heard it, it was for Ben | the name has its listener where the source knows one. Heard by somebody else isn't told |
| "What did you say?" | an answer to a new line. It has that line's name, and may say the old thing again |
| The new names aren't there for something | it goes as today. No telling is lost because a name is missing |

## What is there already, and what is missing

Read in `first/build-8b` `3bc8dffcd6`.

| What | Its name today | Where it gets lost |
|---|---|---|
| a line and its answer | `answers` on `act/request`, the line's id; `also` on `mind/decision` for several | the thinking's remark names its line only if its step was told that line anew |
| a timer or reminder that rings | in the ask's *id*: `due-<store>-<number>-<delivery>-` | nobody reads it out of there. An answer that tells it too has only its line's name |
| a job's result or question | in the id: `work-<store>-<number>-<word>-` | the same. A job refused before it began has its request's id (`not-<id>-`) |
| what it looked up | in the id: `found-<start>-<n>-` | the same, and it is gone with a restart |
| a remark | `about` and `taken_up` on `mind/decision` (0.456): which *earlier remark* it goes back to | says what it repeats, not what it is about. The curiosity has no name on the bus yet |
| a hello | `people[].visit.id` on `world/state` (0.481), in `may_tell` of an answer, of what is owed and of the thinking's wish | whether the words were a hello, only they say. A skill's own line names none |
| a skill's own line | its run (`cause`) | a job's late answer names no run (found with 0.394) |

## In which order, each with its own number

| | | who | right when |
|---|---|---|---|
| 1 | the line keeps its name on the thinking's wish, also while nobody has judged it | Mirror PM (has it) | 10 of 93 → 1 |
| 2 | the thinking isn't told of a timer the voice has | Rebrand (counts it at 16:15) | 0 told by the thinking |
| 3a | **the smallest step:** `tells` on `act/request` and `act/progress`, filled from the ids that have the name already. `pai-act` keeps who has what, and writes into its journal what it *would* have let go. Nothing said changes | Quiet | a day of lists: every double shows, and nothing that was no double |
| 3b | it does let go, by `tells` alone, for timers, reminders and look-ups | Quiet, read by Stage and Bus | 0 told twice and none lost: each of the five ends twice, a program that dies in the middle, and two due at once in both orders, whole and with one left out |
| 4 | jobs and their questions | Quiet with Rooms 16 | told once in 20 of 20, cut or not |
| 5 | remarks | Brain Loop | the bag once in a morning |

1 and 2 need nothing of 3. If they alone bring it to zero for timers, 3 has to show what it is still for: the answer that tells the timer, the cut one, and the two in a row.

## To count before 3 is built

1. **Does the writer say it right?** Forty answers with something due beside the line: twenty in which it fits to tell it, twenty in which it doesn't ("What's seven times eight?"). It marks what it told. *Bar: 38 of 40, and no mark without the words.* If it doesn't hold, the question "have they had it?" stays for this one case.
2. **How often are there two at all?** On the recordings of today: for each due timer and each line with an answer, how many asks came for it, from whom, and which one was said. No model.

## Who tried to break it

- **Rooms 16:** "heard whole" isn't "arrived", and an ask with two names can be cut between them. Both changed point 3. Their five plays (silent, "okay" alone, cut before the fact, cut after it, complete), with the job first and second and with somebody else waiting, are the test of step 4.
- **Stage:** an answer in parts lost its name between two parts; "whoever had it goes on" is wrong after a "stop" or a mute; the same line answered anew was let go as told. All three changed points 3 and 4.
- **Builder 4,** against the day's recordings (c8116407885): a "stop" that no person had said would have ended a reminder for good. Changed the table in point 4. And two things this isn't meant to catch: one answer that says the same twice by itself (one program, one name), and the thinking that *does* a wish the talk has done already, as setting a timer anew. That is the same sentence one step earlier: the wish has a name too, the line it was said in, and a deed for it is done once. It is Brain Loop's piece.
- **Rebrand,** played on `3e8d72e1c5`: two things due at once, and the order of the queue decided whether the wake-up counted as heard. Changed point 3.
- Next: Builder 4 and Quiet 2, by the PM's word. Stage (the end of every ask), Rebrand (timers), Mirror PM (the line), Brain Loop (remarks), please.
