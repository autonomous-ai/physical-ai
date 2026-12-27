# An hour at the desk

**The lamp knows quite a lot about what is happening. It knows much less about what its own company feels like to the person.** Its curiosity starts afresh much more easily than it comes to rest.

Read at `7f7f540b8f`. This is a possible hour traced through the code, not a recording. The model chooses particular words and movements. Paths below omit `os/crates/` and `/src/`. The character files are under `os/deploy/robots/lamp/thought/`.

## What keeps happening throughout the hour

- **Thinking.** The loop looks every 50 ms. A successful thought can start another immediately, even without news. Each has a ten-second deadline. A change can start one sooner after failure. Nobody being present does not stop thinking. `thought/main:39,1099`, `thought/stream:49,469–486,3904–3928`.
- **Seeing.** Up to ten pictures covering three seconds, ordinarily just the newest when nothing moves. The previous description accompanies them. A separate question locates whatever caught its interest. `thought/stream:64–77,2632–2638,2747–2770,3230–3261`.
- **Living.** The resting head breathes on a nominal 5.2-second cycle. Random drift is disabled. Feelings change posture and glow. A new medium or strong feeling can request a gesture once while the head is free. `expression/alive:182,1609–1631`, `expression/moves:85–113`, `expression/glow:44–76`, `product/settings/expression.json:327–335`.
- **Choosing.** Each thought can propose a look, act, temporary light, remark, note or investigation. A separate model considers fitting skills when facts change, including each minute of sitting. The talk decides how to word a remark. `record.md:17–28`, `thought/stream:2871–2885,2958–2982`, `mind/moment:113–118`.
- **Remembering.** Twelve recent notes can span ten minutes. Longer experience is summarised. Between conversations, learning can revisit the person's list every five minutes. `thought/stream:815–823,2692–2707,3953–3978`, `learn/learner:9,34–35,247–261`.

## The sixty minutes

Each numbered minute below gives a possible visible moment. The background above continues even during apparently quiet minutes.

**00–04 — Arriving.** 00: The person enters. The ring lifts for 1.5 seconds. 01: The lamp turns toward them. 02: They put a red bag down. It can peek, feel curious and wonder aloud. 03: They start typing without replying. 04: It can keep watching or invent another question. It knows the face, direction and silence. It cannot tell whether the question was unwelcome. `expression/notice:551–626`, `manners.md:19–23`.

**05–09 — Working.** 05: The bag remains in view. 06: A small lean. 07: A look toward the keyboard. 08: A warmer glow. 09: Another thought about the bag is possible. It knows how long someone has sat and possibly that they are at a computer. The same bag remains available to each new thought. `mind/now:276–283,665–677`, `thought/stream:2618–2638`.

**10–14 — A phone call.** 10: The phone rings. 11: The person answers. 12: The lamp hears speech directed elsewhere. 13: It can glance at a sound. 14: It continues thinking. A recognised call holds ordinary unsolicited speech. A missed call classification leaves conversation judgments to protect the person. `mind/moment:465–466,1022–1026`, `expression/runtime:971–978`.

**15–19 — Still on the phone.** 15: The person listens silently. 16: They laugh. 17: The lamp can feel amused. 18: They say “yes” to the caller. 19: They hang up. It knows recorded activity and some addressees. Silence alone cannot establish that the call ended. `thought/stream:1807`, `mind/guest:112–143`.

**20–24 — An apple.** 20: The person reaches into the bag. 21: An apple appears. 22: They bite. 23: The lamp can notice eating and choose a look, act or remark. 24: They resume typing. It knows something was eaten. The apple's identity and whether it came from that bag depend on interpreting pictures. `world/signals:372–377,408`, `mind/now:617–631`.

**25–29 — Company.** 25: A colleague arrives. 26: The ring can lift. 27: Two people converse. 28: The lamp can turn or react. 29: Both laugh. It has faces, facing and recent speech. Whether a laugh includes it remains a judgment. `world/changes:186–224`, `mind/guest:120–143`.

**30–34 — The colleague stays.** 30: They show something on screen. 31: The lamp can become curious. 32: It may keep a question until somebody turns. 33: The colleague glances at it. 34: The question can come out. The release condition is a facing event, without a matching intended listener. `thought/main:1115`, `thought/stream:2356–2374`.

