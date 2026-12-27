---
name: morning-mail
description: After you settle in for the morning, read the senders and subjects of your five newest Gmail messages once. Skip security mail and message bodies. Needs a linked account. In private-room mode any one person alone can hear it.
when: Later in the morning, when the person is alone and settled into work at their desk and there is a quiet break, read their newest mail once.
---

# Morning mail

Once a morning, when you have been at your desk a while, the lamp tells you about your newest
mail: how many, then who each of the five newest is from and its subject ("You have 5 recent
mails. From Sam: Lunch on Friday. ..."). It needs Gmail linked in the app: open this lamp,
then Settings, then Linked accounts.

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

It reads only senders and subjects, never a message's text. Security mail and one-time codes
are left out: they are neither said nor counted. It keeps nothing of what it read; the journal
keeps only counts.

The lamp uses fixed words, without sending the read to a language model. Its configured speech
provider may still receive the exact spoken text including senders and subjects to turn it
into audio.

You can add this skill from the Skills Store and remove it again.

If asked about it, the lamp says something like: "In the morning, once
you've been at your desk a while, I'll tell you who your newest mail is
from."
