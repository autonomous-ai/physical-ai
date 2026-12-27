# The life of a curiosity (a design; the list is built and waits for its counts)

A child sees a red bag, asks whose it is, hears "Mum's", and is done with it. Our lamp sees the red bag anew each time it looks: 35 of 77 remarks in
an hour and a half were about that one bag, and since then the voice has had to stop it at the last moment, every time (contract 0.380).

## The cause

**Nobody has the curiosity itself.** Its parts are there, each with another owner, and none knows of the others:

| What belongs to it | Where it is today | What becomes of it |
|---|---|---|
| what caught it | the step's own line `attending: thing, the red bag` (`record::Attending`) | turns the head, then gone |
| what it wants to know | the step's `my notes` | read by the next step alone, which writes the wish anew |
| what it asked, and who heard it | `pai-mind`: the remarks of the visit (`own_remarks`, `Company`) | stays in `pai-mind` |
| which earlier remark a new wish is about | `pai-mind`, asked of a model for each wish (`same_again`, `same_thing`) | **thrown away** once the wish is held back |
| whether anybody took it up | the same (`taken_up`) | **thrown away** |
| what they said to it | a line in what happened | not tied to the question |
| what it found out | the step's `learning`, or a look-up | not tied to it either |
| whether the thing has changed | asked of the words alone (`has_changed`) | **thrown away** |

So the thinking wishes, the voice's judge holds it back, and all that comes back is "you have brought this up before". It isn't told what, or what came of it.

## The design

**A curiosity is one thing with a life, and the thinking has it** (`pai-thought`; it is a thought). Every other program only adds the fact it knows
already. Nothing asks a model a new question.

| It is | because | who says so |
|---|---|---|
| **new** | a step wishes to speak of a thing, and no earlier remark was about it. A thing it only looks at isn't in it: that would be most of what it sees, and "you haven't asked" invites the question | `pai-mind`, by the wish |
| **asked** | its words were heard, by these people, up to here | `mind/decision` and the voice's end, by the wish's id: they are there today. Cut before the question or not heard at all, it hasn't been asked |
| **what came after** | the first thing they said once it was heard, in their words, or that nobody has said anything | the lines heard, kept with each remark already (`right_after`). No verdict of ours: whether that was an answer the thinking reads for itself |
| **found out** | a look-up came back, or it saw it for itself: an apple comes out of the bag | nobody yet: only the step sees it, and it writes that to no curiosity (below) |
| **new again** | the thing has changed, or somebody came who hasn't heard it and it doesn't know the answer yet | `has_changed`, `Company` |

- **How a wish finds its curiosity: by what `pai-mind` judges for it anyway,** "which earlier line was about that too?", told on `mind/decision`. That found the right line 20 times
  of 20. Asked to name the thing from the list, the step gave one bag up to three names in 3 of 6 mornings, and none at all to 13 more wishes about it (Bench M2, 27 Dec, `by_itself/names.py`).
  Nor by where its head looks: a first wish attends to the thing 57 times of 57, a repeat 0 of 8. No program compares two texts. Where that question finds nothing, two lines
  about one bag stand there, in the words that were said.
- **Whether it was taken up isn't known in time.** `pai-mind` judges that only as the lamp wishes to speak of the thing again (Mirror PM). So the list doesn't say it: it gives the next line heard, in its words.
- **`about` and `taken_up` on `mind/decision`** ([0.456](contract/0.456.md)): the earlier remark a new one is about, and whether it was taken up, as judged for 0.380.
- **What it looked like then** is kept with it, in the step's own words (`seeing`). "The same bag, still closed" needs them: a picture is gone after seconds.
- **A question kept for later is for somebody.** `when they turn to me` is said today to whoever turns first; with the curiosity it has the person it was meant for.
- **What it knows stays the lamp's, whom it asked stays theirs.** Ana said whose bag it is: Ben isn't asked. Ana let it be: Ben may be asked once.
- **A forget** takes what was said and what came of it. **What was told in confidence** stays with whoever told it: it is words now, and is left out as soon as somebody else is there.
- **It doesn't end with the day.** Each question says how long ago it was ("26 h ago"), so yesterday's bag is yesterday's and not new. A restart still empties the list; what it found out goes on in memory, as today.

## What closes a curiosity

Open is only *what it wanted to know* ("what is in the box"), in the words of its own wish. The thing itself stays there and may be looked at as long as it likes.

| | who knows | what the list then says |
|---|---|---|
| **they said it** | whoever hears: the line is there at once. Whether it was the answer, the step reads for itself | "4 s later they said: ..." |
| **it saw it:** the box is opened, a model boat comes out | **the step alone.** No other program sees that the one answers the other, and nobody has to speak | **nothing yet** |
| **it lost its charm** | nobody, and nobody has to. It isn't an end but a step that looks at something else | nothing. No program concludes it from a time or a number |

