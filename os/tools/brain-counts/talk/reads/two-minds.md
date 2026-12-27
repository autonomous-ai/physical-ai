# Two minds, one lamp

*A reading of a139c0655e (27 Dec 2026), by one of our two code readers; nothing was run.*

`first/build-2000e` · `a139c0655e` · Reading only, no edits.

**The two minds share observations, but they do not consistently share responsibility.** Each knows quite a lot about what the other has seen and said. Neither has a complete account of what the other has undertaken, what remains unfinished, and who must finish it.

This matters most between deciding to do something and actually doing it. That is where the reminder, the story and the wake-up call can go wrong.

All file references below are relative to `os/crates/`, with `src/` and `.rs` omitted.

## 1. What each knows about the other

| Fact | Who writes it | Who reads it | How late, and what is missing |
|---|---|---|---|
| Somebody is speaking | `pai-hear`, `hearing/turn` and `hearing/line` | Talk through `mind/call/run:1254–1359`. Thinking through `thought/main:992,1153–1187` and world | Both can begin before the person's intention has been settled. |
| The person addressed the lamp | Talk's judge, `call/verdict` | `thought/main:1187–1192`, `thought/stream:630–655,1934–1978` | Thinking takes the first or settled positive verdict on its next pass. Its running model request may have begun without it. |
| Talk has taken a line | `mind/lib:2048–2060,2361`, `talk/state.answers`, `at_it` | `world/signals:514–535`, `thought/stream:150–177` | Indirectly through `world/state`. Missing before Talk actually takes the line, even when it has already begun drafting. |
| What Talk is saying | `mind/lib:2073–2089,3323–3329`, `talk/state.said` | Same world path, `thought/stream:165–177` | This is text sent to the speech pipeline. It can be ahead of what the person heard. |
| Talk made a decision | `mind/lib:2513–2535,3313–3317`, `mind/decision` | `thought/main:1196–1214` | `msgs/brain_v3:2339–2341` counts words **or an action** as a model answer. It does not establish that either succeeded. |
| What actually sounded | `speak/serve:895–939`, `voice/line`, `robot/outcome` | Both minds. Thinking at `thought/main:1223–1266`, `thought/stream:3772–3790` | Available at the end of speech. A cut needs its separate heard count matched by ask ID. |
| Thinking is attending to something | `thought/back:26–63`, `mind/state` | `world/signals:480–488,625–635`, `mind/lib:1660–1692` | Talk gets a description and its age. It receives no complete list of pending intentions. |
| Why Thinking made a move | `thought/stream:4196–4236`, `mind/state.chose` | `mind/lately:837–841` | Joined through the completed action's cause. Useful for explaining an action afterwards. |
| The arm, voice or light has a turn | `pai-act`, `act/now` | `thought/main:749–764`, Talk's senses | A turn is visible once the actor knows it. Earlier model requests remain invisible. |
| What an action came to | `pai-act`, `act/progress`, and the actor's `robot/outcome` | `thought/main:1223–1236`, `mind/lib:3834–3891` | After dispatch. Thinking uses its own list of request IDs to reconstruct what happened. |
| A question remains open | `mind/lib:2499–2511`, `mind/asked_first:740–774`, `talk/state.waits_for` | `world/signals:646`, `thought/stream:3019–3026` | A separate model judgment runs after the answer. There is an interval during which neither the open question nor its closure is visible. |
| A promised search is under way | `mind/looked:377–396`, `talk/state.looking` | `world/signals:639–645`, `thought/stream:245–261` | Thinking learns what Talk is looking up. The reverse path is different and less complete. |
| Work has begun or ended | `pai-tasks`, `tasks/progress` | `mind/owed:1908–2009`, `thought/main:766–772`, `thought/stream:2357–2401` | Both read the same work, but maintain separate lists of starts and outstanding announcements. |
| A reminder is due | `pai-schedule`, `schedule/due` | Talk directly at `mind/owed:2462–2488`. Thinking through `world/signals:264–271` | Thinking receives the oldest notice through the world. The text it is given omits the occurrence identity and delivery progress. |
| A first wake-up call succeeded | `mind/owed:2321–2335`, `talk/state.rang` | `world/view:1664–1670`, `thought/stream:451–460` | Requires a completed audible call. World removes it on subsequent movement or speech. |
| Something was forgotten | `pai-memory`, `memory/forgot`, `memory/forgot_one` | Talk's memory handling and `thought/main:1270–1339` | Thinking throws away the current generation and reconstructs its conversation. It also loses unrelated context. |

### How late is late?

