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

`asks-3.jsonl`: a second round for `prepare-unplug`, `mail` and `calendar`, ten and ten each, mixed, the answers apart: SHA-256 `cce7b2451df3b9133505890142c94abc181a1e8eecec8f6a6e39f1b346577d50`.

`key.jsonl`: what `moments.jsonl` expects, open since both counts were in (27 Dec 2026, 21:00). **Its six lines of `not-feeling-well`
are wrong and count for nothing:** that skill is about the lamp's own parts, and I had taken it for the person's health from its name. So are
its fourteen in `moments-more.jsonl`. In their place, `moments-unwell.jsonl`: ten and ten, numbers 261 to 280, with how the lamp itself is.
Expected: SHA-256 `f0712e1a0ae48a18e0657f686394df428adddbd2770f201bb83572268fad179e`.

`asks-4.jsonl`: a second round for `guard-mode` and `who-was-here`, ten and ten each, mixed: `d62d65e4086cb2852494675546ce5fbc5c014c6844f4716374514307e5f7c9ec`.
`asks-moves-3.jsonl`: twenty for the lamp's body, ten that ask it to be something and ten for a height, mixed: `58ef02a1b4b6703c0d6134e5e821dc6217b23b2a093a289024c6fce2a8052b5a`.
For these three I had read each skill's `description`, not its page.

Open since Rebrand's counts were in (27 Dec 2026, 21:23): `key-moments-unwell.jsonl`, whole, and `key-asks-3-unplug.jsonl`, the twenty lines of
`prepare-unplug` out of the key of `asks-3.jsonl`; the rest of that one stays shut until mail and calendar are counted.
`key-asks-4.jsonl`: open since Rooms 16's 80 calls were in (27 Dec 2026, 21:35).

`asks-5.jsonl`: a third round for `prepare-unplug`, and ten and ten on what the lamp does by itself (`what-it-does-by-itself`: a question about it,
or not), mixed; for the first I had read the skill's `description`. The answers apart: SHA-256 `b16c5c73d9913271469b781aede62204a257b5783118505a5c5de376110153de`.

Open since 27 Dec 2026, 22:15: `key-moments-more.jsonl`, whole (Builder 3's picks were committed before), and `key-asks-5-unplug.jsonl`, the twenty
lines of `prepare-unplug` out of the key of `asks-5.jsonl` (Rebrand's were in); the other twenty stay shut until they are counted.
