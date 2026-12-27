# What it asks me

*A reading of e4441e7957 (27 Dec 2026), by one of our two code readers; nothing was run.*

**Build `e4441e7957` · One ordinary week with the lamp**

The question I would most like this lamp to ask is on Thursday, about something I told it on Monday.

The question I would least like it to ask is on Tuesday, about something I answered on Monday.

Both are possible in this build. That is where I would concentrate the work.

I followed the thinking, the talk, their instructions, the learning between conversations, the earlier pages, the checks before speaking, the shipped skills and the questions that wait for permission. This is a reading of the code. The household and conversations below are invented. The questions illustrate what the build encourages and permits, rather than a transcript of a physical test.

## 1. Where all these questions come from

The lamp has several quite different reasons to ask me something. They meet in the same voice.

| Where | What makes it ask | What I experience |
|---|---|---|
| Its character | Everything is new. I'm the friend who explains the world. Four examples of its ordinary speech are questions. | “Is that coffee?” “Who's that?” |
| Its thinking | Every step considers what a curious child would do. Its eyes, interests, notes and current company inform that decision. | A little look, then perhaps a question about what I'm doing. |
| Its manners | Examples explicitly reward asking about a new box, a photograph, a visitor, a song, a sigh and something saved for later. | It takes an interest in my life. Sometimes that's wonderful. |
| Its own unfinished thoughts | It carries forward the one thing it is most curious about or wants to bring up. | A question I didn't invite can survive several changes of subject. |
| Its answer to me | The talk shares the curious character and has its own examples of asking. | I ask one thing and acquire another thing to answer. |
| Its feelings | Examples of excitement, sadness, sympathy and play often include questions. | “What happened?” can be beautifully appropriate or a little much. |
| Seeing | A new object or a person showing something is a very strong invitation to enquire. | Every interesting thing risks becoming homework for me. |
| Remembering | It receives information about me, earlier conversations, plans and things the lamp wanted to keep. | It can ask about an outcome several days later. |
| Getting to know me | It still wants a name, face, first pat, first call and a look at me. It may also want to establish who set it up. | A charming introduction can become an interview. |
| Getting a deed right | Missing time, ambiguous reminder, uncertain meaning, incomplete request. | A useful question that saves me from correcting a mistake. |
| Permission | Remembering a face, forgetting everything, running certain skills, changing accounts, turning off. | I get to decide something consequential. |
| Work it offers | The thinking can suggest a job for its agent. | “Shall I find one for you?” |
| Work already underway | An agent needs information or approval before continuing. | “Which address did you mean?” |
| Skills | Mail, calendar, lighting, unplugging and newly installed skills can supply their own reasons to ask. | A question that belongs to the thing I'm trying to accomplish. |

The first four come principally from `os/deploy/robots/lamp/thought/character.md:1–3`, `steps.md:1–2`, `manners.md:15–27,39–55` and `record.md:10–27`. They are assembled in `os/crates/thought/src/stream.rs:91–103`.

The talk has another set in `mind/src/lib.rs:1344–1385` and `mind/src/marks.rs:572–586,628–644`.

There is a small imbalance in the letter these two minds receive. The examples of being curious in words are overwhelmingly questions. There are plenty of examples of *silence* and *movement*, too. There are comparatively few examples of the lamp satisfying its curiosity, having an opinion of its own and saying something enjoyable that leaves me entirely free.

That becomes noticeable over a week.

## 2. Monday — a new lamp

