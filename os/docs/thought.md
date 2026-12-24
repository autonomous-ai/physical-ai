# pai-thought: the stream

`pai-thought` is Brain v3's own small loop, piece 2 of the Dec 22 build
([#11876](https://github.com/autonomous-ai/physical-ai/issues/11876)). It holds one conversation
with the model all day, takes a step at a time, and publishes each step's record on `thought/step`.
It moves nothing itself: `pai-choice` carries out a step's actions.

## Command line

```
pai-thought --bus-root DIR [--second-config FILE] [--model NAME] [--opening FILE]... [--clock-file FILE --boot-id ID]
```

- `--second-config`: the voice's `second.json`. The stream reads its `llm_base_url`,
  `llm_credential_file` and `llm_extra` the way `pai-mind` reads them. The company relay's
  `.../ai` base takes `/v1`. Without the file the stream runs, says once that it never steps,
  and never asks the model.
- `--model`: the stream's model, `qwen/qwen4-35b-a3b` by default. The settings' `llm_model` is
  the voice's and isn't used.
- `--opening`: the files of the conversation's opening, read once at start and joined in order.
  With none, a short built-in opening asks for the record below.
- `--clock-file` with `--boot-id`: the virtual lamp's scene clock, as `pai-mind` takes it.

Every request is a streamed OpenAI chat completion at `{base}/chat/completions`, sent by
`pai-mind`'s client at temperature 0.3, with `reasoning_effort: "none"` to turn thinking off.
The unit is `crates/thought/pai-thought.service`. It runs as root, because the settings and the key
in `/etc/pai/voice` belong to root, and it reads `/etc/pai/voice` read-only.

## A step

The conversation is the opening, then one exchange per step. Each step's request appends a new
moment, made of:
- the picture (the newest `world/state`, cut down to who is in view, `here`, `turn`, focus, touch, air,
  mood and doing);
- the `world/events` since the last whole step. The lamp's own `outcome` events (how its act went)
  are told too, but they never start or cut a step, so a step's own nod doesn't start the next one;
- each final `hearing/line` since then, told with all its fields except its times: the line's id,
  the call's verdict and who, and the words and how they sounded once piece 4 adds them to the
  message.

The frames come later: nothing on the branch writes `camera/decoded` yet. The moment already has a
place for them (`Fresh::frames`).

At most 12 of each are told; older ones are counted. After its step the moment stays in the
history as one line, without the picture.

A step runs:
- at once on a change: an event of the world or a line heard. The step's `cause_id` is the change's
  id: the line's id, or the event's ref;
- otherwise on the clock while awake: every 5 s with someone in view and no conversation open,
  10 s while a conversation is open, and 15 s with nobody in view.

It never runs while muted, in quiet hours, offline (`robot/online` says no), or before any
`world/state`. A change while a step runs cuts that step. Its request is dropped, its half answer
goes nowhere, and the next moment holds everything since the last whole step. A step has
20 s to finish.

The journal says `pai-thought: its model answers (HTTP n)` or `pai-thought: its model can't be
reached: why` at start. Then it gives one line per step:
- `pai-thought: step <id>: <cause>, <n> actions, <ms> ms` when the step is published;
- `refused: why` when the answer was no record;
- `failed: why` when the call failed;
- `cut by a new moment` when a change cut it.

It never logs the moment or the answer's words.

## The record

The model answers each moment with nine short lines and the actions:

```
seeing: …
listening: …
people: …
mood: …
awareness: …
thought: …
habits: …
action selection: …
learning: …
actions:
- body: glance {"at": "face"}
- light: warm
```

`record::parse` reads it (`crates/thought/src/record.rs`) into the contract's own types
(`pai_msgs::StepAnswers`, `StepAction`). It allows small slips: any case, a bullet or number before
a line, `action_selection` or `selection`, a missing answer, and `actions: none`. Each answer is cut
to the contract's 480 bytes on a character's edge. It refuses the whole record for an action kind
not on the contract's list (body, light, skill, talk, task, note, intention; a `talk` is what to say,
and the talker words it), args that are no object, an action with nothing to do, an action the
contract refuses (more than 8 args, or args past 1,024 bytes), or more than 8 actions. A step is
checked by `ThoughtStep::check` before it goes out; one that fails is said as refused.

## The day so far

When the moment lines and replies exceed 24,000 UTF-8 bytes, a background call writes the
day so far from the previous summary and all but the newest four exchanges. A second background
call sends the opening, this summary and the retained exchanges to warm the model's prompt cache.
The stream discards its reply. It swaps only the summarized prefix when no step is running and
no change arrived. Every exchange added during either call survives.

Each call has 20 seconds. Failure, an empty reply or a summary over 4,096 characters leaves
the live history intact and delays retry by 30 seconds. Going asleep or offline cancels pending
work. Cache reuse depends on the model server.

## `thought/step`

`pai-thought` alone writes `thought/step` (contract 0.33, `pai_msgs::ThoughtStep`), one message per
step: `{id, at_us, cause: change|clock, cause_id?, answers: {seeing, listening, people, mood,
awareness, thought, habits, selection, learning}, actions: [{kind, what, args}]}`. Its `id` is the
step's number since `pai-thought` started. Its bus name is `thought`.
