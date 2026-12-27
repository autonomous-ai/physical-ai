# Moments for the skills that start by themselves

72 made-up moments, for counting which skill the lamp picks (`crates/thought/src/fits.rs`). Written from the skills' names, for twelve
of them: sip of water, comfort break, dusty air, light out, morning mail, room humidity, room temperature, not feeling well, stand up,
stretch break, posture, sit back. Six each: four where it is right, two where it only looks so.

`moments.jsonl` has one a line, in mixed order, with no word of what is expected: the clock, who is there and for how long, what they do,
what was said last, the room, and what the lamp did before. Whoever counts puts them into the words the lamp uses.

What is expected is told after the count. Its file (`key.jsonl`: number, skill, whether it is right, which others are right too) has the
SHA-256 `133a5bceb02fadba5a37a5a52aaf0ba0c2fa48f17934ab4b349c117d3bbb80b6`, so that nobody can change it once the answers are known.

## Asked for by a person

`asks.jsonl` has 300 lines for the fifteen skills a person asks for: ten ways to ask for each, and ten lines that only look so
(`asks_for_it` false: anything else may come of it, but not that skill). Each is one whole line said to the lamp, with nothing said before
it. They are for a count and not for a text: whoever words a skill anew after reading them needs fresh ones.

`moments-more.jsonl` brings the same twelve skills to ten right and ten that only look so (numbers 73 to 240, six and eight of each). What
is expected of them: SHA-256 `64c7dbec29a76aba2f2adee9216b460ebae69461a1af1d0cd2ed05b73eb7ef10`.

`asks-moves-2.jsonl`: fresh ones for `move` (where it looks, nod, shake), `pose` (how tall it stands) and `act-it-out` (being something),
after the first were read. Ten and ten each, and five that take it back, ask about it or want it again (`yours`, with what went `before`).

`moments-meal.jsonl`: the meal check, ten and ten (numbers 241 to 260), long mornings among them; `room` tells when they last ate and drank.
Expected: SHA-256 `808294237832fddcdf6de2eadee501aa1073cb1e7bada33dc7e7eaa197f20db0`.

## Seven more that start by themselves

`moments-seven.jsonl` has 140 moments (numbers 301 to 440, mixed) for quiet focus, meal check, rest your eyes, stuffy air, wind-down, morning
agenda and tomorrow's plan: ten each where a good friend in the room would do it now, ten that only look so. Written from the seven names
alone, by somebody who hasn't read the skills' texts, nor `moments-meal.jsonl`.

- **Only what the lamp is told on its topics is in them:** the clock; who is in view and since when; computer, phone, a book or writing, and
  when it last saw them drink, eat, yawn or stretch; what was said, for whom and how long ago; CO₂ and dust; its own light; today's page. No
  room temperature: the one it has is inside its warm base. That a calendar is linked it learns only by asking.
- **What is expected** was opened after Builder 3's count (`skill-picks`, 27 Dec, 21:00): `key-seven.jsonl` (number, skill, whether it is right, which others are right too, and why in
  a few words) has the SHA-256 `b61e25bee0a02e97f624c05e2979a8c7cdf8ae97d0af922172369f45b7b2d880`.

`moments-quiet-focus.jsonl`: quiet focus once more, ten and ten (numbers 441 to 460). The ten right ones above had the head still down, where
the lamp rightly says nothing (8122674276): they are the look-alikes here, word for word, under new numbers. In the ten new ones somebody has
just looked up from a long stretch. For these the writer had read the skill's sentence, in both wordings of 27 December, and three lines of its
page beside it. Expected, with whether they also say or show that they are finished: SHA-256 `10f14d16e5db39c0fcd006dbe362d76ea869e2f0ad99f5849884806b6f701084`.