| Boundary | Code |
|---|---|
| Thinking's bus loop | 50 ms sleep per pass, `thought/main:39,1116–1119`. |
| Thinking's ordinary model step | Up to 10 seconds, `thought/stream:49,3738`. |
| New information during a step | Sets `pending` at `thought/stream:3996–4003`. The current step can still complete and issue actions. |
| Next thinking step | Can start immediately after completion, `thought/stream:4342–4365`. |
| Both minds' published state | On change and a one-second refresh. The declared lifetime is three seconds, `msgs/brain_thought:553–555,760–762`. |
| World publication | On meaningful change or a one-second heartbeat, `world/view:2339–2353`, `world/lib:679`. |
| Thinking asking Talk to speak | `pai-act` grants three seconds for wording and a further 1.5 seconds for the answer, `act/lib:89–91,2918–2919`. |
| Talk checking an unresolved line before speaking for Thinking | Reserves two seconds for wording, polls the verdict every 50 ms, `mind/moment:534,608–641`. |

The most consequential delay is the running model step. A fact can reach Thinking in 50 ms and still arrive too late for the decision being made.

## 2. Everything both can do

The intended division is documented in `os/docs/brain-v3.md:13–26` and `os/deploy/robots/lamp/thought/README.md:33`. The following is what the executable paths allow.

