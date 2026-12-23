# pai-act: the shared action layer

The Curious Lamp's design (23 Dec 2026, the design page's row 19) puts one
program between the lamp's own minds and its parts. The stream
(`pai-thought`), the reflexes (`pai-attention`, `pai-expression`) and the
talker each say what they want done on `act/request`. `pai-act` gives each
device one turn at a time, by one fixed rank, and is the one writer of what
those minds ask the parts. It is the mirror of the shared picture
(`world/state`): one place where everything the lamp means to do meets.

It decides nothing about meaning. There are no word lists, no paces and no
caps: the brain decides when to move, look or speak (the product owner, 23 Dec
2026). `pai-choice`, which used to sit here, is retired ([choice.md](choice.md)).

## On the lamp

- **Its unit, `pai-act.service`:** `pai-act --bus-root /run/pai-bus`, as the
  lamp's user `pai`, on the bus alone (`crates/act/pai-act.service`, beside
  its crate until it joins the product build; the trial arm adds it). The
  parts take its asks from this unit and user.
- **It reads:**
  - `act/request`, from its writers alone, as the kernel names them
    (`ActRequest::WRITERS`): `pai-thought` (root), `pai-attention` and
    `pai-expression` (pai), and the talker (`pai-mind`, root);
  - `gate/senses` and `gate/hold`, from `pai-gate` alone, and `body/lease`,
    from `pai-body` alone: what holds the lamp, and the head's lease, count
    only from their one writer;
  - `world/state`;
  - `call/verdict` from `pai-call` alone, and `robot/outcome`;
  - `attention/focus`, from `pai-attention` alone: who the lamp turns to.
- **It writes:** `body/move`, `light/request`, the talker's `mind/moment`
  `talk` and `skills/run`, plus `act/turns`, what became of each request.

## `act/request`

```
{id, at_us, cause, from: thought|attention|expression|talk, action: {kind, what, answers?, args?}}
```

- The type is `pai_msgs::ActRequest`, beside the stream's step (`action` is a
  step's own `StepAction`, never an `intention`).
- `id` is the act's own: its part's `robot/outcome` names it as `ask`, and so
  does `act/turns`. A step's act is `<step id>-<n>`, with the step as `cause`.
- `what` is a name or short text: the move, the light's word, what to say,
  the skill. `args` are its settings (a light's `level`, a skill's
  arguments). `answers` is for a `talk` only: the line it answers.
- It can carry words (what to say), so it never leaves the lamp, and no skill
  reads it.

## The rank and the turns

One fixed order decides who goes first on a device (`pai_msgs::rank`):

| Rank | Who | `from` | Claim sent |
|---|---|---|---|
| 1 | a stop and safety | (its own path) | |
| 2 | a person's own app or computer, once it asks here | `app` | `conversation` |
| 3 | turning to someone | `attention` | `conversation` |
| 4 | speaking | `talk` | `conversation` |
| 5 | the brain's own acts, and a skill it runs | `thought` | `skill` |
| 6 | breathing and the feeling's light | `expression` | `idle` |

The parts cap what `pai-act` may claim at `conversation`. A stop and a
person's own app keep their own straight ways, so they never come on
`act/request`: a stop reaches the motors through `gate/hold`, and the app's
light and a paired computer's moves go as before.

- **One turn per device:** the head, the voice, the skills, the tasks, the
  notes and the timers. A request that ranks before the turn holding its
  device is sent at once, under its higher claim, and the part cuts the one
  before, as it does today. One that doesn't is passed over as `busy`.
- **A step's later moves** (the same `cause`, the same rank) follow in order:
  each goes once the one before ended `did`. One that ended `cut`, `dropped`
  or `failed` passes over what waited, and so does a higher rank taking the
  head.
- **The same id again renews** its turn and its claim, and a light is asked
  again under that id, so the ring keeps one ask and cuts nothing: a reflex
  keeping its light or its look while its reason holds.
- **The light** takes every request, since the ring keeps the newest of each
  asker by claim. Its `args` may carry `pattern` and `fade_ms`, as
  `light/request` takes them, and `lasts_ms` for the claim's length, at most
  10 s.
