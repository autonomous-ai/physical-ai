# What I hear when it does what I ask

*A reading of 269def3381 (27 Dec 2026), by one of our two code readers; nothing was run.*

**Build `269def3381` · 40 everyday requests · Read-only review**

The lamp has a rather nice personality until it has successfully done something. Then it often sounds like the person behind a counter who has to read me the details of my transaction.

The biggest improvement would be to let it understand **what I still need to know after watching it do something**.

If I ask for a green light and my desk turns green, I have my answer. If I ask for an alarm tomorrow morning, I have no way of seeing that it has set one. Those two successes deserve quite different amounts of speech.

I followed the functions, their returned fields, the instructions surrounding them and the handling of their outcomes in the specified commit. The conversational examples are predictions from the code, not recordings or measured frequencies. The forty are representative everyday uses, without a usage ranking.

## 1. The twenty-second timer

I would start here because the cause is unusually clear.

What I say at 4:28:31 in the afternoon:

> Lamp, twenty seconds.

What I want to hear:

> Twenty seconds.

There are several separate reasons the model is invited to say more.

| Place | What the model is given |
|---|---|
| `schedule/src/tools.rs:220,249` | “Confirm the returned time only after durable success.” |
| `schedule/src/tools.rs:1930–1934` | `status`, `id`, `delivery`, `due_unix_ms`, `local`, `clock`, the message “The timer or reminder is saved.” and a `say` field. |
| `schedule/src/tools.rs:163–164` | “Say its time as `clock`, the local HH:MM it is due, never read from `local`.” |
| `mind/src/lib.rs:3887–3894` | Before the result goes back to the model, Mind puts the due time into spoken words. |
| `mind/src/time.rs:215–229,260–267` | The due time becomes a phrase containing the relative day, weekday, date, month, hour, minute and part of the day. |
| `mind/src/time.rs:271–295` | The original `say` becomes “`when` is when it is due (first), as you say it aloud.” |

For a short relative timer, the successful result is missing the most useful fact in the most useful form — **how long was actually set**. The original request supplies that fact, while the function returns a much richer account of the deadline.

There is consequently every reason for the model to give me a receipt.

One detail about this afternoon's observation deserves checking. At this exact head, `schedule/src/tools.rs:1879–1883` extracts hours and minutes, and `mind/src/time.rs:215–229` also uses minutes. I can explain the unnecessary clock reading directly from this code. I cannot account for the precise spoken *fifty-one seconds* through that formatter alone. The original returned timestamp has second-level information, and the ordinary model path transforms it. A recorded model request from the affected run would settle which representation reached it.

There is a second problem here. “How long is left?” needs the **remaining duration**. The talk receives a separate upcoming-items summary with that information in `mind/src/timers.rs:141–201`, but `list_reminders` itself constructs its items without `remaining_ms` in `schedule/src/tools.rs:2128–2170`. It supplies the original duration where available and the due time. The underlying engine already has the remaining amount at `schedule/src/engine.rs:1307–1317`.

I would give the functions three distinct results.

| Request | Fact the talk needs most | What I hear |
|---|---|---|
| “Twenty seconds.” | A twenty-second countdown was successfully started. | “Twenty seconds.” |
| “Wake me at seven.” | The next alarm is tomorrow at 07:00 local. | “Seven tomorrow morning.” |
| “How long's left?” | The countdown has thirteen seconds remaining now. | “Thirteen seconds.” |

The calculation of the deadline still belongs in Schedule. The spoken confirmation needs the meaning of what was set.

## 2. The forty things I ask it to do

**Friend** means I'd happily hear it every day. **Receipt** means it gives me details of the transaction. **Clerk** means it explains its machinery or passes the work back to me. **Form** means it turns my request into an unnecessary series of questions.

### A. Timers, alarms and reminders

