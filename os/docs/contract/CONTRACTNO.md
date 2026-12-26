# CONTRACTNO

**The lamp picks the skill that fits the moment from the skill's own sentence, and a trigger no longer offers a run** (#12964 c8081039548). A trigger's run was kept for the stream, which saw one line about it in a long opening and hardly ever chose it at its moment.

| Before | Now |
|---|---|
| a trigger holds, and its run is kept as an offer | a trigger holds, `skills/events` says so, and nothing is kept |
| the stream names a skill in a step | `pai-thought` asks its model a question of its own: does one of these fit the moment? |
| `skills/run` runs the offer with its moment's details | `skills/run` runs the skill by its name, `args.on` its kind |

- **`skills/brief` with `all`: `by_itself`, true,** for a skill that keeps its own clock (the smoke warning). It is absent for every other. `pai-thought` never picks one that has it.
- **Asked when what is told of the moment has changed,** never by a clock ([thought.md](../thought.md#does-a-skill-fit-this-moment)).
- **`act/request` and `tasks/request` as before.** The cause of a pick is the question's id, `<step>-fits`.
- **`skills/run` takes a skill that reads a linked service** (the morning's calendar) when the lamp itself picked it. The check that the owner is there, alone, stays in the read itself. One that writes is refused as before, `needs_owner`.

**No rule is added.** The kept offers and their count are gone.
