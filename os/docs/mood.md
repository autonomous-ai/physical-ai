# Mood: gone since 23 Dec 2026

`pai-mood` held the lamp's inner state: how awake it was, its energy and
warmth, its feeling, and its needs for company, rest and curiosity. It was
removed on Brain v3 (the PM's 09:08 and 09:40 on
[#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)): the
brain's own record carries how the lamp feels. An install takes the unit and
its program off a lamp that has them (`install::RETIRED`); it kept nothing on
disk.

| What it did | Now |
|---|---|
| Awake or asleep, by the clock | `thought/state` from `pai-thought`: asleep after 15 minutes with nobody seen or heard, with no clock and no model ([thought.md](thought.md)) |
| The feeling a step names (glad, lively, low) | `thought/mood` from `pai-thought`, held 90 s after it was last named |
| A feeling from a smile, a touch, a lively voice or someone low | none by rule: the stream sees and hears these and names its own feeling |
| The breath's pace and the idle moves' liveliness | the plain 5.2 s breath, in the ring and the head alike ([ring-choreography.md](ring-choreography.md#the-lamps-one-breath-1670)) |
| How familiar someone is, passed on in `mood/state` | read straight from the eyes, `humans/familiar` ([eyes.md](eyes.md)) |
| The needs, and the impulses for company on `mood/impulses` | none by rule: the stream asks for a lean, a look or a word itself |
| `mood` in the computer API ([control.md](control.md)) | `{asleep}` |

The research behind it is in
[reuse-decisions.md](reuse-decisions.md#mood-bounded-inner-state-task-35-2026-10-14).