| What | Talk today | Thinking today | Intended owner and what a person meets |
|---|---|---|---|
| **Answer a person** | Takes the line, drafts, answers and acts. `mind/begun:365–469`, `mind/aloud:966–1015` | Independently reads the line and decides whether it was for the lamp. `thought/stream:4641–4739` | **Talk.** A settled positive verdict suppresses much of Thinking's answer. A late verdict can leave a second proposal. |
| **Speak without being asked** | Words an impulse or a proposed remark. `mind/moment:697–845,917–1212` | Chooses a remark and sends `act/request`. `thought/stream:4470–4558` | **Thinking chooses, Talk words.** This separation works when the proposal has a clear origin. |
| **Repair a missing answer** | Checks whether a previous answer was silent or lost. `mind/moment:558–609` | Can send a talk about a heard line, which Talk can convert into an answer. `thought/stream:4721–4729`, `mind/moment:1045–1065` | **Talk.** A repair can otherwise compete with the original answer still arriving. |
| **Ask a question back** | As part of a reply, offer or required confirmation. `mind/asked_first:208–369`, `mind/lib:2423–2430` | As a curious remark, with its own reading of what remains interesting. `thought/stream:2764–2935` | **Talk** during an exchange. **Thinking** when starting an independent conversation. A person can receive another question before answering the first. |
| **Take up a yes or no** | Keeps the offer and verifies what the response belongs to. `mind/asked_first:265–369`, `mind/begun:732–816` | Sees waiting-for text and earlier speech. `thought/stream:3019–3026` | **Talk.** Thinking must not independently interpret consent. |
| **Set a timer** | Has schedule tools. `mind/acts:1642–1681,2229–2236` | Has an executable `timer` action. `thought/record:228`, `act/lib:781–819,2968–2981` | **Talk for a person's request.** Thinking can also originate a timer. Actor suppression uses recent calls and labels. |
| **Set a dated or repeating reminder** | Schedule tools and their arguments. `mind/acts:129,1642–1681,2229–2236` | No equivalent general schedule-management tool in its normal record. It sees routines and timers. `thought/stream:367–381,2769–2772` | **Talk**, persisted by Schedule. Thinking should not recreate a reminder from its history. |
| **Tell a due reminder** | Maintains the outstanding occurrence, includes it in answers or announces it separately. `mind/owed:1642–1727,1785–1836` | Told that its voice will handle it. Still has a general talk action. `thought/stream:373–381,4470–4500` | **Talk.** The same reminder can be covered in an answer and offered again separately. |
| **Wake somebody again** | Records first delivery and validates the repeat. `mind/owed:2321–2335`, `mind/moment:941–958,1398–1427` | Decides whether to request `wake_again`. `thought/stream:2750–2760,3664–3682,4083–4098` | **Talk** should own the outstanding wake-up obligation. Thinking and World provide the evidence that somebody stirred. |
| **Remember to say something when an event happens** | Stores the one-time wish through `remind_when`. `mind/acts:912–933,1514–1578` | Detects the event, asks for speech, then removes the wish. `thought/stream:3234–3374`, `thought/main:1500–1513` | **Thinking detects the event. Talk owns its delivery. Memory owns completion.** Today a lost outcome can leave an outstanding wish waiting. |
| **Start an ordinary agent job** | `start_agent_task`, handover and confirmation. `mind/tasks:404–475,1113–1165,1660–1758` | Converts an unqualified task into an offer. `thought/record:466–495,516–548` | **Talk** owns requested work and approval. Thinking may offer. This is a good boundary already. |
| **Start a named skill** | `start_skill` and skill selection. `mind/tasks:498–549`, `mind/lib:3751–3765` | Both an action in a normal step and a separate skill-fit decision. `thought/stream:3375–3469,3499–3612,4253–4272` | **Talk** for an explicit request, **Thinking** for an unsolicited opportunity. Skill execution belongs to the skill runner. Three decisions can name the same skill. |
| **Tell somebody how a job ended** | Reads progress and creates an outstanding result. `mind/owed:1908–2009,2498–2525` | Sees the status and is told that its voice will announce it. `thought/stream:264–349` | **Talk.** A skill or task result should have one delivery identity, including when the person asks for progress. |
| **Search** | Searches for a person and keeps unfinished searches. `mind/lib:3625–3632`, `mind/looked:323–396` | Searches from curiosity and keeps its own results. `thought/lookup:151–168,262–311` | **Talk** owns requested searches. **Thinking** may investigate its own questions. Two searches on the same subject can run independently. |
| **Tell a search result** | Words promised findings and can read Thinking's retained pages. `mind/moment:1167–1183`, `mind/looked:738–831` | Proposes a remark carrying a lookup ID. `thought/stream:4076–4083`, `thought/lookup:208–224` | **Talk** owns the announcement. The lookup ID is a useful existing example of an explicit handover. |
| **Move or perform an act** | Direct function or speech mark. `mind/acts:1427–1439`, `mind/marks:212–213` | Direct act, look, or moves packaged with its remark. `thought/record:195–218,502–548` | **Talk** owns requested movement. **Thinking** owns spontaneous expression. **Act** decides the physical turn. Two sequential gestures can still express the same thought. |
| **Change the light** | Direct setting or a mark during speech. `mind/acts:1642–1681`, `mind/marks:213` | Temporary light or light packaged with speech. `thought/stream:4548–4558`, `thought/record:520–544` | **Talk** owns a person's chosen setting. Thinking may express itself temporarily. `act/turns:2957–2967` already refuses some unowned permanent changes. |
| **Look at something** | Requests a current picture or turns the head. `mind/lib:3503–3509,3632–3650`, `mind/see:58–98` | Receives pictures continually and can request a turn of the head. `thought/main:1467–1474,1703–1705`, `thought/record:195` | **Talk** owns an explicitly requested inspection. Thinking provides observations. A previously described picture can be mistaken for what was just requested. |
| **Remember something** | Saves a person's explicit facts, corrections and wishes. `mind/acts:1459–1578` | Writes observations and memorable moments. `thought/record:177–193`, `act/lib:3044–3048` | **Memory** owns the stored fact. Talk owns what somebody told it. Thinking owns what it observed. Both accounts can describe the same event differently. |
| **Forget** | Calls memory services and clears conversational state. `mind/acts:1596–1626`, `mind/lib:2477–2480` | Receives forget events, clears history, pictures, searches and outstanding proposals. `thought/main:1270–1339` | **Memory** owns the deletion. Both minds must respect the same revision. A selective deletion can currently discard unrelated pending thinking. |
| **Notice somebody arriving** | Receives people and world information. Can include a greeting in an outstanding announcement. `mind/lib:1660–1689`, `mind/owed:802–839,1261–1405` | Reads `world/events`, may keep a greeting until somebody turns. `thought/main:1121–1138`, `thought/stream:2507–2546` | **World** owns arrival. **Thinking** owns an ordinary greeting. An announcement that already greeted the person must settle that greeting too. |
| **Continue or end a story** | Keeps the unsaid portion, answers `[go_on]` and knows when to let it go. `mind/held:297–306,952–964,1173–1181`, `mind/lib:3162–3171` | Sees the story, cut, heard portion and subsequent events. Can propose more speech. `thought/stream:2580–2598,4470–4500` | **Talk.** Thinking knows the content without knowing that a continuation is reserved for Talk. A person can get a newly invented continuation. |
| **Stop speaking or acting** | Ends the answering turn and withdraws requests. `mind/aloud:1440–1467`, `mind/acts:2127–2164` | Takes stop events and cuts the current thinking step. `thought/main:1217–1220`, `thought/stream:2267–2282` | **Gate and Act** own the stop. Both minds should discard work belonging to the stopped exchange. |

