# pai-choice: retired

`pai-choice` is gone. Since the product owner's rulings of 23 Dec 2026 ("the
brain decides, not rules", and the shared action layer), no program decides
between the stream and the parts. The stream (`pai-thought`), the reflexes and
the talker each say what they want done on `act/request`, and `pai-act` gives
each device one turn at a time by one fixed rank, as the one writer of what
they ask the parts ([act.md](act.md)). When order matters, the stream does the
next part in its next step.

Its unit is retired: an install takes `pai-choice.service` and
`/opt/pai/choice` off a lamp that has them (`crates/update/src/install.rs`,
`RETIRED`). The trial arm adds `pai-act` in its place, and the virtual lamp no
longer starts it.

## Where each of its jobs went

| What `pai-choice` did | Where it is now |
|---|---|
| A step's acts, carried out: the body's words, the light's words, a skill, a talk, a step's moves in order | `pai-act`, from `act/request` ([act.md](act.md)) |
| Holding the lamp's own acts on the gate, `gate/hold` and the world's holds | `pai-act`: safety and privacy only |
| A talk answering a line only on `pai-call`'s verdict | `pai-act`, which waits for the verdict |
| The kept rules about speaking first, the head's rest, the light's rest | gone: the brain decides (the product owner, 23 Dec 2026) |
| The impulses' firing (`skills/impulses`, `mood/impulses`) and `policy/decisions` | gone: the stream decides when |
| A step's `note` | `pai-memory`, which reads the step's notes itself |
| A step's `intention` | the stream keeps it in its own history |
