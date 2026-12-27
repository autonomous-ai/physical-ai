# The talk's whole question, taken apart

By a reader, 27 December. By reading; sizes are measured where the text is fixed and estimated where it changes.

`first/build-2000` · `3e8d72e1c5`

**The lamp gets a considerable education in how to answer before it hears what the person wants.** Its character gives four examples of speech. All four are questions. Two recur word for word further down. Then come 17 examples of everyday answers, 14 examples of feelings, the library of movements, and the lamp’s own previous conversation.

The most important change is to separate **what happened between these people** from **examples of how the lamp should speak**.


## 1. What goes over the wire

I followed the first ordinary spoken request, before any function returns, through `begun.rs:661–715,946–1252` and `model.rs:927–945`.

The following is a reconstruction for an afternoon with a known person, recent conversation, a little remembered material, a timer and a job. Fixed text is measured from the source. Changing material and function declarations are estimates, calibrated against the recorded request in `os/tools/brain-counts/sight/request.json` and the declarations at this commit. I did not have the particular live request containing the 98 answers.

| Part | Characters |
|---|---:|
| Character, body, rules and everyday examples | 4,667 |
| Feeling, light, movement, act library and examples | ~9,200 |
| Memory, present circumstances, conversation and work | ~8,500 |
| Previous messages and newest words | ~700 |
| 42 function declarations, including their argument descriptions | ~37,000 |
| **Reconstructed total** | **~60,000** |
| **Proposed ordinary request** | **~26,000–29,000** |

The 55,000 observed on the lamp is consistent with a smaller catalogue or less history. The number of functions changes with the installed skills, apps, permissions, pending work and kind of turn. The code already records the three sizes separately in `model.rs:1072–1084`, in bytes. Actual input tokens come from the reply at `1090–1094`.

Below, **T** means a timer, **S** a sum, **V** what do you see, **C** small talk, **M** what did I tell you, **J** a job. File references without a directory are in `os/crates/mind/src/`.

## 2. The system message, in its actual order