## 3. The three cases from this week

### A. The reminder told twice

There is a complete path to this failure within Talk itself.

| Order | What happens | Code |
|---:|---|---|
| 1 | Schedule publishes an outstanding occurrence. Talk names it using store, item and delivery. | `mind/owed:372–377,1785–1817` |
| 2 | A person speaks while it is due. Talk includes the outstanding reminder in the answer request and remembers which line might cover it. | `mind/begun:985`, `mind/owed:1668–1727` |
| 3 | That answer plays. Talk records the words heard and the outstanding items associated with them. | `mind/aloud:1015`, `mind/owed:1642–1665` |
| 4 | The separate announcement is considered again. A small model is asked whether the person already received it. | `mind/owed:1516–1569` |
| 5 | An error returns `false`. A missed deadline also fails to produce `Ok(true)`. | `mind/owed:1545–1556`, `mind/moment:1085,1171–1185` |
| 6 | The separate announcement can proceed, even though the ordinary answer already told the person. | `mind/owed:2346–2395` |
| 7 | Schedule is finally acknowledged using its occurrence and request ID. | `mind/owed:2413–2428` |

Thinking receives a generic statement that the voice will handle the reminder. It does not acquire the schedule occurrence as its own obligation. It can nevertheless suggest an ordinary remark about the subject.

**Smallest mend:** carry the schedule occurrence on the spoken clause that delivers it. When that clause is heard, settle that occurrence once. A missing semantic judgment must leave delivery unknown instead of authorizing another announcement.

### B. The story continued by the other mind

Talk has a genuine continuation mechanism. Its held answer contains the remaining words. A person asking it to continue can receive those words from the point where it stopped.

Thinking receives a different representation.

- `thought/stream:710–728` keeps text, cut, ask and a coarse indication of who spoke.
- `thought/stream:2580–2598` reconstructs the heard and unheard portions.
- `thought/stream:2764–2935` gives the model the conversation and recent circumstances.
- `thought/stream:4703–4739` removes actions it recognizes as belonging to an addressed line.
- A subsequent independent remark can still request speech through `act/turns:2384–2392` and `mind/moment:320–362`.

There is no corresponding transfer of Talk's saved continuation, its ownership or its disposition. `mind/held:952–964` consumes the actual rest locally.

That explains how Thinking can see a story break and take it as an invitation to say more. By the time Talk words the new proposal, it is a new moment.

**Smallest mend:** publish the paused answer's identity, whether its remaining words are held, and whether it is waiting for the person, resumed, stopped or finished. Thinking can react with body and light, but cannot originate a continuation of that answer.

### C. The wake-up call left to “my voice”

This is the clearest division of one responsibility between two programs.

| Order | Who | Code |
|---:|---|---|
| 1 | Talk successfully delivers the first wake-up call and creates `rang`. | `mind/owed:2321–2335` |
| 2 | World passes it on only while nobody has visibly stirred or spoken since. | `world/signals:638–648`, `world/view:1664–1670` |
| 3 | Thinking checks the exact time of the last speech, absence of an answer and absence of another pending call. | `thought/stream:2726–2760` |
| 4 | Thinking is told it **can** request `wake_again`. | `thought/stream:3664–3682` |
| 5 | If chosen, Thinking sets `called_again_us` before publishing the action. | `thought/stream:4083–4098` |
| 6 | Act recognizes a specially authorized wake-up request. | `msgs/brain_thought:1123–1139` |
| 7 | Talk verifies the original receipt again. | `mind/moment:941–958` |
| 8 | Talk consumes its own `rang` before checking the final words and submitting them for speech. | `mind/moment:1398–1427,1644–1652,1692–1742` |

There are two independent ways for a second call to disappear.

1. Thinking can decide that its voice will take care of the matter. Talk has no independent request to repeat it.
2. Thinking can issue the request, mark its attempt spent, and then lose the action. Talk can also consume its receipt before successful playback.

The existing tests at `mind/owed:2933–3011` cover a successful repeat, movement during wording, an ordinary reminder and an unheard first call. The additional case needed is a valid repeat that is refused or lost before any sound.

**Smallest mend:** keep one outstanding wake-up occurrence in Talk. World contributes evidence of waking. Talk decides whether another call is needed and settles it on audible completion, explicit cancellation or evidence that the person is awake. Thinking no longer owns the repeat request.

These are code paths consistent with the three reported incidents. A recorded run would distinguish the exact path taken on each occasion.

## 4. One owner for each responsibility

