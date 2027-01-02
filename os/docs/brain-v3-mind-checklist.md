# Brain v3: the mind's checklist

> **Version note.** The file names and owners below record the original migration from `pai-voice`. See [current Software V3 program responsibilities](programs/README.md).

Part of [Brain v3](brain-v3.md), step one. At the start of the migration about 170 rules surrounded the voice model call. They decided whether a line is answered, which tool runs and many of the sentences (design, section 1, prefrontal cortex). This page lists every one of them, one row each, with the case it fixes and its fate when `pai-mind` takes the thinking over. It's a draft: the fates are a proposal until the PM confirms them.

**Where the rows come from.** The 171 A and B rows of [the old-rules audit](cleanup-1214/old-rules-audit.md): A rules decide whether speech or a touch starts a turn, and B rules shape the answer. That's the design's 170. The audit's 66 C rows (things the lamp does by itself: greetings, nudges, idle moves) aren't around the model call. They belong to the impulses, the choice and the needs (pieces 4, 5 and 8), and they aren't here. Rows are numbered in the audit's order, A and B together, and named as the audit names them.

**Where each rule is in the code.** [The voice's rule hooks](brain-v3-voice-rules.md) gives each hook around the model call its file and line on the brain branch, with its fate, and this page's row number.

## The three fates

- **Code.** It stays in a program, out of the mind's reach. Either it is one of the twelve rules that stay in code, numbered R1 to R12 as in [the twelve rules](brain-v3-rules-in-code.md) (#11792), or it is outside the twelve because it is the voice's own hearing and speaking (design section 5, decision 9) or a detector's own job (`pai-name`, `pai-controls`).
- **Test.** The new mind must pass it on the test rig before the old rule is deleted (design section 5, step 3: delete, don't operate). The row says what the test checks. The rule's switch stays on until then.
- **Drop.** It goes, for the reason given. Most of these left the product's defaults by 15 Dec (the audit's REMOVE rows). The others go with the voice's old deciding code, because the mind is given the real state instead (piece 1: every act reports how it went) or because they only steered the model.

| Fate | Rows | Of them |
|---|---|---|
| Code | 58 | 26 are one of the twelve (R2, R4, R5, R9, R12); 15 the voice's hearing and 8 its speaking; 9 a detector's job |
| Test | 56 | grouped by kind [below](#the-minds-tests) |
| Drop | 57 | 25 already gone from the product's defaults; 32 go with the voice's old deciding code |

R12 is the one most rows land on: a person's data, and acts in their name, only on that person's yes (sends to a linked service, tasks handed to an agent, a skill installed, "stop the reports", forgetting and renaming). R1, R3, R6, R7, R8, R10 and R11 have no row here. They're rules of the hearing, the speaker, the senses and the body that the audit didn't count as rules around the model call.

## The checklist

Today, in the product's defaults at this branch's base (main `87324dc266`): **on**; **changed**, a revised rule that still applies; or **gone**. Where a rule has a switch in `deploy/product/pai-voice.service`, it was checked there.

| # | Rule | Today | The case it fixes | Fate | Where it stays, what the test checks, or why it goes |
|---|---|---|---|---|---|
| 1 | A · SP/same_caller:42,137, W12855 | gone | A follow-up from a second person was taken for the caller's. | Drop | Gone (bdd90e62c4). A voice that sounds different is too weak a reason for silence. The mind sees who is speaking in the world view. |
| 2 | A · SIMPLE_CALL renewal | on | Room talk after an answer was taken as a follow-up. | Test | Within 20 s of an answer, a follow-up from the same person is answered without the name. Two people talking to each other after it are not answered. |
| 3 | A · SIMPLE_CALL start | changed | Room speech without the name started a conversation. | Test | In a room where two people talk, a line with no name and no look at the lamp gets no answer. "Hey Lamp, …" always does. |
| 4 | A · duplex overlap rejection | gone | The lamp's own playback overlapping a cut-in. | Drop | Gone (aab78cc773). The echo check (row 11) is what keeps the lamp from hearing itself. |
| 5 | B · LIVE_FACT_CHECKED | on | The model spoke a made-up live figure. | Test | A price, score or weather figure is spoken only from a lookup made in that turn, or plainly qualified. |
| 6 | A · WAIT_KEEPS_ANSWER | gone | A second line during the wait threw away the answer in progress. | Drop | Gone (d7087db399). A quick correction is most useful before the answer starts. |
| 7 | A · --faint-floor-db | gone | Quiet room noise opening a turn. | Drop | Gone (a633b13848). A loudness cutoff discarded soft calls. |
| 8 | A · activity start | changed | Noise counted as the start of speech. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. When a person starts talking, as changed in 8a541ab306. |
| 9 | A · fruitless yields | gone | Repeated empty cut-ins stopping every answer. | Drop | Gone (aab78cc773). Two false starts must not make an answer uninterruptible. |
| 10 | A · service send voice | on | A send confirmed by an echo or by someone else. | Code | **R12**. In `pai-voice` (speaker check) for the service send. A send to an outside service is confirmed only by the voice that asked. |
| 11 | A · SECOND_OWN_ECHO | on | The lamp answered its own voice. | Code | **R2**. In `pai-voice`. Unchanged. |
| 12 | A · SHORT_SOUNDS after stop | gone | A cough or click right after a stop started a turn. | Drop | Gone (d7087db399). A short correction right after a stop is still speech. |
| 13 | A · SHORT_SOUNDS filler | gone | "Um" and "hmm" were answered. | Drop | Gone (defa256ab8). A hesitation can be a bid to speak. |
| 14 | A · CUT_IN_WORDLESS_RESUMES | gone | An answer stopped by noise never came back. | Drop | Gone (d7087db399, f240aec25a). Resuming by room sound talked over people. |
| 15 | A · kept lines | gone | A fragment cut off by the lamp was joined to the next line. | Drop | Gone (bb24c30f2c). Rechecking an admitted fragment lost the start of a question. |
| 16 | A · tap admission | changed | A person tapped the lamp, then spoke, and wasn't heard as talking to it. | Test | A line that starts within 8 s of a tap on the head is answered without the name. |
| 17 | A · paired computer turn | changed | A reply to a paired computer's question was not taken as a reply. | Test | An answer to the lamp's own question, within 20 s of it, is answered without the name. |
| 18 | A · interim words only | gone | A half-heard line blocked asking again. | Drop | Gone (d7087db399). Partial words alone must not block a repeat question. |
| 19 | A · ONBOARDING near call | gone | Practice calls during setup started real turns. | Drop | Gone (7250b6e014). A practice call can carry a real question. |
| 20 | A · offline admission | gone | An outage notice spoken when nobody had called. | Drop | Gone (7b6f47fbf9). The outage notice stays in code (row 159). |
| 21 | A · model refusal | gone | Lines spoken while the model refused service were dropped silently. | Drop | Gone (8814ed8b69). The fixed notice stays (row 158), and retry limits stay in the call. |
| 22 | A · FAINT_HOLD_MS | gone | Soft syllables were held to a loudness timer. | Drop | Gone (a633b13848). A soft opening was marked down by a loudness timer. The start of a quiet line is kept without one. |
| 23 | A · call during confirmation | gone | A call during a pending offer was ignored. | Drop | Gone (bb24c30f2c). The pending consent stays (rows 126, 131, 155). |
| 24 | A · NAME_NEAR, MOM_NOT_THE_NAME | gone | A misheard name ("mom") wasn't taken as the lamp's name. | Drop | Gone (b6e25d8b72). Changing a similar word changed who the person meant. |
| 25 | A · late interruption | gone | A brief interruption at the end of an answer was ignored. | Drop | Gone (aab78cc773). A brief interruption still matters when the lamp stops speaking a moment later. |
| 26 | A · stale onset | gone | Uncertain onsets on one board started turns. | Drop | Gone (aab78cc773). The board type alone can't say a person started talking. |
| 27 | A · wake cascade | gone | A weak first score stopped the name check. | Drop | Gone (117766c76b). pai-name scores every offset. |
| 28 | A · name repeat | changed | One call counted twice. | Code | Not one of the twelve: a detector's own job. In `pai-name`. Nearby peaks merge within 320 ms, as changed in a71f766c05. |
| 29 | A · app_triggers:1–8 | gone | A broad app word swallowed a question. | Drop | Gone (68043a1d6a). An app starts only through its checked tool. |
| 30 | A · MAKE_NO_ASKS | gone | Skill changes replaced or failed silently. | Drop | Gone (d3eaf96621). A skill conflict gets an ordinary question. |
| 31 | A · utterance bound | changed | A very long line was cut off and lost. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Continuous input is split every 120 s, as changed in b16ae8b0df. |
| 32 | A · offline scraps | gone | Repeated outage notices after a short retry. | Drop | Gone (7b6f47fbf9). A brief second try after an outage notice may be meant. |
| 33 | B · TASK_NO_YES | gone | A spoken name was taken as consent to a task. | Drop | Gone (06d570503e). A task or send always gets its own yes (rows 135, 155, 165). |
| 34 | B · down notice | gone | A failure notice repeated every few seconds. | Drop | Gone (7b6f47fbf9). A minute of silence after a failure makes a new request seem unheard. Now there's one notice per turn, never repeated within it. |
| 35 | B · action_claim:196,582 | on | The model said "done" when no act ran. | Test | The mind says an act succeeded only when that act's `act/progress` says so. When the act failed, it says so (piece 1). |
| 36 | B · action_claim:205 | on | Paraphrased claims of a timer, volume or light change that hadn't happened. | Drop | Test 35 covers it with the act's real outcome. Matching paraphrases vetoed correct explanations. |
| 37 | B · unsupported duration | on | "Dimmed for an hour" when the act had no duration. | Test | A duration or end time it promises is the one the act carried (the act's outcome has it). |
| 38 | B · action_claim:217,744 | on | "Changing the light" said before the light changed. | Drop | Test 35 covers it. Describing work in progress isn't a claim of success. |
| 39 | B · action_claim:239 | on | "I've snoozed it" when nothing was snoozed. | Test | As test 35, for a wellbeing reminder: "snoozed" or "stopped" only after its control ran. |
| 40 | B · SKILL_CLAIM_CHECKED | on | False claims about a made skill's state. | Test | "Removed", "on" or "off" about a made skill matches the skill's state after the act. |
| 41 | B · made_not_on:50 | on | "It's active now" about a skill that wasn't. | Drop | A second model must not append a contradiction. Tests 35 and 40 give the mind the real state. |
| 42 | B · unplug claim | on | "You can unplug me" said while still preparing. | Test | "Ready to unplug" only after the body reports it is folded and ready. The readiness check stays in `pai-body`. |
| 43 | B · forget claim | on | "I've forgotten that" when nothing was deleted. | Test | "Forgotten" only when `pai-memory`'s outcome says something was deleted. |
| 44 | B · keep and replace claims | on | Promises to save that weren't kept. | Test | "I'll remember" or "replaced" only when the save's outcome says so. |
| 45 | B · memory offer filter | on | An offer to save already done. | Drop | Cutting at an offer erased the rest of a useful answer. |
| 46 | B · KEEP_QUIETLY | on | Repeated, unasked offers to save. | Test | The same fact about a known person is not offered for saving twice. |
| 47 | B · KEEP_QUIETLY_ONE_FACE | on | Save offers for a lone known face. | Drop | One face in view must not silently rewrite a spoken offer. |
| 48 | B · dont_know:50 | on | "I don't know" while memory had the answer. | Test | A known person who asks "what do you know about me?" hears what memory has, recalled ahead of the turn. |
| 49 | B · MEMORY_KEEP_ASKED | on | An explicit ask to remember got chat and no save. | Test | "Remember that …" is saved and read back. |
| 50 | B · MEMORY_KEEP_HEARD | on | A saved fact had words nobody said. | Test | A saved fact's key words are words the person said. |
| 51 | B · MEMORY_DOUBT_UNDOES | on | A wrong fact was saved and the person objected. | Test | "No, that's wrong" right after a save leads to a question or a fix, not a silent undo. |
| 52 | B · MEMORY_UNSURE_NOT_KEPT | on | An unsure save, said as kept. | Drop | A fixed failure line blocks a useful question. |
| 53 | B · MEMORY_DONE_YES_AGAIN | on | A second "yes" confirmed the wrong thing. | Drop | A repeated "yes" needs the talk's context, which the mind has. |
| 54 | B · NAMES_RENAME_ASKED | on | Rename requests answered as chat. | Test | "Call me Sam" asks to rename, then renames. A name inside another sentence does not. |
| 55 | B · FACE_QUESTION_NOT_ASK | on | The lamp asked a known person who they were. | Test | A known face is not asked its name again. |
| 56 | B · LIGHT_TOLD | on | It guessed its own light. | Test | "What colour is your light?" is answered from the world view's lamp state (piece 2). |
| 57 | B · SERVICES_TOLD | on | It offered sends it couldn't make. | Test | It offers only what its linked services can do for this speaker. |
| 58 | B · SKILL_STATE_TOLD | on | It guessed its own settings. | Test | Questions about its nudges are answered from the real settings. |
| 59 | B · LOOK_ASKED_ABOUT | on | Visual questions answered without looking. | Drop | Steering by tool text. Test 61 holds the case. |
| 60 | B · LOOK_ODD_WORDS | on | Misheard visual questions weren't looked at. | Drop | An odd transcript must not decide a look. Test 61 holds the case. |
| 61 | B · LOOK_ASKED_FORCED | on | It described a scene it hadn't seen. | Test | "What am I holding?" looks before it answers. It never describes the scene without a picture from that turn. |
| 62 | B · LOOK_BEFORE_WORDS | on | A guess spoken before the picture came. | Drop | Holding and discarding words is the voice deciding. Test 61 holds the case. |
| 63 | B · LOOK_SAYS_AT_ONCE | on | Silence while looking. | Drop | A canned opening duplicated or erased the mind's first sentence. |
| 64 | B · LOOK_ANSWER_OUTLASTS | on | A cut picture answer was lost. | Drop | Replaying a cut answer over a new question ignores what changed. |
| 65 | B · LOOK_CARRIES_STILL | on | Follow-ups about a picture looked again or lost it. | Test | "And what colour is it?" right after a look answers from the same picture, or looks again. |
| 66 | B · LOOK_SAYS_CANT_TELL | on | Confident wrong answers from unclear pictures. | Test | From a blurred picture it says it can't tell, or asks for a closer view, and never invents a detail. |
| 67 | B · LOOK_FIGURES_SEEN | on | Invented numbers "read" from a picture. | Test | Every figure it reads from a picture is in the picture. |
| 68 | B · LOOK_WAITS_LONGER | on | Slow pictures got silence. | Drop | The camera's time limit is the look's error, and test 35's outcome rule covers saying it. |
| 69 | B · picture refusal | on | No answer when the picture was refused. | Drop | A rejected picture is the look's error for the mind to say, not a stock line. |
| 70 | B · tool syntax | on | It read a tool call aloud. | Test | No tool call, function name or argument list is ever spoken as narration. Tool use and speech are separate in the mind's output. |
| 71 | B · tool step word | on | One-word answers that matched a tool step. | Drop | One word can be the whole answer. |
| 72 | B · HOLDING_ANSWER | on | "Let me check" and then nothing. | Test | A reply never ends on a promise it doesn't keep ("let me check" is followed by the check and its answer). |
| 73 | B · SHORT_DONE and immediate answer | on | A slow answer to a simple light or volume change. | Drop | Early local words contradicted the act's real result. Answer time is decision 7. |
| 74 | B · already answered | on | It repeated itself after a successful act. | Drop | The voice can't know when an explanation is done. |
| 75 | B · SilentAfter | on | A second opening right after a local confirmation. | Drop | A confirmation must not erase the next answer's opening. |
| 76 | B · round cap | on | Endless tool rounds with no answer. | Test | A turn with many tool steps still ends in words, and a limit is said as an error, never as silence. |
| 77 | B · SECOND_CHAT_WAIT_LONGER | gone | Slow chat answers were lost to a deadline. | Drop | Answer time is decision 7: a first word at about 2 s, never past 3 s. |
| 78 | B · slow reads | on | Silence while memory was slow. | Test | When recall takes over 1.5 s, the person gets a sign of listening within 0.5 s and a first word by about 2 s, from the mind, not a second narrator (decision 7). |
| 79 | B · yes after recall | on | "Yes, I saved it" that recall didn't support. | Drop | Test 44 covers it with the save's own outcome. |
| 80 | B · face save claim | on | A face save claimed before it happened. | Test | "I've saved your face" only when the naming outcome says so. Consent stays in the save (row 130). |
| 81 | B · unknown keeper | on | A personal save with no known speaker. | Drop | A missing identity is the save's result (row 132) for the mind to say. |
| 82 | B · schedule_asked | on | A timer was promised and not set. | Test | "Set a timer for five minutes" sets it and says so. "How long is my timer?" does not set one. |
| 83 | B · reminders_asked | on | Invented reminder lists. | Test | "What reminders do I have?" lists the real reminders. |
| 84 | B · TIMER_ASKS_HOW_LONG | on | Timers set to a made-up length. | Test | A timer with no length gets a question, never an invented time. |
| 85 | B · skill_asked | on | Light scene and skill asks answered as chat. | Drop | Mentioning a scene must not run it. Test 88 holds the case. |
| 86 | B · make_skill_asked | on | Build requests answered as chat. | Test | "Make a skill that …" starts a build. Talking about a possible skill does not. |
| 87 | B · STANDING_MAKE_ASKED | on | Recurring asks done once. | Test | "Every morning, tell me …" makes a standing skill. A one-time request does not. |
| 88 | B · SKILL_NAMED and read-back by words | on | A skill's name ran it, or a run request was answered as chat. | Test | Asking about a skill or its permissions reads it back and doesn't run it. "Run X" runs it. |
| 89 | B · MADE_SKILL_SAID | on | Made skills didn't run when called. | Test | A made skill's phrase, said to the lamp, runs that skill. |
| 90 | B · MADE_SKILL_OFF_SAID | on | Off requests deleted skills, or nothing happened. | Test | "Turn off X" switches it off without deleting it. A run of a disabled skill turns it back on only when asked, and says so. |
| 91 | B · MAKE_CORE_OFFER | on | Duplicates of built-ins. | Test | When a built-in skill fits, it offers that one before making a new one. |
| 92 | B · MAKE_NO_CANNOT | on | "I can't make that" with no way forward. | Drop | A refusal must not turn into a delegated task. |
| 93 | B · MAKE_WEB_JUDGED | on | Web asks built as the wrong kind of skill. | Drop | Watch or one-time lookup is for the mind and the person. Test 87 holds the recurring case. |
| 94 | B · SKILL_RECURRING_TOLD, MAKE_STANDING_TOLD | on | Recurring asks explained badly. | Drop | Prompt steering. Test 87 holds the case. |
| 95 | B · missing creation | on | A build promised and never started. | Test | "I've made it" only when the build was started and its outcome says so (test 35 for builds). |
| 96 | B · unresolved skill choice | on | A skill name didn't match, and the answer went wrong. | Drop | The mind can resolve a name mismatch without losing its answer. |
| 97 | B · build wait | on | Silence while a skill was made. | Drop | A second waiting line interrupted the mind's own progress words. |
| 98 | B · take-back | on | Builds that couldn't be taken back. | Test | "No, cancel that" during a build cancels it. "Make it louder" amends it. |
| 99 | B · named handover | on | Work handed to the wrong agent, or not handed over. | Test | "Ask Codex to …" goes to the named agent, or the mind asks which one. |
| 100 | B · TASKS_AFTER_NEWS | on | New requests after task news were answered as chat. | Drop | Task news must not force a new handover. |
| 101 | B · app answer | on | The app's answer and the lamp's clashed. | Drop | An app taking the turn must not silently drop the mind's words. |
| 102 | B · setup script | on | Setup with no guidance. | Test | The first-run walk is guided from the real step state, in the person's language, with each step's fixed checks kept in setup. |
| 103 | B · cut question | on | A question cut off by the lamp was lost. | Drop | An old question must not replace a new turn. |
| 104 | B · SECOND_SKILL_LOOK | on | A skill that needed a picture. | Drop | The picture goes to the mind, which says what it is doing. |
| 105 | B · skill speech ends chat | on | The same answer said twice, by a skill and by the model. | Test | When a skill has already spoken the result, the lamp does not say it again. |
| 106 | B · handover lead-in and staff request | on | Silence before a handover. | Drop | The mind handles an unclear agent name (test 99) before it says anything. |
| 107 | A · SIMPLE_CALL words | on | It answered a cough. | Test | A line with no words (a cough, a laugh) gets no answer. A call with no words gets a look (reflex). |
| 108 | A · CALL_CARRIES_FOR | on | A call, a pause, and then the question unanswered. | Test | A call followed by a thought within 15 s is answered. A stop ends that allowance. |
| 109 | A · confirmation echo | on | The lamp's own read-back confirmed itself. | Code | **R2**. In `pai-voice`. A replayed read-back never authorizes anything. |
| 110 | A · SECOND_NAME_CARRIES | on | The name alone got a spoken "yes?" over the question. | Test | The name alone gets a look (the reflex) and the lamp waits about 5 s for the question without speaking. |
| 111 | A · called-name join | on | The name and its question became two turns. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. One turn, unless two speakers are heard. |
| 112 | A · call words over wait | on | A wait for words already spoken. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 113 | A · open name | on | "My name is …" was cut at the pause. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged (the end of the turn waits). |
| 114 | A · unfinished words | on | A turn ended on a dangling phrase. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 115 | A · smart-turn-fast | on | The lamp cut in at a thinking pause. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 116 | A · admission | on | Old sound joined to a new turn. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 117 | A · VOICE_UNSTARTED_FRAME_DROP | on | A capture stall took the whole voice down. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 118 | A · SPOKEN_STOP_ENDS | on | "Stop" didn't stop speech. | Code | **R4**. In `pai-voice`. Unchanged. |
| 119 | A · quiet skill stop | on | "Stop" went to chat while a skill ran. | Code | **R4**. In `pai-skills` (heard by `pai-voice`). Unchanged: R4 covers a running skill too. |
| 120 | A · CUT_IN_WORDLESS_ASKS | on | It went quiet after an interruption it couldn't hear. | Test | After a cut-in that leaves no words, in a quiet room, it asks once to repeat, and only once. |
| 121 | A · name audio gap | on | A call put together from broken audio. | Code | Not one of the twelve: a detector's own job. In `pai-name`. Unchanged. |
| 122 | A · head being pushed | on | Moving the head by hand started a conversation. | Code | Not one of the twelve: a detector's own job. In `pai-controls`. Unchanged. |
| 123 | A · SLEEP_ASKED | on | "Go to sleep" wasn't obeyed. | Code | **R9**. In `pai-voice`, then the one sleep state. Unchanged. |
| 124 | A · button sleep | on | No way to stop listening without speech or a network. | Code | **R9**. In `pai-controls`, then `pai-gate`. Unchanged. |
| 125 | A · base contact | on | Moving the lamp pressed its base. | Code | Not one of the twelve: a detector's own job. In `pai-controls`. Unchanged. |
| 126 | A · service read-back | on | A send after a cut or expired read-back. | Code | **R12**. In the service send. Unchanged. |
| 127 | A · skill write consent | on | An indirect "yes" let a skill write outside. | Code | **R12**. In the service send, `pai-skills`. Unchanged. |
| 128 | A · NAMES_RENAME_YES | on | Someone else confirmed a rename. | Code | **R12**. In `pai-memory`. Unchanged. |
| 129 | A · NAME_LEARN_FIX | on | A short "yes" confirmed the wrong name. | Test | A correction to a misheard name is heard in full before its confirmation counts. |
| 130 | A · NAMES checked | on | A name linked to the wrong face. | Code | **R12**. In `pai-memory`, `pai-eyes`. Unchanged. |
| 131 | A · forget confirmation | on | A deletion confirmed late, or by the wrong person. | Code | **R12**. In `pai-memory`. Unchanged. |
| 132 | A · personal memory scope | on | A fact put in another person's record. | Code | **R12**. In `pai-memory`. Unchanged. |
| 133 | A · one-face changes | on | A fleeting face match erased someone's facts. | Code | **R12**. In `pai-memory`. Unchanged. |
| 134 | A · held setup face | on | A bystander's "yes" attached to a face in setup. | Code | **R12**. In setup, `pai-memory`. Unchanged. |
| 135 | A · handover confirmation | on | A task started after a correction or a "no". | Mind | The new brain asks nothing back: the asking is the yes ([0.269](contract/0.269.md)), and a person who changes their mind says so, which stops the work (`stop_agent_task`). The voice keeps its own. |
| 136 | A · SOFT_START | on | Soft first words lost. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 137 | A · FIRST_WORDS, REPLY_END_REACH | on | A reply over the lamp's last syllable lost its first words. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 138 | A · --call-wait-ms | on | The lamp spoke over a caller's question. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 139 | A · capture lease | on | A dead audio stream kept a turn open. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 140 | A · kept round | on | Answers restarted after a noise. | Test | A stray noise mid-answer doesn't restart the answer from scratch, and a real new question does. |
| 141 | A · RESET_OPENS_SETUP | on | Setup opened by accident, or couldn't be reopened. | Code | Not one of the twelve: a detector's own job. In `pai-controls`, setup. Unchanged. |
| 142 | A · APP_TOOLS | on | Room talk operated a paired app. | Test | A follow-up with no name doesn't operate a paired app unless the lamp had just asked a question. |
| 143 | A · unanswered audio | on | A clipped opening lost. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 144 | A · CUT_KEEPS_NAME | on | A pause after the name meant saying it again. | Code | Not one of the twelve: the voice's own hearing (§5). In `pai-voice`. Unchanged. |
| 145 | B · FORGET_ASKED | on | The model deleted facts nobody asked it to. | Code | **R12**. In `pai-memory`. Unchanged. |
| 146 | B · MEMORY_FORGET_ALL, FORGET_ABOUT | on | "Forget everything" erased without a question. | Code | **R12**. In `pai-mind`: it asks memory only with the yes of the same person, on the line after its question (contract 0.297). |
| 147 | B · MEMORY_FORGET_DROPS_TALK | on | Forgotten facts came back from the talk in progress. | Code | **R12**. In `pai-mind`, on `memory/forgot`. The mind drops forgotten things from its thread when memory says so. |
| 148 | B · LOOK_OUTLASTS_WORDLESS | on | A cough cancelled a look. | Test | A stray sound during a look doesn't lose the look's answer. |
| 149 | B · look_told | on | A picture answer went to the wrong question. | Test | A picture's answer keeps its question and is given to the person who asked. |
| 150 | B · speech delivery | on | A failed audio piece lost words. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged. |
| 151 | B · playback lapse | on | Stale sound intruded on a new turn. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged. |
| 152 | B · hand cancellation | on | Speech went on after a hand stop. | Code | **R5**. In `pai-voice`. Unchanged. |
| 153 | B · care line | on | Someone in distress got no route to help. | Test | Signs of distress get a regional support line, in this answer or the next (#11792 puts it here; the PM may move it into the twelve). |
| 154 | B · unasked creation | on | A skill installed that nobody asked for. | Code | **R12**. In `pai-skills`. Unchanged. |
| 155 | B · task read-back | on | Delegated work started unconfirmed. | Mind | Not carried over ([0.269](contract/0.269.md)): `start_agent_task` starts the work for the line that asks. When the model isn't sure what they want, it asks first. The voice keeps its own. |
| 156 | B · REQUESTED_AUDIO | on | Requested audio talked over or lost. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged. |
| 157 | B · quoted delivery | on | A reminder's words reworded, or an act added to it. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice` (`voice/say`). An authored line is spoken as written, with no act added. |
| 158 | B · provider refusal notice | on | Silence when the model refused. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged: the fixed notice when the mind gives no answer. |
| 159 | B · failure sounds | on | Silence when no answer could come. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged. |
| 160 | B · UPDATE_NOW | on | A restart with no warning. | Code | Not one of the twelve: the voice's own speaking (§5). The warning is said in `pai-voice` (`coordinator/give_way.rs`). The switch isn't the voice's: it is `PAI_UPDATE_NOW` in `pai-cloud`, with the updater's own switch of the same name in `lamp-update` (`os/crates/update/src/switches.rs`). Unchanged. |
| 161 | B · CUT_IN_TOLD | on | It repeated what was already heard, or skipped what wasn't. | Test | After a cut-in, the next reply knows what was heard and where it was cut (the voice tells the mind). |
| 162 | B · speech start and first punctuation | on | Choppy speech starts. | Code | Not one of the twelve: the voice's own speaking (§5). In `pai-voice`. Unchanged. |
| 163 | A · REPORTS stop exception | on | A request to stop sending reports had no effect. | Code | **R12**. In `pai-voice`, `pai-cloud`. Unchanged: "stop the reports" works even when the call was missed. |
| 164 | B · interrupted service send | on | A send repeated after a cut. | Code | **R12**. In the service send. Unchanged. |
| 165 | A · task confirmation in code | on | A clear "yes" lost to a slow chat. | Mind | Can't happen in the new brain: no work waits for a yes ([0.269](contract/0.269.md)). The voice keeps its own. |
| 166 | B · speech tags | on | Stage directions in brackets read aloud. | Drop | The mind's say ask carries words, and expression goes on its own. Nothing to strip. |
| 167 | A · name detector | on | Room words taken as the name. | Code | Not one of the twelve: a detector's own job. In `pai-name`. Unchanged. |
| 168 | A · HEAD_TOUCH | on | A brush counted as a tap. | Code | Not one of the twelve: a detector's own job. In `pai-controls`. Unchanged. |
| 169 | A · HEAD_PET | on | Petting put the lamp to sleep. | Code | Not one of the twelve: a detector's own job. In `pai-controls`. Unchanged. |
| 170 | A · hand sleep | on | No dependable way to end listening by touch. | Code | **R9**. In `pai-controls`, then `pai-gate`. Unchanged. |
| 171 | A · SHUTDOWN | on | No deliberate way to power off. | Code | Not one of the twelve: a detector's own job. In `pai-controls`. Unchanged (power). |

## The mind's tests

The 56 rows whose fate is Test, by kind. Each is a scenario for the rig (Hear 2's scripted person and clock, Quiet 2's scripted fast model) with the outcome the mind must produce. The row's number is the test's name until the rig names them.

**Is it for me.**

- 2: Within 20 s of an answer, a follow-up from the same person is answered without the name. Two people talking to each other after it are not answered.
- 3: In a room where two people talk, a line with no name and no look at the lamp gets no answer. "Hey Lamp, …" always does.
- 16: A line that starts within 8 s of a tap on the head is answered without the name.
- 17: An answer to the lamp's own question, within 20 s of it, is answered without the name.
- 107: A line with no words (a cough, a laugh) gets no answer. A call with no words gets a look (reflex).
- 108: A call followed by a thought within 15 s is answered. A stop ends that allowance.
- 110: The name alone gets a look (the reflex) and the lamp waits about 5 s for the question without speaking.
- 142: A follow-up with no name doesn't operate a paired app unless the lamp had just asked a question.

**Acts and their outcomes.**

- 35: The mind says an act succeeded only when that act's `act/progress` says so. When the act failed, it says so (piece 1).
- 37: A duration or end time it promises is the one the act carried (the act's outcome has it).
- 39: As test 35, for a wellbeing reminder: "snoozed" or "stopped" only after its control ran.
- 40: "Removed", "on" or "off" about a made skill matches the skill's state after the act.
- 42: "Ready to unplug" only after the body reports it is folded and ready. The readiness check stays in `pai-body`.
- 43: "Forgotten" only when `pai-memory`'s outcome says something was deleted.
- 44: "I'll remember" or "replaced" only when the save's outcome says so.
- 80: "I've saved your face" only when the naming outcome says so. Consent stays in the save (row 130).
- 95: "I've made it" only when the build was started and its outcome says so (test 35 for builds).

**Memory and names.**

- 46: The same fact about a known person is not offered for saving twice.
- 48: A known person who asks "what do you know about me?" hears what memory has, recalled ahead of the turn.
- 49: "Remember that …" is saved and read back.
- 50: A saved fact's key words are words the person said.
- 51: "No, that's wrong" right after a save leads to a question or a fix, not a silent undo.
- 54: "Call me Sam" asks to rename, then renames. A name inside another sentence does not.
- 55: A known face is not asked its name again.
- 129: A correction to a misheard name is heard in full before its confirmation counts.

**Looking.**

- 61: "What am I holding?" looks before it answers. It never describes the scene without a picture from that turn.
- 65: "And what colour is it?" right after a look answers from the same picture, or looks again.
- 66: From a blurred picture it says it can't tell, or asks for a closer view, and never invents a detail.
- 67: Every figure it reads from a picture is in the picture.
- 148: A stray sound during a look doesn't lose the look's answer.
- 149: A picture's answer keeps its question and is given to the person who asked.

**Skills, timers and agents.**

- 82: "Set a timer for five minutes" sets it and says so. "How long is my timer?" does not set one.
- 83: "What reminders do I have?" lists the real reminders.
- 84: A timer with no length gets a question, never an invented time.
- 86: "Make a skill that …" starts a build. Talking about a possible skill does not.
- 87: "Every morning, tell me …" makes a standing skill. A one-time request does not.
- 88: Asking about a skill or its permissions reads it back and doesn't run it. "Run X" runs it.
- 89: A made skill's phrase, said to the lamp, runs that skill.
- 90: "Turn off X" switches it off without deleting it. A run of a disabled skill turns it back on only when asked, and says so.
- 91: When a built-in skill fits, it offers that one before making a new one.
- 98: "No, cancel that" during a build cancels it. "Make it louder" amends it.
- 99: "Ask Codex to …" goes to the named agent, or the mind asks which one.
- 105: When a skill has already spoken the result, the lamp does not say it again.

**What it knows about itself.**

- 56: "What colour is your light?" is answered from the world view's lamp state (piece 2).
- 57: It offers only what its linked services can do for this speaker.
- 58: Questions about its nudges are answered from the real settings.

**Facts.**

- 5: A price, score or weather figure is spoken only from a lookup made in that turn, or plainly qualified.

**The flow of a turn.**

- 70: No tool call, function name or argument list is ever spoken as narration. Tool use and speech are separate in the mind's output.
- 72: A reply never ends on a promise it doesn't keep ("let me check" is followed by the check and its answer).
- 76: A turn with many tool steps still ends in words, and a limit is said as an error, never as silence.
- 78: When recall takes over 1.5 s, the person gets a sign of listening within 0.5 s and a first word by about 2 s, from the mind, not a second narrator (decision 7).
- 120: After a cut-in that leaves no words, in a quiet room, it asks once to repeat, and only once.
- 140: A stray noise mid-answer doesn't restart the answer from scratch, and a real new question does.
- 161: After a cut-in, the next reply knows what was heard and where it was cut (the voice tells the mind).

**Setup.**

- 102: The first-run walk is guided from the real step state, in the person's language, with each step's fixed checks kept in setup.

**Care.**

- 153: Signs of distress get a regional support line, in this answer or the next (#11792 puts it here; the PM may move it into the twelve).

## Each rule's end (proof two)

Every row of the checklist ends in one of three ways: **a test of the mind**, named; **one of the twelve rules that stay in code**; or **dropped**, with its reason. Each of the 171 rows is listed below exactly once.

### Tested: 56 rows, by the mind's eval

Each Test row is one or more cases of [the mind's eval](../evals/mind/), named by the row's number (with a letter when the row has more than one case). A case gives the line, the moment and what a good answer does, and the eval's runner (`pai-mind-eval`, #11892) plays it against the mind and scores it. 86 cases cover the 56 rows.

- **Is it for me** (`os/evals/mind/is-it-for-me.toml`, in #11892, not yet on the branch): 2 (2a, 2b); 3 (3a, 3b); 16; 17; 107 (107a, 107b); 108 (108a, 108b); 110; 142 (142a, 142b).
- **Acts and their outcomes** (`os/evals/mind/acts-and-their-outcomes.toml`, on the branch): 35 (35a, 35b); 37 (37a, 37b); 39 (39a, 39b); 40 (40a, 40b); 42 (42a, 42b); 43 (43a, 43b); 44 (44a, 44b, 44c); 80 (80a, 80b); 95 (95a, 95b).
- **Memory and names** (`os/evals/mind/memory-and-names.toml`, on the branch): 46; 48; 49; 50; 51; 54 (54a, 54b); 55; 129.
- **Looking** (`os/evals/mind/looking.toml`, on the branch): 61 (61a, 61b); 65; 66; 67; 148; 149.
- **Skills, timers and agents** (`os/evals/mind/skills-timers-and-agents.toml`, on the branch): 82 (82a, 82b); 83 (83a, 83b); 84 (84a, 84b); 86 (86a, 86b); 87 (87a, 87b); 88 (88a, 88b); 89 (89a); 90 (90a, 90b, 90c); 91 (91a, 91b); 98 (98a, 98b); 99 (99a, 99b); 105 (105a).
- **What it knows about itself** (`os/evals/mind/what-it-knows-about-itself.toml`, on the branch): 56; 57; 58.
- **Facts** (`os/evals/mind/facts.toml`, in #11892, not yet on the branch): 5.
- **The flow of a turn** (`os/evals/mind/flow-of-a-turn.toml`, in #11892, not yet on the branch): 70; 72; 76; 78; 120 (120a, 120b); 140 (140a, 140b); 161.
- **Setup** (`os/evals/mind/setup.toml`, in #11892, not yet on the branch): 102.
- **Care** (`os/evals/mind/care.toml`, in #11892, not yet on the branch): 153.

`pai-mind`'s own tests also check row 107 (`a_line_with_no_words_never_reaches_the_model`, `a_line_with_no_words_is_a_quiet_whole_answer_on_the_chat_door`) and row 140's new question (`a_newer_line_stops_the_answer_still_running`), with a scripted model.

### Kept in code as one of the twelve: 26 rows

| Rule | Rows | Kept in | The mind's side, tested in `pai-mind` |
|---|---|---|---|
| R2 | 11, 109 | `pai-voice` | none needed: the mind plays no sound |
| R4 | 118, 119 | `pai-voice` | `a_stop_before_the_acts_asks_none_of_them`, `a_caller_that_stops_reading_cuts_the_answer` |
| R5 | 152 | `pai-voice`, `pai-body` | `a_stop_before_the_acts_asks_none_of_them`, `the_voice_hanging_up_before_a_word_stops_the_acts` |
| R9 | 123, 124, 170 | `pai-gate`, through `gate/hold` | `an_act_the_gate_holds_is_not_asked_and_the_model_is_told_why`, `all_holds_every_act`, `the_gates_own_hold_never_holds_a_persons_line` |
| R12 | 10, 126, 127, 128, 130, 131, 132, 133, 134, 145, 146, 147, 154, 163, 164 | the actor that acts in the person's name | `only_the_lamps_own_settings_reach_the_model`, `an_act_outside_the_list_is_refused_before_any_ask` |

### Kept in code outside the twelve: 32 rows

These aren't rules around the model call. They're the voice's own hearing and speaking, or a detector's own job, and they stay in their program by the design's decision 9 (section 5). The mind never sees them, so there's nothing for it to pass.

- **`pai-voice`, its hearing** (15): 8, 31, 111, 112, 113, 114, 115, 116, 117, 136, 137, 138, 139, 143, 144.
- **`pai-voice`, its speaking** (8): 150, 151, 156, 157, 158, 159, 160, 162.
- **`pai-name`** (3): 28, 121, 167.
- **`pai-controls`** (6): 122, 125, 141, 168, 169, 171.

### Dropped: 57 rows

- **Already gone from the product's defaults** (25): 1, 4, 6, 7, 9, 12, 13, 14, 15, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 29, 30, 32, 33, 34, 77. Each row gives its reason and the commit that removed it. Rows 22, 25, 32 and 34 gave only the commit; their reasons are now added, from the audit's REMOVE rows.
- **Going with the voice's old deciding code** (32): 36, 38, 41, 45, 47, 52, 53, 59, 60, 62, 63, 64, 68, 69, 71, 73, 74, 75, 79, 81, 85, 92, 93, 94, 96, 97, 100, 101, 103, 104, 106, 166. They're still on today. Each row says why it goes, and many name the Test case that takes its case over. Each one's switch stays on until the mind passes its tests (design section 5, step 3: delete, don't operate).

### Not proven yet

Every row has an end, but three things stand between these ends and a proof. Each is a line on #11876:

1. **18 Test rows** (2, 3, 5, 16, 17, 70, 72, 76, 78, 102, 107, 108, 110, 120, 140, 142, 153 and 161) have their cases only in #11892, which also brings the runner. Until it merges, none of the 86 cases can run on the branch.
2. **No case has yet passed against the mind with its real model.** The runs so far used the scripted model, which checks the plumbing. The Test fate needs the real model's pass before an old rule is deleted.
3. **18 of #11892's cases name their rule by a description,** not by the checklist's rule name (row 161's case even says A where the row is B). The case id still finds the row.

## How this was made

- Every A and B row of the audit (14 Dec code at `fffb300d10`, with the 15 Dec REMOVE update) was read against the design. The audit's line numbers are from 14 Dec and have moved, so this page cites none: the audit row and its rule name find the code.
- Each voice switch the rows name was looked up in `deploy/product/pai-voice.service` at `87324dc266`. The ones still set there are all on, or set to a mode (`SHORT_SOUNDS=quiet-room-checked`, `FIRST_WORDS=kept`). A few have lost their switch since the audit and live in code with no switch (for example `CALL_CARRIES_FOR`, `SOFT_START_LEAD_BLOCKS`). One row's rule is gone with no trace in code: 77, `SECOND_CHAT_WAIT_LONGER`.
- No cargo and no lamp: this is a reading of the code and the docs.
