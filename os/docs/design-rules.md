# Design rules: read this before you write code here

Every agent and every person who joins this repository reads this page first,
whatever tool they use. It is short on purpose. The product owner set these
rules on 24 December 2026, after an audit found 3,107 fixed rules in the code,
988 of them added one at a time to make one failing scene pass.

## 1. No hard-coded rule to fix a fault

When the robot does the wrong thing, do not add a number that decides: a timer,
a cap, a cooldown, a threshold, a word list, a special case, or a "never" or
"at most" line in a prompt. Each one is right for the scene it was written for
and wrong for the next. A few hundred of them make a machine, not a living
thing.

A fault's fix is one of three things:

- **a fact the model was missing.** Give it the fact, with its age.
- **an action the model could not ask for.** Add the action.
- **a line missing from the contract between programs.** Add the event, the
  result or the field.

If none of the three fits, stop and write down which part of the architecture
should have handled the fault. That goes to the PM as a design question. The
design changes first; the code follows.

## 2. The rules that stay

Rules are not bad in themselves. These stay, and a model must not replace them:

- **hardware safety:** servo limits, temperature, speed, power;
- **signal processing:** echo cancelling, speech detection, frame rates;
- **reflexes** on the named list: stop, mute, body safety;
- **plumbing:** retries, timeouts, size limits.

The test for any other rule: would a person in the room ever ask "why did it do
that?" because of it? If yes, it is a judgment, and the judgment belongs to the
model.

## 3. The architecture, in six lines

- The robot is a set of small programs. Each has one job and one owner.
- Programs talk only over named bus topics, services and actions. No program
  calls into another, reads another's files, or keeps its own copy of another's
  rule.
- **Senses** report facts and decide nothing. **Actors** do what they are asked,
  within hardware limits, and decide nothing. **Reflexes** are a short named
  list. **The brain decides everything else.**
- One shared picture of now, one program that gives turns on the body, the light
  and the voice, and one door to the models.
- A judgment is made in one place. If two programs judge the same thing, one of
  them is wrong.
- **Three answers stay three.** "Yes", "no" and "I don't know" are different
  facts, and each reaches the decision as itself. Eyes that can't tell where
  somebody looks have not said that they look away; an act whose end nobody
  knows has not failed. The test: a correction, a "couldn't look" and a plain
  "no" arrive with three different meanings.
- [architecture.md](architecture.md) is the full design. A change that departs
  from it goes to the product owner before it is built.

## 4. The order of work

1. **The glue between programs first.** Get the contract right: the topics, the
   events, the results, who gives turns. Ship that.
2. **Then each program,** removing the rules that hide a design fault. Each
   removal is filmed on a robot before and after, and kept only if the robot is
   better.
3. **Then optimise,** one program at a time.

## 5. In a pull request

- Keep it small, so it merges the same day and conflicts with nobody.
- Say in the description which rules the change adds, or "adds no rule". A
  reviewer holds a change that adds a deciding rule outside section 2.
- A change that removes a rule says what the model is given in its place.
- Good code and good design over a quick patch. A scene that passes because of
  a special case has not been fixed.

## 6. When you ask a model something

What some forty counts of 27 December 2026 say about how to ask
([the PM's table](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8119629062)).
It is a help for whoever writes a question, not a rule for the robot. The numbers
are from our Qwen, that day.

1. **Whoever words something, words it.** A judgment or a second deed that stands
   beside the words is passed over. Ask it for itself, small, beside the wording,
   and let the program put the two together. *Beside the words: 1 of 8, 3 of 10,
   0 of 12. "May somebody be hurt?", asked by itself: 19 of 20.*
2. **What it wrote last stands before it, and it goes on as it reads.** Give it the
   thing itself to compare with, not its own sentence about it. *A box that was
   gone: 0 of 12 with its last words, 12 of 12 with the picture from before.*
3. **A sentence about how something ended pushes,** one way or the other. Tell what
   was said, and when. *"They did not hear the rest": it went on in 10 of 10.*
4. **What a text names, it brings,** also when it names it as not wanted. *A note
   that shouldn't speak of the timer: 0 of 14 before, 6 of 14 once the sentence
   named it.*
5. **Never let it copy a number or a state back.** Give the deed a name; the program
   knows the rest. *"Put it back": 3 of 10 with the values, 8 to 9 of 10 as an
   action of its own.*
6. **Repetition may go, a fact may not.** Half as long was better, until facts had
   fallen out with the words. *50 to 66 of 100; and one request 4 to 0 of 6 where a
   fact was lost.*
7. **An empty answer isn't an answer.** A model that thinks aloud first may have no
   words left. Count it as none, not as "no".

If your design hangs on the first, turn it round before you count.
