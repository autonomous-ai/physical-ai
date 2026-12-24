---
name: welcome-back
description: Greets someone who has come back to the desk. The lamp turns to them, warms its light and says a short hello, by name if it knows them.
---

# Welcome back

The lamp's hello to someone who comes back, as a physical skill (`os/docs/skills.md`).
It is as small as what a person at the next desk does when a colleague comes back: look
up, a word or two, and nothing more.

- **When:** the mind says (`pai-thought`). It sees who comes and goes, how long the lamp
  was alone and what it said last, and asks for this skill by name. The skill watches
  nothing itself, and keeps no wait and no count of its own (#12831).
- **What it does:** looks at the face, warms the light (`lights/warm_glow.toml`), and
  gives the voice a note to say a hello and the name only, if it knows it, in one short
  line. With `who = true` in its permissions (no other skill has it), the voice tells the
  note a known face's name, and to be one beat warmer to someone who comes by often.
- **The only hello:** the voice has none of its own (#2825).

Asked about it, the lamp says it greets people when they come back to their desk, and
that it can be switched off.