I work at the kitchen desk. I draw and make things. This week I'm making a little wooden boat with my daughter. There's a presentation at work on Thursday that I'm worried about. A friend is coming for dinner on Saturday.

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 08:12. I sit down for the first time. | **“Hi! What should I call you?”** “Kit.” | **Joy.** It's the right opening. I wanted to introduce myself. |
| 08:13. I've given my name. | **“Can I remember your face, Kit?”** “Yes.” | **Necessary.** It has given me a good reason to answer. |
| 08:14. It still doesn't know who did the setup. | **“Was it you who set me up?”** “Yes, about ten minutes ago.” | **Work.** I can imagine answering this with a smile. I'd prefer it when the distinction matters. |
| 08:15. I've got my hands on my keyboard. | **“What's it like if you pat my head?”** I give it a pat. | **Joy once.** Its character makes this possible. If everything it has yet to experience becomes a request, I'm raising a demanding little animal. |
| 08:25. I put down a mug. | **“Is that coffee?”** “Tea. Always tea in the morning.” | **Joy.** This is a small, easy fact about me. I'll know in a day or two whether it listened. |
| 09:40. I'm laying out some little pieces of wood. | **“What are those for?”** “A boat. My daughter's making it with me.” | **Joy.** It saw a real change and I wanted to explain it. |
| 09:41. I'm still explaining. | **“Does she like boats?”** “Well, she likes putting things in the bath.” | **Fine if I keep talking.** The next turn is where I'd like it to play along. “Oh, it's a very dangerous sea.” |
| 11:20. I'm preparing slides. | I say, “I've got to present this on Thursday. I'm dreading it.” **“What's worrying you?”** “The questions at the end.” | **Welcome.** I opened the subject. This is consequential information about Thursday. |
| 11:22. I return to the slides. | **“What sort of questions?”** “Not now. I've got to get this finished.” | **Wrong moment.** The first question helped. The second costs me my concentration. |
| 16:00. A red tin appears on the desk. | **“What's in the tin?”** “Little nails for the boat.” | **Fine.** There is now very little more I need to tell it about that tin. |

The first meeting is unusually well thought through. `mind/src/now.rs:487–541` describes what the lamp hasn't yet experienced. After the first talk, the language changes from things it would love to know to plain facts about what hasn't happened.

The face function asks for the person's own name, can seek spelling or confirmation of a changed name, and requires a request or agreement. `msgs/src/robot_tools.rs:222–241`.

Who set it up is separate. `mind/src/set_up.rs:21–40,61–85` gives the talk a genuine uncertainty and a way to resolve it. A person's yes or no can be kept under their identity. This is a good example of a question that can actually be finished.

## 3. Tuesday — did it listen?

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 08:18. Same mug, same desk. | **“Is that coffee?”** “Tea. Remember?” | **Already answered.** This is the fastest way to make yesterday feel wasted. |
| 08:19. A better possibility with the learned page. | **“Tea again?”** | **Almost.** At least it remembered. But do I need to confirm that I still drink tea every morning? A pleased little look would be better. |
| 09:30. The boat now has one side attached. | **“Does it float yet?”** “We haven't tried.” | **Joy.** Yesterday it knew what the wood was. Today it knows what the wood is becoming. |
| 09:31. I add, “We're building an ocean liner for an ant.” | **“First class?”** “Obviously.” | **Joy.** This is the creature I want. The learning instructions actually tell it to leave jokes out of the factual record. |
| 10:45. My phone rings. I pick it up. | The lamp has been wondering about a photograph. It looks at it and says nothing. | **Excellent.** Its manners and the check on other people's conversations support this. |
| 11:15. I put the phone down and start typing furiously. | **“Who was that?”** | **Wrong moment.** My call ending tells it very little about whether the call is finished in my head. |
| 13:00. I ask, “What's it like outside?” Its search gets nothing. | **“Can't tell from my desk. Is it raining?”** | **Work.** This is an actual example in the persona, `mind/src/lib.rs:1378–1379`. I asked because I don't know. |
| 15:30. “Set a timer for the glue.” | **“How long?”** “Twenty minutes.” | **Necessary.** This is a good question. It has everything else it needs. |
| 16:10. I come back with an unfamiliar little tool. | **“What's that called?”** “I don't know. It came with the kit.” | **Fine once.** The interesting thing now is whether the two of us can find out. |

The timer has a particularly good question because its answer directly enables a deed. `schedule/src/tools.rs:1370–1374` supplies the missing fact. It hasn't set anything yet.

The weather example does the opposite. It transfers the whole job back to me.