| # | What I say | What I'd probably hear in this build | How it feels |
|---|---|---|---|
| 1 | Twenty seconds. | “Twenty seconds. It'll ring at four twenty-eight.” | **Receipt.** The clock is entirely unnecessary. |
| 2 | Five minutes for the tea. | “I've set a five-minute timer for the tea. It'll go off at twenty past nine.” | **Receipt.** My entire sentence back, then another time. |
| 3 | Give the eggs two more minutes. | “I've changed your egg timer. It'll now ring at nine twenty-two.” | **Receipt.** I want to know it added two minutes. I could mistake this for a new two-minute timer. |
| 4 | How long's left on the tea? | “Your tea timer is due at twenty past nine. There's about a minute left.” | **Receipt.** The last part is the answer. The list and the earlier summary supply different forms of time. |
| 5 | Cancel the tea timer. | “Okay, I've cancelled your tea timer.” | **Friend**, though a little long. Naming tea is worthwhile if several are running. |
| 6 | Wake me at seven tomorrow. | “Your alarm is set for tomorrow, Monday the twenty-eighth of December, at seven in the morning.” | **Receipt.** Tomorrow morning is enough. The day matters, the month rarely does. |
| 7 | Remind me to feed the cat every morning at eight. | “I'll remind you to feed the cat every day at eight in the morning, starting tomorrow.” | **Mostly good.** The repeat matters. The first date is useful when there's doubt about today. |
| 8 | Skip tomorrow's cat reminder. | “Only tomorrow's occurrence will be skipped. The series continues.” | **Clerk.** Two useful facts expressed in the language of a calendar program. |
| 9 | Move the bins reminder to six. | “I've moved your bins reminder to six in the evening. It repeats every Tuesday.” | **Receipt**, although the evening and the unchanged repeat may matter. |
| 10 | Remind me again in ten minutes. | “I've postponed the current reminder. It'll go off at four forty-two. Your repeating schedule hasn't changed.” | **Clerk.** Three facts when I wanted ten minutes of peace. |
| 11 | Set a timer for the pasta. | “For how long?” | **Friend.** Excellent. Nothing invented. One missing fact. |
| 12 | What have I got running? | “You've got a tea timer set at nine fifteen, due at nine twenty, and an egg timer…” | **Receipt risk.** I want the names and time remaining. When I set them is rarely part of this question. |

The strongest sources of this language are `schedule/src/tools.rs:101–120,163–167,220–224,827–833,880–885,1930–1988`.

One particularly good protection already exists. If moving a reminder creates the new one but cancelling the old one fails, `schedule/src/tools.rs:917–925` acknowledges that both may still be present. This is exactly when a longer answer is justified.

> “Six is set, but the old one's still there too.”

I want to hear that every time it happens.

### B. The light, voice and body

| # | What I say | What I'd probably hear | How it feels |
|---|---|---|---|
| 13 | Light on. | “There you go!” | **Friend**, especially the first time. The hundredth time I'd be happy with the light. |
| 14 | Make it green. | “Okay, my light's green now.” | **Receipt.** I can see it. |
| 15 | A little brighter. | “There, a bit brighter.” | **Friend.** The action itself is sufficient. |
| 16 | Brighter. It's already at the top. | “I'm already as bright as I can go.” | **Friend.** This is when words are needed. Otherwise I'd repeat myself. |
| 17 | Leave the light on for ten minutes. | “I'll keep my light on for ten minutes, then it'll go back to how it was.” | **Good.** The duration is invisible. I'd shorten the explanation after the first time. |
| 18 | Give me reading light. | “I've set the light for reading.” | **Receipt.** The white light and head coming down over the book do most of the talking. |
| 19 | A bit louder. | “Okay, I've turned my volume up.” | **Receipt.** I'd prefer to hear a word at the new volume. |
| 20 | Set your volume to thirty. | “I've set my volume to thirty percent.” | **Acceptable.** The number matters because I can't judge an exact setting by ear. |
| 21 | Talk a little slower. | “Sure, I'll speak a little more slowly from now on.” | **Receipt.** A short answer at the new pace proves it. A lengthy promise doesn't. |
| 22 | Speak Spanish from now on. | “Claro, a partir de ahora hablaré en español.” | **Mostly good.** Just speaking in Spanish immediately is a particularly nice confirmation. |
| 23 | Sit down a bit. | “Okay, down I go!” | **Friend.** Charming occasionally. I'd usually prefer the movement alone. |
| 24 | Do a little dance. | “Like this!” followed by the dance. | **Friend.** The performance is the answer. I particularly like that the code tries to avoid a second announcement afterwards. |

The underlying data is often better here than in Schedule.

- **Light** can report the actual change, whether it was already so and the resulting light. `light/src/calls.rs:376–424`.
- **Volume** can supply the before and after measurements and the already-at-that-level state. `volume/src/lib.rs:58–75,141–170`.
- **Language, voice and related settings** return the kept value, whether it was already so, and sometimes a note. `act/src/settings.rs:256–283`.
- **Pace** is a choice of slow, normal or fast. “A little slower” should never earn “I've slowed down” when that choice was already slow. `msgs/src/setting.rs:91–93,143–149`.
- **Visible actions** have an existing protection against being announced twice. `mind/src/acts.rs:185–206`, `mind/src/lib.rs:2806–2822`.