| Responsibility | One owner | What the others supply |
|---|---|---|
| What was heard | Hear | Sound samples, speaker observations |
| Who is present, looking, arriving or stirring | World | The senses and their timestamps |
| Whether a line was for the lamp | Talk's call judge | Words, name, people and preceding exchange |
| Answering a person | Talk | Thinking's observations |
| Starting an unsolicited conversation | Thinking | World and Talk's outstanding commitments |
| Wording a lamp utterance | Talk | The originating purpose and relevant facts |
| Taking up an answer or consent | Talk | The exact outstanding question |
| Holding, continuing or ending a story | Talk | Speak's heard count and the person's next line |
| Requested timer or reminder | Schedule | Talk translates and submits the request |
| Delivering a reminder or waking somebody | Talk | Schedule's occurrence and World's response evidence |
| Detecting a requested future event | Thinking | The stored condition and current world |
| Recording and withdrawing personal facts | Memory | Talk's explicit requests and Thinking's observations |
| Starting work requested by a person | Talk | Tasks owns execution and status |
| Choosing an unsolicited skill | Thinking | Enabled skills, eligibility and existing work |
| Executing a skill | Skills or Tasks, according to its registered kind | Exactly one accepted invocation |
| Reporting a job or promised search | Talk | The executor's result and delivery identity |
| Investigating something independently | Thinking | Search results and observations |
| Requested movement or illumination | Talk | Act arbitrates and the device confirms |
| Spontaneous expression | Thinking | Act arbitrates against existing commitments |
| Stopping an output | Gate and its designated actuator | A shared cancellation identity |

## 5. Ten places where I would change the code first

| # | What the person notices | Where responsibility is split | Smallest change |
|---:|---|---|---|
| 1 | **The reminder comes twice.** | `mind/owed:1516–1569,1642–1727`, `mind/moment:1182` | Hand over the occurrence ID on the actual spoken clause and settle it from playback. |
| 2 | **The lamp fails to wake them again.** | `thought/stream:3664–3682,4083–4098`, `mind/moment:1644–1742` | Take the repeat decision out of Thinking. Give Talk the outstanding wake-up occurrence until completion. |
| 3 | **The other mind continues the story.** | `mind/held:952–964`, `thought/stream:2580–2598,4703–4739` | Publish the held continuation's ID, owner and state. Reserve continuation for Talk. |
| 4 | **The lamp speaks into a conversation it is already answering.** | `thought/stream:3996–4045,4703–4739`, `mind/moment:608–641` | Carry the originating line through every related proposal. Recheck its final ownership before dispatch. |
| 5 | **The lamp assumes it answered when it only decided to act.** | `msgs/brain_v3:2339–2341`, `thought/main:1203–1214`, `mind/lib:3323–3329` | Distinguish accepted, written, audible, completed and failed. Use the existing execution outcomes for the last three. |
| 6 | **It sets an extra timer, or refuses a legitimate second one.** | `thought/record:228`, `act/lib:81–84,3335–3408` | Remove independent creation of personal timers from Thinking. Deduplicate requested timers by the originating request and occurrence, rather than label and recent conversation. |
| 7 | **The same skill starts twice.** | `mind/tasks:498–549`, `thought/stream:3499–3612,4253–4272`, `tasks/engine:2605–2616` | Have the skill runner accept one identity for the opportunity or request. A new generated request ID alone cannot distinguish a retry from a genuinely new job. |
| 8 | **It asks something else while waiting for the person's answer.** | `mind/lib:2499–2511`, `mind/asked_first:740–774`, `thought/stream:3019–3026` | Publish that a question has been asked as soon as it is delivered, with the person and question ID. Let the later judgment refine it. |
| 9 | **It greets somebody twice or repeats a finding.** | `thought/stream:2507–2546,4076–4083`, `mind/moment:409–439`, `mind/owed:1261–1405` | Carry the arrival or finding identity into the speech receipt. Cancel the corresponding retained proposal when another utterance covers it. |
| 10 | **It forgets unrelated things when asked to forget one fact.** | `thought/main:1270–1339`, `thought/stream:2086–2136,2180–2192` | Hand over the forgotten fact and its dependencies. Invalidate affected drafts, pictures and notes while preserving unrelated obligations. Keep full clearing for a full forget. |

**The one change I would make across all ten:** give every outstanding exchange or deed an identity, one owner, the fact that started it, and its last confirmed outcome. Both minds may read those facts. Only the owner may continue, repeat or settle that undertaking. The lamp already carries most of the necessary IDs and receipts. What is missing is their continuity from the first decision to the last thing the person actually hears or sees.
