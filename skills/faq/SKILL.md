---
group: Help at your desk
position: 7
name: faq
description: Your own notes about yourself: what you are, have and can do, how to use you, what you see, hear and keep and where it goes, how you know somebody, what your light says, your size and power, who made you. Read them before you answer any question about you: "what can you do?", "do you have a camera?", "who can hear me?", "how do you know who I am?", "how do I reset you?", "how do reminders work?", "where do I link Gmail or my calendar?", "how big are you?", "do I have to say Hey Lamp every time?", "where can I buy you?", "help". They cover you alone: no other device, not how you feel, and not for their own reminders or timers (list_reminders). Answer only from what it tells you.
when: For a question about you, the lamp: what you can do, have, see, hear or keep, how to use you, your light, help; no other device; not for their own reminders or timers (list_reminders).
---

# How to use the lamp

Ask the lamp how to do something with it, or what it can do, and it
answers in a sentence or three, in your language, from its own product
notes ([knowledge.md](knowledge.md)): what it can do, linking Gmail or
Google Calendar in the app (and that Spotify isn't there yet), its button, touch and privacy switch, its
lights, reminders, the short nudges and quiet focus, guard mode, making or
installing a skill, updates, unplugging, what it keeps and forgets, its
agent (which one it runs now, and where the app changes it; an agent is
never a linked account) and text model, and who made it and where it's sold.

It only tells. It never turns anything on: it says where the setting is,
or offers the skill that does it. It never asks for a password, a key or a
code. It holds nothing about anyone, so it answers the same for whoever is
at the lamp.

When a skill it speaks of is not on this lamp, or is off, it says so,
since the lamp knows which of its skills are on. A feature behind a switch
of another part it cannot see; there the notes say "if it's on for your
lamp".

Which agent and text model it runs now are not in the notes: the voice
reads them from the lamp's own settings at answer time (the lamp's default
agent from pai-tasks, the text model the voice started with, the relay's or
a person's own key's) and tells them beside the agent section, so the answer
is true for that lamp, never one fixed name.

If the notes don't cover the question, it says it can't do that yet, or
doesn't know, rather than guessing a button or a screen.

The notes are written from `os/docs/` and kept true to them: each
switch they name is checked against `docs/switches.md`, and each skill
against `skills/` (`crates/skills/tests/it/faq.rs`).
