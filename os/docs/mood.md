# Mood: one topic, from the brain

`mood/state` (`pai_msgs::MoodState`) says how the lamp is: awake or asleep,
and what it feels. `pai-thought` alone writes it, from a thread of its own
([thought.md](thought.md#awake-asleep-and-the-feeling-held)), at each change
and every second, good for 2.5 s. It needs no model and no network.

| | `awake` | `energy` | `warmth` | Breath's pace |
|---|---:|---:|---:|---:|
| No feeling | 1 | 0.30 | 0.60 | 1 |
| `curious` | 1 | 0.45 | 0.55 | 1.09 |
| `happy`, `amused` | 1 | 0.40 | 0.63 | 1.06 |
| `excited` | 1 | 0.70 | 0.60 | 1.25 |
| `playful` | 1 | 0.60 | 0.63 | 1.19 |
| `surprised` | 1 | 0.55 | 0.60 | 1.16 |
| The other five | 1 | 0.30 | 0.60 | 1 |
| Asleep | 0 | 0.30 | 0.60 | 0.7 |

The numbers are authored, not fitted to a lamp. `felt` carries the feeling's
name and when it ends. It never leaves the lamp, and the numbers do, so `sad`,
`scared`, `shy`, `sleepy` and `confused` have the numbers of no feeling: no program can read from them that someone
is low.

**Who reads it:** the head and the ring (sleep, the feeling and the one breath,
[ring-choreography.md](ring-choreography.md#the-lamps-one-breath-1670)),
`pai-gate` (asleep holds the lamp's own acts), `pai-world` (`self.mood`), the
computer API ([control.md](control.md)) and programs.

## What went with `pai-mood`

`pai-mood` wrote this topic until 23 Dec 2026 (the PM's 09:40 and 11:46 on
[#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)). An
install takes its unit and program off a lamp that has them
(`install::RETIRED`); it kept nothing on disk.

| What it did | Now |
|---|---|
| Slept by the clock, 22:00 to 07:00 | asleep after 15 minutes with nobody seen or heard, at any hour |
| Took a feeling from a smile, a touch, a lively voice or someone low | the stream sees and hears these, and names its own feeling |
| Quickened at a bang, and tired in stale air | nothing by rule |
| Said how familiar someone is, and what it attends to | `humans/familiar` from the eyes, `attention/focus` from `pai-attention` |
| Counted needs, and raised a lean, a look or a line for company on `mood/impulses` | the stream asks for them itself |

The research behind it is in
[reuse-decisions.md](reuse-decisions.md#mood-bounded-inner-state-task-35-2026-10-14).