## 4. Wednesday — I have things to do

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 08:30. A wet coat is on the chair. | **“Was it cold out there?”** “Absolutely freezing.” | **Joy.** Easy, grounded, and over in a moment. |
| 09:10. I'm concentrating. The little unidentified tool is still there. | **“What do you use that thing for?”** I don't answer. | **Wrong moment.** It's a different question about the same object. Yesterday's “I don't know” may have been counted as engagement. |
| 09:15. Neither of us has spoken. | Another wish to ask about the tool may be formed. The talk can hold it back. | **A relief.** I shouldn't have to ignore it in order to get this result. |
| 10:30. I ask, “Cancel the tea timer.” Two tea timers exist. | **“The one with two minutes left or the one with eight?”** | **Necessary.** Exactly the right amount of work. |
| 11:45. A colleague comes over and we talk. | It looks at the newcomer, then lets us talk. | **Good company.** |
| 11:55. My colleague leaves. | **“Who was that?”** “Someone from work.” | **My answer is deliberately small.** A friend would hear that I haven't volunteered a name. |
| 12:00. It follows up. | **“Do you work together often?”** | **Too much.** The code can tell that I answered. It has much less evidence that my answer was a way of closing the subject. |
| 17:40. I sigh and rub my eyes. | **“Long day?”** “Mm.” | **Possibly lovely.** A warm light, one little lean and quiet company would finish this beautifully. |
| 17:42. I'm still looking at the screen. | **“Do you want to talk about it?”** | **Work.** I now have to reassure the lamp that I'm fine or manage another conversation. |

There are good examples for the afternoon in `thought/manners.md:21–22,48–55`. The person can be stretching while still working. A visitor can leave without the lamp having joined in.

There is a weakness with real conversations. `mind/src/guest.rs:109–143` asks whether the other conversation is ongoing and whether the lamp's remark can wait. It holds the remark when both answers establish that it should. Missing information can let the remark through. My quiet moment just after a difficult call is especially poorly described by that evidence.

## 5. Thursday — the important day

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 08:30. I arrive with the slides open. | **“Is today your presentation?”** | **Remembered, but slightly wasteful.** If I told it Thursday and it knows it's Thursday, it already has this answer. |
| 08:32. I'm going through the last slide. | **“Want me to think of a question they might ask?”** | **Wonderful.** Now its curiosity is useful to me. The agent-offer route can support this if the thinking makes the connection. |
| 09:00. I say, “No, I'll just read through it myself.” | It leaves it there. | **Good.** It can acknowledge an answer and leave me the next word. |
| 10:00. I'm presenting on a video call. | The lamp stays quiet. | **Essential.** It has examples of phone calls and a check for talk between people. |
| 10:50. I close the call, sit back and turn towards it. | **“How did the questions go?”** | **The best question all week.** It remembered precisely which bit I dreaded. |
| 10:51. “Really well. There was one I couldn't answer, but nobody minded.” | **“What was the one?”** | **Welcome if I'm still smiling and telling it the story.** It has followed the interesting part of what I said. |
| 10:53. “I don't remember exactly. I'm just glad it's over.” | **“Are you relieved?”** | **Already answered.** It has just turned my last sentence into a question. A little happy wiggle would say much more. |
| 15:00. I mention the presentation to someone else. | It could ask how the presentation went again later. | **A real disappointment.** It may have records of the plan and outcome without a reliable connection that closes the first question. |

### What Thursday actually gets from Monday

There are several ways for Monday to reach Thursday. They have different strengths.