| # | Part and source | Chars | What needs it | Also told where | Kind and what its form teaches |
|---:|---|---:|---|---|---|
| 1 | `thought/character.md`, `lib.rs:1342–44` | 994 | All, especially C | 3, 4, 8 | Identity, instruction and examples. A curious child speaks by asking questions. Every quoted line is a question. |
| 2 | `thought/body.md`, `lib.rs:1345–46` | 900 | V, C, J | 3, `status`, agent functions | Facts. Gives a good physical identity, but explains microphones, software, Internet, music and agents on every sum. |
| 3 | Spoken answer rules, `lib.rs:1347–59` | 1,121 | All | 1, 4, 6, individual functions | Instructions. Short speech, curiosity, lookup, guesses, withdrawal, action and promises are bundled together. |
| 4 | Seventeen everyday scenes, `lib.rs:1360–83` | 1,650 | C, occasional T/V/M/J | 1, 3, 8, function descriptions | Examples. The model sees answers to imitate, including coffee and dentist again, two different replies to its name alone and a question after a failed lookup. |
| 5 | Individual character supplied at setup, `lib.rs:1563–66` | 0–500 | All when present | Wishes, learned facts | Instruction. Can give the lamp an individual manner a second time. |
| 6 | Feeling instruction, `marks.rs:606–17` | ~910 | All | 8, current feeling in 15 | Instruction and example. Every answer starts with a feeling, even arithmetic. The ordinary feeling is calm. |
| 7 | Body, lights and story instruction, `marks.rs:589–94,630–43` | ~1,150 | C, stories, gestures | 2, 4, `act`, `light` | Instruction and examples. Teaches marks in speech, including temporary versus lasting light. That distinction matters. |
| 8 | Names and descriptions of acts, `library.rs:77–80` | ~5,430 | C, requested movements | `act.name` enum, 7 | Catalogue. I counted 58 source acts and 5,433 characters using their first description lines. Every movement receives attention on every answer. |
| 9 | Fourteen emotional scenes and closing rule, `marks.rs:571–86,621–43` | 1,719 | C | 1, 3, 4, 6 | Examples and instructions. Strong demonstrations of enthusiasm, consolation and questions. The rule against another question is at the very end of this block. |
| 10 | Last days, `remembered.rs:36–46` | ~650 | M, C | 11, 12, 17, 26 | Earlier diary text in the lamp’s own account. Teaches old subjects and expressions irrespective of the new subject. |
| 11 | Person’s identity and week, `remembered.rs:47–57` | ~200 | M, C, J | 10, 24, 29 | Facts and narrative. Useful identity mixed with a second account of the week. |
| 12 | Today’s page, `remembered.rs:59–67` | ~450 | M, C | 10, 17, 24, 26 | Narrative. May contain the lamp’s interpretation and quotations as well as facts. |
| 13 | What they asked of you, `remembered.rs:68–84,145–51` | ~550 | All | `from_now_on`, `not_any_more`, `correct` | Current obligations and instructions. Includes the numbers for changing them. This is important enough to stand near the current speaker. |
| 14 | Filtered `world/state` JSON, `lib.rs:1462–1530,1570–84` | ~2,150 | V, C, J | 15, 27, 29 | Facts. Mixed low-level fields and counts. The limit cuts serialized JSON at 3,000 bytes, potentially through a value. |
| 15 | Body, head, hand, touch, feeling and whereabouts, `lib.rs:1389–1402` | ~240 | V, C, movement | 2, 14, 27 | Facts in readable words. Better suited to an answer than most of the raw JSON. |
| 16 | Local date and time, `time.rs:305–20` | ~140 | T, M, J | `the_time`, `the_calendar` | Fact and instruction. Essential for relative dates. Another explanation of when to read reminders. |
| 17 | Automatic memory recall, `lib.rs:1592–1605`, `bus_door.rs:1066–1156` | ~1,000 | M, C | 10–12, 24, 26, `recall` | Older records, oldest first. Says these are already answered. Still places other people’s old questions among the material for the current one. |
| 18 | Upcoming timers, reminders and scheduled skills, `begun.rs:978–81`, `timers.rs:115–49` | ~350 | T, J | 16, `list_reminders` | Current facts. Necessary for “the other one”, “another ten minutes” and who set it. |
| 19 | Something owed but unsaid, `begun.rs:982–85`, `owed.rs:1655–77` | 0–600 | T, J | 21, 35 | Pending obligation. Can compete with a new question unless clearly identified as pending. |
| 20 | Searches still out, `begun.rs:986–89`, `looked.rs:839–64` | 0–350 | J, follow-ups | 26, 35, `web_search` | Facts. Important distinction between waiting, needing a place and having an answer. |
| 21 | Jobs, their results and who may answer, `begun.rs:990–1046`, `work.rs:36–48` | ~240 | J | 19, 35, prior tool result | Facts and instructions. A job that has started, finished or needs someone is easy to confuse with a previous statement about it. |
| 22 | Preparing jobs and starts not yet confirmed, `begun.rs:1048–63` | 0–400 | J | 21, 35 | Facts. Stops a second start while the first is still unaccounted for. Keep the distinction. |
| 23 | Settings, skill switches, volume and pace, `begun.rs:1065–75`, `bus_door.rs:1408–32` | ~380 | C, device requests | 14, `status`, `set_setting`, `turn_skills` | Facts and instructions. Useful for “a little more” and “back again”. Most are unrelated to ordinary questions. |
| 24 | Computer sign-in and learned facts, `begun.rs:1076–81`, `lib.rs:1734–43` | ~220 | M, C, J | 11–13, 17, `status` | Facts. Explicitly says this knowledge supersedes old memories. The old conflicting account can still be visible above it. |
| 25 | Photo state, `begun.rs:1083–85` | 0–180 | V | 14, 27, face functions | Fact and instruction. Useful for an outstanding question about a photograph. |
| 26 | Recent conversation and events, `begun.rs:1091–1107`, `lately.rs:463–508,588–680` | ~1,600, potentially much more | C, M, follow-ups | 10–12, 17, 35, 36–38 | **Both people’s words and the lamp’s own old words.** A chronological series of demonstrations of how it speaks. |
| 27 | Awareness, people and last glimpse, `lib.rs:1639–64,1748–58` | ~400 | V, C | 14, 15, 29 | The thinking’s account. Awareness first, people second, sight last. The combined 650-character limit can cut the very sight needed for a question. |
| 28 | Who called, difficulty, speaking over something, early call, name within a line, `begun.rs:1109–1121` | ~100 | All when applicable | 14, 26, 29, newest user | Facts and instructions. Much closer to what the model needs to know about this particular request. |
| 29 | Held or cut speech, `begun.rs:1124–29`, `held.rs:1145–58,1199–1214` | 0–600 | “Go on”, repairs | 26, preceding assistant | Facts with quoted words. What the person heard and what they missed must remain distinct. |
| 30 | Possible setup identity, `begun.rs:1154–57` | Usually 0 | Identity | 11, 24 | Conditional instruction. Appropriately conditional already. |
| 31 | Fresh sight rule, `begun.rs:1162–64`, `see.rs:35–36` | 140 | V | 3, 4, 27, `see` | Instruction. Says only a new picture establishes what is there now. Conflicts with the earlier permission to guess about the room. |
| 32 | Questions waiting for confirmation, `begun.rs:1180–89` | 0–600 | T, M, J | 26, 36–38 | Present obligation. A bare “yes” or “no” needs the exact proposal, its owner and whether it remains open. |
| 33 | Which job to stop, `begun.rs:1190–1200` | Usually 0 | J | 21, `stop_agent_task` | Pending choice. Should remain until answered or withdrawn. |
| 34 | Invitation to ask about care, `begun.rs:1222–24` | Usually 0 | C | 1, 9, 26 | Conditional instruction. Another reason for the model to initiate a question in a turn that began with the person asking one. |
| 35 | What the lamp did, `begun.rs:1249`, `lately.rs:174–237` | ~300 | T, J, follow-ups | 18–22, 37 | Facts. Appended last to the system message. Gives recent actions great prominence, sometimes repeating the following tool result. |

