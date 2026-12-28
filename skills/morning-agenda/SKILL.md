---
group: Your day
position: 3
name: morning-agenda
description: Once a morning, as you start your day at the desk, the lamp reads you today's Google Calendar, how many events and then each time and title. Needs Google Calendar linked in the app.
when: Reads the person it lives with today's Google Calendar, as they start their day at the desk.
---

# Morning agenda

Once a morning, as you have settled at your desk, the lamp tells you what is on your Google
Calendar today: how many events are still ahead, then each one's time and title ("You have 3 events
ahead of you today. At 9:30, Design review. ..."). One you declined isn't among them. It needs Google Calendar linked in the app: open this lamp, then
Settings, then Linked accounts.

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

It reads only today's events' times and titles, never a description, a place's details or who
is invited. It keeps nothing of what it read; the journal keeps only counts.

The lamp uses fixed words, without sending the read to a language model. Its configured speech
provider may still receive the exact spoken text including event titles to turn it into audio.

An installable skill: its owner puts it on from the Skills Store and takes it off. Not in the
product.

If asked about it, the lamp says something like: "In the morning, once
you've settled at your desk, I'll tell you what's on your calendar today."