There is a particularly important distinction in `mind/src/outcomes.rs:493–542`. An operation may have finished without changing anything. It can also have completed a write without the volume difference being measured.

I'd preserve both distinctions. For an ordinary successful change, a little less speech. For an unchanged or uncertain one, an honest explanation.

### C. Quiet, sleep, privacy and memory

| # | What I say | What I'd probably hear | How it feels |
|---|---|---|---|
| 25 | Stop. | Silence. | **Exactly right.** No confirmation is more convincing. |
| 26 | Be quiet for an hour. | “Okay, I'll be quiet for an hour, until about five thirty.” | **Receipt.** I'd like a very small acknowledgement, then the quiet. |
| 27 | Good night. I'm going to sleep. | If it takes this as a sleep request, “Good night. Tap my head or press my button to wake me. Your alarm will still ring.” | **First-night instruction manual.** The alarm fact is worth keeping. The wake instructions get old quickly. |
| 28 | Stop watching me. | “I won't take pictures on my own now. I can still take one if you ask me to look at something. Close the camera slide or mute me to stop all pictures.” | **Long but necessary information.** The difference between stopping observation and closing the camera matters. |
| 29 | No more reminders to sit back. | “I've turned off the sit-back reminders until you ask me to turn them on again.” | **Receipt.** The word “off” already carries most of that meaning. |
| 30 | Remember that my spare keys are in the blue drawer. | “I'll remember that your spare keys are in the blue drawer.” | **Echo.** The location is a useful check. The rest is my sentence in another voice. |
| 31 | Actually, they're in the top drawer now. | “I've updated that. Your spare keys are now in the top drawer instead of the blue one.” | **Receipt.** I'd like to hear the corrected fact. There's no need to rehearse the mistake. |
| 32 | Forget what I told you about the keys. | “I've forgotten what you told me about your spare keys.” | **Mostly good**, provided the forget actually removed it. In company I would prefer no mention of the subject at all. |

There are four different kinds of silence here.

1. **Stop now.** The instruction explicitly asks for `[quiet]` after success when nothing else was requested. `mind/src/acts.rs:992–998`.
2. **Leave me alone for a while.** The standing-wish function explicitly asks the model to acknowledge even a request for quiet. `mind/src/acts.rs:1009–1024`.
3. **Go to sleep.** The gate is closed after the answer. The result describes how to wake it, while the tool specifically tells the model to include that in its goodnight. `mind/src/lib.rs:3568–3604`, `msgs/src/robot_tools.rs:178–184`.
4. **Stop observing me.** The function really does distinguish stopping autonomous pictures from blocking every picture. `msgs/src/setting.rs:120–130,334–342`.

A nod alone cannot safely explain the fourth one.

For memory, the lamp returns a saved fact, a previous fact in some corrections, and whether anything was actually removed. It also looks for what may still remain after a forget. `mind/src/acts.rs:1463–1505,1580–1630`, `mind/src/lib.rs:3803–3846`.

This last effort is valuable. “Forgotten” should be one of the most expensive words for this lamp to earn.

### D. Questions, looking and work

| # | What I say | What I'd probably hear | How it feels |
|---|---|---|---|
| 33 | What time is it in Tokyo? | “It's ten past eight in the morning in Tokyo. They're fourteen hours ahead of us.” | **Receipt risk.** The difference is useful if I'm planning a call. Otherwise I only asked the time. |
| 34 | What's the weather like tomorrow? | “Let me look that up. Tomorrow looks like rain, with a high of twelve degrees…” | **Friend**, if it gets to the forecast quickly. An unnecessary introduction if the answer comes immediately. |
| 35 | Are my glasses on the desk? | “Let me look. Yes, beside the mug.” | **Friend.** Particularly useful if it tells me where. The initial words are useful while its head is moving. |
| 36 | Say that again. | The preceding words themselves, when available. | **Excellent.** It has a path to repeat the actual words without an introduction or paraphrase. |
| 37 | Ask my computer to sort those photos. | “I've asked your agent to sort the photos. I'll let you know when it's finished.” | **Clerk.** The distinction between asked, accepted, started and finished is vital. The word agent usually adds nothing. |
| 38 | Send a message saying we'll be ten minutes late. | For mail with a known recipient, a readback of the destination and proposed message, followed by “Shall I send it?” | **Necessary repetition.** This is exactly when I want it to repeat my words. It needs to distinguish email from unsupported messaging services. |
| 39 | What's on my calendar today? | “Let me check your calendar. You've got the dentist at three and dinner at seven.” | **Friend**, unless it announces its work twice. On an empty day, the page encourages saying I'm free, which is more than it knows. |
| 40 | Dim the light and set a ten-minute timer. | “I've dimmed the light and set a ten-minute timer. It'll go off at five twenty.” | **Receipt.** The light tells me about one deed. The ten minutes are what I need to hear about the other. |