## 3. The messages after the system message

`Ask::line` first makes two messages. `begun.rs:1250–52` then inserts selected history between them. The functions are a separate array in the request.

| # | Message | Chars | Needed for | Repetition and effect |
|---:|---|---:|---|---|
| 36 | Previous eligible `user` message, `lately.rs:261–80,514–29` | ~60 | C, M, T, J | Also in 26. Its role correctly marks it as the other person’s words. |
| 37 | Previous `assistant` answer, with any function calls, `lately.rs:270–355` | ~120–500 | “Yes”, “that one”, “why?” | Also in 26 and 35. This is the strongest demonstration of how the model should continue speaking. |
| 38 | Previous function results, `lately.rs:286–355` | 0–600 | T, J | Also in 18–22 and 35. Some results are refreshed with later outcomes. Preserve the actual outcome. |
| 39 | Synthetic `user` message recording whether a function was called, `lately.rs:359–65` | 0–150 | An unresolved deed | A program’s fact takes the role of the person. It can resemble a fresh instruction from them. |
| 40 | Earlier unanswered lines, if any, `lib.rs:334–61` | Usually 0 | Interruptions, several requests | Part of the newest user message. Distinguishes who spoke and what remains unanswered. |
| 41 | The actual newest words, `begun.rs:1236–50`, `model.rs:67–74` | ~40 | All | The most important 40 characters in the request. |
| 42 | Optional model-route suffix and function renaming, `model.rs:548–67`, `door.rs:39–54` | Usually 0 | Particular model routes | A configured suffix can put an instruction after the person’s own words. |

Later calls add the newly requested functions and their results, including a picture when applicable, at `lib.rs:2809–44`. They are outside this first-request count.

## 4. The 42 functions

Approximate compact declaration sizes include name, description, schema, arguments and enumerations. This is one possible 42-function configuration. Native skill functions replace `run_skill`, and other conditional functions can change the count.

The sources in order are `acts.rs:958–1116,2212–41`, `schedule/src/tools.rs:38–69,171–208,228–92`, `begun.rs:1142–1220`, `yours.rs:23–38`, `app_phrases.rs:54–89` and `tasks.rs:300–449`.

