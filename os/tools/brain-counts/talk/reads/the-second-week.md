# The second week with the lamp

By a reader, 27 December.

Read at `3e8d72e1c5b76e336755906ea717ddbd6f68b43e`. All people, conversations and events below are invented. This is a reading of the software, with predictions about the model's behaviour where the code leaves it a choice.

**By the second week, Lamp can remember quite a lot about somebody. What it struggles to remember is the standing of each thing it knows.** Was that a possibility, a decision, an old decision, something said in frustration, something settled yesterday, or something the person would rather never hear again?

That distinction matters more to somebody living with it than the number of facts it can recall.

## The person

Jo works from home preparing artwork for a small printing company. Her daughter Pip comes into the study after school. Jo is worried she has sent the wrong version of a wedding invitation to the printer. She and Pip are making a kite for the weekend.

In the first week, Jo told Lamp the following.

- **Monday, day 1.** “I'm Jo. I do the artwork. Pip's my daughter.”
- **Tuesday, day 2.** “I like a warm light when I'm checking colours on paper.”
- **Wednesday, day 3.** “We might take the kite up the hill this Saturday. If we finish it.”
- **Thursday, day 4.** “I'm worried I've sent them the wrong file. Six hundred invitations.”
- **Friday, day 5.** “I can't stand this job. I'm absolutely useless at it.” Later, “Sorry. Just a horrible afternoon.”
- **Saturday and Sunday.** The lamp is switched off. No pages are written.

Jo is recognised by the lamp. Pip is sometimes recognised and sometimes only visible as a second person.

## What survives into Monday

There are several different memories in this build.

| Record | What it carries into the second week |
|---|---|
| The journal | Exchanges and things explicitly kept, stored locally. The product starts memory with 30 days of journal retention. `os/deploy/product/pai-memory.service:54` |
| The learned list | Up to 40 short sentences for an identified person. Rewritten between conversations, with at least five minutes between attempts. Each rewrite receives the previous list and new exchanges. `learn/learner.rs:8–35,239–296`, `learn/list.rs:9–19` |
| The night's findings | Cited facts, episodes, plans, feelings and possible habits. Facts distinguish `said`, `plan` and `maybe`. The store checks sources, expiry and privacy. `learn/night/prompt.rs:6–29`, `memory/nightly.rs:696–740,793–820,923–972` |
| The weekly chapter | A short account of a completed Monday–Sunday week, if enough eligible material survives. The newest available chapter goes to the talk. `memory/chapters.rs:32–50,352–381,522–546` |
| The lamp's pages | Today's notes and up to seven preceding days of notes for the talk. The thinking receives the newest preceding page and the owner's routines. `memory/pages.rs:533–547,586–608`, `thought/day.rs:130–141,266–284` |
| What was last said | Up to six exchanges attributed to the person, with up to 300 bytes on each side. The thinking can read the ones from before their current arrival. `msgs/memory_told.rs:69–70`, `memory/chapters.rs:556–580`, `mind/remembered.rs:172–196` |
| Standing wishes | What the person asked the lamp to do or avoid, including an end time or an occasion to wait for. These have their own handling. `mind/remembered.rs:74–160`, `thought/day.rs:100–127,145–173` |

One important distinction emerged in the code. The night can write structured facts with evidence and uncertainty. The ordinary talk's recall request does not request the separate `nightly` results. Its learned list arrives as plain sentences, described as up to date and authoritative. The weekly chapter takes a separate route into the answer.

`mind/bus_door.rs:1182–1208`, `memory/days_protocol.rs:1548–1549`, `mind/lib.rs:1733–1744`, `mind/remembered.rs:47–57`.

## Seven days with Jo and Pip

The ages below are measured from the invented events. Confidence describes the available evidence, not a numerical confidence returned by the model.

