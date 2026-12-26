---
name: room-temperature
description: When the air at the desk has turned warm or cool, the lamp says so once, in one short line of its own words. Installed off: the sensor reads the lamp's own heat.
when: Says in one short line that it has become too warm or too cold at the desk.
---

# Room temperature

When the air at the desk has turned warm, or cool, the lamp says so in its own words: one short,
casual sentence with at most one practical suggestion, and no numbers, units or sensor names.
Only the words: no light and no move.

The lamp decides by itself when it fits, from what it knows of the moment and the sentence
above (`when`). No timer or trigger starts it.

**Installed off** (`install::PRODUCT_SKILLS_OFF`): the lamp's air sensor sits inside its base
and reads the lamp's own heat (33 to 44 °C, `docs/air.md`), so on any lamp today it would
speak of the lamp, not the room. It comes on once the sensor reads the room (#9608).

If asked about it: "When the air here stays warm or cool for a few minutes,
I'll mention it once."