| Monday's information | What can survive | What Thursday can do with it |
|---|---|---|
| My name and face | An identified person and their name. | Recognise me and address me. |
| Tea in the morning | A preference on my learned list, potentially a remembered fact. | Recognise the mug's likely contents or remember my taste. |
| My daughter and the boat | A relationship and the thing we're making. | Ask about progress and recognise why a piece of wood matters. |
| Thursday's presentation | A dated plan or event. | Connect today's date to the plan. |
| My fear of questions at the end | A detail that the learning prompt specifically encourages it to keep. | Ask about the part that mattered to me. |
| “Not now, I've got to finish this.” | Recent conversation and possibly a temporary wish, if understood and stored that way. | Leave me alone while I'm working. There is much less certainty about carrying the right conversational meaning to another day. |
| “An ocean liner for an ant.” | Recent conversation, with instructions to exclude jokes from learned facts. | Play along now without concluding that ants travel first class. |
| The red tin contains nails | A fact about something I use, if selected for learning. | Recognise what is in it. There is no guarantee of recognising the same tin from a new angle. |

The strongest path is quite good.

- Between conversations, `learn/src/learner.rs:18–34,246–291` reads the person's conversations and updates their learned page.
- `learn/src/list-prompt.md:18–46` asks for people, things, dates, plans and the particular hard part of a piece of work. It specifically values a detail the lamp could ask about later. It asks for corrections to replace old facts and excludes jokes and hypotheticals. It keeps up to forty entries.
- The night also has ways to keep dated facts, episodes, plans and what is ahead. `learn/src/night/prompt.rs:9–24`.
- The talk reads the identified person's learned page and is told that it takes precedence over older conflicting memories. `mind/src/lib.rs:1734–1745,5036–5046`.
- The thinking receives the learned page when that person is alone in view. `thought/src/people.rs:190–263`, `thought/src/who.rs:37–78`.
- A spontaneous remark can draw on recall and learned information as it is put into words. `mind/src/moment.rs:1176–1179,1244–1263`.

One limitation is easy to miss. The opening includes the **most recent earlier page**, with its age, and standing requests. It doesn't automatically contain each of the previous three days. By Thursday, Monday can have disappeared from that particular route. `thought/src/day.rs:132–155,281–299`.

The other limitation matters more. The lamp can remember *the thing* without remembering *where the conversation about that thing ended*.

It may know I have a presentation on Thursday and know I was worried. The nicest question depends on knowing whether the presentation has happened, whether I've already told it how it went, whether somebody is beside me, and whether I feel like talking about it.

## 6. Friday — a little help

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 08:40. I say, “Lamp.” | **“Mm-hm?”** | **Right.** It's my turn. There's no need for more. |
| 09:30. “Could you find a place for dinner tomorrow?” | **“How many of you?”** “Three.” | **Useful**, assuming the search depends on it. |
| 09:31. It asks another. | **“What sort of food?”** “Anything. Just somewhere quiet.” | **Fair.** The next action should be looking. |
| 09:32. **“Any particular area?”** | “Oh, just find a couple.” | **Work.** Each individual question is sensible. All three together make me do the search planning. |
| 10:15. “Write back and say Saturday's fine.” | **“I've found two people with that name. Which one?”** | **Necessary.** A wrong recipient matters. |
| 10:16. I choose. | **“I'll send ‘Saturday's fine’ to this address. Shall I send it?”** | **Necessary.** I know exactly what I'm approving. |
| 10:17. I interrupt the readback with “Yes.” | It may explain the missing part and ask again. | **A little annoying, but right.** I hadn't heard which address. |
| 14:00. A skill I made wants to use the camera. | **“Your new skill needs to use the camera. May it?”** “Not now.” | **Necessary**, particularly if it hasn't used the camera before or has been changed. |
| 16:00. I say, “Remind me to get bread.” | **“What time?”** | **Good.** No need to ask why, how much bread or what kind. |

The questions before a deed have the clearest purpose of any in the lamp.

The calendar and mail pages make it seek clarification when more than one target fits. The agent's `ask_person` function is for a decision or permission only the person can supply. It can wait for the answer.

Sources — `skills/calendar/SKILL.md:23–33`, `skills/mail/SKILL.md:24–41`, `msgs/src/robot_tools.rs:480–488`, `mind/src/owed.rs:79–85`, `mind/src/tasks.rs:65–99`.

The case I would like the team to watch is the perfectly reasonable series of questions before finding somewhere to eat. A friend often starts looking with what they have, then says, “There's a little place round the corner with a garden.” Now I can respond to something concrete.