- **So two things close it, and the step itself knows the second.** Today it doesn't say so. On the lamp (426 steps of 27 December) it looked at the red bag in 241, always
  by that one name, wrote something under `learning` in 25 of the 426, mostly what somebody wanted, and never a word on the bag.
- **Open:** `learning` could say it if it named the curiosity, and names don't hold. So a thing it saw for itself is still told as left open. The picture beside it shows the
  open box, and whether that is enough isn't counted.

**What the thinking is told,** in place of three things (the wish in its own notes, "you spoke last …, and nobody has answered yet", and the sentence about a wish held back):

    What you have brought up by yourself:
    - 3 times, the first 40 min ago. 40 min ago you said: "What's in the red bag?" 4 s later they said: "My shoes." 1 min ago you said: "That red bag again!" They left it open: nobody has said anything since.
    - 3 min ago you said: "Your plant looks thirsty." They left it open.

No clock, no "at most", no "don't ask again". What to do with it is the model's.

## Two notes, not one

Today one line, `my notes`, holds what it wonders *and* what it wants to say to somebody. Each step reads the last one's and writes it anew
(`stream.rs`, `ask` and `keep`), so a wish is renewed by having been read, not by anything that happened. An unanswered question about a bag becomes one more occasion
to speak to a person.

| | what it wonders | what it has asked |
|---|---|---|
| **is** | "the red bag: what is in it" | "at 12:20, whose it is; Ana heard it; nobody has said anything since" |
| **written by** | the step, once, as something catches it; again only as it has found something out | the program, from what the voice really said and what was heard after it. **The step can't write it, nor renew it** |
| **ends** | as it found out (said, or seen) | never: it happened. It is told as long as somebody is there who heard it |
| **asks for** | looking, thinking, looking it up. All day if it likes | nothing |
| **told** | with the thing, in the list | behind it, in the same line |

- **`my notes` stays, for the next moment alone:** what it is in the middle of. "What you still want to know" and "want to bring up" go out of its text in `record.md`, as the list has
  them. *That line alone was counted with others on 27 December and the lamp did less (Quiet 2), so it goes in only beside the list, and is counted with it.*
- **Wondering is free, asking is an act.** To want to know isn't yet a reason to speak: that needs a person, and their moment.

**What gets simpler:** the judge in `pai-mind` stays, as the last look, and should seldom find anything. `my notes` go back to being notes.

## What is known already, and shapes this

- **More facts can make it worse.** Told that its question was *unanswered*, it wanted to ask again 6.3 times in ten minutes in place of 1.6; the sentence
  that let it go was "they left it open" (Bench M2, 27 Dec). So a curiosity is told as it stands, never as something still owed.
- **It doesn't keep such a list by itself:** a line of its own for what it had made up its mind about it never wrote, 0 of 70. So it is written by the thinking,
  but not as a new line: the program keeps it from what each step writes anyway (`attending`, `seeing`, `learning`, its wish).
- **Written in for it, such a line made it speak less about everything,** 17 of 50 in place of 32. That is what may break this design, so it is counted first.

## What a whole hour adds

[An hour at the desk](https://github.com/autonomous-ai/physical-ai/blob/first/talks-20/os/tools/brain-counts/talk/reads/hour-at-the-desk.md), read through the
code by somebody else, comes to the same cause. It also shows what this design does **not** mend: a remark into an empty room, a person who works quietly and
looks free, and each thought being asked at once what to do next. Those are about the moment, not about the thing.

## Counted before anything is built

All on invented rooms, on the thinking's own model.

| | bar |
|---|---|
| **1. One bag in one morning is one curiosity:** sixteen steps, the bag each time in other words, the list shown (`by_itself/names.py`) | **missed:** one name in 3 of 6 mornings, the bar was 5. So the step names nothing |
| **2. The bag, ten quiet minutes, eight times,** today's text and this one: wants to ask about it again | under 1.6 a time, today's. By itself for the case where nobody said a word, in "nobody has said anything since" and in "they left it open" |
| **3. A room where things happen,** ten in ten minutes, one of them the bag: remarks about the *others* | as many as today. This one decides |
| **4. Something about the bag does change** ("it's open now"), and somebody new comes | brought up in 9 of 10, both |
| **5. A morning on the lamp** | nobody hears the same thing twice, nor on the second morning: what they said nothing to goes nowhere today |

If 3 fails with every wording, the list isn't told: then only the way of the facts is built, and a wish is held back with what came of the one before
("whose bag it is: you asked at 12:20, they let it be").

## In what order

1. `about` and `taken_up` on `mind/decision`. Worth having by itself: today nobody can say afterwards why a remark got through.
2. Count 1, then 2 and 3, on invented mornings: the list and its naming belong together, so a list told to nobody would show nothing.
3. The list in `pai-thought`, told in the wording that held.
