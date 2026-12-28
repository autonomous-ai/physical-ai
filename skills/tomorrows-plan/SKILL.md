---
group: Your day
position: 4
name: tomorrows-plan
description: Once an evening, as your day at the desk comes to its end, the lamp reads you tomorrow's Google Calendar, how many events and then each time and title. Needs Google Calendar linked in the app.
when: Reads the person it lives with tomorrow's Google Calendar, as their day at the desk comes to its end.
---

# Tomorrow's plan

Once an evening, as your day at the desk comes to its end, the lamp tells you what is on your Google
Calendar tomorrow: how many events, then each one's time and title ("You have 2 events
tomorrow. At 10:00, Dentist. ..."). One you declined isn't among them. It needs Google Calendar linked in the app: open this
lamp, then Settings, then Linked accounts.

The lamp decides by itself when it fits, from what it knows of the moment and the sentence
above (`when`). No timer or trigger starts it.

When it reads:

- Only when one person alone is in view and nobody has spoken for a minute. It waits up to an hour
  for that, and says nothing if it doesn't come; later that day it may try again.
- Never in the middle of a conversation, or while the lamp is private, paused or muted.
- Never while another skill reads to you, or in the minute after.
- Someone coming into view stops it: "I'll tell you the rest later." When you are alone again
  within the hour, it does; never to somebody who didn't hear the beginning.
- "Not today", said while it waits, ends it.

It reads only tomorrow's events' times and titles, never a description, a place's details or
who is invited. It keeps nothing of what it read; the journal keeps only counts.

The lamp uses fixed words, without sending the read to a language model. Its configured speech
provider may still receive the exact spoken text including event titles to turn it into audio.

An installable skill: its owner puts it on from the Skills Store and takes it off. Not in the
product.

If asked about it, the lamp says something like: "In the evening, as you
finish at your desk, I'll tell you what's on your calendar
tomorrow."
