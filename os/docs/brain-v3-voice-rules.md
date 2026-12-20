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

<!-- Core Loop: tools and the *_asked tools, memory, reminders, setup, the *_told topic readers, apps, agents, service records, cameras and the day's files. -->