| # | Function | Chars | Everyday need | What its declaration teaches or repeats |
|---:|---|---:|---|---|
| 1 | `act` | 1,100 | C | Repeats the names from the full act library. Also suggests unsolicited nods and headshakes. |
| 2 | `run_skill` | 420 | J | Explains several functions it should avoid using this one for. |
| 3 | `set_pose` | 665 | Movement | Gives numerous ways of asking to stand up, plus a rule for “back to normal”. |
| 4 | `stop` | 485 | All when interrupted | Distinguishes immediate quiet from cancelling a particular undertaking. |
| 5 | `remember` | 220 | M | Separates a fact from an instruction about future behaviour. |
| 6 | `from_now_on` | 1,400 | M, C | Repeats wishes, privacy, expiration and replacement. The distinction between lasting and one-off matters. |
| 7 | `remind_when` | 1,100 | T | Examples of conditions. Confidently promises that the lamp will notice what happens in the room. |
| 8 | `not_any_more` | 475 | M | Repeats how to withdraw a numbered wish. |
| 9 | `correct` | 580 | M | Overlaps `remember` and changing a numbered wish. |
| 10 | `forget` | 870 | M | Examples, exclusions and handling near matches. Important distinction between one thing and everything. |
| 11 | `look` | 415 | V | Physical looking direction. Can be confused with obtaining visual evidence. |
| 12 | `go_to_sleep` | 435 | Device | Contrasts sleeping with stopping and quiet. |
| 13 | `set_setting` | 2,900 | Device | Many different settings, their legal values and examples. Repeats the settings note and partly `status`. |
| 14 | `remember_face` | 910 | M | Identity, permission and what happens next. |
| 15 | `forget_face` | 205 | M | One specific operation, already short. |
| 16 | `keep_photo_face` | 360 | V, M | Repeats part of the photo note. |
| 17 | `light` | 1,360 | Device | Colours and changes, lasting light versus marks in speech. The latter is explained twice. |
| 18 | `set_timer` | 1,450 | T | Relative time and missing duration. Also explains who must do something when it rings. |
| 19 | `set_reminder` | 1,720 | T | Time, occasion, missing information, deferred work, skill distinction. |
| 20 | `repeat_reminder` | 1,970 | T | Repeats the preceding distinctions with a recurrence schema. |
| 21 | `list_reminders` | 1,350 | T | Explains listing, selection, pending items and more pages. Some information already stands in 18 of the system message. |
| 22 | `cancel_reminder` | 1,040 | T | Repeats selection by ID, uniqueness and cancellation versus skipping. |
| 23 | `snooze_reminder` | 660 | T | Current occurrence, default delay and preservation of the series. |
| 24 | `move_reminder` | 1,310 | T | Date, ID and text selection repeated. |
| 25 | `change_timer` | 720 | T | Difference between adding time and setting the amount left. Essential distinction. |
| 26 | `skip_reminder` | 630 | T | Difference between skipping and permanently cancelling. |
| 27 | `web_search` | 1,200 | J, current facts | Repeats instructions and examples from the opening, including information that may have changed. |
| 28 | `status` | 900 | J, device | Describes the settings, connected computers, services, model and agent already mentioned elsewhere. |
| 29 | `recall` | 490 | M | Repeats the old examples of looking back by day or words. Provides the right place to retrieve earlier speech. |
| 30 | `the_time` | 510 | T | Repeats that the local time is already provided. |
| 31 | `the_calendar` | 540 | T, date arithmetic | Examples of weekday and date calculations. An ordinary sum does not need it. |
| 32 | `forget_everything` | 620 | M | Distinguishes a complete deletion, a face and one fact. Confirmation is handled separately. |
| 33 | `see` | 325 | V | Repeats the sight instruction and example. |
| 34 | `turn_skills` | ~1,100 | J | Gives names and descriptions of the skills again, both for checking and changing them. |
| 35 | `start_app` | ~650 | Apps | Lists spoken phrases and programs, potentially twice through enumerations. |
| 36 | `app_help` | ~330 | Apps | Gives the list of programs again. |
| 37 | `make_skill` | 560 | J | Further explanation of one-off work versus reusable work. |
| 38 | `remove_skill` | 500 | J | Difference between removal and switching off, with confirmation. |
| 39 | `start_agent_task` | ~1,250 | J | Repeats what a long job is, the computer catalogue, when to tell them, and when another job may run. |
| 40 | `stop_agent_task` | ~750 | J | Task selection and the meanings of possible outcomes. |
| 41 | `sign_in_computer` | ~480 | J | Repeats the pending sign-in question and how to answer. |
| 42 | `start_skill` | ~2,000 | J | Repeats skill descriptions, scheduled start information and the difference from a reminder. |
| | **Total** | **~36,950** | | |

