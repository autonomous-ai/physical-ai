# Brain v3: the first working loop

**Ready for the team to try on Monday 21 Dec, 08:00.** One loop, end to end, on the virtual lamp and on one test lamp. It is not the product: it runs from this branch, beside today's build, and nothing here reaches `main` before the migration is released.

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
| The contract in `pai_msgs`: the types and names of the contract page | 16:30 |
| `pai-posture` | 18:00 |
| The world view with the lamp itself, touch, the air and the opening; outcomes from today's topics, with no change to the actors | 19:00 |
| The test rig: a clock the test moves, a scripted person, the real world view, a recorder, a scripted model | 19:00 |
| `pai-mind`: a line in, the world view and memory read, one model call, the answer streamed out, its decision published | 21:00 |
| Impulses from the reminder and hello skills; the choice in `pai-policy` | 22:00 |
| The whole loop on the virtual lamp, one command | 23:00 |
| The whole loop on a test lamp, as a build beside today's | Mon 03:00 |
| The trace, the try-it sheet for the team, and first numbers against today's build | Mon 07:00 |

## What it leaves for the days after

Every skill through the choice; needs, quick reactions and habits; attention, the light and the gate as programs of their own; the learning record; the mind checked against each of the voice's old rules; the comparisons on test lamps; the tests with real people; and the deletion of the voice's old deciding code.