Times, weather, calendar contents and names of objects here are illustrative.

The relevant paths include `mind/src/time.rs:67–78,150–168`, `mind/src/search.rs:73–79,149–189`, `mind/src/looked.rs:246–271,300–317`, `mind/src/see.rs:78–92`, `mind/src/lib.rs:2693–2714,4654–4735` and `mind/src/owed.rs:70–85`.

For mail and calendar, the agent also receives the pages in `skills/mail/SKILL.md:12–46` and `skills/calendar/SKILL.md:12–38`.

## 3. What is telling it to sound like that?

I found five recurring causes.

### A. A successful function returns a little speech of its own

The timer is the clearest example. The same thing occurs when changing one, moving a reminder, snoozing and skipping an occurrence.

The talk receives the result and advice about how to describe the result. Sometimes it also has a description of the function telling it how to describe that same result.

The safest way to remove repetition is near the source. Have the result say what changed, what stayed and what remains uncertain. The talk already knows the person's request.

### B. A technical distinction becomes the person's vocabulary

Some actual phrases given to the model:

| Text in the program | What I think it means at my desk |
|---|---|
| “The selected timer or whole reminder series is cancelled.” | My tea timer is gone, or my daily reminder has ended. Which? |
| “The current occurrence is postponed.” | Give me another ten minutes. |
| “The series continues.” | It'll still remind me tomorrow. |
| “The task service took the request.” | You sent it. You don't know whether they've started. |
| “Your agent is doing it now, as you.” | You're working on it. |
| “The unsaved changes are in effect now but won't survive a restart.” | It works now. I'll have to set it again if you restart. |
| “I cannot use my reminder store just now.” | You couldn't set my reminder. |

These aren't necessarily spoken verbatim. They're very strong examples of language in the model's immediate context.

### C. Some of the answer has already happened in front of me

There is already an excellent piece of thinking in `mind/src/acts.rs:185–206`. If the lamp has spoken and its actions have succeeded, or a requested movement is underway, another model turn may be unnecessary.

This prevents:

> “Like this!”  
> *wiggle*  
> “I'm wiggling!”

I would apply the underlying observation a little further. The light itself can be an answer. A visible movement can be an answer. Hearing the lamp answer more quietly can be an answer.

The general persona at `mind/src/lib.rs:1360–1361` currently suggests that a few words accompany a function call.

### D. It sometimes has two introductions and a conclusion

A search can bring words while it looks, followed by a separately worded answer. An agent job can be announced when requested, separately reported when started and reported again at the end.

Those aren't inherently wrong. An eight-minute job and a half-second search are different experiences.

The useful events are:

- Something will take a while and I needn't repeat myself.
- Something has changed that needs my decision.
- What I asked for is ready.
- It couldn't do it.

A new internal state doesn't necessarily mean anything has changed for the person.

### E. A failed result tells the person how to operate the software

There are several especially clear examples in `schedule/src/tools.rs:1361–1415`.

> “Please list the current reminders before asking me to make the change again.”

That makes me do work the lamp can do itself.

For an uncertain timer, the important facts are that it may already exist, that another write could duplicate it, and that the lamp can read the current list.

I'd want it to check and come back with:

> “It's there. Just the one.”

Or, if it genuinely can't check:

> “I couldn't check whether it was set.”

## 4. Where more words really are needed

There are cases where making the lamp terser would make it worse.

