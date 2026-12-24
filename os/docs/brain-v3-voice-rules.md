# Brain v3: the voice's rule hooks, in code

Part of [Brain v3](brain-v3.md), decision 2: the mind is built new, beside the voice, and replaces nothing until it wins the comparison on a test lamp. [The mind's checklist](brain-v3-mind-checklist.md) lists the 171 rules around the voice's model call by name, each with the case it fixes and its test. This page is the same work seen from the code: **every hook in `pai-voice` that decides by a fixed rule around its model call, with its file and line**, and what becomes of it. It is the map for step 3 of the voice's plan (design, section 5: delete, don't operate).

Files and lines are at `first/brain-v3` `13b33536bd`, under `os/crates/voice/src/`. A hook behind a `PAI_*` switch gives the switch and its value in `deploy/product/pai-voice.service`.

## The fates

- **Mind.** It shapes the words, or what the model is told or offered. `pai-mind` does that now ([mind.md](mind.md)).
- **Choice.** It decides whether or when the lamp speaks or acts unprompted, or which of two wants goes first. `pai-choice` does that now ([choice.md](choice.md)).
- **Contract.** It is a rule of [the contract](brain-v3-contract.md) now: a claim, a consent, or a rule for a message.
- **Kept.** It stays in code, named: one of [the twelve rules](brain-v3-rules-in-code.md) (R1 to R12), or the voice's own hearing and speaking (design, section 5, "What stays in `pai-voice`").
- **Dropped.** It goes with the old deciding code, and nothing takes its place, for the reason given.

A hook marked mind, choice or contract goes once the mind passes the comparison, as its checklist row says. The checklist's number is given where the hook is one of its rules.

## The turn and the answer

From the final line to the answer's last word: `second_provider.rs` and `second_provider/`, `coordinator.rs` and `coordinator/`, and the voice's own turn and answer files.

**Where the model is called.** `chat_for` (`second_provider.rs:18395`), inside `answer` (`:20719`). Before it, with `PAI_SECOND_CHAT=agent`, `answer` hands the whole turn to the mind's chat door (`second_provider/agent_reply.rs:5`, `handles`), and the coordinator then sets aside its holding, look-at-once and carried-look rules (`coordinator.rs:6434`, `agent_route`). The product runs `PAI_SECOND_CHAT=deepseek`, so every row below runs on a customer's lamp today, and on the B arm only those around the hand-over do.