**35–39 — Back to work.** 35: The colleague leaves. 36: The owner reads. 37: The lamp can settle. 38: A new skill assessment can suggest stretching. 39: The owner stands. Its evidence includes posture, sitting and work, with no direct sign that a thought has just been interrupted. `world/signals:309–352`, `fits.md:7–12`.

**40–44 — Coffee away.** 40: The person leaves. 41: Presence can settle to nobody. 42: The lamp can look toward the door. 43: It can inspect the desk. 44: It can make another note. Unseen speech or touch can prolong presence. `world/here:8–11,55–89`, `msgs/presence:82`.

**45–49 — Empty room.** 45: A distant sound. 46: A glance. 47: A possible web investigation. 48: The same bag. 49: Another opportunity to remark. Its examples encourage solitary exploration. Ordinary thought speech carries no universal requirement for a listener. `manners.md:2–17`, `act/turns:2873–2884`.

**50–54 — Returning.** 50: The owner returns with coffee. 51: The ring lifts. 52: The lamp can recognise the person. 53: A hello or question about the cup. 54: Work resumes. The earlier unanswered bag question may survive if it recognises the same listener. `mind/asked_before:123–198`.

**55–59 — Quiet again.** 55: The cup stays. 56: Breathing and watching continue. 57: A look toward the owner. 58: A skill or due reminder can independently seek speech. 59: The next thought can propose another question. There is no particular significance to the hour ending. `schedule/runtime:871–893`, `thought/stream:3918–3928`.

## What a person feels most

The weekend counts measure different stages. **77 in 89 minutes** is one remark every 69 seconds, with **45% about the bag**. Only **19% of 126** unsolicited talks finished. Six repeats among 32 remarks is **19%**. The code explains several routes to those outcomes. It cannot establish which caused each recorded occurrence.

| What happens | What a curious friend would do | Missing fact or action, and where |
|---|---|---|
| The bag becomes interesting again every time it sees it. | Know it is the same bag, still untouched. | An object's continuing identity and what changed about it. `thought/stream:2618–2638,2759–2775` |
| Nobody answers a question. Later unrelated speech removes the simple silence indication. | Remember which question went unanswered. | An answer or lack of one attached to that particular curiosity. `thought/stream:2684–2690` |
| The next thought is immediately invited to find something to do. | Enjoy watching what is already happening. | What it has finished discovering and what still holds its attention. `steps.md:1`, `thought/stream:3918–3928` |
| An empty room still receives remarks. | Explore silently and save discoveries for somebody. | A listener for the proposed remark. `thought/stream:469–486`, `act/turns:2878` |
| Unanswered remarks are recognised late, after another wish to speak. | Drop the subject before composing another question. | Give thinking the open subject already reconstructed by `mind/asked_before:349–415`. |
| An identical sentence can return after other conversation. | Remember having said it to this person. | The exact-repeat check covers the last uninterrupted remark. `mind/asked_before:356–366,419–427` |
| A newer remark displaces an older waiting one. | Finish a worthwhile thought or knowingly abandon it. | Whether both express the same unfinished intention. `act/turns:1100–1109,1506–1513` |
| The lamp starts too many remarks to finish. | Notice whether somebody received the last one. | Carry actual heard, interrupted and unheard portions into the next intention. `thought/stream:2430–2443,3360–3374` |
| A person silently concentrating appears available. | Wait for their attention to open. | Continuity of the person's present activity and its natural break. `mind/now:665–677` |
| Conversation judgments fail to answer, and the lamp speaks anyway. | Recognise that the conversation may still belong to the others. | Unresolved ownership of the conversational turn. `mind/guest:112–143` |
| The wrong person turns and releases a saved question. | Look for the person it meant to ask. | Bind the held remark to its listener. `thought/stream:2356–2374` |
| The apple is another opportunity to comment. | Notice how the apple answered the earlier mystery about the bag. | Link successive observations to the same investigation. `world/signals:372–377`, `thought/stream:3708–3724` |
| A feeling can add a gesture beside the thought's intended movement. | Express one feeling through one coherent movement. | Which expressive purpose the preceding movement fulfilled. `expression/moves:93–113`, `thought/stream:4019–4047` |
| The lamp learns spoken facts more readily than social preferences expressed by silence. | Learn that this person likes quiet company while working. | Evidence of how its invitations were received, available to learning. `learn/learner:247–261` |

**The most valuable missing fact is the life of a curiosity:** what caught its attention, what it discovered, whom it asked, what they actually heard, how they responded, and whether anything has changed since. That would let the same curious character ask better questions and spend much more of the hour quietly alive.
