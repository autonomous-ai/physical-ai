# pai-choice: retired

`pai-choice` is gone. Since the product owner's ruling of 23 Dec 2026 ("the
brain decides, not rules"), no program sits between the stream and the
actors. Each part reads its own action from the stream's step
(`thought/step`, from `pai-thought` alone) and carries it out. When order
matters, the stream does the next part in its next step. The design page
draws it as rows 17 and 18, the simplified layout.

Its unit is retired: an install takes `pai-choice.service` and
`/opt/pai/choice` off a lamp that has them (`crates/update/src/install.rs`,
`RETIRED`). The trial arm no longer adds it, and the virtual lamp no longer
starts it.

## Where each of its jobs went

| What `pai-choice` did | Where it is now |
|---|---|
| A step's `body` action: the stream's five words at the head of `what`, a step's moves following one another, the head's rest after the stream's own move | `pai-body` |
| A step's `light` action: the words and levels, `settle` given back with no id, the ring's rest and renewal | `pai-light` |
| A step's `talk`: what to say and the line it answers | `pai-talk` (the talker), which also takes `pai-call`'s verdict |
| A step's `skill` | `pai-skills` |
| A step's `task` (`pai-choice` passed these over) | `pai-tasks` |
| A step's `note` | `pai-memory`, which already read them itself |
| A step's `intention` | the stream keeps it in its own history |
| The impulses' firing (`skills/impulses`, `mood/impulses`) and `policy/decisions` | gone: the stream decides when |
| `mind/moment` | gone: the talker takes a step's `talk` itself |

## The rules every actor keeps

They are the ones `pai-choice` kept, so nothing the lamp held before goes
through now:

- **One writer:** `thought/step` is read only from `pai-thought.service` as
  `root` (`ThoughtStep::WRITERS`) on Linux, and by type elsewhere. A step
  whose id was already seen asks nothing.
- **Its own kind only,** at most the step's first six actions. Each act's id
  is `<step id>-<n>` (n is the action's place) and its cause is the step, so
  its one `robot/outcome` names both.
- **The holds:** an unheard or stale `gate/hold` or `gate/senses` holds every
  act; a `gate/hold` of the act's output holds it; `world/state`'s `hold[]`
  holds its scope; a talk also waits while `gate/senses` is shut; a person's
  kept rule (`memory/rules`) holds what speaks first, a talk that answers
  nobody and a skill.
- **No words in the journal:** codes only, `passed over (why)`.