**One switch sets most of the old call rules aside.** With `PAI_SIMPLE_CALL=on` (the product's), whether a line is for the lamp is one rule, `simple_verdict` (`second_provider/worker.rs:8749`). Every switch read through `unless_simple` (`second_provider.rs:1183`) is then off, whatever the unit says: `PAI_CUT_IN_TOLD`, `PAI_CUT_IN_WORDLESS_ASKS`, `PAI_NAME_NOTE`, `PAI_NAME_NOTE_BUSY`, `PAI_OTHER_LANGUAGE` and the second look. The said-to-me, spoken-to and busy-room rules are worked out and then not used (`worker.rs:11588`). So the checklist's rows 120 and 161, marked "on", are off in the product today.

### Is it a line, and whose turn

The voice's own hearing. All kept.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `InputAdmission::decide` | `admission.rs:611` | Which sound becomes the turn, and when old sound is let go | Kept: the voice's hearing | 116 | — |
| `decide_prospective_input` | `coordinator.rs:14871` | A sound that is the lamp's own, or its tail, is masked and starts no turn | Kept: R2 | 11, 116 | `--turn-taking duplex` |
| `own_echo_of`, `own_echo::judge` (`TAIL_US`, 1.5 s) | `second_provider.rs:12855`, `second_provider/own_echo.rs:277` | A line made of the lamp's own just-spoken words is held, and its words at a line's start or end are cut before the model sees it | Kept: R2 | 11 | `PAI_SECOND_OWN_ECHO=on` |
| `own_yes_echo_of`, `own_echo::yes_echo` | `second_provider.rs:12848`, `second_provider/own_echo.rs:131` | A read-back heard back never counts as the person's yes | Kept: R2 (the yes is R12) | 109, 127 | always |
| `spoken_stop::could_be_echo` | `spoken_stop.rs:158` | A "stop" that matches the lamp's own words is its echo | Kept: R2 | 11 | `PAI_SPOKEN_STOP_ENDS=on` |
| `endpoint::with_product_dials` | `coordinator/endpoint.rs:78` | When a line has ended: the end-of-turn model, else 600 ms of quiet | Kept: the voice's end of a turn | 115 | `--endpoint smart-turn-fast`, `--end-silence-ms 600` |
| `unfinished_words::trailing`, `WordsEnd` | `unfinished_words.rs:130`, `coordinator.rs:8677` | A line ending on a dangling word waits up to 1.3 s more | Kept: the voice's end of a turn | 114 | always |
| `with_call_wait` | `coordinator.rs:6885` | A line that is only "Lamp" waits up to 2 s for the rest | Kept: the voice's end of a turn | 138 | `--call-wait-ms 2000` |
| `EndedTurn::goes_on_in` | `coordinator.rs:602` | Speech within 1 s of a turn the lamp ended goes on with that turn | Kept: the voice's joining of a line | 144 | `PAI_CUT_KEEPS_NAME=on` |
| `open_name::goes_on`, `open_name::called` | `coordinator/open_name.rs:69`, `:35` | A sound within 2.5 s after a bare name, or a line cut before its name, joins it | Kept: the voice's joining of a line | 111, 113 | `PAI_SECOND_NAME_CARRIES=on` |
| `joined_with_cut`, `same_voice::SAME_FROM` | `second_provider.rs:13889`, `same_voice.rs:135` | Words cut short by this line, from the same voice or face, are asked as one line | Kept: the voice's joining of a line | 111 | `PAI_JOIN_CUT_WORDS=on`, `PAI_JOIN_SAME_VOICE=on` |
| `Hearings::named_since` | `second_provider/wordless_call.rs:80` | Whether `pai-name` heard the name in the line's window | Kept: the voice's hearing (it becomes `called.why: name`) | 107 | — |

### Is it for the lamp

The voice keeps working out the signs and sends them as `called{open, why}` on `hearing/line` and `mind/hear` (contract, lines 18 and 41). Whether the line is answered becomes the mind's.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `simple_verdict` | `second_provider/worker.rs:8749` (asked at `:11506`) | A line is answered only after a name, "Hey Lamp", a tap or a computer's turn, or within 20 s of the lamp's words or 15 s of a call. A line with no words is held (`held`, `second_provider.rs:12828`) | Contract: `called{open, why}` | 2, 3, 16, 17, 107, 108 | `PAI_SIMPLE_CALL=on` |
| `Attention::simple_called` | `attention.rs:3057` | The call signs themselves: a tap within 8 s, a computer's turn, `pai-name` at the line's start, a written "Hey Lamp" | Contract: `called.why` | 3, 16, 110 | `PAI_SIMPLE_CALL=on`, `PAI_HEAD_TOUCH=on` |
| `follows_on::due` (`WITHIN_US`, 20 s) | `follows_on.rs:37` | A line begun within 20 s of the lamp's last words is the lamp's, and each answer renews it | Contract: `called.why: window` | 2, 17 | `PAI_SIMPLE_CALL=on` |
| `QuietLine::holds` | `coordinator/quiet_line.rs:91` | A line with no call sign is kept off the ring and `voice/state` | Contract: `called.open` | 2, 3, 16, 17 | `PAI_SIMPLE_CALL=on` |
| `call_note` | `coordinator.rs:18243` | The model is told the line was only the lamp's name | Mind | 110 | `--call-wait-ms 2000` |
| `name_waits`, `name_alone_held` | `second_provider.rs:12556`, `:4788` | The name alone waits 2.5 s for the next line, which is then said by it; the lamp looks and doesn't reply | Mind (the look stays a reflex) | 110 | `PAI_SECOND_NAME_CARRIES=on` |
| `acknowledge_call` (`CALL_ACK`) | `second_provider.rs:13773` | A call heard only by the detector while a read-back waits gets "I'm here.", with no model | Mind | — | always |

**Set aside today by the simple call.** Worked out, then not used. They go with the old deciding code. The mind sees the real room in the world view instead.

| Hook | File:line | What it decided | Fate | # | Switch |
|---|---|---|---|---|---|
| `judged_verdict` (`busy_bar`, `lone_words_held`, `holds_call`, `holds_said_start`, `decline_offered`) | `second_provider/worker.rs:11491` (set aside at `:11588`) | The said-to-me and busy-room bars, lone words, follow-up notes, a "not for me" decline | Dropped: inert | — | `PAI_SAID_TO_ME=on`, `PAI_SPOKEN_TO=on`, `PAI_FOLLOW_UPS=on`, all set aside |
| `decide_called` | `attention.rs:2027` | A busy room's answer held unless quiet, a talk, the name, or a face turned | Dropped: inert | 3 | `PAI_ATTENTION=busy-near` |
| `Attention::weigh_the_name` | `attention.rs:2655` | A name counts only with a second sign; stand-in names and "one" as the name | Dropped: inert; the name's sound is `pai-name`'s | 3, 24 | `PAI_NAME_IN_PASSING=ignored`, `PAI_ONE_AS_LAMP=on` |
| `Attention::first_output_busy` (`addresses_someone_else`, short-sound verdict, `NEWS_REPLY_US`) | `attention.rs:3959`, `:3829`, `:327` | Holds a line said to someone named, a short sound, a reply to the lamp's own news | Dropped: inert | 2, 3, 13, 107 | `PAI_SPOKEN_TO=on`, `PAI_SHORT_SOUNDS=quiet-room-checked` |
| `said_to_me::judge` | `said_to_me.rs:428` | Lets a line out by name, by the window with a face, or by a face turned and speaking | Dropped: inert (`worker.rs:10271`) | 2, 3 | `PAI_SAID_TO_ME=on`, `PAI_SAID_TO_ME_NAME_IN_LINE=on` |
| `not_speech::dropped` | `not_speech.rs:230` (asked at `coordinator.rs:10969`) | Drops an utterance too short to be speech | Dropped: inert, as the simple call sends every utterance on | 12, 13 | `PAI_SHORT_SOUNDS=quiet-room-checked` |
| `not_speech::unclear_in_conversation` | `not_speech.rs:1022` | A line in another script, or a lone number, gets "Sorry?" | Dropped: off by `unless_simple` | — | `PAI_OTHER_LANGUAGE=sorry` |
| `called::NOTE` | `called.rs:21` | The model is told its name was heard | Dropped: off by `unless_simple` | — | `PAI_NAME_NOTE=on` |
| `second_look.due` | `coordinator.rs:12514` | A line said by name that got nothing gets a second look | Dropped: off by `unless_simple` | — | `PAI_SECOND_LOOK=on` |
| `same_voice::DIFFERENT_BELOW`, `voiced_note` | `same_voice.rs:123`, `coordinator.rs:18266` | A line in a voice not the talk's is not part of it | Dropped: prints are made for services only; the mind has `who` | 1 | `PAI_SAME_VOICE_FOR=services` |
| `while_own_line_waits` | `coordinator.rs:428` | Talk over the lamp's own unprompted line waits, is let go, or cuts in | Dropped: wired off (`:6227`) | — | — |
| `asker_first::Mode::from_environment` | `asker_first.rs:109` | Quieter speech takes no turn while an answer is awaited | Dropped: fixed at `Record`, it never acts | — | — |

Off in the product, and dropped with the old code: `stop_words::listen` and `listen_gaps` (`stop_words.rs:62`; `PAI_STOP_WORDS` commented out), `turned_away::turns_to_another` and its family (`turned_away.rs:146`), `addressed::judge` (`addressed.rs:172`), `untied_going_on::tied` (`untied_going_on.rs:604`, no caller), `misheard_hum::answers_the_hum` (`misheard_hum.rs:31`), `policy_holds::holds` and `Desk::wait` (`policy_holds.rs:307`, `second_provider/policy.rs:101`; `PAI_POLICY_HOLDS_ACTIONS` unset; contract, "Whose an act in a person's turn is"), `name_rule::decide` (`second_provider/name_rule.rs:531`; `PAI_NAME_WORDS` unset), and the early end, early words and pause join (`coordinator/early_end.rs:91`, `coordinator/early_finalize.rs:76`, `coordinator.rs:18315`).

### What the model is told and offered

All of it is the mind's now: it builds its own prompt from the world view, `memory/recall` and `robot/outcome`.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `spoken_character`, `quiet_with_calls` | `second_provider/worker.rs:1944` (applied `:3450`) | Rules added to the persona: misheard words, greetings by the time of day, names only when given, recall before "I don't know", say nothing beside a light or timer call | Mind | 48 | `PAI_MEMORY_HITS_TOLD=on` |
| `language::instruction` | `language.rs:1219` | "Always speak English" is replaced by the owner's language | Mind | — | `PAI_LANGUAGE_FILE` |
| `without_a_tool::told` | `without_a_tool.rs:142` | Never agree to an act with no function for it; what the head does | Mind | — | `PAI_SLEEP_ASKED=on`, `PAI_UNPLUG=on` |
| `facts` | `second_provider/worker.rs:3732` | Which state the system message carries: session, health, light, world, the known name, "nobody known" | Mind (the world view) | 56 | `PAI_SESSION_FACT`, `PAI_HEALTH_FACTS`, `PAI_LIGHT_TOLD`, `PAI_ROOM_FACTS`, all on |
| `notes` | `second_provider.rs:14286` | Which notes go beside the line: stopped by hand, a push, a task or write waiting, skills, apps, air, services, place, memory hits | Mind | 46, 57, 58 | `PAI_SECOND_MEMORY_HITS`, `PAI_SERVICES_TOLD`, `PAI_KEEP_QUIETLY`, `PAI_AIR_FACTS`, all on |
| `someone_else_by_ids` | `second_provider/worker.rs:3682` | The owner is named only when nobody else may be speaking | Contract: `who` (line 18) | — | always |
| `line_sight` | `second_provider.rs:2848` (asked at `:11755`) | Who was seen saying the line decides whose memory is read and kept | Contract: `who` is null unless the eyes saw them say it; R12 in `pai-memory` | 132, 133 | `PAI_SESSION_PERSON=on`, `PAI_MEMORY_FOLLOWS_FACE=on` |
| `thread_and_history`, `thread.rs` (`EXCHANGES`, `REMEMBERED_FOR`, `GOING_ON_FOR`) | `second_provider/worker.rs:13229`, `thread.rs:55` | The last 12 exchanges within 10 min, one person's only, results cut to notes, within a byte budget | Mind (its own thread) | — | `PAI_MEMORY_NOTE_RICH=on` |
| `said_as_heard::heard` | `said_as_heard.rs:108` | Only the words actually played are kept as the lamp's, with "—" at a cut | Mind, told by the voice's `robot/outcome` | 161 | always |
| `Start{after_stop, over_the_lamp}`, `StopToTell::take_for` | `coordinator.rs:17231`, `not_speech.rs:212` | The model is told a stop cut the last answer, within 2 min | Mind | 161 | always |
| `cut_in_told::note` | `second_provider.rs:14198`, `cut_in_told.rs:73` | The model is told the person cut in | Mind (#12075); off today by `unless_simple` | 161 | `PAI_CUT_IN_TOLD=on` |
| `chat_tools` | `second_provider/worker.rs:1727` | Which functions are offered: at most 64 in a fixed order, plus weather, look, apps and `stay_quiet` | Mind (the acts it offers) | — | `PAI_TOOLS=on` |
| `Chat::declared`, `Chat::forced_among` | `second_provider/net/chat.rs:697`, `:731` | Tools hidden or narrowed for a round, and `tool_choice` forced to one function | Mind | — | — |
| `first_force` | `second_provider/worker.rs:3323` | Round 1 must call a set function when the words plainly ask (timer, reminder, light, look, remember, rename, a live figure) | Mind. Its forces for a named skill (85) and after news (100) are dropped | 5, 49, 54, 61, 82, 83, 85, 86, 100 | `PAI_LOOK_ASKED_FORCED`, `PAI_MEMORY_KEEP_ASKED`, `PAI_TASKS_AFTER_NEWS`, all on |
| `named_call` | `second_provider.rs:21803` | A line plainly naming an installed skill runs it with no chat; "what does X use?" is read back in code | Mind | 88, 89 | `PAI_SKILL_NAMED=on`, `PAI_MADE_SKILL_ASKS=on` |
| `app_tools::notes_for` | `second_provider.rs:14356` | An app's tools only on the known owner's turn, never while private or in the care hold | Mind | 142 | when apps are installed |
| `remarks::lamp_asked` | `remarks.rs:134` | An unnamed follow-up to words that asked nothing gets no app tools | Mind | 142 | `PAI_SIMPLE_CALL=on` |
| `Search::declarations`, `search::with_own_price` | `second_provider/net/search.rs:119`, `:324` | Web search is offered and steered, and a price is read from the maker's own page | Mind (it offers no search yet) | 5 | `PAI_SECOND_SEARCH=deepseek` |
| `weather::declaration` | `second_provider/net/weather.rs:88` | The weather tool, and "ask them which place" with none known | Mind | 5 | — |
| `held_rename::asked_note` (and `ran_note`, `not_ran_note`) | `second_provider/held_rename.rs:559` | Each turn, the model is told whether a rename ran, so it never claims one | Mind | 54, 80 | `PAI_NAMES_RENAME_YES=on` |
| `moment::of_asker`, `moment::quiet_call` | `second_provider.rs:20743`, `second_provider/moment.rs:12` | A skill's moment or a due reminder may be left quiet (`stay_quiet`) | Choice (`mind/moment`) | — | — |
| `cold_start_example` | `second_provider.rs:708` | A made-up hand-over example is put in round 1 | Dropped: it only steered the old model | 106 | always |
| `speech_tags::NOTE` | `second_provider/speech_tags.rs:18` | The model may use four speech tags | Dropped: the mind's say is words only | 166 | `PAI_SECOND_SPEECH_MODEL=eleven_v4_turbo` |

### The rounds, and the answer's words

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `MAX_ROUNDS` | `second_provider.rs:147` | At most 4 rounds; the last offers no functions | Mind (its own bound) | 76 | — |
| `kept_round::start`, `kept_round::take_for` | `second_provider.rs:22369`, `second_provider/kept_round.rs:266` | A line's round 1 is kept past a cut, and reused within 20 s by the line that answers it | Mind | 140 | always |
| `aloud`, `CallsLeftOut::keeps` | `second_provider.rs:23634`, `not_speech.rs:702` | A function call written as words is not said, and the round is asked again | Mind | 70, 71 | always |
| `step_word_alone` | `not_speech.rs:431` | A reply of only "Louder." is a missed call | Dropped | 71 | — |
| `action_claim::claim_checked_on` | `second_provider.rs:24367` | A reply claiming an act no call made is not said: asked again, then "I didn't do that" | Mind (its acts' outcomes, test 35) | 35, 37, 39, 40, 42, 43 (36, 38 dropped) | `PAI_SKILL_CLAIM_CHECKED=on` |
| `claimed` (keep claim) | `second_provider.rs:24142` | A reply saying something was kept, with no `remember` call, is not said | Mind | 44, 80 | `PAI_MEMORY_PERSONAL_NEEDS_FACE=on` |
| `live.take`, `live_fact::states_figure` | `second_provider.rs:24843`, `live_fact.rs:876` | A live figure with no lookup is held, and the lookup forced or "couldn't look it up" said | Mind | 5, 67 | `PAI_LIVE_FACT_CHECKED=on` |
| `dont_know_first`, `dont_know::opens_dont_know` | `second_provider.rs:23325`, `dont_know.rs:291` | "I don't know" about the person's own life recalls first and replaces that answer | Mind | 48 | always |
| `holding`, `holding_answer::holding_only`, `holding::ready` | `second_provider.rs:26653`, `holding_answer.rs:162`, `coordinator/holding.rs:161` | A reply that only says "let me check" gets one more turn | Mind | 72 | `PAI_HOLDING_ANSWER=on` |
| `said_while_recalls` | `second_provider.rs:25817` | "Let me check." if nothing is said 1.5 s into a recall | Mind (decision 7) | 78 | always |
| `made_turn::ran_turned_off` | `second_provider.rs:25874` | A made skill that is off, when asked for, is turned on, run, and turned off again | Mind | 90 | `PAI_MADE_SKILL_OFF_SAID=on` |
| `MadeRunNow`, `say_run_name` | `coordinator.rs:8818`, `:15076` | About 1 s after a voice-run skill, a fixed English line names the run | Mind | — | English only |
| `tells_air_said` | `coordinator.rs:16956` | Once the stuffy-air line is said, the model is told not to suggest a window again | Mind | — | `PAI_AIR_FACTS=on` |
| `held_rename::take` (`question_cut`) | `second_provider/held_rename.rs:369` | A rename whose question was cut is kept once, and the model asks again | Mind | 129 | `PAI_NAME_LEARN_FIX=on` |
| `wordless_asks` | `second_provider.rs:13729`, `cut_in_wordless.rs:36` | A wordless cut-in that ended the answer gets one fixed "say again" | Mind (test 120); off today by `unless_simple` | 120 | `PAI_CUT_IN_WORDLESS_ASKS=on` |
| `ask_again_now` | `coordinator.rs:16882` | A turn found unclear is cut, and the lamp asks again within 5 s unless someone speaks | Mind | 120 | — |
| `keep_cut` | `second_provider.rs:13901` | A cut ask is answered in this line's place if this answer only declines | Dropped: an old question must not replace a new turn | 103 | `PAI_CUT_ASK_ANSWERED=on` |
| `said_made_not_on` | `second_provider.rs:24931` | A second model judges the reply and adds a correction | Dropped: a second model must not add a contradiction | 41 | always |
| `short_done_line` | `second_provider.rs:1349` | When every call answered short, "Done." is said at once and the model's words are dropped | Dropped | 73, 75 | when no owner language is set |
| look phrases (`forces_look`) | `second_provider.rs:22313` | "Let me look." at once, "Still looking." after a wait, words before a look held back | Dropped | 62, 63, 68 | `PAI_LOOK_SAYS_AT_ONCE`, `PAI_LOOK_WAITS_LONGER`, `PAI_LOOK_BEFORE_WORDS`, all on |
| `record_look_intent`, `record_tool_look`, `parked_goes_on`, `held_look` | `coordinator.rs:15887`, `:16601`, `:16343`, `:16239` | The model's "let me look" takes a picture; when a tool's look is taken, and the next line carries the same picture | Mind | 59–62, 65, 68, 148 | `PAI_SECOND_LOOK=on`, `PAI_LOOK_CARRIES_STILL=on` |
| `at_once_look_wanted`, `park_cut_answer` | `coordinator.rs:16538`, `:16373` | A fixed look phrase's own look, and a look's cut answer replayed after a newer line | Dropped | 63, 64 | `PAI_LOOK_ANSWER_OUTLASTS=on` |
| `Stage::piece` | `second_provider/speech_tags.rs:184` | `\tool\`, `<tags>` and `[stage directions]` are taken out of a reply before it is said | Mind (its words carry none) | 70, 166 | always |
| `Tags::piece` | `second_provider/speech_tags.rs:61` | One listed speech tag at most is given to the speech model | Dropped | 166 | with `eleven_v4_turbo` |
| `Sentences::push` | `second_provider/net/sentences.rs:53` | The reply is cut into sentences for speech, and list marks become pauses | Kept: the voice's speaking | 162 | always |

### What stays the voice's, around the answer

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `PlaybackMask::listen` | `turn_taking.rs:512` | Speech over a reply makes it yield; its first words are kept | Kept: R1 | 137 | `PAI_FIRST_WORDS=kept` |
| `commit_admitted_input` | `coordinator.rs:17199` | A person's line admitted over the answer revokes that answer | Kept: R1 | — | `--turn-taking duplex` |
| `keeping_answer` (`KEEP_ANSWER_US`, 4 s) | `coordinator.rs:9649` | After three lines went unanswered in a busy room, a new answer does not yield for 4 s | Kept: R1's one exception. Worth the PM's look: it overrides R1 | — | always |
| `dispatch_speaker_chunk` | `coordinator.rs:17887` | One permit-held chunk at a time reaches the speaker | Kept: R3 | — | — |
| `spoken_stop::is_stop_request`, `spoken_stop_ends` | `spoken_stop.rs:53`, `second_provider.rs:13196`, `coordinator.rs:7707` | "Stop" over the answer, or within 3 s, ends it with one fixed line; said while a skill runs, ends the skill | Kept: R4 | 118, 119 | `PAI_SPOKEN_STOP_ENDS=on` |
| `hand::cancel`, `cancelled_output` | `coordinator/hand.rs:13`, `:64` | A hand or head touch retires the answer and drops its late pieces | Kept: R5 | 152 | `PAI_HEAD_TOUCH=on` |
| `SleepAsked`, `SleepOwed::due` | `coordinator.rs:8837`, `:696` | "Go to sleep" plays the fixed sleep line, then sleeps | Kept: R9 (`pai-gate`) | 123 | `PAI_SLEEP_ASKED=on`, `PAI_SLEEP_LINE=on` |
| rest of a cut answer | `second_provider.rs:13707` | A wordless cut-in that cut the answer gets the unplayed rest said | Kept: the voice's speaking | — | always |
| `agent_reply::say_quote` | `second_provider/agent_reply.rs:11` | A quoted say is spoken exactly as written | Kept: the voice's speaking | 157 | — |
| `stream_reply` | `second_provider/agent_reply.rs:119` | The mind's answer is dropped once its line is no longer current | Kept: the voice's speaking | — | `PAI_SECOND_CHAT=agent` |
| `handle_requested_audio` | `coordinator.rs:3539` | A recording the model asked for is played | Kept: the voice's speaking | 156 | `PAI_REQUESTED_AUDIO=on` |
| `ModelRefusing::holds`, `Outage::line_owed`, `usage_limit::line_at`, `limit_local` | `coordinator.rs:10444`, `coordinator/notices.rs:332`, `second_provider/usage_limit.rs:10`, `second_provider.rs:22265` | While the model refuses or is out of reach, the fixed down, offline, back or limit line is said; at the limit, a light or volume ask runs with no model | Kept: the voice's failure lines. The local light and volume (`limit_local.rs:31`) dropped: the voice no longer runs acts | 158, 159 | always; `PAI_OFFLINE_RINGS=on` |
| `language::TURN_LOST` | `language.rs:181` | The fixed line when no answer can come | Kept: the voice's failure lines | 158 | — |
| `give_way` | `coordinator.rs:12589` | The "updating" line is said once to someone near | Kept: the voice's speaking | 160 | `PAI_RING_UPDATE=on` |

### A person's data, and acts in their name

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `in_echo_tail`, `own_echo::in_tail_with_its_words` | `second_provider.rs:12900`, `second_provider/own_echo.rs:260` | A line begun over the lamp's voice can confirm a waiting send only in the asker's voice | Kept: R12 | 10 | always |
| `taken`, `declined` (a task's yes) | `second_provider.rs:14104` | A plain yes starts a read-back task; a plain no drops it | Kept: R12 (`pai-mind`'s `tasks.rs`, and `pai-tasks`) | 135, 165 | always |
| `take_held_forget`, `hold_forget` | `second_provider.rs:20987`, `:19654` | A forget or keep the model called unasked runs only on the same person's plain yes | Kept: R12 (`pai-memory`) | 128, 131, 145 | `PAI_MEMORY_DOUBT_UNDOES=on` |
| `held_rename::verdict` | `second_provider/held_rename.rs:183` | A face rename runs only on the asker's yes, never twice | Kept: R12 (`pai-memory`) | 128 | `PAI_NAMES_RENAME_YES=on` |
| `withheld`, `one_face_refused` | `second_provider.rs:18543` | A line held by a face gap runs no memory call, and one-face changes are refused | Kept: R12 (`pai-memory`) | 132, 133 | `PAI_ONE_FACE_REMINDERS=on` |
| `after_forget::context` | `second_provider/after_forget.rs:259` | After a forget, the history, recall and pictures are dropped from the next request | Kept: R12 (in `pai-mind`, on `memory/forgot`) | 147 | always |
| `run_writes` read-back | `coordinator.rs:13917` | A skill's held write is read back to the owner alone, never in quiet hours | Kept: R12 (the yes at its tool) | 127 | `PAI_SKILL_WRITES=on` |

### The lamp's own lines, which the coordinator lets out

What the lamp says unasked, and when. `pai-choice` decides this now.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `care_line::said_harm`, `care_caught` | `care_line.rs:884`, `second_provider.rs:12912` | Words of self-harm are never held: the model is told, the talk stays out of memory, and a fixed support line follows | Mind (a test; the PM may move it into the twelve) | 153 | always |
| `care_line::Hold::holds`, `care_hold`, `care_cuts` | `care_line.rs:575`, `coordinator.rs:8433`, `:15193` | For 30 min after a care turn, what nobody asked for is held, and an unasked say is cut | Choice | 153 | always |
| reminder gate (`reminder_quiet`, `talk_pause`, `reminder_waits`) | `coordinator.rs:12700` | A due reminder goes at 1 s of quiet, an overdue one only to someone there; it waits 10 s for its skill's say | Choice | — | `PAI_SCHEDULE_SPEAK=skill` |
| `offer_quiet_one_again` | `coordinator.rs:15753` | A reminder left quiet is offered again when someone comes | Choice | — | `PAI_SCHEDULE_SPEAK=skill` |
| say gate (`skill_sound_now`, `Talk`, `take_asked`) | `coordinator.rs:12961` | A skill's say goes only at rest, after talk plus 60 s, and only asked ones in the care hold | Choice. `quoted_refused` (`:16945`) is dropped with `pai-addons` (decision 5) | — | `PAI_SAY=on`, `PAI_SKILL_SAY_WAITS=on` |
| `told_who`, `told_hello` | `coordinator.rs:13047` | Welcome back is told who is there and the part of the day | Mind | — | `PAI_SAY=on` |
| task news (`quiet_for_news`) | `coordinator.rs:14194` | An agent's news is told at a pause, to someone there, and after 10 min as one short line | Choice | — | `PAI_TASK_NEWS=skill`, `PAI_TASK_NEWS_AT_PAUSE=on` |
| photo face ask | `coordinator.rs:13866` | A face added from a photo is asked about once, while it is quiet | Choice (its yes stays R12) | 130 | `PAI_PHOTO_FACES=on` |
| computer's turn (`control_turns`) | `coordinator.rs:13188` | A computer's turn is refused while a person talks or the lamp's words wait | Contract: priority, a person's over the rest (lines 58, 61) | — | — |
| setup walk (`sentence_window`, `step_call`, `sleep_not_now`, `tell_walk`) | `coordinator.rs:5967`, `:5873`, `:18165`, `:18119` | The first-run walk's own lines, its practice call, and "not now" to sleep | Mind | 102 | `PAI_ONBOARDING=on` |
| `look_note::SEARCH_LOOKS_AT_MOST`, `body_pushed` | `coordinator/look_note.rs:11`, `coordinator.rs:7716` | A skill's search takes at most 8 looks, and a push ends it | Dropped: `pai-skills` keeps its own bound | — | — |

### What this part found

- **The mind hears only the words today.** `AgentChat::send` (`second_provider/net/chat.rs:900`) sends the mind this turn's words alone. The contract's `mind/hear` row also carries `who` and `called{open, why}`, which every "is it for the lamp" row above needs. #12011 brings `mind/hear` itself.
- **A stop or a cut has no field on `mind/hear`.** The mind reads the cut from the voice's `robot/outcome` (#12075). A hand's stop reaches it the same way only if the voice ends that ask with an outcome.
- **`keeping_answer` overrides R1** for 4 s in a busy room. It's in the product, and the twelve rules don't name it.
- **The checklist is out of date** on rows 120 and 161: both are off in the product under the simple call.
- **Not row by row:** `conversation_with_gate_inner` (`coordinator.rs:6040` to `:14342`) was read by its switches, its provider messages and every place it writes a turn. A rule with none of those marks could be missing.

## Around the turn

What feeds the prompt or acts for it: memory and the people at the lamp, the tools and skills, the agents' work, reminders and the linked services, and the first-run walk with the topic readers. Taken by Reviewer 4 for the shared line, after no word from Core Loop by 07:00. Files and lines are at the same `13b33536bd`.

### Memory, and the people at the lamp

`pai-memory` keeps a person's data on that person's yes (R12), and the mind reads it by `memory/recall`. Whose a line is becomes the contract's `who`. That is stricter than today: `who` is null unless the eyes saw that person say the line, "never just the one face in view" (contract, line 18). So the first three rows' widenings go rather than move.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `SessionPerson::line`, `ScopeLease::keeper_within` | `session_person.rs:139`, `memory_scope.rs:2055` | A known person's line stays theirs while a passer-by's face is in view; a room line's keep goes to the face named a moment later | Contract: `who` | — | `PAI_SESSION_PERSON=on` |
| `gap_from_environment`, `sticky_on` | `memory_scope.rs:92`, `known_faces.rs:5321` | A known face lost from view for up to 2 min still counts as the line's person | Contract: `who` | — | `PAI_FACE_NO_FACE_HOLD=on`, `PAI_FACE_STICKY=on` |
| `someone_elses`, `ScopeLease::narrow_to_room` | `speaking_faces.rs:1580`, `memory_scope.rs:1257` | Another face seen speaking sends the line to the room's memory | Contract: `who` | — | `PAI_SECOND_SPEAKING_FACE=on` |
| `note_seen`, `memory_person`, `person_of` | `known_faces.rs:4253`, `:4263`, `:3784` | Use the valid ID last seen with a name for memory, falling back to the name-derived ID. This remains active independently of the second setup walk. | Contract (`who`) | — | `PAI_MEMORY_STABLE_ID=on` |
| `person::may_tell`, `known_faces::note` | `person.rs:223`, `known_faces.rs:5454` | The setup name is told only while the owner is alone in view; a known face's name and role go with the line | Contract: `who`; the mind words the name | — | `PAI_PERSON_NAME_OWNER_ONLY=on`, `PAI_PRIVATE_ROOM=on` |
| `opened_note` | `remember.rs:8851` | A new session is told the room's and the person's kept things, and fixed rules for days, summary and habits | Mind | — | `PAI_MEMORY_DAYS=on`, `PAI_MEMORY_NOTE_RICH=on`, `PAI_MEMORY_PROFILE=on` |
| `hits_note`, `turn_hits_told` | `remember.rs:10958`, `:11394` | Each spoken turn is told the kept things that share its words, if they come within 400 ms | Mind (`memory/recall`) | — | `PAI_SECOND_MEMORY_HITS=on`, `PAI_MEMORY_HITS_WITHIN_MS=400` |
| `room_as_someone_s` | `remember.rs:3475` | A room-kept fact about a person is told as "someone in the room said", never as the asker's | Mind | — | `PAI_MEMORY_ROOM_NOT_ASKER=on` |
| `about_me_told` | `remember.rs:11606` | "What do you know about me" gets the person's pages and a note to name concrete things | Mind | 48 | `PAI_MEMORY_ABOUT_ME_TOLD=on` |
| `conversation_summary::told` | `conversation_summary.rs:621` | Each turn is told its scope's running summary, folded by a second model call | Mind | — | `PAI_CONVERSATION_SUMMARY=on` |
| `rules::note`, `rules::admit` | `rules.rs:737`, `:705` | A person's taught rules (6 at most) are told, with `keep_rule`, `forget_rule` and `list_rules` | Mind | — | `PAI_MEMORY_RULES=on` |
| `rules::facts` | `rules.rs:779` | A rule not to speak first (at all, mornings, hellos, news) becomes a fact on `memory/rules` | Choice | — | `PAI_MEMORY_RULES=on` |
| `role::told`, `heard_sets` | `remember/role.rs:437`, `:373` | A person's role is told on their turns; `set_role` runs only for a name heard in the line | Mind | — | `PAI_MEMORY_ROLE=on` |
| `keep_quietly::note_for`, `keep_quietly::offers` | `keep_quietly.rs:241`, `:498` | Keep plain facts by a call without asking; offer to keep at most once a talk | Mind | 46 | `PAI_KEEP_QUIETLY=on` |
| `keep_quietly::unheard` | `keep_quietly.rs:320` | A quiet keep runs only if every key word was heard and the person was seen saying it | Mind; the one-face part dropped (47) | 46, 47 | `PAI_KEEP_QUIETLY_ONE_FACE=on` |
| `owner_place::note_for` | `owner_place.rs:211` | The owner's rounded place is told only when the words need one | Mind | — | `PAI_OWNER_PLACE=on` |
| `session_fact::FLAG`, `session_tools::not_ready` | `session_fact.rs:27`, `session_tools.rs:378` | A new session is told how the room stood, and that the light, volume or reminders aren't ready | Mind | — | `PAI_SESSION_FACT=on` |
| `remember::tools_for`, `known_faces::tools_for` | `remember.rs:4256`, `known_faces.rs:2247` | Which memory and face functions the model gets | Mind (it offers remember and recall, no forget or face) | — | `PAI_MEMORY_DAYS=on`, `PAI_NAMES=checked` |
| `asks_to_keep` | `remember/asked.rs:120` | A line that plainly asks to keep forces round 1 to call `remember` | Mind | 49 | `PAI_MEMORY_KEEP_ASKED=on` |
| `heard_instead` | `remember/heard.rs:790` | A keep whose key words weren't heard is kept as the heard words | Mind | 50 | `PAI_MEMORY_KEEP_HEARD=on` |
| `names_the_day` | `remember/on.rs:152` | A keep's day is kept only when the words name it; "Friday" gets its date | Mind | — | `PAI_MEMORY_EVENTS=on`, `PAI_TOLD_DATES=on` |
| `doubts_what_was_heard` | `remember/doubted.rs:360` | A keep in a round that doubts the hearing doesn't run, and a doubt just after undoes it | Mind (51); its fixed "not caught" line dropped (52) | 51, 52 | `PAI_MEMORY_DOUBT_UNDOES=on`, `PAI_MEMORY_UNSURE_NOT_KEPT=on` |
| `face_question_first` | `known_faces.rs:2997` | A face already known by the asked name gets no look and no save | Mind | 55 | `PAI_FACE_QUESTION_NOT_ASK=on` |
| `gives_another_name`, `rename_asked` | `known_faces.rs:2108`, `:3527` | A different name from the one face asks "known as?" before any rename; a cut question is asked again | Mind | 54, 129 | `PAI_NAMES_RENAME_ASKED=on`, `PAI_NAME_LEARN_FIX=on` |
| `keep_claim_of` | `remember.rs:1806` | A reply claiming a keep or face save with no call is held, then a fixed "not kept" line | Mind | 44, 80 | always |
| `seen_yes::stop_instead` | `seen_yes.rs:943` | A call turning off remarks is redone as a stop of the noticing when the line names the looking | Mind | 35 | `PAI_NOTICING_BY_DEFAULT=on` |
| `seen_yes::run_in` | `seen_yes.rs:1106` | Desk noticing turns on from anyone's spoken ask, and off from anyone's stop or any forget | Contract: consent, as today (line 156) | — | `PAI_NOTICING_BY_DEFAULT=on` |
| `photo_faces::turn` | `photo_faces.rs:114` | A face from a photo is asked about once, in a fixed line | Choice for the ask; the yes kept: R12 (`pai-eyes`) | — | `PAI_PHOTO_FACES=on` |
| `offers_a_keep` | `remember.rs:1983` | An offer to keep said beside a keep is cut | Dropped: it erased the rest of a useful answer | 45 | always |
| `yes_alone` | `remember/heard.rs:362` | A bare second "yes" after a keep is told "already done" | Dropped: the mind has the talk | 53 | `PAI_MEMORY_DONE_YES_AGAIN=on` |
| `forget_may_run` | `remember.rs:442` | The default guard requires a spoken request to forget. An unasked forget waits for a known person's confirmation. Setting the switch to `off` bypasses this guard. | Kept: R12 (`pai-memory`) | 145 | `PAI_FORGET_ASKED` unset (guard on) |
| `keep_back_if_kept_nothing` | `tools.rs:1750` | Restore journal eligibility only for a newly marked exchange after a definite refusal in the same spoken scope. An unanswered save may have succeeded. | Kept: avoid duplicate storage and preserve scope | — | `PAI_REFUSED_KEEP_KEEPS_EXCHANGE=on` |
| `everything_asked` | `remember.rs:542` | Forget-everything runs only for words that ask for everything, said by a face seen saying them | Kept: R12 (`pai-memory`) | 131, 146 | always |
| `HELD_FORGET_FOR`, `one_face_forget_target` | `remember.rs:118`, `:6120` | A held forget waits 60 s (30 s on a one-face line) for the asker's own yes, never reading the kept text out | Kept: R12 (`pai-memory`) | 131, 133 | always |
| `ScopeLease::changes_refused` | `memory_scope.rs:1695` | A carried line runs no forget, correction, rule or yes | Kept: R12 (`pai-memory`) | 133 | `PAI_FACE_STICKY=on` |
| `needs_face::withheld` | `remember/needs_face.rs:83` | With nobody known, nothing about a person is kept | Kept: R12 (`pai-memory`); its wording dropped (81) | 81, 132 | `PAI_MEMORY_PERSONAL_NEEDS_FACE=on` |
| private and secret lines | `remember.rs:12195` | A past line about health or money is told back only to its own asker, and a secret never | Kept: R12 (`pai-memory`, recall's `person`) | — | `PAI_MEMORY_HITS_TOLD=on` |
| `rename_agreed` | `known_faces.rs:549` | A held rename runs only on the known face's own yes | Kept: R12 (`pai-memory`) | 128 | `PAI_NAMES_RENAME_YES=on` |
| `note_confirmed`, `held_save_verdict` | `known_faces.rs:1996`, `:683` | A name is confirmed, and a face saved, only on a plain yes with one near face in view | Kept: R12 (`pai-memory`, `pai-eyes`) | 130, 134 | `PAI_NAMES=checked` |
| `guest::mark_line` | `remember/guest.rs:157` | A stranger's line beside the known person is filed as a guest's and expires in 30 days | Kept: R12 (`pai-memory`) | — | `PAI_MEMORY_GUEST_MARKED=on` |
| `follows_face::theirs` | `follows_face.rs:329` | Room lines move to a person's scope only when it's their voice or their one face | Kept: R12 (`pai-memory`) | 132 | `PAI_MEMORY_FOLLOWS_FACE=on` |
| `journalable` | `remember.rs:8225` | An exchange that kept or forgot something is never journalled | Kept: R12 (`pai-memory`, from `mind/thread`) | 147 | always |
| `OBSERVE_PROMPT`, `named::kept` | `remember.rs:3774`, `remember/named.rs:202` | After a talk, a model call proposes facts to keep; a name only if the person introduced themself, seen | Kept: `pai-memory`'s side of the talk; the name rule R12 | — | `PAI_MEMORY_OBSERVE=on` |
| `said_scope::owner_alone` | `said_scope.rs:57` | A reply goes on `voice/line` as the owner's only while the owner is alone in view | Kept: R12 (`pai-voice`). Not in R12's list: for the PM | — | always |

Off in the product, and dropped: `owner_link::on` (`owner_link.rs:51`), `sole_owner::on` (`remember/sole_owner.rs:31`), `never_kept::on` (`remember/never_kept.rs:57`) and `unplaced_no_ask::on` (`remember/unplaced_no_ask.rs:27`) each return false outside tests. `scoped_session::refuses` (`scoped_session.rs:35`) is the Live route's, and `history_send`, `history_forget` are always off.

### Tools and skills

Design section 5 names skills made by voice as a family that goes, and the mind offers no make. So that family is marked dropped here, though the checklist marks rows 86, 87, 91, 95 and 98 as tests. That's for the PM to rule.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `core_tools_within` (`not_for_me`, `the_time`, `fit_within`) | `tools.rs:1091` | Which functions the model gets this turn, among them a "not said to me" that silences the answer and a clock | Mind (its own asks; the time is in every prompt) | — | `PAI_TOOLS=on`, `PAI_CLOCK=on` |
| `use_skill::section` | `use_skill.rs:212` | Installed skills are offered through one function with a "Your skills" list | Mind (`skills/run`) | 88 | `PAI_USE_SKILL=on` |
| `skill_named::heard` | `skill_named.rs:949` | A line plainly naming a skill runs it as round 1; the model only words the result | Mind | 88 | `PAI_SKILL_NAMED=on` |
| `schedule_asked::force`, `reminders_asked::force` | `tools/schedule_asked.rs:409`, `tools/reminders_asked.rs:217` | A plain timer, reminder or "what reminders" ask forces its function | Mind | 82, 83 | always |
| `look_asked::force` | `look_asked.rs:848` | A plain visual question forces `take_a_look` | Mind | 61 | `PAI_LOOK_ASKED_FORCED=on` |
| `skill_about::told_here` | `skill_about.rs:948` | "Is my water reminder on?" is answered from the skill's own files | Mind | 58 | `PAI_SKILL_STATE_TOLD=on` |
| `app_tools::notes_for` | `app_tools.rs:562` | An app's tools only on the owner's turn; after its result the turn is narrowed to it | Mind | 142 | always |
| `start_app_answer` | `app_triggers.rs:361` | The model may start an app by its trigger words; when the app takes the line, the model is told "say nothing" | Mind; the "say nothing" hand-over dropped (101) | 101 | always |
| `made_run::asked`, `made_turn::asked` | `made_run.rs:614`, `made_turn.rs:220` | A made skill is run or turned on or off by voice only when the owner asked aloud | Mind (`skills/run`) | 89, 90 | `PAI_MADE_SKILL_SAID=on`, `PAI_MADE_SKILL_OFF_SAID=on` |
| `answer_typed` | `tools.rs:1985` | A typed line from the app moves nothing, uses the room's memory, and refuses face calls | Mind for the moves; the faces kept: R12 (`pai-memory`, `pai-eyes`) | 130 | — |
| `language_asked::answer` | `language_asked.rs:196` | The language or voice changes only for a heard line, at most 3 times in 10 min | Mind (the cap would move to `pai-setup`'s helper) | — | — |
| `action_claim::claim`, `worded_limit`, `skill_claim` | `action_claim.rs:582`, `:1654`, `:1000` | A "done" line, a promised duration, or a made skill's on or off, with no act behind it, is held, then "Sorry, I didn't do that" | Mind (an act is done only on `robot/outcome`) | 35, 37, 39, 40, 42, 43 | always; `PAI_SKILL_CLAIM_CHECKED=on` |
| `worded_claim` | `action_claim.rs:3198` | Paraphrased "done" claims matched against phrase tables | Dropped | 36, 38 | always |
| `made_not_on::Guard` | `made_not_on.rs:133` | A second model judges words saying a code skill is on, and replaces them | Dropped | 41 | always |
| `skill_recurring::tell` | `skill_recurring.rs:195` | "A recurring ask is a skill to make" is added to several functions' descriptions | Dropped: it only steered the model | 94 | `PAI_SKILL_RECURRING_TOLD=on` |
| `STANDING_TOLD`, `REMEMBER_TOLD`, `RULE_TOLD` | `skill_recurring.rs:150`, `:169`, `:180` | Steer future actions toward skill creation while keeping facts and reply preferences separate | Dropped: these prompts steer voice skill creation | 94 | `PAI_MAKE_STANDING_TOLD=on` |
| `web_watch_judgement` | `make_skill_local.rs:425` | Ask a model whether the request needs the web, requires repeated checks without prompting or specifies a threshold | Dropped: the mind can clarify a watch versus a one-time lookup | 93 | `PAI_MAKE_WEB_JUDGED=on` |
| `skill_asked::force` | `tools/skill_asked.rs:270` | A plain light-scene or "who made you" line forces that skill | Dropped | 85 | always |
| `make_skill_local::tool`, `made_change::tool` | `make_skill_local.rs:1705`, `made_change.rs:58` | `make_skill` and `change_skill` are offered | Dropped: skills made by voice go | 86, 95 | `PAI_MAKE_SKILL=on` |
| `make_skill_asked::force` | `tools/make_skill_asked.rs:509` | A plain ask for a skill forces `make_skill` | Dropped: skills made by voice go | 86, 87 | always |
| `made_remove::asked`, `made_list::listed`, `made_change::changed` | `made_remove.rs:507`, `made_list.rs:76`, `made_change.rs:168` | Remove, list or change the owner's made skills by voice | Dropped: skills made by voice go (the app keeps them) | — | `PAI_MAKE_SKILL=on` |
| `make_core_offer::candidates` | `make_core_offer.rs:148` | A second model judges whether a built-in skill already does it | Dropped: skills made by voice go | 91 | `PAI_MAKE_CORE_OFFER=on` |
| `MOST_REPAIRS`, `make_no_cannot` | `make_skill_local.rs:42`, `make_no_cannot.rs:947` | A refused draft is redone 3 times, handed to an agent after 2 | Dropped: skills made by voice go | 92, 93 | `PAI_MAKE_SKILL_AGENT=on`, `PAI_MAKE_NO_CANNOT=on` |
| `made_clash::found`, `just_made::note` | `made_clash.rs:221`, `just_made.rs:292` | A new skill that clashes with one on the lamp is held for a fixed question | Dropped: skills made by voice go | — | `PAI_MAKE_SKILL=on` |
| `takes_back` | `make_skill_local.rs:3346` | "No, cancel that" during a build is caught by a word list | Dropped: skills made by voice go | 97, 98 | `PAI_MAKE_SKILL=on` |
| `made_claim` | `action_claim.rs:840` | "I made X" with no make is held | Dropped: skills made by voice go | 95 | `PAI_MAKE_SKILL=on` |
| `made_skill::keep` | `made_skill.rs:10295` | A made skill is held to the voice's caps before it is packed | Dropped with the maker; the install check stays R12 (`pai-skills`) | 154 | `PAI_MAKE_SKILL=on` |
| `skill_write_yes::wait_for_yes` | `skill_write_yes.rs:184` | A skill that sends, or has code, waits for the person's yes to an uncut read-back, by its SHA-256 | Kept: R12 (`pai-skills`) | 127, 154 | `PAI_SKILL_WRITES=on`, `PAI_MADE_SCRIPTS=on` |
| `skill_task_yes::asked_aloud_here` | `skill_task_yes.rs:767` | A pushed skill's task and grants are read back; the yes is kept for that SHA only, with the owner seen alone | Kept: R12 (`pai-control`) | 127 | `PAI_AGENT_SERVICES=on` |
| `tools.rs` one-face forget | `tools.rs:2725` | A bare "forget that" on a one-face line forgets only that person's just-kept fact | Kept: R12 (`pai-memory`) | 131, 133 | `PAI_ONE_FACE_REMINDERS=on` |
| `schedule_whose::caller_among` | `tools/schedule_whose.rs:145` | Schedule calls carry the asker, so "my reminders" lists only theirs and the room's | Kept: R12 (`pai-schedule`; the asker is `mind/hear`'s `who`). Not in R12's list: for the PM | 132 | `PAI_ONE_FACE_REMINDERS=on` |
| `run_write_yes::Waits::next` | `run_write_yes.rs:393` | A skill run's held send is read back as the lamp's own turn, at a pause, to the owner only | Choice for when; the yes kept: R12 | 126 | `PAI_PRIVATE_ROOM=on` |
| `sleep_asked::told` | `sleep_asked.rs:89` | "Go to sleep" says one fixed line, then asks for the same sleep a hand gives | Kept: R9 | 123 | `PAI_SLEEP_ASKED=on` |
| `requested_audio::asks_to_play` | `requested_audio.rs:257` | A recording plays only when the line asks to play one | Kept: the voice's speaking | 156 | `PAI_REQUESTED_AUDIO=on` |
| `say::waits_out_talk` | `say.rs:2969` | An unasked say waits out talk plus 60 s, is held by the care hold, and a sound plays at most once in 30 s | Choice | — | `PAI_SAY=on`, `PAI_SKILL_SAY_WAITS=on` |
| `say::moment_turn` | `say.rs:422` | The model decides whether a noticed moment or a due reminder fits now, or stays quiet | Choice (`mind/moment`; an owed reminder never goes to the mind, contract line 86) | — | `PAI_SAY=on` |
| `say::agent_turn` | `say.rs:765` | An agent's answer is framed for the model as untrusted words, with no functions | Mind | — | `PAI_SAY=on` |
| `say::quoted_turn`, `skill_words::fill` | `say.rs:751`, `skill_words.rs:107` | An authored line is said exactly as written | Kept: the voice's speaking | 157 | `PAI_SAY=on` |
| `alone_guard::Monitor` | `say/alone_guard.rs:21` | An agent's answer to a read is said only while the owner is seen alone | Kept: R12 (`pai-voice`). Not in R12's list: for the PM | — | `PAI_SAY=on` |
| `unplug_guard::deadline` | `say/unplug_guard.rs:137` | "You can unplug me" plays only on fresh proof from the body | Kept: the proof is `pai-body`'s; the voice checks it as it speaks | 42 | `PAI_UNPLUG=on` |
| `ask::permitted` | `say/action/ask.rs:79` | Who may claim `person` on `voice/say`; a lower claim is `outranked`, a late one `too_late` | Contract ("An ask, a claim, an outcome") | — | `PAI_BUS=on` |
| `BodyAsk::called` | `body_ask.rs:94` | The body's plea is said once per let-go, and again only when called by name | Contract (a warning in its skill's own words) | — | `PAI_BUS=on` |

Off in the product, and dropped: `make_queue::on` (`make_queue.rs:89`), `long_make::on` (`long_make.rs:91`), `app_context::on` (`app_context.rs:64`), the walk's exercises (`tools/walk_runtime.rs:175`) and `devices_tools::tools` (`devices_tools.rs:101`).

### The agents' work, reminders, and the linked services

Design section 5 names the agents' work and news as a family that goes from the voice. A send to a service and a task handed to an agent wait for the person's yes at the tool (R12).

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `local_time::told_here`, `hello_told` | `local_time.rs:590`, `:766` | The session is told the clock, date and place, or that the clock isn't set; a hello names the part of the day | Mind | — | `PAI_CLOCK=on`, `PAI_TIME_PLACES=on`, `PAI_KERNEL_CLOCK=on` |
| `staff_note::note` | `staff_note.rs:35` | Words naming an agent tell the model to hand it over, never do it itself | Mind | 99 | always |
| `declared_on` | `agent_tasks.rs:2112` | Which task functions are offered, and what their descriptions say | Mind (it offers start and confirm only, #11875) | 99 | `PAI_TASKS_SIGN_IN=on`, `PAI_TASKS_HARNESS_STATUS=on` |
| `open_work_note` | `agent_tasks.rs:7630` | A note while the last work handed over is still open, or lost after a restart | Mind (the world view and outcomes) | — | `PAI_TASKS_DIR` |
| `whole_ask`, `refused_early` | `agent_tasks.rs:4984`, `:5631` | `start_agent_task` is refused once when it drops most of the ask; one fixed line per refusal code | Mind (the outcome's code) | 35 | `PAI_TASKS_DIR` |
| `task_stop::choose` | `task_stop.rs:441` | Which work the words single out, or ask which; one fixed line per outcome | Mind | 35 | always |
| `task_news::note` | `task_news.rs:2818` | What the model is told of an agent's news, up to 3 tasks in one turn | Mind | — | `PAI_TASK_NEWS_AT_PAUSE=on` |
| `service_records::told::note_now`, `service_read_ids::note_for` | `service_records/told.rs:566`, `service_read_ids.rs:293` | The owner's recent service records and kept ids are told on each owner turn | Mind | — | `PAI_SERVICE_RECORDS_TOLD=on`, `PAI_SERVICE_READ_IDS_KEPT=on` |
| `service_records::told::chosen` | `service_records/told.rs:445` | Filter records to the selected person before ranking by change and request time | Kept: R12 for scope. Mind for ranking | — | `PAI_SERVICE_RECORDS_TOLD=on` |
| `services::tools_told`, `services::waiting_note` | `services.rs:226`, `:947` | The services' functions, with their rules in the descriptions, and a note that a write waits | Mind (it offers no send or read today); the hold stays R12 | 57, 126 | `PAI_SERVICES=on` |
| `redo::fill` | `service_records/redo.rs:306` | A write redone from a record is filled from it | Mind; the send stays R12 | — | `PAI_SERVICE_REDO=on` |
| `reminders::cannot_ring`, `when_not_heard` | `reminders.rs:110`, `:263` | A timer is refused while the ledger can't ring, or when no length or time was heard ("For how long?") | Mind | 35, 84 | `PAI_TIMER_ASKS_HOW_LONG=on` |
| `someone_here`, `OverdueWait::may_begin` | `reminders.rs:329`, `:342` | For overdue delivery, count presence or speech heard less than two minutes ago as someone there | Choice | — | `PAI_SCHEDULE_SPEAK=skill` |
| `stop_said` | `reminders.rs:1095` | Apply a stop within five seconds of an interrupted ring unless a different request cut it | Kept: R4 | — | `PAI_SCHEDULE_SPEAK=skill` |
| `schedule_uncertain` | `tools.rs:3558` | Ask the person to check before retrying a change whose result is unknown | Mind | — | `PAI_SCHEDULE_TOOLS=on` |
| `faq_now::add` | `faq_now.rs:56` | The lamp's agent and model are added to `lamp_help`'s answer | Mind | — | — |
| `SearchPushed::holds` | `search_pushed.rs:153` | After a push on the body, looks are refused for 30 s unless asked in words | Mind; `pai-skills` ends the run | — | `PAI_BUS=on` |
| `stop_scope::scoped` | `stop_scope.rs:256` | A wellbeing stop's kind is taken from the person's own words | Mind | — | `PAI_USE_SKILL=on` |
| `read_back`, `pending_note` | `agent_tasks.rs:2072`, `:5181` | Read the task back from the call's answer and ask; each turn, a task waits for a yes for 120 s | Kept: R12 (`pai-tasks`, `pai-mind`'s `tasks.rs`) | 135, 155 | `PAI_TASKS_DIR` |
| `yes_taken`, `declined`, `yes_may_start_now` | `agent_tasks.rs:4533`, `:5426`, `:6353` | A plain yes after a whole read-back, within 120 s, starts the task; a plain no drops it | Kept: R12 (`pai-tasks`, contract line 156) | 135, 165 | `PAI_TASKS_DIR` |
| `default_agent`, `task_stop::run` | `agent_tasks.rs:2559`, `task_stop.rs:584` | The default agent changes only on the owner's own words; a stop sees only the speaker's own work | Kept: R12 (`pai-tasks`). Not in R12's list: for the PM | — | `PAI_TASKS_DIR` |
| `services::gate` | `services.rs:1433` | A services call needs a line heard live from the owner, and a new write their face seen saying it | Kept: R12 | 126 | `PAI_SERVICES=on` |
| `answers_the_read_back` | `services.rs:928` | A send counts only on the next line after an uncut read-back, within 120 s | Kept: R12 | 126 | `PAI_SERVICES=on` |
| `gate`, its echo tail | `services.rs:1540` | A send begun in the lamp's echo tail needs the asker's voice | Kept: R12 and R2 | 10, 109 | `PAI_SAME_VOICE_FOR=services` |
| `take_attempt` | `services.rs:1291` | A send cut midway is never repeated | Kept: R12 | 164 | `PAI_SERVICES=on` |
| `services::answered` | `services.rs:1613` | A prepared write is read back word for word; a send gets a fixed "say only it was sent" | Kept: R12 for the read-back; the words are the mind's | 126 | `PAI_SERVICES=on` |
| `run_declined` | `services.rs:1114` | A skill run's write waits for a plain yes | Kept: R12 | 127 | `PAI_SKILL_WRITES=on` |
| `after_read` | `services.rs:546` | After a read, only another read or the waiting send runs in that request | Kept: R12 (the services' tool) | — | `PAI_SERVICES=on` |
| `service_contacts::fill`, `service_read_ids::check_write` | `service_contacts.rs:252`, `service_read_ids.rs:340` | A bare name in "to" is filled from the owner's saved address; a write naming an expired read's id is refused | Kept: R12 | — | `PAI_SERVICE_CONTACTS=on` |
| `reports_stop::run` | `reports_stop.rs:144` | Only a heard line stops the reports | Kept: R12 (`pai-cloud`) | 163 | `PAI_REPORTS=on` |
| `told_when_asked::quiet_holds` | `told_when_asked.rs:56` | Quiet hours lift for 5 min for an answer the owner asked for aloud | Contract: no scope holds what a person asked (line 86) | — | `PAI_TOLD_WHEN_ASKED=on` |
| `task_news::by_skill` | `task_news.rs:60` | News waits for a skill's `from: tasks` ask, is let go after 12 h, and is offered once more after a cut | Contract (lines 154, 155, 173) | — | `PAI_TASK_NEWS=skill` |
| reminder retries | `reminders/consumer.rs:174` | A cut reminder is offered again (3 light cuts); one stopped over its ring is never offered again | Contract (line 173; the stop is R4) | — | `PAI_SCHEDULE_SPEAK=skill` |
| `quiet_for_news`, `TaskNews::overdue` | `task_news.rs:190`, `:1678` | News waits for a pause and someone there; after 10 min, one fixed "excuse me" line | Choice | — | `PAI_TASK_NEWS_AT_PAUSE=on` |
| `hand_wait::watch` | `hand_wait.rs:115` | 20 s after a hand-over still queued, one fixed "your computer is waking up" | Choice | — | `PAI_SAY=on` |
| `Offer::may_begin` | `reminders.rs:588` | A reminder over an hour late is said only with someone there; a late one waits for a pause | Choice | — | `PAI_SCHEDULE_SPEAK=skill` |
| `new_work_after_news` | `agent_tasks.rs:1760` | Word lists force a hand-over for new work asked just after news | Dropped: news must not force a hand-over | 100 | `PAI_TASKS_AFTER_NEWS=on` |

Off in the product, and dropped: `policy_goals::on` (`policy_goals.rs:62`), `reminder_waits::on` and the day shed each return false, and the watches, app messages, attachments, marks and progress news (`watches.rs:464`) have no switch set. The memory's night pass (`nightly`, `tiers_night`) is its own model call, outside any turn: `pai-memory`'s, not a hook here.

### The first-run walk, the topic readers, and the eyes

The mind reads the world view itself, so the readers that tell the model state go to it. Design section 5 names the first-run walk as a family that goes from the voice.

| Hook | File:line | What it decides | Fate | # | Switch |
|---|---|---|---|---|---|
| `MAX_UTTERANCE_BLOCKS` | `activity.rs:19` | A line that runs on unbroken is split every 120 s | Kept: the voice's hearing | 31 | — |
| `CALL_SPEECH_BLOCKS` | `activity.rs:30` | A line that is only the name holds its end up to 3 s | Kept: the voice's hearing | 112, 138 | `--call-wait-ms` |
| `first_words_kept` | `activity.rs:55` | A line said over the lamp reaches back 1.6 s for its first words | Kept: the voice's hearing | 136, 137 | `PAI_FIRST_WORDS=kept` |
| `GapRide::rides` | `privacy_gap.rs:151` | When the slide's readings lapse, the turn in flight is cut; it goes on if the slide reads open within 1 s | Kept: R7 (`pai-gate`) | — | `PAI_PRIVACY_RIDES_STALL=on` |
| `control_turn::refused` | `control_turn.rs:110` | A paired computer's turn is refused while muted, paused, in a talk or speaking | Kept: the voice's whose-turn | 17 | — |
| `ControlTurns::admitted` | `control_turn.rs:247` | The next line inside a computer's turn is answered as said to the lamp | Contract: `called.why: computer` (lines 18, 41) | 17 | — |
| `someone_turned_to_lamp` | `bus_out.rs:671` | Whether a face is turned to the lamp | Mind: the world view's `people[].facing` (line 23) | 3 | — |
| `RoomTold::at` | `room_told.rs:693` | Busy or quiet from lines left unanswered; two lines left as talk end the conversation, so the name is needed again. Live in the product | Mind: the world view's busy room (line 23) | 2, 3 | `PAI_SPOKEN_TO=on` |
| `world_told::line` | `world_told.rs:117` | A "what I know now" line from `world/state` in the system message, 120 words at most | Mind (it reads the world view) | — | `PAI_BUS=on` |
| `light_told::line` | `light_told.rs:42` | The light's state is told | Mind | 56 | `PAI_LIGHT_TOLD=on` |
| `AirTold::now_line` | `air_told.rs:122` | How the air is, beside every request | Mind: the world view's air | — | `PAI_AIR_FACTS=on` |
| `HealthTold::seen` | `health_told.rs:70` | A part in error is told once a session, to say only if asked | Mind: the world view's health | — | `PAI_HEALTH_FACTS=on` |
| `services_told::note_for` | `services_told.rs:80` | Only the owner's line is told which services are linked | Mind | 57 | `PAI_SERVICES_TOLD=on` |
| `desk_time::told` | `desk_time.rs:104` | Sitting time is told only to a heard line with exactly one face in view | Mind; the one-face scope stays with the tool | — | `PAI_DESK_TIME=on` |
| `with_character` | `chosen_voice.rs:76` | The owner's chosen character is added to the instruction | Mind | — | `PAI_CHOSEN_VOICE=on` |
| `CALLED_NOTE` | `provider_worker.rs:6627` | A line that is only the name: say "Yes?" and wait | Mind | 110 | `PAI_SECOND_NAME_CARRIES=on` |
| `STOPPED_NOTE` | `provider_worker.rs:6638` | After a touch stop, the next request is told what it was saying is over | Mind | 152, 161 | — |
| `look_told::turn_text`, `cant_tell_note` | `look_told.rs:167`, `:85` | The look turn carries the asker's question and memory's hits; say "can't tell" rather than guess | Mind | 65, 66, 149 | `PAI_LOOK_SAYS_CANT_TELL=on` |
| `Look::turn`, `look_outlasts_wordless_on` | `sight.rs:341`, `:100` | A look waits 2.6 s at most for its picture, and outlasts wordless sound | Mind | 61, 65, 68, 69, 148 | `PAI_LOOK_OUTLASTS_WORDLESS=on`, `PAI_LOOK_CARRIES_STILL=on` |
| `reminder_policy::checked_note` | `provider_worker/reminder_policy.rs:79` | A due item is worded for the model: on time, late, overdue, "Again:" | Mind, at the choice's go (`mind/moment`) | — | — |
| `reminder_policy::plain` | `provider_worker/reminder_policy.rs:119` | A lone, on-time item is said as written, with no model | Kept: the voice's speaking | 157 | — |
| `AirTold::due` | `air_told.rs:88` | After 10 min of stuffy air, once in 3 h, the model may suggest a window | Choice: the stuffy-air skill's impulse | — | `PAI_AIR_FACTS=on` |
| `skill_writes_told::untold` | `skill_writes_told.rs:54` | Each made skill's send is told once, to whoever speaks next | Choice: owed news (lines 154, 171) | — | `PAI_SKILL_WRITES=on` |
| `agent_switch_told::ended_note` | `agent_switch_told.rs:36` | Work ended by an agent switch is said as the lamp's own line | Choice: owed news (line 154) | — | — |
| `rings_offline` | `offline_rings.rs:185` | With the link down, a due timer rings from a ready-made clip | Choice (a go with the mind away, line 141); playing the clip stays the voice's | 159 | `PAI_OFFLINE_RINGS=on` |
| `lamp_lines_owner::of`, `Desk::at` | `lamp_lines_owner.rs:78`, `at_desk.rs:173` | The lamp's own lines are kept in the owner's memory while the owner or nobody is at the desk | Kept: R12 (`pai-memory`, `eyes/who`) | 132 | `PAI_LAMP_LINES_OWNER=on` |
| `sign_in::may_start` | `sign_in.rs:721` | `sign_in_computer` runs only if the person asked, or said yes to the offer in time | Contract: consent (line 156) | — | `PAI_TASKS_SIGN_IN=on` |
| `sign_in::run`, its `heard` check | `sign_in.rs:1054` | Only a heard line starts or answers a sign-in, within 2 min of the question | Kept: R12 (`pai-tasks`) | — | `PAI_TASKS_SIGN_IN=on` |
| `sign_in::scrub` | `sign_in.rs:213` | The sign-in code and email are cut from the thread, history and journal | Kept: R12 (the mind's thread, as 147) | — | — |
| `AskAgain` | `sign_in.rs:65` | The sign-in question is asked unprompted, again after 30 s, 3 times at most | Choice: owed news (line 154) | — | `PAI_TASKS_SIGN_IN=on` |
| `publish_state`, `tell_walk` | `onboarding.rs:4162`, `:4247`, `coordinator.rs:18141` | Forward setup state even outside a walk when an explicit start is required. Only the second walk sets this flag. | Dropped with the second walk. Keep the ordinary walk and first-update notices. | — | `walk_v2::on()` returns false outside tests (`onboarding/walk_v2.rs:64`) |
| `Onboarding::tick` | `onboarding.rs:4153` | The walk's steps start unprompted after 3 s of quiet with a face in front | Choice; the walk goes (design section 5) | 102 | `PAI_ONBOARDING=on` |
| `Onboarding::heard` | `onboarding.rs:3654` | Walk steps end on the person's words, by fixed lists in seven languages | Mind; the walk goes | 102 | `PAI_ONBOARDING=on` |
| `fixed_words`, `own_line` | `onboarding.rs:1727` | The walk's fixed lines, and the first update's wait line, are said as written | Mind; the walk goes | 102, 160 | `PAI_ONBOARDING=on`, `PAI_FIRST_UPDATE=on` |
| `model_words`, `may_open_a_step` | `onboarding.rs:1831` | Step words are cut from the model's reply during the walk | Mind; the walk goes | 102 | `PAI_ONBOARDING=on` |
| `yes_or_no` | `onboarding.rs:7318` | A consent (room sounds, expressions) or the face save is read from a short yes or no | Kept: R12, in setup (consent, line 156) | 134 | `PAI_ONBOARDING=on` |
| `RoomTold::due_in_request` | `room_told.rs:772` | The model is told "the room has gone quiet" | Dropped: off by `unless_simple` (`:813`) | — | `PAI_ROOM_FACTS=on` |
| `SecondLook::finished` | `second_look.rs:152` | A silent answer after the name was heard is asked again with "you were called" | Dropped: off by `unless_simple`; the name goes as `called.why: name` | — | `PAI_SECOND_LOOK=on` |
| `about_on`, `odd_words_on` | `look_told.rs:36`, `:47` | The look tool's description steers the model to look, garbled questions too | Dropped: steering by a tool's text | 59, 60 | `PAI_LOOK_ASKED_ABOUT=on`, `PAI_LOOK_ODD_WORDS=on` |
| `look_at_once::wanted`, `LookFirst::piece` | `look_at_once.rs:40`, `look_first.rs:84` | A fixed "Let me look." at once, and every word after it in the round held | Dropped | 62, 63 | `PAI_LOOK_SAYS_AT_ONCE=on`, `PAI_LOOK_BEFORE_WORDS=on` |
| `look_answer_outlasts_on` | `sight.rs:149` | A look's cut answer is replayed within 30 s | Dropped | 64 | `PAI_LOOK_ANSWER_OUTLASTS=on` |

Off in the product, and dropped: `paused_end` (`pause_join.rs:45`, `PAI_ENDPOINT_PAUSE_JOIN` unset), `quiet_by` (`name_bright.rs:211`, a shadow measure), `Desk::owner_away` (`at_desk.rs:200`), the walk's second version and `required_face`. The Live route's own copies of the readers (`provider_worker.rs:1679` and the notes beside it) don't run: the product runs the second route alone.

Kept rules with no row, as they decide nothing around the call: `hand_controls` (R5, R6, R9), `control_mute` (R6), `privacy`, `privacy_bus`, `physical_privacy`, `slide_wiring`, `privacy_indicator` (R7), `slide_wake` (R7, R9), `ring_caps` (R11), `ring_asleep`, `ring_night` (R9's face), `look_topic` (R8), `eyes_bus::ask_fenced` (R12), `unstarted_frames` and `options` (the voice's hearing and R1), and `head_cue` (a reflex). The rest of the voice's files are its plumbing.

### What this part found

- **Making skills by voice.** Design section 5 says the family goes, and the mind offers no make, so its rows are dropped here. The checklist marks rows 86, 87, 91, 95 and 98 as tests for the mind. The PM rules which.
- **Five rules kept for a person's data aren't in R12's list:** `schedule_whose` (whose reminders a line can see), `alone_guard` (an agent's answer said only to the owner alone), `default_agent` and `task_stop::run` (only the owner changes the agent; a stop sees only the speaker's work), and `said_scope::owner_alone`. Either R12 names them, or they go.
- **`who` is stricter than today.** The contract's `who` is never "just the one face in view", so the session person's hold, the face gap and the sticky face go, not move.
- **Not row by row:** `remember.rs` (about 57,000 lines), `agent_tasks.rs` (20,000), `made_skill.rs` and `make_skill_local.rs`, and `onboarding.rs` were read by their definitions, switches and notes, with the checks inside a family folded into its row.
