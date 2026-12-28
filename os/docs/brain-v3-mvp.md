# Brain v3: the first working loop

> **Version note.** The early Brain v3 builds below used the old voice service. See [current program names and bus topics](voice-path.md).

**Ready for the team to try on Sunday 20 Dec, by 19:30** (first planned for Monday 08:00; the pieces are arriving in minutes, not hours). One loop, end to end, on the virtual lamp and on one test lamp. It is not the product: it runs from this branch, beside today's build, and nothing here reaches `main` before the migration is released.

## What the first loop does

1. **You say a line, and a new mind answers it.** `pai-voice` hears, hands the final line to `pai-mind` through the hand-over it already has, and speaks the answer as it streams back. Nothing else in the voice changes.
2. **The mind knows the moment.** It reads the world view, which now holds the lamp itself: its posture, what it is doing and how its last act went. "Are you standing?" gets a true answer.
3. **The lamp feels its body.** `pai-posture` turns the joints' raw angles into folded or standing.
4. **What the lamp starts by itself passes one choice.** A due reminder and the hello are raised as impulses. `pai-policy` lets each through at an opening. A reminder is said in plain words if the mind is late, and is never lost.
5. **Every act ends with an outcome,** and one trace answers "why did it do that now?".

## The pieces, and who builds each

Each is a draft pull request to `first/brain-v3`, built against [the contract](brain-v3-contract.md). The times are when it is read and merged into this branch, on Sunday 20 Dec unless said.

| Piece | By |
|---|---|
| The contract in `pai_msgs`: the types and names of the contract page | 15:15 |
| `pai-posture` | 15:30 |
| The world view with the lamp itself, touch, the air and the opening; outcomes from today's topics, with no change to the actors | 15:15 |
| The test rig: a clock the test moves, a scripted person, the real world view, a recorder, a scripted model | done, but for the one-file recorder |
| `pai-mind`: a line in, the world view and memory read, one model call, the answer streamed out, its decision published | 16:00 |
| Impulses from the reminder and hello skills; the choice in `pai-policy` | 16:00 |
| The whole loop on the virtual lamp, one command | 17:00 |
| The whole loop on a test lamp, as a build beside today's | 18:30 |
| The trace, the try-it sheet for the team, and first numbers against today's build | 19:30 |

## What is built beside it, tonight

The contract fixes the shapes, so the rest of the design is built at the same time, each piece by its own builder: every skill through the choice; the needs; attention; the listening signs; the gate; the learning record; outcomes from every actor; and the mind's eval against each of the voice's old rules.

What takes days is not building: the comparisons on test lamps, the tests with real people, and, after those, the deletion of the voice's old deciding code.