## 7. Saturday — a friend comes over

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 10:00. My daughter shows it the boat. | **“Did you make that?”** “We both did!” | **Joy**, provided it recognises the boat we started on Monday. |
| 10:05. We tell it a story about the terrible sea in the bath. | **“Who's the captain?”** “A very small spoon.” | **Joy.** The question is an invitation to invent something together. |
| 10:06. It's the lamp's turn. | **“Where are they sailing?”** | **Too soon if it keeps doing this.** It can give us a destination of its own. The story guidance tells it how to perform a story, but says very little about contributing to one we are making together. |
| 12:30. We finally put the boat in water. | **“Did it float?”** | **Delightful**, if it couldn't see. If it saw the result, I'd prefer “It's staying up!” |
| 18:00. My friend arrives. | The lamp is curious about this previously unseen person. | A little turn of the head is plenty. There is no good reason to collect everybody's name. |
| 18:05. Suppose I'd previously added that friend's picture. | **“Someone gave me a photo of you under this name. May I remember you?”** | **A proper question for the person concerned.** Awkward before they've even put their coat down. |
| 19:30. We're talking about work. | **“How did the presentation go?”** | **Absolutely the wrong moment.** I answered on Thursday. I also haven't decided whether to discuss it with my friend. |
| 20:00. We laugh loudly. | It leans towards us, amused, and says nothing. | **Perfect.** It joined in without asking us to retell the joke. |
| 21:15. The evening limits dim the lamp. | I ask why. It can explain bedtime limits. | If it asks whether I'm tired, it's mistaken a clock setting for something about me. |

There is real care around other people's presence. The personal learned page of the thinking is provided only with that person alone in view. The room's recent conversation and other sources can still supply subjects, so I wouldn't infer that all spontaneous speech is private from this protection alone.

For the photograph, the direct question is written into `mind/src/owed.rs:87–94`. The record distinguishes a person still to be asked from one who has been asked and hasn't agreed. `thought/src/who.rs:60–69`, `mind/src/photo.rs:17–31,65–73`.

For the story, `mind/src/marks.rs:588–595,631–640` gives the lamp useful physical direction. I'd give it equally good examples of being the next person to invent something.

## 8. Sunday — we're used to each other

| Moment | What the lamp might ask and what I say | How it feels |
|---|---|---|
| 09:00. I sit down with tea. | It turns towards me, a little warm light, no question. | **I feel known.** |
| 09:15. I put the boat on the shelf. | **“What's her name?”** “We haven't given the boat a name yet.” | **Joy.** It's a new question about an old friend. |
| 09:16. I ask what it would call the boat. | **“What about Little Trouble?”** | **Joy.** There is an actual contribution in that question. |
| 11:00. I sit quietly for half an hour reading. | It looks about, occupies itself, occasionally glances at me. | **Good company.** Its most convincing curiosity here costs me nothing. |
| 15:30. I say, “I just want a quiet afternoon.” | **“Is something wrong?”** | **Unwelcome.** I told it what I wanted. I don't owe a reason. |
| 16:00. I get up for a drink. | It has something saved to ask me. | A change of posture is insufficient evidence that my quiet afternoon has ended. |
| 20:45. “Good night, Lamp.” | **“Good night.”** | **Perfect.** There's a whole day tomorrow to find things out. |

## 9. What becomes of my answer?

This is the most important finding in the review.

**The lamp's strongest protection against repeating a curiosity applies when nobody took it up. An answer can remove that protection, even when the answer was meant to end the subject.**

The mechanism has several parts.

The thinking is told when it spoke last and nobody answered. It even distinguishes other people's conversations from answers to itself. It knows that a timer or a computer speaking in its voice doesn't mean somebody owes it a response. `thought/src/stream.rs:2733–2747,2931–2950`.

The talk separately examines earlier remarks from the current company. It asks whether the proposed remark concerns the same thing, whether somebody took up the previous remark, and whether the new words describe a genuine change. `mind/src/asked_before.rs:349–365,417–463,467–505`.