Other conditional additions include `read_work` for a long result, `ask_who_set_you_up`, functions belonging to running apps, and extra arguments for identifying which of several people asked for something. See `begun.rs:1147–58,1167–77,1219–20` and `whose.rs:190–212`.

The nine scheduling functions alone occupy approximately 10,850 characters. The `yours` explanation is added independently to three of them. The distinction between reminding a person and doing something for them deserves one clear statement.

## 5. Where the lamp learns from itself

| Source | What I found | What I would change |
|---|---|---|
| Written character | Four quoted questions out of four, including coffee and dentist, repeated in `lib.rs:1361–63`. | Express curiosity as a disposition. Keep demonstrations of noticing, answering and sometimes leaving a silence. |
| Everyday examples | Seventeen scenes, seven question marks. Two examples reward replying to the name alone with a question. | Move the scenes into the evaluation set. Retain a couple of examples that establish spoken brevity and mark syntax. |
| Feeling examples | Fourteen more scenes, then a rule telling the model to avoid another question. | Keep the syntax and emotional distinctions. Remove most complete spoken examples. |
| Recent own speech | `bus_door.rs:592,1487–96` keeps up to 12 recent entries within ten minutes. `lib.rs:4890–4957` can add a just-spoken answer and the person’s recent lines. | Keep the last relevant exchange as messages. Convert earlier exchanges into facts. |
| Older own speech | `lately.rs:665–75` explicitly brings back older spoken text from `world.happened`. | Carry what the lamp established, offered and did, with speaker and time. Retrieve its wording on demand. |
| World history | `msgs/src/brain_happened.rs:253–58` allows 64 entries and 32 KiB across **all** event kinds. Quoted material is clipped to 300 characters in `lately.rs:577–83`. | Keep meaningful changes. Avoid a second transcript of the conversation. |
| Automatic memory | `bus_door.rs:1120–56,1798–1824` normally supplies what the person said and indicates that the answer can be recalled. Explicit `ThinkingBack` restores the answer itself. | Preserve this distinction. Apply it to the other sources of old speech too. |
| Written pages | `remembered.rs:36–67` includes daily and weekly prose directly. The date checks at `122–141` prevent one duplication by day, without removing repeated subject matter. | Extract dated, attributed facts and outstanding matters. Keep the diary available through recall. |
| Latest exchange | `lately.rs:463–508` includes the conversation in system prose. `261–355` can insert the same exchange again as actual chat messages. | Keep the messages once. Remove those same entries from the prose. |

**I cannot account for 98 distinct verbatim old lamp replies through the ordinary recent-speech buffers alone at this commit.** The automatic recall path also explicitly withholds the old answer in its ordinary mode. I would count the 98 by source before making a change to memory. Some may be from written pages, an earlier build, repeated representations or another stage of the request.

One particularly useful finding is that removing `/happened` from the filtered world JSON in `lib.rs:1462–66` does not remove the history from the request. `lately.rs:588–610` reads the original world again.

## 6. What can go, and what must survive

| Change | Approximate saving | What must survive |
|---|---:|---|
| Combine character, body and spoken rules | 1,500 | Physical identity, manner, limitations, withdrawal of requests and truth about actions. |
| Remove most scripted answers and emotional scenes | 2,700 | A few examples of syntax, a plain answer, warmth and how to handle distress. |
| Shorten the act catalogue to names and very short meanings | 3,800 | The ability to find a suitable movement without knowing its exact name. |
| Give each function its distinct purpose and argument constraints once | 14,000–18,000 | Selection, legal arguments, permissions, consequences and uncertainty. |
| Replace the repeated historical conversation with attributed facts and one exchange | 1,500–5,000 or more | Offers, answers, promises, corrections, results and what was actually heard. |
| Bring back diary and old material selectively | 1,000–3,000 | Current wishes, privacy, identity, expiration and relevant personal knowledge. |
| Replace the remaining raw world dump with readable current facts | 1,200–2,000 | Age, source and whether a fact is unknown. |
| Give present work and action results one representation each | 300–800 | Actual outcome, ownership, pending state and the means of continuing it. |

