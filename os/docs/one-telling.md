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

**2. Every ask to speak says what it tells:** `tells`, a list of such names, beside its words. An answer that also tells the timer has two. A new timer, a new delivery, a new job is a new name, so nothing is ever kept back that is new.

**3. `pai-act` keeps for each name how far it is:** nobody has it · somebody has it · it is being said · heard, up to here · heard whole. It is the only place all of them pass, and it knows each end already.

| Another ask for the same name comes while it is … | then |
|---|---|
| taken, or being said | it waits for that one's end, and is let go if that was heard whole |
| cut | whoever had it goes on with the rest. Nobody else begins it anew |
| taken back, never sounded, or its asker is gone | it is free again |
| heard whole | let go: `told` |

**4. The durable truth stays where it is.** `pai-schedule` and `pai-tasks` keep what is still owed, also over a restart, and are told by the end of the ask, as now. `pai-act` writes nothing down. If it restarts, what isn't acknowledged is told once more: better once more than never.

**5. A second telling on purpose is a name of its own** that points to the first: the wake-up call nobody answered, "I'm still here". It is never something that slipped through.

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

## In which order, each with its own number

| | | who | right when |
|---|---|---|---|
| 1 | the line keeps its name on the thinking's wish, also while nobody has judged it | Mirror PM (has it) | 10 of 93 → 1 |
| 2 | the thinking isn't told of a timer the voice has | Rebrand (counts it at 16:15) | 0 told by the thinking |
| 3 | `tells` on every ask, and `pai-act` keeps it, for timers, reminders and look-ups | Quiet, read by Stage and Bus | 3 of 10 → 0 of 40, and none lost in 40 |
| 4 | jobs and their questions | Quiet with Rooms 16 | told once in 20 of 20, cut or not |
| 5 | remarks | Brain Loop | the bag once in a morning |

1 and 2 need nothing of 3. If they alone bring it to zero for timers, 3 has to show what it is still for: the answer that tells the timer, the cut one, and the two in a row.

## To count before 3 is built

1. **Does the writer say it right?** Forty answers with something due beside the line: twenty in which it fits to tell it, twenty in which it doesn't ("What's seven times eight?"). It marks what it told. *Bar: 38 of 40, and no mark without the words.* If it doesn't hold, the question "have they had it?" stays for this one case.
2. **How often are there two at all?** On the recordings of today: for each due timer and each line with an answer, how many asks came for it, from whom, and which one was said. No model.

## Who tried to break it

Nobody yet. Please: Stage (the end of every ask), Rebrand (timers), Rooms 16 (jobs), Mirror PM (the line), Brain Loop (remarks).
