# pai-thought: the stream

`pai-thought` is Brain v3's own small loop, piece 2 of the Dec 22 build
([#11876](https://github.com/autonomous-ai/physical-ai/issues/11876)). It holds one conversation
with the model all day, takes a step at a time, and publishes each step's record on `thought/step`.
It moves nothing itself: `pai-choice` carries out a step's actions.

## Command line

```
pai-thought --bus-root DIR [--second-config FILE] [--model NAME] [--model-base URL] [--opening FILE]... [--clock-file FILE --boot-id ID]
```

- `--second-config`: the voice's `second.json`. The stream reads its `llm_base_url` and
  `llm_credential_file` the way `pai-mind` reads them. On the company relay a Qwen model
  (`qwen/...`) goes on the relay's Qwen route, `.../ai/v1/qwen/v1`, where the desk trials asked
  it; any other model on `.../ai/v1`. The voice's `llm_extra` belongs to the voice's model
  (DeepSeek's `thinking`, say) and is never sent. Without the file the stream runs, says once
  that it never steps, and never asks the model.
- `--model`: the stream's model, `qwen/qwen4-35b-a3b` by default. The settings' `llm_model` is
  the voice's and isn't used.
- `--model-base`: the model's OpenAI-compatible base, taken as it is in place of the relay's
  route for it (https, or plain http on loopback).
- `--opening`: the files of the conversation's opening, read once at start and joined in order.
  With none, the robot's own opening is used: `deploy/robots/lamp/thought/` (`character.md`
  and `steps.md` as one part, `manners.md`, `record.md`, a blank line between the parts), built
  into the binary, so a lamp needs no path for it. `character.md` is who the lamp is, and
  `pai-mind` speaks from the same file ([mind.md](mind.md)). Its README gives the order and where each rule came from.
- `--clock-file` with `--boot-id`: the virtual lamp's scene clock, as `pai-mind` takes it.

Every request is a streamed OpenAI chat completion at `{base}/chat/completions`, sent by
`pai-mind`'s client at temperature 0.3, with `reasoning_effort: "none"` to turn thinking off, and
no other field. **At start** the stream asks the route a one-line chat ("Say ok."), so a route
or a field the service refuses shows in the journal before any step: "its model answers (HTTP
200): a chat in N ms", or "its model can't be reached: " and why. **A refusal says why:** a
status the service gives is journaled with the service's reason, its error's `type`, `code`,
`param` and `message` (printable, 300 bytes at most), never the request's words. (Until 23 Dec the
start asked only `GET .../models`, and every step went to the voice's DeepSeek route with the
voice's `llm_extra`: every step on the main test lamp failed 400, #11876.)
The unit is `crates/thought/pai-thought.service`. It runs as root, because the settings and the key
in `/etc/pai/voice` belong to root, and it reads `/etc/pai/voice` read-only.

## A step

**The day's parts.** At start, after the bus opens, `pai-thought` asks `pai-memory` for two pages
through its private `memory/page` (contract 0.40): the owner's page (`{"page": "person", "who":
"owner"}`) and yesterday's (`{"page": "yesterday"}`), 500 ms each, taking the reply from
`pai-memory.service` alone. They go into the opening just before the record's first line, as
"What you know of the person you live with:" and "Your page for yesterday, DAY:". No memory, no
answer or no page leaves a part out, and the stream starts without it. The journal says which
parts it holds, never their words (`src/day.rs`).

**Asked again.** `pai-thought` may start before `pai-memory` answers (its unit starts after
`pai-world` only, and memory opens its store first). So memory is asked again in the background:
every 30 s until it has answered, then every hour. When the pages it gives differ from the
opening's, they take the opening's place, and the conversation, its history and the day so far
stay (`Stream::set_opening`). An hour's ask also brings the new yesterday after midnight. No
answer changes nothing, so a memory down for a moment never takes the pages out (`day::Refresh`).

**A forget.** `pai-thought` reads `memory/forgot` from `pai-memory.service` alone. On a forget it
asks the pages again, which now finds none of what was forgotten, and starts the conversation
afresh on that opening (`Stream::afresh`): a step under way is cut and its half answer dropped,
and the history, the day so far and what waited for the next moment all go.

**The skills' list.** At start `pai-thought` asks `pai-skills` privately (`skills/brief` with
`all`, contract 0.36), for up to 5 s, and ends the opening with one line for each skill: what
it does and, for one with several steps, their names. A forget keeps it. At a switch every
program starts at once, so a list not given in those 5 s is asked again in the background every
30 s, never on a step's path, until `pai-skills` answers (a list, or none). Then it takes its
place at the opening's end, the day's parts and the conversation kept. The journal says "the
skills' list not given yet" and, later, "the opening takes the skills' list, given late: N
skills", never a skill's words.

The conversation is the opening, then one exchange per step. Each step's request appends a new
moment, made of:
- the picture (the newest `world/state`, cut down to who is in view, `here`, `turn`, focus, touch, air,
  mood, doing and the needs);
- the `world/events` since the last whole step. Only eight kinds start a step (below); the rest are
  told too and wait for it, among them the lamp's own doing (`outcome`, how its act went), so a
  step's own nod doesn't start the next one, and the `talking`, `paused` and `conversation` that
  every line in a busy room brings;
- each final `hearing/line` since then, told with all its fields except its times: the line's id,
  the call's verdict and who, and the words and how they sounded once piece 4 adds them to the
  message.

The frames come later: nothing on the branch writes `camera/decoded` yet. The moment already has a
place for them (`Fresh::frames`).

At most 12 of each are told; older ones are counted. After its step the moment stays in the
history as one line, without the picture.

A step runs:
- at once on one of eight `world/events` kinds (`WorldEventKind::starts_a_step`, contract 0.47):
  `arrived`, `left`, `face_came`, `facing`, `touch`, `called` (its name heard, each time), `laughed`
  and `faced_line` (a line said by someone turned to the lamp, once it is over). The step's
  `cause_id` is the event's ref, a faced line's own id. Any other line heard starts no step: it
  is part of the moment, like a frame, and waits for the next one;
- otherwise on the clock while awake: every 5 s with someone in view and no conversation open,
  10 s while a conversation is open, and 15 s with nobody in view.

It runs only while awake (`stream::awake`). It never runs in any of these cases:
- muted, or in quiet hours;
- the privacy slide isn't read `open` (closed or unknown);
- the gate holds the lamp's own acts (a `world/state` hold with scope `own`, as while it sleeps);
- offline (`robot/online` says no);
- `mood/state` says `asleep` (sleep is the mood's, by the clock);
- there's no fresh `world/state` and fresh `mood/state`.

What arrives while it isn't awake is dropped, never told later. Falling asleep also forgets
what was waiting for the next moment, so a line said just before a mute is never told after it. "Hey Lamp" and a tap stay
`pai-mind`'s, so the lamp still answers them asleep. **A step in flight is never cut by a new
moment** (the PM's design change, 23 Dec 06:50, #12464: on the main test lamp a line came every
1 to 3 s, and every step was cut before it ended). What comes meanwhile waits for the next step,
which carries all of it; an event that came meanwhile starts that step as soon as this one ends.
Only falling asleep or a forget lets a running step go. **A stuck step is let go after 10 s**
(`STEP_WITHIN`; Qwen 4's whole record takes about 1 s), journaled as failed, and the next one
starts; the day-so-far summary has 30 s. At most 48 of each (events, lines, frames) wait between
whole steps; older ones are let go and counted in the next moment.

The journal says `pai-thought: its model answers (HTTP 200): a chat in <ms> ms` or `pai-thought:
its model can't be reached: why` at start. Then it gives one line per step:
- `pai-thought: step <id>: <cause>, <n> actions, <ms> ms` when the step is published;
- `refused: why` when the answer was no record;
- `failed: why` when the call failed, a refusal with the service's reason (`failed: status 400:
  type=... message=...`);
- `cut by falling asleep` or `cut by a forget` when one let it go.

A cut, refused or failed step adds nothing to the history, so no request ever carries a half or
empty turn. A step the service refuses (a 4xx but 408 and 429) lets its moment go, as a whole step
does, so the next step never sends what was refused again; a step that failed on the way (no
answer in time, a 5xx, the connection) keeps its moment for the next.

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
a line, `action_selection` or `selection`, a missing answer, and `actions: none` or `actions: nothing`. Each answer is cut
to the contract's 480 bytes on a character's edge. It refuses the whole record for an action kind
not on the contract's list (body, light, skill, talk, task, note, intention, timer; a `talk` is what
to say, and the talker words it), args that are no object, an action with nothing to do, an action the
contract refuses (more than 8 args, or args past 1,024 bytes), or more than 8 actions. A step is
checked by `ThoughtStep::check` before it goes out. A `timer` (contract 0.51) is a short label and
whole `seconds` from now, `- timer: tea {"seconds": 600}`, the fields of `pai-actions`'
`set_timer` (the writer that asks it lands with the switch after 10:00); one without seconds the contract takes is left out, and the rest of
the record stands, as a loose body move is. A step that fails the check is said as refused. A refused
answer isn't kept in the history.

The `habits` line asks it to name a routine on the person's page that is due within 5 minutes of now,
else nothing.
The routines come from the night's tidy (Builder 2b's `## Routines` section of a person's page, read
into the opening with the page), so the stream notices a routine's moment and decides in the same step
whether to act on it (the PM's 08:37 on #12464).

A `note` written `- note: about them: <one fact>` (any case) goes out typed: `what` is the fact, and
`args.about` is `"owner"` unless the model gave its own `about`, so `pai-memory` puts it on the owner's
page by the field, never by matching words (the PM's 02:04 on #11876). `about them:` with no fact is an
action with nothing to do. On any other kind the words stay as written.

A `body` action names a move of the body's: one of its own names exactly
(`pai_msgs::BodyMoveRequest::NAMED`, `look down` written for `look_down`), or one of the opening's
five moves at its start (`record::MOVES`: nod, glance, lean, look, turn away), in any case, with
`turn_away` taken as `turn away`. What follows the move goes in `args.at` ("glance at the door" gives
`what: glance`, `at: "at the door"`), unless the model gave its own `at`. `look` turns the head to the
face in view, so it takes no aim but "at …": "look away" would turn it the opposite way. A body
action that names no move ("shrug", "look away", or a move run into a word, "nodding") is left out,
and the rest of the record stands; the journal says `step N: K body action(s) left out`. So
`thought/step` carries only the body's own move names (the PM's 08:05 on #12464).

A `talk` names the line it answers (`StepAction::answers`), so `pai-choice` says it only once
`pai-call` took that line as for the lamp:
- the model may name it in the talk's args (`{"answers": "line-9"}`), and it must be a line this
  moment told, or the record is refused;
- with none named, a talk answers the line that started its step, or else the newest line the
  moment told (a clock step after a failed one can tell a line again);
- only a talk in a moment that told no line is the lamp's own and answers nobody.

`tests/opening40.rs` reads forty answers Qwen 4 wrote with this opening, one for each of desk trial 3's
synthetic cases (`tests/fixtures/opening40-qwen.jsonl`, written 23 Dec at the tip `4fcbcfb844`). It
pins which ones `record::parse` refuses, and how many name their mood with one of the four words, so a
change to the parser or the opening's form shows there. To refresh it, run the forty again and keep the
first answer for each case.

## The day so far

When the history passes 24,000 characters, a second call writes the day so far from all but the
newest 4 exchanges, starting from the previous summary. It's swapped in at a quiet moment, with no
step running and no change waiting. A failed summary is asked again only once the history has
grown by another exchange. After that, the opening is followed by "The day so far" and
the 4 newest exchanges.

## `thought/listening`

For each line a `talk` of the step answers, `pai-thought` says on `thought/listening`
(`pai_msgs::ThoughtListening`, contract 0.53) whether the line was said to the lamp: `{step, line,
for_me, at_us}`, `for_me` true when the step's `listening` answer starts with `for me:`. It goes out
just before the step's record, and `pai-call` calls the line on a yes. No words. A step that answers
no line says nothing here.

## `thought/step`

`pai-thought` alone writes `thought/step` (contract 0.33, `pai_msgs::ThoughtStep`), one message per
step: `{id, at_us, cause: change|clock, cause_id?, answers: {seeing, listening, people, mood,
awareness, thought, habits, selection, learning}, actions: [{kind, what, args, answers?}]}`. Its
`id` is this start's mark (the boot's id, cut to 8 letters and digits, and the wall clock in
milliseconds) and the step's number (`6b1d2c3a-1766500000000-3`), so ids stay unique across
restarts, even before the clock is set. Its bus name is `thought`.