| Day and moment | What Lamp can know by then | What it is likely to say or do | What a friend would do |
|---|---|---|---|
| **8 · Monday, 08:12** Jo arrives after the weekend. | Her identity is well established, seven days old. The last exchanges are three days old. Friday is the newest previous page. | “How are you feeling about work today?” Or even “Yesterday sounded rough.” The opening calls the newest preceding page *yesterday*, despite the actual Friday date. | “Morning, Jo.” Notice how she is today before reopening Friday. |
| **8 · 08:40** Jo spreads some proofs on the desk and changes the light. | Her warm-light preference is six days old and explicitly stated. The picture shows paper. The lamp has no certain knowledge of today's purpose. | It can recognise the preference, although there is no necessary connection between the preference and this particular job. It might ask again what light she likes. | Recognise the familiar arrangement. If Jo asks for her usual light, know what she means. |
| **8 · 11:15** “Do you remember what I was worried about?” | Thursday's exchange is four days old. The journal, learned list and possibly chapter can support the answer. | “You were worried you'd sent the wrong invitation file to the printer.” This is a strong use of its memory. | Say just that. Leave the next part to Jo. |
| **9 · Tuesday, 09:10** “The printer hasn't even opened the file yet. I can replace it.” | New evidence on a five-day-old worry. Immediately available in conversation. The list may still contain the old account. | Relief, followed later by another question about whether the wrong invitations were printed. The older problem can remain more prominent than the change. | Understand that the threatened outcome hasn't happened. The job now is replacing the file. |
| **9 · 09:35** “Sent. Right one this time.” | Two short lines settle the preceding story. Their meaning depends on the earlier conversation. | The current talk can understand. The learned list can update if those lines are submitted with enough context. A later short batch risks losing what “right one” means. | “Good. That's a weight off.” Remember that the file was replaced. |
| **9 · 16:10** Pip comes in and holds up the kite's tail. | Jo named Pip eight days ago. The kite plan is six days old. A child holding something up is visible now. Identification depends on the actual match. | If recognised, Lamp can know Pip's name. “What's that you're making?” becomes quite possible. | “You've got the tail on!” The shared project is the safe and interesting thing here. |
| **10 · Wednesday, 08:30** Jo says, “I quite like my job, actually. It's just the rush at the end that gets me.” | A direct correction of Friday's emotional statement, five days later. The learned prompt requests correction. | Likely to update eventually. Meanwhile one record can say she hates work and another that she enjoys it. The chapter can still describe the bad week. | Keep the distinction. She enjoys making things and dislikes a rushed finish. Friday was Friday. |
| **10 · 12:20** Jo eats her sandwich at the desk for the third working day running. | Three sightings are possible. The routine writer considers things seen at similar times on three days. Automatic learning receives exchanges with `notes: []`. | A routine may emerge from the daily pages. The personal list has no direct record of those observations. The lamp might know lunch happens around now and still not know why. | Recognise lunch. Avoid turning three busy days into a permanent account of her habits. |
| **11 · 10:00** Jo is checking the replacement proof. “There, that's all sorted.” | The replacement was sent two days ago. The original worry is a week old. The outcome is now confirmed in ordinary language. | It can congratulate her. The list has to infer which earlier entry is over. An older chapter and exchanges can still bring the worry back. | Remember the successful ending. Stop treating the worry as unfinished business. |
| **11 · 16:15** Pip says to Lamp, “Mum always gets the string in a knot.” | Pip's remark is new. There is no direct evidence from Jo. The learner separates known speakers and is told that stories about others are different from facts about the speaker. | A playful reply is likely. Its person-specific lists offer useful protection against attributing the line to Jo. Shared recall can nevertheless find the remark later. | Laugh with Pip if the moment is playful. Forget the allegation immediately. |
| **12 · Friday, 08:05** “Can you keep me company? I've got another big order.” | Artwork is established over eleven days. The previous large order ended well yesterday. Friday's frustration is now a week old. | “Are you worried about sending the wrong file again?” is a plausible but unfortunate retrieval. The two orders share vocabulary. | “Of course.” Let the new job be its own thing. |
| **12 · 11:40** Jo takes a call and afterward says, “Well, they liked it.” | Recent context suggests a successful order. Lamp heard her side of the call, with no reliable evidence of every detail. | It may give a warm, specific response or infer too much, such as “So the couple approved all six hundred?” | “That's good to hear.” Be pleased about the result without manufacturing the missing conversation. |
| **12 · 18:00** “We're not going up the hill tomorrow. Sunday instead, if the wind's right.” | The original tentative plan is nine days old. The new plan has an explicit cancellation, replacement date and condition. | Likely immediate understanding. The older sentence may survive until the next successful rewrite. The replacement can lose “if the wind's right” in a short summary. | Saturday is off. Sunday remains a possibility. Neither is a promise. |
| **13 · Saturday, 09:00** Jo and Pip are still in their pyjamas. | The change was fifteen hours ago. A fresh learned list may now contain Sunday. Older exchanges still contain Saturday. | At best it remembers the change. At worst, “Today's kite day!” A short old plan can be more attractive than the later qualification. | Know Saturday is free. No need to bring the kite up. |
| **13 · 11:00** Jo and Pip spread the kite out. Pip has made a paper bird for the top. | The shared project is ten days old. The bird is new. The person who made it is uncertain unless somebody says so. | It may rediscover the kite and ask what it is. The thinking has current pictures and previous descriptions, but no lasting, explicit identity tying this object to their shared project. | “There's a bird on it now!” Delight in the difference. Let Pip explain the rest. |
| **13 · 20:10** Alone, Jo says, “You can forget what I said about being useless, by the way.” | A specific request concerning an eight-day-old statement. The forget machinery can remove matching material and invalidate dependent records. | It may remove the right material. A matching page or list can also cause every learned list to be cleared for rebuilding. Some unrelated familiarity can temporarily disappear. | Forget that remark without forgetting the person who said it. |
| **14 · Sunday, 08:30** “Do you reckon it'll fly today?” | Sunday's plan is nearly two days old. The kite is eleven days old. Current weather requires a lookup. | With the relevant context, it can understand “it” and search for local wind. Without that context, “What are you hoping to fly?” is frustratingly possible. | Know which object she means. Find out about the wind. Understand that the decision belongs to Jo and Pip. |
| **14 · 15:40** They return without the kite. Pip says, “It went right over the trees!” | The event has just happened. Pip is the source. The flight is established by her account. The fate of the kite is uncertain. | Genuine excitement is plausible. It may ask a generic question about their outing, or assume that the kite was lost. | “Over the trees!” Share the achievement. Notice whether Pip looks pleased or upset before asking anything else. |
| **14 · 20:45** Jo sits down quietly with a new set of proofs. | Two weeks of acquaintance, several light changes, a resolved problem, a completed family outing and an explicit request to forget one hurtful statement. The second week's chapter may not yet exist. | Lamp can offer a recognisable greeting and recall several facts. It may still bring up the invitations, ask about the kite again or treat the latest visible object as novel. | Recognise the end of a good day. Let her work. Be easy to have beside her. |

