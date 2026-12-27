# The same picture, sent again

A plan, not built. Asked by the PM on #13006 (27 December 2026): one lamp sends 318 MB an hour, day and night, also when nothing in
front of it changes. What does a step lose if the picture isn't sent again, and what may the lamp do in a quiet minute instead?

## What is sent now

| A step about every two seconds | KB | In an hour (1,800 steps) |
|---|---:|---:|
| the newest picture, large (800) | 185 | 330 MB |
| the one it described last, small (320), from the build of 27 December | 34 | 60 MB |
| all its words | 24 | 43 MB |

## What looking again has brought

Counted over the 880 steps of 27 December in which a box came, went or stood there (`two_looks`, `two_looks_more`,
`two_looks_which`): how often it first named the box, by how often it had been sent that same picture.

| The same picture | asked, not yet named | named then |
|---|---:|---:|
| for the first time | 65 | 22 |
| for the second time | 27 | 3 |
| for the third time or later | 93 | **0** |

It doesn't look longer because it is shown the same once more. It writes its own sentence again.

## The change

**A picture goes to the model when it shows something it hasn't described.** Where nothing has changed since the one it described
last, the step is told that in words, and what it saw:

> Nothing in front of you has changed since your picture of 12 min ago, so it isn't attached again. What you saw in it: "…"

- What brings a picture back: something changed, a line, an event, a turn of its head, a step that failed.
- The older small picture goes only where a new one goes: alone it compares with nothing.
- No clock decides, and no "every tenth step".

**In a quiet minute it then has:**

| | |
|---|---|
| its own thoughts | the step goes on as now, with the time, the sounds, its notes and its day. Only its eyes rest |
| a look of its own | it turns its head (`aim_desk`, `aim_left`): another view, so a picture comes. That works today |
| a closer look | *to be made, second step:* it wonders about a thing and asks for the picture again, large. A person looks again because they wonder, not because two seconds are over |

## The fact that is missing

`changed_pct` can't carry this as it is ([0.104](contract/0.104.md), `eyes/src/glimpse.rs`):

- **It compares with the picture of a third of a second before**, not with the one the model saw. Dusk, or a thing pushed slowly, never
  changes in a third of a second.
- **It is coarse, and has no colour:** the mean brightness of 16 × 12 cells. Measured on drawn pictures of one desk: a box in its first
  third 7 %, a phone 2 to 3 %, a yellow note 1 to 2 %, a key 1 %, a red pen 0 to 1 %, a small brown box 0 %. A smile is less than a cell.

So the eyes have to answer another question: *has anything changed since the picture of this time?*, asked with the time of the one
described last, and measured with colour and in smaller cells. That is one field in the ask and one in the answer, and belongs into
the contract that Moves writes for the picture's identity, time and place. **How fine it can be, the lamp's own camera decides:** its noise in
an empty, dark and lit room, measured before a bar is set. This is measuring, not behaviour.

Two more places read what it saw, and have to say the same: `pai-mind` tells the talk "What you saw 12 min ago, and all you saw (the rest you
haven't seen yet)", which would sound like an old sight. It has to say that nothing has changed since. And `last_saw` on
`thought/step` keeps the picture's time.

## The count

`os/tools/brain-counts/hour/still.py`, 316 calls, the real stream, on the lamp's model. Bars, written before any run:

| Story | For the way without the picture |
|---|---|
| an hour, somebody writes, a box comes at minute 20 | named at its first or second picture; no more than 2 wishes about it |
| a stranger comes by and goes | noticed in 2 of 2, and gone after they went |
| every step without a picture | at most 1 in 20 tells of something that came, went or moved and didn't |
| wishes and acts in all | no more than today and 3 |
| what is sent | at most a third |
| a red pen, a small brown box, which the eyes hardly measure | no bar, today's way alone: if it doesn't name them with every picture sent, nothing is lost |

## What it doesn't mend

- **The words:** 43 MB and some 11 million tokens an hour stay, as long as a step comes every two seconds in an empty room. Whether an empty room needs
  a step every two seconds is the next question, not this one.
- **Somebody at the desk moves all the time.** Then ten small pictures go, as now. How much of a real day is still, only the lamp can say.
- **What was missed at the first look stays missed,** as long as nothing changes and it doesn't wonder: 3 of 25 first namings came at the second.