- **While a paired computer holds the head** (`body/lease` says `held`, or
  `suspended` while someone talks to the lamp: the computer ranks above
  speaking), every
  move of the lamp's own minds is passed over as `leased`, turning to someone
  too. Only a stop, on its own path, goes through.
- **Turning to someone takes the head** (rank 3). `pai-attention` turns the
  head itself, on `body/gaze_command`, so it asks nothing here. `pai-act`
  reads its `attention/focus` instead, from `pai-attention.service` as `pai`
  alone, and a turn to someone is attention's turn on the head for 2 s
  (`turns::ATTENDS_US`), the gaze's own turn. A turn to someone is a new
  focus on a person who `called`, `arrived` or is `speaking`, or a call from
  the one already in focus (`turns::turns_to_someone`). Someone simply
  sitting there (`facing`) is no turn, and neither is the one in focus
  starting to talk, so a nod while a person talks still goes.
  - Through the turn, a move of the brain's (5) or a reflex's (6) is passed
    over as `busy`. It is a turn's length, not a rate: the stream asks again in
    its next step if it still wants the move.
  - A move of theirs already under way is cut. `body/move` has no cancel, so
    `pai-act` asks `look_at_face` at attention's claim (`conversation`), and
    the body's stronger claim ends the move playing and turns to the face.
    What waited behind that move is passed over as `busy`.
  - A free head is only marked, and nothing is asked: the gaze turns it.
  - A person's app (2) keeps the head, and so does a paired computer's lease.
    Whatever became of the look, the turn holds its 2 s.
- **A turn holds** until its act's `robot/outcome`, its refusal, or 10 s, the
  claim's length.
- **Not carried yet:** `task`, `note` and `timer` are let go until their
  parts' asks are agreed. An `intention` stays in the stream (`not_ours`).

## What holds

Only safety and privacy, never a pace:

- An unheard or stale `gate/hold` or `gate/senses` holds every act of the
  lamp's own. A `gate/hold` holds its scope.
- A talk waits while `gate/senses` is shut, and the voice's mute and the slide
  (`world/state`) hold the lamp's own speech.
- A talk that answers a line waits for `pai-call`'s verdict on that line,
  which comes just after the stream's step, and goes only if the line was for
  the lamp. With no verdict within 8 s it's passed over.
- A person's own app (`from: app`) is never held by the lamp's own holds, nor
  by the lease, which is often its own.

## The stream's words

The stream writes the parts' words in its own vocabulary, and `pai-act` turns
them into the parts' names. That is translation, not meaning:

- **body:** one of `nod`, `glance`, `lean`, `look`, `turn away` at the head of
  `what` ("glance at the door" is `glance`), or one of the body's own names,
  with spaces or not ("look down"). `look` is `look_at_face`, a `glance` goes
  `look_left` then `look_right`, and `turn away` is `look_down`. `look` and
  `lean` go toward the person, so another aim after them ("look away", "lean
  back") is passed over as `unknown_move`. The body's own curious moves (`peek`, `tilt`,
  `perk_up`, `bob`, #12592) go by their names the same way, and `args.level`
  from 1 to 5 goes with any move as `body/move`'s `level`.
- **light:** `warm` (level 3), `dim` and `lift` (one level from the light last
  asked), `settle` (given back with no id, ending the light it gives back),
  `off`, or one of the ring's ten colours at `args.level`.

## `act/turns`

`{id, cause, from, kind, turn, why, at_us}`, one per request: `given`,
`follows`, `waits`, or `passed` with its code (`busy`, `before_ended`,
`leased`, `held`, `shut`, `world_holds`, `unknown_move`, `empty`, `seen`,
`not_ours`, `not_carried`). A step's later move that waited is told too when
it goes no further: `before_ended` when the move before it ended `cut`,
`dropped` or `failed`, `busy` when a higher rank took the head, or the hold's
own code. Ids and codes only, never words, so it may leave the lamp. A
line not for the lamp is said `held` there, and the journal keeps the exact
reason (`ActTurn::check`). The Stream screen and the live watch read it.
