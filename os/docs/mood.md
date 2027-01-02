# What the lamp feels: one program holds it

The mind names a feeling. `pai-expression` holds it, lets it fade and shows it
(`crates/expression/src/held.rs`, contract [0.175](contract/0.175.md)). It
needs no model and no network once it is named.

1. A step's `mood` answer names a feeling ([thought.md](thought.md#what-the-lamp-feels-is-asked-for)).
   `pai-thought` asks for it on `act/request`: the act `feel`, its id `<step>-feel`.
2. `pai-act` passes it on at once to `expression/feel`, a private service. It has
   no turn and waits for nothing, and no hold or stop keeps it back: it moves nothing itself.
3. `pai-expression` holds it and shows it in the same step of its loop, 20 ms: the head,
   the light it asks for and the move it makes ([expression.md](expression.md#the-feeling-in-the-head-brain-v3)).
4. It is said as `expression/state`'s `mood`, in that same step. `pai-world` passes it on
   whole as `world/state`'s `self.mood`, and every other program reads it there.

`mood` (`pai_msgs::Mood`) is `{energy, warmth, breath, felt}`:

| | `energy` | `warmth` | Breath's pace |
|---|---:|---:|---:|
| No feeling | 0.30 | 0.60 | 1 |
| `curious` | 0.45 | 0.55 | 1.09 |
| `happy`, `amused` | 0.40 | 0.63 | 1.06 |
| `excited` | 0.70 | 0.60 | 1.25 |
| `playful` | 0.60 | 0.63 | 1.19 |
| `surprised` | 0.55 | 0.60 | 1.16 |
| The other five | 0.30 | 0.60 | 1 |

`breath` is `{phase, pace, at_us}`: the lamp's one breath as it was at `at_us`, said anew only
when its pace changes. A reader moves it on to its own now (`MoodBreath::phase_at`), so the
head, the ring and the arm breathe as one with nothing said for each breath.

**How long it lasts** goes by what is around it, and by no clock of its own (contract 0.466):

- **While the lamp thinks of an answer or says it, what it feels stays.** The feeling a line is said with is the voice's
  too, so what the thinking names meanwhile waits until that has gone (`too_soon`; the newest one waits).
- **After the last word it goes in one breath**, at the feeling's own pace: 4 s for a lively one, 12 s for the quietest,
  10 s for sad and shy. Words that begin within that breath take it on.
- **One that the thinking names with no words around it** is one breath too, and 5 s at the least (`FELT_STAYS_US`), the
  time of its move. Before those 5 s neither another nor `calm` takes its place.
- **While the head makes an act that goes there and back** (`act/now`'s `beat`), it stays to the end of that act, and its
  light beats with it ([ring-choreography.md](ring-choreography.md)). It goes as the head comes to rest, and
  no breath follows. After an act that was over before the last word, one does.
- **Somebody who begins to speak to the lamp ends it.** The lamp listens. Over the lamp's own words
  it does so once they are over, and they aren't while its voice stands still for that line (`voice/state`, `holds`): they keep the feeling they are said with ([0.517](contract/0.517.md)). One the world tells
  late, that was over before the feeling came, is what the lamp feels something about, and ends nothing.
- **Until the talk has answered that line, the thinking's own isn't taken** (`held_by_other`), and isn't kept for later: a
  step's mood was made before the line, and the lamp showed sad at a joke. The answer's feeling, or its `calm`, comes at
  once and ends this; so does the end of an answer's words that name none. An answer to an earlier line doesn't. A line
  nothing answers holds it back 20 s at the most (`ANSWER_OWED_US`).
- **The same name again keeps nothing alive**, and begins nothing once it has gone (`felt_already`). It is a new feeling
  after a line somebody said to the lamp, after somebody came, after `calm` or another feeling, or when it is stronger.

**Words said calmly are calm in the ring too:** a line's `calm` ends whatever the lamp felt, and until its last word the
thinking's own waits. A remark's calm is named before its first word, and holds for a breath until that comes. The thinking's `calm` ends what the thinking felt, and nothing a line is said with (`held_by_other`). A step with nothing new to
feel says `still`, which asks for nothing. Each code goes to `pai-act`'s journal.

The numbers are authored, not fitted to a lamp. They are the mood's and not a feeling's. `felt` carries the feeling, and it
never leaves the lamp, and the numbers do, so `sad`, `scared`, `shy`, `sleepy`
and `confused` have the numbers of no feeling: no program can read from them
that someone is low.

`felt` says:

| Field | What it is |
|---|---|
| `kind` | Its name |
| `dials` | What it is made of: `energy` 0 to 1, `warmth` -1 (cold) to 1 (warm), `direction` -1 (away) to 1 (toward), and how it `comes`: `around` for curious and playful, `in_bursts` for amused, and left out for the others, which are steady ([0.327](contract/0.327.md)). Each name has its own (`FeltKind::dials`, authored from the living lamp's table, #12872) |
| `strength` | `small`, `medium` or `big`: how much shows, as the step said it after the name ("happy, big"); a name alone is `small`. Named again stronger, the feeling begins anew at that (`since_us`); weaker, it stays as it began |
| `since_us`, `step` | When it began, and the step that named it first. A later step that names it again changes neither |
| `until_us` | When it ends. 2^53 - 1 while the words it is felt with go on: nobody knows yet |

The head ([expression.md](expression.md#the-feeling-in-the-head-brain-v3)), the
ring ([alive.md](alive.md)) and the breath ([body.md](body.md)) read the dials and
never the name. A `medium` one
also makes one move of the head, and a `big` one plays one gesture
([expression.md](expression.md#the-move-a-feeling-makes)).

**A test can ask for a feeling** on the same service, so that how
it shows can be filmed and scored. As root, signed in to the lamp:

```
pai-bus call expression/feel pai_msgs/ExpressionFeel '{"kind": "sad", "strength": "big"}' --private on
```

- It answers `{"ok": true, "step": "test.…"}` once the feeling is said, and `felt.step` is that
  for as long as the test's feeling is held. `dials` may be given in place of the
  name's own.
- `{"kind": "calm"}` ends the feeling held at once.
- It answers `{"ok": false, "code": …}`, and changes nothing, for a name (`no_such_feeling`)
  or dials (`bad_dials`) that don't fit, and in the first 5 s of another feeling (`too_soon`).
- It is held as a step's own is. The stream goes on, and a feeling it names takes
  the test's place by the same rule. The test's is in no step, so the day's
  record has none of it.
- Only `pai-act` and a person's own root shell (`Writer::by_hand`) may ask, and on
  the virtual lamp the developer's own processes.

**Who reads it:** `world/state`'s `self.mood` is read by the ring (its breath and the feeling,
[ring-choreography.md](ring-choreography.md#the-lamps-one-breath-1670)), `pai-body` (its breath and
how it sits, [body.md](body.md)), the computer API ([control.md](control.md)), skills and programs.
`felt` stays on the lamp, and a skill is given it only with the face-expressions yes.
The talker is told what the lamp feels in the words of its line, not from here.

## What went with `pai-mood` and `mood/state`

`pai-mood` wrote a topic of its own, `mood/state`, until 23 Dec 2026, and `pai-thought` after it until 0.175
took the topic out (the PM's 09:40 and 11:46 on
[#12464](https://github.com/autonomous-ai/physical-ai/issues/12464)). An
install takes its unit and program off a lamp that has them
(`install::RETIRED`); it kept nothing on disk.

| What it did | Now |
|---|---|
| Slept by the clock, 22:00 to 07:00 | nothing: the lamp stays awake until a person puts it to sleep |
| Took a feeling from a smile, a touch, a lively voice or someone low | the stream sees and hears these, and names its own feeling |
| Quickened at a bang, and tired in stale air | nothing by rule |
| Said how familiar someone is, and what it attends to | `humans/familiar` from the eyes, `attention/focus` from `pai-attention` |
| Counted needs, and raised a lean, a look or a line for company on `mood/impulses` | the stream asks for them itself |

The research behind it is in
[reuse-decisions.md](reuse-decisions.md#mood-bounded-inner-state-task-35-2026-10-14).