| Situation | What I need to hear | Evidence available |
|---|---|---|
| Already at the limit | “I'm already as bright as I go.” | `mind/src/outcomes.rs:493–501,534–542` |
| A change hasn't been measured | “I can't tell if that made me louder.” | `mind/src/outcomes.rs:434–440,495–500` |
| An act hasn't been confirmed | “I couldn't tell whether that worked.” | `mind/src/outcomes.rs:563–574` |
| One of two deeds failed | “The light's down. I couldn't set the timer.” | `mind/src/lib.rs:3860–3895`, `mind/src/outcomes.rs:503–519` |
| A replacement may have left both reminders | “The new one's set. The old one might still ring.” | `schedule/src/tools.rs:917–925` |
| A change wasn't saved permanently | “It'll last until I restart.” | `mind/src/outcomes.rs:523–529` |
| A job has only been requested | “I've sent it over. No word back yet.” | `mind/src/lib.rs:4708–4716` |
| A job has completed | The actual answer, or where the result is. | `mind/src/owed.rs:70–77` |
| A message will leave the lamp | Who receives it and exactly what they'll receive. | `mind/src/owed.rs:79–85`, `mind/src/tasks.rs:86–100` |
| Something private is being forgotten | What was removed, what remains if relevant, without revealing the private content. | `mind/src/forget_me.rs:30–52`, `mind/src/acts.rs:1245–1260` |

The four states I would be most careful to preserve are **changed, already so, started and unknown**. The source has put considerable work into distinguishing them. I would keep that work intact.

## 5. The ten texts I would change first

Old text is quoted from this head, shortened where marked. New text is what I would give the model. The structured examples are proposed results, with illustrative values.

| Priority and place | Old | New |
|---|---|---|
| **1. Timer success** `schedule/src/tools.rs:163–164,1930–1934`, `mind/src/time.rs:271` | “Say its time as `clock`…” → “`when` is when it is due (first), as you say it aloud.” | `{"state":"set","kind":"timer","duration_s":20,"label":null}`. For a reminder at a clock time, supply the resolved local day and time instead. Keep the actual deadline available for questions about it. |
| **2. Timer description** `schedule/src/tools.rs:220,249` | “Confirm the returned time only after durable success.” | “A successful answer means the countdown is saved and running for the duration it returns.” |
| **3. Changed timer** `schedule/src/tools.rs:882–885,911` | “Changed. Say once when it rings now.” The replacement can also carry `say`. | `{"changed":true,"timer":"eggs","added_s":120,"remaining_s":260}`. No inherited instruction about the clock. |
| **4. Cancel** `schedule/src/tools.rs:1977–1979` | “The selected timer or whole reminder series is cancelled.” | `{"cancelled":true,"kind":"timer","label":"tea"}` or `{"cancelled":true,"kind":"daily reminder","label":"feed the cat","future_occurrences":0}`. |
| **5. Snooze** `schedule/src/tools.rs:1980–1988` | “The current occurrence is postponed; its repeating schedule is unchanged.” Also `SAY_CLOCK`. | `{"snoozed":true,"for_s":600,"repeat_changed":false}`. Use actual next time if the person requested one by clock. |
| **6. Move a reminder** `schedule/src/tools.rs:827–833` | “Moved. Say it once: its words, the new time, and how it repeats.” | `{"reminder":"bins","was":"17:00","now":"18:00","repeats":"Tuesday","repeat_changed":false}`. |
| **7. Uncertain reminder write** `schedule/src/tools.rs:1380–1387` | “Please list the current reminders before asking me to make the change again.” | `{"confirmed":false,"may_have_changed":true,"can_check":"list_reminders","duplicate_possible":true}`. Let it check before repeating a write. |
| **8. Work accepted** `mind/src/tasks.rs:23–28,48–49`, `mind/src/lib.rs:4708–4728` | “The task service took the request. The agent hasn't confirmed a start.” / “Your agent is doing it now. You are told when it is over…” | `{"request_delivered":true,"started":null,"result_will_follow":true}` or `{"started":true,"on":"desk computer","result_will_follow":true}`. |
| **9. Sleep** `msgs/src/robot_tools.rs:181–183`, `mind/src/lib.rs:3581–3603` | “How they wake you comes back with it: tell them so in your good night.” | “You fall asleep after this answer. A tap on your head or your button wakes you.” Keep what will still ring and what will be missed beside it. |
| **10. Words beside every deed** `mind/src/lib.rs:1360–1361` | “When someone asks you to do something one of your functions does, you call it, and a few words go with it.” | “When somebody asks you to do something, you use the function that does it. They can see your light and your movements and hear your voice. Tell them what they still need to know.” |

The first six changes belong together. Taking out `SAY_CLOCK` alone leaves the instruction in the function description and the separate messages about moving and changing timers. Taking out just the message leaves `when` and its speech instruction.

