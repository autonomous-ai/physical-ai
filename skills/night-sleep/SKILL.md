---
name: night-sleep
description: The lamp falls asleep at night once nobody has been at the desk for fifteen minutes.
---

This core skill asked for the lamp's sleep at night. `pai-thought` says when the
lamp sleeps now, at any hour ([One sleep rule](../../os/docs/alive.md#one-sleep-rule)),
so Expression refuses this skill's rest, on or off, and the skill is to be
taken out. It has no model tool and says nothing, lights nothing and plays
nothing.

From 23:00 to 06:00, once no face has been seen, the voice has rested and
the lamp has been awake for fifteen minutes, it asks Expression for the
night's rest. Woken at night, it asks again after the same fifteen
minutes. A sound the voice only listens to does not wake it. With
`PAI_REST_THROUGH_SOUNDS=on`, a sound heard as no words does not start the
fifteen minutes again either: only words, its name, a push, a touch
or the lamp speaking do.