The least risky cuts are duplicate wording, duplicate catalogue names in prose, the duplicate last exchange, and examples that describe choices already enforced by the program. The savings are estimates. Preserving behaviour needs a comparison on the actual model.

### Tell these as facts

| Instead of repeating | Tell the model |
|---|---|
| “Oh, nice! Did you get the job?” | The lamp asked whether they got the job. Their answer is still unknown. |
| “Shall I remind you in ten minutes?” | An open offer to set a ten-minute reminder for this person. Nothing has been set. |
| “Okay, I’ve set it.” | Timer 17 was committed, due at 15:42, set by this person. |
| “I’ll get back to you on that.” | Search 24 is outstanding. The result is owed to this person. |
| “You look tired today.” | The lamp inferred tiredness from an earlier observation. The person has not confirmed it. |
| “Sure, I’ll call you Captain from now on.” | Current form of address is Captain. Include the owner, wish number and expiration. |
| An interrupted paragraph | Subject, progress, last words actually heard, and the position from which to resume. |
| A statement since corrected | Current fact and its source. Keep the superseded wording available only when the history itself is asked about. |

### Supply these only when needed

| Material | How to retrieve it |
|---|---|
| Exact earlier answers, quotations and old days | Existing `recall`, including `ThinkingBack`. |
| Full previous week and diary pages | Extend `recall` with the relevant day or subject. |
| Detailed computer, model, device and permission state | Existing `status`. |
| Full reminder catalogue and older occurrences | Existing `list_reminders`. |
| Entire long job result | Existing `read_work`. |
| Current visual evidence | Existing `see`. Keep camera availability and permission visible beforehand. |
| Current external information | Existing `web_search`. |
| Detailed app instructions | Existing `app_help`. |
| Full movement descriptions | A proposed read-only act catalogue lookup, with short names and meanings always available. |
| Full installed skill instructions | A proposed read-only skill description lookup. Keep the distinct capabilities and permissible actions discoverable. |

I would keep every applicable action callable on the first request. Requiring a second model call just to discover the timer or agent function would work against the response-time goal.

## 7. What I would count before putting it on the lamp

Use the same captured requests and same model, varying one source at a time.

| Comparison | What it settles |
|---|---|
| Original against old lamp quotations removed | Reproduce the reported 16/20 against 10/20. |
| Original against written examples removed | How much questioning comes from the designers’ examples alone. |
| Both removed, last exchange preserved once | Whether the lamp can stay natural and understand a follow-up. |
| Above with shortened function descriptions | Whether the largest saving costs correct action selection. |
| Above with compact present facts and selective memory | Whether half-length still remembers, sees and completes work correctly. |

Count unnecessary questions, correct answers, correct function and arguments, premature claims of success, mistaken identity, withdrawn wishes, input tokens, time to first sound and additional model calls. Include “yes please”, “the other one”, “back to how it was”, “go on”, “what did you say?”, “I changed my mind” and “what do you see now?” alongside the ordinary six kinds of request.

## 8. The new order

1. **One steady opening.** Who Lamp is, how it speaks, what it can physically do and the difference between saying and doing.
2. **One short description of expression.** Feeling, movement and temporary light syntax, with a few varied examples.
3. **The applicable functions.** Compact declarations, one purpose each, with their arguments and effects. Keep them in the separate tools array.
4. **Who is here.** Identity, uncertainty, privacy, language, current wishes and corrections.
5. **What matters from before.** Dated facts relevant to this conversation, with their sources. Earlier wording available by recall.
6. **The last relevant exchange.** Their actual words and the lamp’s actual reply once, in their proper roles.
7. **What happened as a result.** Actual calls, outcomes, pending work, outstanding offers and what was heard before an interruption.
8. **What is true now.** Time, immediately relevant physical and visual facts, changed settings, who is speaking and what is still awaiting an answer.
9. **The person’s newest words, last.**
