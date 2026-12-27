# Skill days

Four made-up days and 32 made-up skills: how often a person's own skills start, and whether somebody wanted each start.
Every line, event, face and skill here is invented and played by the virtual lamp. Nothing comes from a person, a room or a real lamp.

- `cases.json`: the 32 skills (main's skill format, no `when` line) and what happens on each day.
- `days.json`: the four days as `pai-sim scene` scripts, with their air readings.
- `wanted.json`: the 49 starts main made on these days (each skill replayed alone with `pai-skills test`, no lamp
  behind it), and for each whether somebody wanted it.
- `one-question.txt`: one skill question whole, in which one leaving has two ages.
- `replay.py`: one command that plays the days and counts (see its first lines).

```
python3 replay.py --bin ../../target/release --src ../.. OUT
```

A start is wanted when somebody is there to notice it (unless the skill is about the empty room or a person leaving),
it is what the skill's one line asks for at that second, and it is not the same skill again within 5 minutes with
nothing new done by the person. The list's author had seen the per-skill counts and start seconds before writing that
measure: it is not a blind one.

41 of the 49 are wanted. In the noon count of 27 December four of them (b1 at 760 s, b6, b7, b8) were never asked,
by a size limit of the counting script: "8 of 37" is that count without them. `replay.py` prints both.

A start counts for one of main's when it begins from 10 s before it to 120 s after it.

Limits: main's starts have no lamp behind them, and 21 of the 49 fall within 5 s of another skill's; the skills have
no `when` line; a real lamp has more than 10 skills at a time. Once somebody tunes against these days they are no
test of that work any more.