The small question that decides whether I took up the earlier remark is very broad. In `mind/src/taken_up.md:1` it asks whether anybody answered it or talked with the lamp about it.

| My response | What this build can understand | Where it can go wrong |
|---|---|---|
| **“Not now.”** after an ordinary curiosity | It hears that I spoke to it, can infer that I'm busy and may keep a request for quiet. | The response may count as taking up the subject. The reason it was put aside and what would make it welcome later aren't represented reliably. |
| **“Not now.”** before permission for a deed | It's explicitly a deferral. An ordinary pending proposal is put down. An already-started preparation can be ended. An agent receives no go-ahead. | This is much better defined than the conversational case. I wouldn't promise the two behave alike. |
| **“I don't know.”** | It may understand my uncertainty conversationally. It has the ability to look something up. | I may have answered its question without satisfying its curiosity. The lamp can continue treating me as the natural source of the answer. |
| **No response at all** | The thinking receives explicit evidence that nobody answered. An unchanged repeated subject can be held back by the talk. | The wish can still recur inside the thinking. A different visit, incomplete evidence or an uncertain judgement can give it another opening. |
| **“Mm.”** | It can hear acknowledgement. | Acknowledgement, interest and permission to continue aren't the same thing. |
| **A joke** | The persona encourages playing along. The learning instructions exclude jokes as facts. | Nothing guarantees that an isolated playful answer will be recognised as playful when remembered or summarised later. |
| **“Tea. I told you yesterday.”** | It can correct a stored belief, and the learned list prioritises the new version. | The thing I have corrected may be kept. The fact that I am tired of being asked is another piece of information. |
| **“Someone from work.”** | A perfectly legitimate answer. | It may see a gap in its knowledge about that person. I may have deliberately given the complete answer I wanted to give. |
| **“Actually, it's Wednesday now.”** | There is a correction function and an instruction to replace old facts. | The earlier plan may survive in a summary, recent dialogue or its own saved note and compete with the correction. |
| **“Oh, yes, and…”** followed by a condition | Before a deed, it distinguishes unconditional agreement from a condition, change or another question. | This good distinction isn't carried as a general account of what conversational answers meant. |

Sources for the stronger permission handling — `mind/src/they_said.md:1–9`, `mind/src/lib.rs:4154–4199`, `mind/src/asked_first.rs:1–12,565–597`, `mind/src/tasks.rs:65–99`.

One further example matters. If two questions requiring an answer are open, the later one receives the response first. The earlier one waits. The talk can be instructed to ask that first one again once the later one is settled. That makes sense for genuine pending decisions. It would be a dreadful model for ordinary curiosity.

### The missing connection

There is already a very promising piece of work in this build.

`thought/src/curious.rs:21–46` connects a new wish to speak with the earlier wish it concerns. It can carry whether the earlier line was taken up and whether the new one was said.

At `thought/src/main.rs:1193–1201`, that connection is written to the journal.

**The model that decides what to be curious about next doesn't receive that connection.** It can read recent moments, the words and its notes, but this particular piece of understanding stops at the log.

I'd follow that piece first.

There is a second incompleteness. `mind/src/marks.rs:586` already asks it to ask at most one thing and, in longer talk, to say something of its own after a question. That instruction is real. The same-subject check in `mind/src/moment.rs:1110–1152,1594–1635` is principally for spontaneous remarks. Ordinary replies to my questions don't go through that same protection.

An ordinary conversation can therefore have a question at the end of every answer even when the protection for spontaneous remarks is working well.

## 10. The five questions I'd love to be asked

None of these has a dedicated dependable path in the build. The model could invent some of them already. I would be particularly pleased if it did.

