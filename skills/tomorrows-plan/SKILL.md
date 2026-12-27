---
name: tomorrows-plan
description: As you finish at your desk in the evening, read tomorrow's Google Calendar once, up to ten events with times and titles. Needs a linked account. In private-room mode any one person alone can hear it.
when: In the evening, when the person is still alone at their desk and winding up the day's work, read tomorrow's calendar once before they leave.
---

# Tomorrow's plan

Once an evening, as your day at the desk comes to its end, the lamp tells you what is on your Google
Calendar tomorrow: up to ten events, with a count and each time and title ("You have 2 events
tomorrow. At 10:00, Dentist. ..."). It needs Google Calendar linked in the app: open this
lamp, then Settings, then Linked accounts.

The lamp decides by itself when it fits, from what it knows of the moment and the sentence
above (`when`). No timer or trigger starts it.

When it reads:

- The lamp waits for one face in view and a minute without speech. In private-room
  mode it assumes the person alone is you, even if it has never seen that face.
  Outside that mode it must recognise your face as the owner's. After an hour
  without a chance to read, it skips that day.
- Never in the middle of a conversation, or while the lamp is private, paused or muted.
- Never while another skill reads to you, or in the minute after.
- A second face stops the list after the current line. To hear more, ask again.

It reads only tomorrow's events' times and titles, never a description, a place's details or
who is invited. It keeps nothing of what it read; the journal keeps only counts.

The lamp uses fixed words, without sending the read to a language model. Its configured speech
provider may still receive the exact spoken text including event titles to turn it into audio.

You can add this skill from the Skills Store and remove it again.

If asked about it, the lamp says something like: "In the evening, as
you finish at your desk, I'll tell you what's on your calendar
tomorrow."