I would continue to calculate absolute deadlines exactly as the program does now. I would also keep `when_in_words` for dates and clock times that people actually asked about. It solves a real problem with the model reading numeric times incorrectly.

Two smaller corrections worth picking up alongside those ten:

- `mind/src/say_again.rs:24–27` tells the model, when the repeat path found nothing, “You have just said them again, or there are none that they heard to the end.” At this point it knows which happened. The successful path already returned in `mind/src/lib.rs:2694–2710`. Give it the one fact that no complete earlier answer was available.
- `mind/src/lib.rs:1382–1383` gives a failed weather lookup the example “Can't tell from my desk. Is it raining?” I'd replace that with “I couldn't get the weather just now.”

## 6. How short can it be?

These are the shortest answers I'd still trust in the ordinary successful case. The numbered requests correspond to the forty above.

**Zero** means the visible or audible result itself answers me. It assumes the action really happened and that I'm present to experience it.

| # | Request | Fewest words I'd be happy with | Could the lamp show it instead? |
|---|---|---|---|
| 1 | Twenty-second timer | “Twenty seconds.” | No |
| 2 | Tea timer | “Tea, five minutes.” | No |
| 3 | Extend eggs | “Two minutes added.” | No |
| 4 | Time remaining | “A minute left.” | No |
| 5 | Cancel tea | “Tea timer cancelled.” | No |
| 6 | Seven tomorrow | “Seven tomorrow morning.” | No |
| 7 | Daily cat reminder | “Every morning at eight.” | No |
| 8 | Skip tomorrow | “Just tomorrow.” | No |
| 9 | Move the bins reminder | “Bins, six tonight.” | No |
| 10 | Snooze ten minutes | “Ten more minutes.” | No |
| 11 | Timer without length | “How long?” | No |
| 12 | What's running? | “Tea, one minute. Eggs, four.” | No |
| 13 | Light on | **Zero** | The light comes on. |
| 14 | Green | **Zero** | It turns green. |
| 15 | Brighter | **Zero** | It gets brighter. |
| 16 | Already brightest | “Already at my brightest.” | No |
| 17 | Light for ten minutes | “Ten minutes.” | The light confirms only half of it. |
| 18 | Reading light | **Zero** | The light changes and the head comes down. |
| 19 | Louder | “There.” | Said at the new volume. |
| 20 | Volume thirty | “Thirty.” | No |
| 21 | Speak slower | “There we go.” | Said at the new pace. |
| 22 | Spanish | “Claro.” | The new language is the confirmation. |
| 23 | Sit down | **Zero** | It lowers itself. |
| 24 | Dance | **Zero** | It dances. |
| 25 | Stop | **Zero** | It stops. |
| 26 | Quiet for an hour | “An hour.” | A nod could do if the duration was unambiguous. |
| 27 | Sleep | “Good night.” | A gentle settling movement. Mention the alarm if one is standing and relevant. |
| 28 | Stop watching | “I'll only look when asked.” | The camera slide's stronger protection should be explained when relevant. |
| 29 | No sit-back reminders | “They're off.” | A nod alone might mean just this time. |
| 30 | Remember the keys | “Blue drawer. Got it.” | No |
| 31 | Correct the location | “Top drawer now.” | No |
| 32 | Forget the keys | “Forgotten.” | No |
| 33 | Tokyo time | “Eight ten there.” | No |
| 34 | Tomorrow's weather | “Rain tomorrow. Twelve degrees.” | No |
| 35 | Find my glasses | “Beside the mug.” | A look towards them helps. |
| 36 | Say that again | The actual previous words. | No introduction. |
| 37 | Start computer work | “It's started.” | Only when it has started. A later result still matters. |
| 38 | Send a message | Recipient, exact message, “Send it?” Then “Sent.” | No |
| 39 | Today's calendar | “Dentist at three. Dinner at seven.” | No |
| 40 | Dim light and timer | “Ten minutes.” | The light confirms the other deed. |

There are **seven ordinary requests here for which I would happily hear nothing**, and several more where one word, spoken in the changed voice, would be enough.

I'd give the lamp one example of the whole idea, in the letter to the talk.

> They are reading. They say, “A bit brighter.” You brighten the page. They go on reading.
>
> They say, “And give me twenty minutes.” You set the timer. “Twenty minutes.”
>
> They say, “A bit brighter still.” You are already at your brightest. “That's as bright as I go.”
>
> They say, “Thanks.” You give a little nod.

That is how I'd like a very capable little friend to behave after we've lived together for a week.