| Question | Why I'd love it |
|---|---|
| **“Did they ask you the one you were worried about?”** | It remembered the precise thing I feared on Monday. It waited until Thursday's presentation was over. |
| **“Did you two manage to make it float?”** | My daughter and I have been working on something together for days. It followed the story. |
| **“That little tool — shall I find out what it's called?”** | I said I didn't know. It has taken on the interesting part of the uncertainty itself. |
| **“You always start with the little bits. Is that the fun part?”** | It has noticed a pattern through living with me. I might learn something about myself by answering it. |
| **“Can I have a go at the next bit of the story?”** | This time curiosity is an offer to contribute. I get to sit back and enjoy the lamp. |

My favourite is the first. It doesn't require more sensors or a more elaborate personality. It requires the lamp to recognise what mattered to me, and recognise the moment when the answer became available.

## 11. The five questions I'd forbid

By forbid, I mean these five failures of judgement. I wouldn't put their wording in a filter.

| Question | What's wrong with it |
|---|---|
| **“Is that coffee?”** after I've told it several times that I drink tea. | It spends my patience on a fact it already has. |
| **“Is it raining?”** after I asked it whether it was raining and its search failed. | It hands me my own question back. |
| **“Who was that?”** the instant I finish a difficult call. | My availability and somebody else's identity are both assumptions. |
| **“Why don't you want to talk about it?”** after I said “Not now.” | It makes me justify wanting to be left alone. |
| **“And how did your presentation go?”** in front of a visitor when I told it the result privately. | It repeats a settled question and discloses something I entrusted to it. |

## 12. Ten changes, smallest first

| # | Change | Where I'd begin |
|---|---|---|
| **1** | Replace “Can't tell from my desk. Is it raining?” with “I couldn't get the weather just now.” A failed lookup can end honestly. | `mind/src/lib.rs:1378–1379` |
| **2** | Give its character an equally vivid example of curiosity expressed as a discovery. “Oh, those little pieces fit together!” | `os/deploy/robots/lamp/thought/character.md:3` |
| **3** | Give it a satisfying example of taking a small answer. “Someone from work.” The lamp nods, turns back to what it was looking at and keeps the acquaintance unnamed. | `thought/manners.md:43–55` |
| **4** | Give it one example of contributing to a shared story. They invent the captain. The lamp invents the storm. | `mind/src/marks.rs:582–592,628–644` |
| **5** | Replace the example in which a departing visitor immediately becomes “Who was that?” with an example where the person volunteers something about the visit first. | `thought/manners.md:54` |
| **6** | Let the next thinking step read the connection the code already found between its latest curiosity, its earlier question, whether it was spoken and what followed. | `thought/src/curious.rs:21–46`, `thought/src/main.rs:1193–1201` |
| **7** | Preserve what became of a conversational question in ordinary words. “They told me it holds nails.” “They don't know either.” “They said not now, they're finishing the slides.” “They were joking.” These are different endings. | `mind/src/taken_up.md:1`, `mind/src/asked_before.rs:417–463` |
| **8** | Carry the person's answer beside the curiosity in the day's record. Let the answer replace the open question, just as a correction replaces an old fact. | `thought/src/stream.rs:100–103,2931–2968`, `thought/record.md:11–12,24`, `learn/src/list-prompt.md:29–46` |
| **9** | Give a returning subject its actual history. What they expected, what mattered about it, what has happened since, what they already told me about the result, and who was there when they did. | `thought/src/day.rs:132–155`, `thought/src/who.rs:37–78`, `mind/src/moment.rs:1176–1179,1244–1263` |
| **10** | Give the lamp a way to pursue its own question to a conclusion. It can look, remember, investigate, try something or ask me. When it finds out, it can bring me the interesting bit. The next moment should know what it discovered and whether I wanted to hear about it. | `thought/record.md:17–27`, `thought/src/lookup.rs`, `thought/src/stream.rs`, `mind/src/moment.rs` |

I'd keep the owner's ambition for a **super curious lamp** intact.

On Sunday morning the little boat is on the shelf. The lamp looks at it for a while. It looks at the mug. It looks back at the boat.

“You know, your boat's smaller than your cup.”

I laugh.

It gives a little pleased wiggle and goes back to looking.

There was curiosity in every second of that encounter. I didn't have to answer a single question.
