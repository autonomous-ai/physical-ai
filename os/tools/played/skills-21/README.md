# The 21 skills, asked for by voice

`lines.tsv` holds two or three spoken lines for each skill: one it should come on, one that only sounds like it, and for a
skill that comes by itself its switch. It is played at a real lamp in order, one line after the other's answer is over.
Two or three lines find what doesn't work at all. They are no mark: that takes ten of each.

| `needs` | before it is played |
|---|---|
| `now` | nothing |
| `thing` | somebody lays it under the lamp: glasses to the left, no keys, a page with one wrong sum |
| `account` | `status` says that it is linked. If it isn't, the right answer is that it isn't, and nothing else |
| `switch` | how the skill stands is read first (`skills/turn` without `to`). One that is off already is left out, `off` and `on` are played as a pair, and at the end it stands as it was found |
| `app` | nothing |

`point-light`, `act-it-out`, `light-scenes`, `look-for-things` and `desk-tutor` move the arm: when the lamp's own page allows
it, with room around it. `guard-mode` texts the lamp's owner when somebody comes: its `off` line follows at once.

What proves a line is on the bus, not in the answer: a skill's run or a switch ends on `act/progress`, an agent's skill on
`tasks/progress`. "Okay" with neither is a miss. A lamp's own talks and a person's mail or calendar are never posted: the
result is the id and yes or no.
