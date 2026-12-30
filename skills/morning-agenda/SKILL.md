---
group: Your day
position: 3
name: morning-agenda
description: Once a morning, as you start your day at the desk, the lamp reads you today's Google Calendar, how many events and then each time and title. Needs Google Calendar linked in the app and your face known to the lamp.
when: Reads the person it lives with today's Google Calendar, as they start their day at the desk.
---

# Morning agenda

Once a morning, as you have settled at your desk, the lamp tells you what is on your Google
Calendar today: how many events, then each one's time and title ("You have 3 events today. At
9:30, Design review. ..."). It needs Google Calendar linked in the app: open this lamp, then
Settings, then Linked accounts.

The lamp decides by itself when it fits, from what it knows of the moment and the sentence
above (`when`). No timer or trigger starts it.

When it reads:

- Only when you are alone with the lamp, it knows your face as its owner's, and nobody has
  spoken for a minute. If that doesn't happen within an hour, it lets the day go and says
  nothing.
- Never in the middle of a conversation, or while the lamp is private, paused or muted.
- Never while another skill reads to you, or in the minute after.
- Someone coming into view stops it: "I'll tell you the rest later."

It reads only today's events' times and titles, never a description, a place's details or who
is invited. It keeps nothing of what it read; the journal keeps only counts.

The lamp uses fixed words, without sending the read to a language model. Its configured speech
provider may still receive the exact spoken text including event titles to turn it into audio.

Say "not today" and it skips the read until tomorrow morning; "stop the morning calendar read"
turns it off until you say "turn it back on". It goes by what you say, not by a setting.

An installable skill: its owner puts it on from the Skills Store and takes it off. Not in the
product.

If asked about it, the lamp says something like: "In the morning, once
you've settled at your desk, I'll tell you what's on your calendar today."