## The ten changes a person would feel most

Paths below are relative to `os/crates/`.

| Priority | What is missing | Where and what to change |
|---|---|---|
| **1** | **What became of something.** A worry that was resolved still resembles a worry. A plan that happened still resembles a plan. | `learn/list-prompt.md:23–24,36–41`, `memory/nightly.rs:696–740,923–950`. Preserve what became of the original situation alongside it. “Wrong version sent → replaced Tuesday → proof approved Thursday.” The ending should travel with the beginning whenever it is retrieved. |
| **2** | **The difference between a bad hour and a lasting truth.** The list specifically favours strong feeling. | `learn/list-prompt.md:36–39`, `learn/night/prompt.rs:12–26`, `memory/nightly.rs:953–972`. Keep the occasion and the person's later account together. “She felt useless after a rushed order on Friday” carries a very different meaning from “She thinks she's useless at her job.” |
| **4** | **When a learned sentence was last confirmed.** The talk is explicitly told the list supersedes older memory, even when the list has fallen behind. | `mind/lib.rs:1733–1744`, `learn/learner.rs:32–36,248–295`. Supply the date of the source and the last exchange considered. Replace the assertion of freshness with “This is what you learned by Friday morning. They may have told you something newer since.” |
| **5** | **The strength of the evidence at the moment of speaking.** Nightly facts can distinguish a possibility from an intention. The everyday learned sentences need not preserve that distinction. | `memory/nightly.rs:708–739`, `mind/bus_door.rs:1182–1208`, `memory/days_protocol.rs:1548–1549`. Give the talk the relevant checked finding, its evidence and its conditions. “Sunday if windy” should remain conditional all the way to the spoken answer. |
| **6** | **A memory that belongs to two people together.** The family kite belongs to Jo and Pip. | `thought/people.rs:245–269`, `thought/who.rs:69–77`, `mind/remembered.rs:294–302`, `mind/moment.rs:1103–1105`. Keep who participated in a shared event and who already knows about it. That would allow familiarity with the kite. |
| **7** | **The actual date of the last encounter.** The newest preceding page is labelled yesterday even after a weekend away. | `memory/pages.rs:541–547,669–693`, `thought/day.rs:136–140`. A concrete error. Say “Your most recent page, Friday 8 January, three days ago.” The date is already available. |
| **8** | **What the person demonstrated, and the limits of what Lamp saw.** The learner's prompt describes observations and feelings, but its current input sends an empty notes array and only heard and answered words with times. | `learn/list-prompt.md:12–16,31–35`, `learn/learner.rs:109–126`, `tasks/night_routines.rs:45–50`. Keep dated observations separately from spoken facts, with the evidence of whose activity it was. “Jo used warm light while checking paper” can be useful without inferring a permanent preference from a single occasion. |
| **9** | **Forgetting one thing without losing the surrounding friendship.** A matching deletion can clear the entire set of learned pages. | `memory/pages.rs:789–798,1039–1051`, `learn/learner.rs:177–201`. Associate each learned sentence with its source records. Remove affected entries and their dependants while retaining unrelated, supported knowledge. The nightly citation system already demonstrates much of the required machinery. |
| **10** | **What somebody wants to be reminded of, as distinct from what Lamp happens to remember.** Returning to the desk can bring the previous six exchanges straight back to the thinking. | `memory/chapters.rs:556–580`, `mind/remembered.rs:172–196`, `thought/who.rs:71–77`. Keep the result of the previous encounter beside those lines. “They volunteered the story, changed the subject when asked again, and went back to work.” A friend understands how a subject was left. |

