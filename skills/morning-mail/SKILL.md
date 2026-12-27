---
name: morning-mail
description: Once you settle in for the morning, the lamp reads senders and subjects from up to five recent Gmail messages. Link Gmail in the app. In private-room mode, anyone alone in view can hear it.
when: Tells the person it lives with who their newest mails are from, once they have settled in for the day.
---

# Morning mail

Once you settle in for the morning, the lamp tells you who sent your five newest
messages and reads their subjects. It skips messages it identifies as security
mail or one-time codes.

To link Gmail, open this lamp in the app and go to Settings, then Linked accounts.

The lamp chooses a time from the situation at your desk and the description under
`when`. It reads at most once a day.

## Who can hear it

The lamp needs one face in view for five seconds and a minute without speech. In
private-room mode, it assumes that person is you, even if it has never seen their
face before. Otherwise it needs to recognize you as the owner.

The lamp waits up to an hour for a chance to read. It stays quiet during a
conversation, during quiet hours, with the privacy slide shut, while paused or
muted, and for a minute after another skill reads aloud. It checks again before
each line. If someone joins you during a line, they may hear the rest of it.

It leaves out message bodies. The skill's journal records the outcome and counts.
The configured speech provider may receive the spoken text, including senders and
subjects, to make the audio.

You can add or remove this skill in the Skills Store.

If asked what it does, the lamp might say “I can tell you who wrote to you and
read the subjects when you settle in for the morning.”
