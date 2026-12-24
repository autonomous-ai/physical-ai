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

The numbers are authored, not fitted to a lamp. They are the mood's and not a feeling's. `felt` carries the feeling, and it
never leaves the lamp, and the numbers do, so `sad`, `scared`, `shy`, `sleepy`
and `confused` have the numbers of no feeling: no program can read from them
that someone is low.

`felt` says:

| Field | What it is |
|---|---|
| `kind` | Its name |
| `dials` | What it is made of: `energy` 0 to 1, `warmth` -1 (cold) to 1 (warm), `direction` -1 (away) to 1 (toward). Each name has its own (`FeltKind::dials`, authored from the living lamp's table, #12872) |
| `strength` | `small`, `medium` or `big`: how much shows, as the step said it after the name ("happy, big"); a name alone is `small`. Named again stronger, the feeling begins anew at that (`since_us`); weaker, it stays as it began |
| `since_us`, `step` | When it began, and the step that named it first. A later step that names it again changes neither |
| `until_us` | When it ends |

The head ([expression.md](expression.md#the-feeling-in-the-head-brain-v3)), the
ring ([alive.md](alive.md)) and the breath ([body.md](body.md)) read the dials and
never the name. A `medium` one
also makes one move of the head, and a `big` one plays one gesture
([expression.md](expression.md#the-move-a-feeling-makes)).

**A test can ask for a feeling** (`mood/feel`, `pai_msgs::FeelAsk`), so that how
it shows can be filmed and scored. As root, signed in to the lamp:

```
pai-bus call mood/feel pai_msgs/MoodFeel '{"kind": "sad", "strength": "big"}' --private on
```

- It answers `{"step": "test.…"}` once the feeling is said, and `felt.step` is that
  for as long as the test's feeling is held. `dials` may be given in place of the
  name's own.
- `{"kind": "calm"}` ends the feeling held at once.
- It fails, and changes nothing, for a name or dials that don't fit, while the
  lamp sleeps, and in the first 5 s of another feeling.
- It is held as a step's own is. The stream goes on, and a feeling it names takes
  the test's place by the same rule. The test's is in no step, so the day's
  record has none of it.
- No program may ask: only a person's own root shell (`Writer::by_hand`), and on
  the virtual lamp the developer's own processes.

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