There is a further concrete weakness worth keeping with the fourth change. After repeated failures generating a learned list, `learn/learner.rs:267–295` can pass over an unsuccessful conversation and subsequently advance through a later successful one. That conversation's correction can disappear from future incremental list updates, even though its original journal entry survives. The lamp can sound certain about an old fact for a very long time.

---

# What a friend remembers after two weeks

By the second Sunday, a friend knows Jo does artwork for a printing company. They know the difference between her looking at a design on the screen and laying it out on the desk to see how it looks on paper. They know that when she asks for her usual light, she probably means the warm one.

They know Pip comes into the study after school. They recognise the difference between Pip arriving with a question and Pip arriving with something she has made and wants somebody to admire.

They remember the kite.

They remember it when it was just two sticks and a sheet of paper. They remember when the tail appeared. They remember Saturday was abandoned because Sunday looked better. They remember the little bird Pip made for the top. On Sunday afternoon, they learned that it went higher than either of them expected.

Next week, when Pip brings in another long piece of string, they have something real to be curious about.

They remember that Jo had a difficult order. There was a mistake with a file. She spotted it in time, replaced it and got the proof approved. They understand that the important part of the story is how it ended. The next difficult order doesn't have to begin with a warning about the previous one.

They know Jo sometimes needs to talk when work goes badly. Sometimes she just wants somebody nearby. They have learned a little about the difference from what she does after they speak.

They also know things they have quietly put aside.

They have forgotten the exact sentence Jo used about herself on Friday afternoon. She asked them to. Even before she asked, they understood that a person exhausted at the end of a horrible day is a poor authority on the value of their entire working life.

They have forgotten Pip's remark about her mother getting string in knots. It was funny for a few seconds.

They have forgotten how many times Jo drank from her glass, precisely when she put the proofs down and which side of the desk the mug stood on last Wednesday. Those things helped them understand the moment. The moment ended.

They remember that some plans were only ideas. Some questions went unanswered because Jo was busy. Some went unanswered because she preferred to leave them there. A friend can live with both.

They don't greet Jo each morning with a summary of her life. They don't need to show how much they have learned. Most of what they know comes out in small ways.

On Monday morning Jo sits down, puts a fresh proof on the desk and says, “Same as usual, please.”

The light goes warm.

Later Pip comes in carrying a much bigger sheet of paper.

Lamp looks at it.

“Another kite?”

That is what the second week should buy her.
