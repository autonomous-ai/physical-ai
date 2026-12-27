# The 56 tests of the old voice, on the software without it

Mirror replay, 27 Dec 2026, by reading alone, on `8b43bfc5ba`. "Rule" is meant strictly here: also the name, the touch and the safety of the arm count as one, which our design rules allow. "Missing" also holds what was left out on purpose (a fixed silence after "Hey Lamp", a fixed window of 15 s, the guided walk through set-up).

**32 general · 11 rule · 13 missing**

Reviewed `first/build-7-u7` at `8b43bfc5ba`, the latest remote head at the time of reading. Of the 13 earlier gaps, **8 have an implementation now and 5 remain open**, using the grouped numbering below.

The 56 tests are listed in `os/docs/brain-v3-mind-checklist.md:201–295`. `hear-and-speak.md` contains the separate migration checklist. I use the grouped test order and include the original test ID for verification. General means the model receives the relevant fact or action. Rule means dedicated code or a fixed case-specific instruction decides it. Missing includes incomplete replacements. This is a code review, without running the tests.

Paths are relative to `os/crates/`. For example, `mind/call:1874` means `os/crates/mind/src/call.rs:1874`.

| # | Test | State | How the new software handles it |
|---:|---:|---|---|
| 1 | 2 | General | Follow-up after an answer. Mind's addressee judge reads the preceding conversation and who is facing it. `call/verdict` · `mind/for_me:471–475`, `mind/for_me.md:2`. |
| 2 | 3 | Rule | Room conversation goes to the judge, but a recognized opening name or sufficient acoustic score directly admits the line. `name/heard` → `call/verdict` · `mind/call:1841–1846,1874`. |
| 3 | 16 | Rule | A tap admits speech for eight seconds, with an allowance for speech already beginning. `touch/event` → `call/verdict` · `mind/call:94–97,1864–1873`. |
| 4 | 17 | General | Answer to the lamp's question. Mind presents the preceding exchange and outstanding question to the judges. `hearing/line` · `mind/begun:967–973,1049–1052`. |
| 5 | 107 | Missing | Wordless ordinary noise is excluded, but a wordless named call may produce a spoken question. The required silent look is optional. `call/verdict` · `mind/aloud:50`, `mind/held:1271–1274`. |
| 6 | 108 | Missing | A later question can pass the general judge. I found no equivalent of the 15-second allowance revoked by a stop. `call/verdict` · `mind/call:1386–1392,1874–1885`. |
| 7 | 110 | Missing | The opening explicitly demonstrates answering “Hey Lamp” with “Yeah?” The required five-second silent wait is absent. `voice/line` · `mind/lib:1323–1324`. |
| 8 | 142 | Missing | Paired app tools are offered on ordinary admitted lines without requiring a name or an outstanding question. `apps/tools` → `apps/call` · `mind/begun:1036–1047`, `mind/app_tools:73–95`. |
| 9 | 35 | General | Act completion, failure and waiting are given back to Talk. `act/progress` · `mind/outcomes:416–435`, `mind/lib:3593–3607`. |
| 10 | 37 | General | Light duration and ending condition come from the requested job rather than a separate claim checker. `act/ask` · `light/jobs:197–206`. |
| 11 | 39 | General | Snooze has a schedule action and an actual result. `schedule/call` · `schedule/tools:1807`, `mind/outcomes:417–433`. |
| 12 | 40 | General | Removing or switching a skill produces a result with the resulting state. `skills/turn` · `mind/tasks:784–802`, `act/settings:134–152`. Persistence remains imperfect. |
| 13 | 42 | Rule | The readiness sentence is gated independently on the matching physical preparation reaching Ready. `body/unplug_state` · `skills/main:6123–6134,6147–6148`. |
| 14 | 43 | Rule | A successful forget reply with zero removals is rewritten as unsuccessful. `memory/forget` · `mind/acts:1330–1334`. |
| 15 | 44 | General | Save and replacement return the memory service's result, including a stale replacement. `memory/remember` · `mind/acts:1202–1229`. |
| 16 | 80 | Rule | The face actor requires a returned remembered name before reporting success. `eyes/who` · `act/own_face:194–208`. |
| 17 | 95 | General | Building and completed installation have distinct receipts. Later work reports the end. `skill-make.sock` → `tasks/progress` · `mind/tasks:765–790`. |
| 18 | 46 | General | Talk already receives remembered facts and is offered saving when requested. No separate repeated-offer detector. `memory/page` · `mind/remembered:47–57`, `mind/acts:760`. |
| 19 | 48 | General | Person-specific pages and recall are read ahead of the answer. `memory/page`, `memory/recall` · `mind/begun:560–565`. |
| 20 | 49 | General | Explicit remembering uses the ordinary save action. `memory/remember` · `mind/acts:1187–1205`. |
| 21 | 50 | General | The action asks for the person's own words. The program accepts the model's text without proving word provenance. `memory/remember` · `mind/acts:760–762,1187–1198`. |
| 22 | 51 | General | A correction names the earlier fact and replaces it through memory. `memory/remember` · `mind/acts:801–808,1213–1229`. |
| 23 | 54 | Missing | A face rename has confirmation, but “Call me Sam” can become a standing address preference directly, bypassing the requested rename exchange. `eyes/who`, `memory/remember` · `act/own_face:230–238`, `mind/acts:766–773`. |
| 24 | 55 | General | The known person's name and previous history are supplied in the opening. `memory/page` · `mind/remembered:47–57`. |
| 25 | 129 | Rule | A near match triggers spelling instructions and a separately confirmed replacement name. `eyes/who` · `act/own_face:25–27,230–246`, `msgs/robot_tools:232–237`. |
| 26 | 61 | General | Talk is given `see`, a current JPEG and capture time. `camera/glimpse` · `mind/see:35–36`, `mind/lib:4640–4646`. |
| 27 | 65 | General | History identifies which earlier answer came from a picture. Talk can take another picture. `camera/glimpse` · `mind/held:1131–1135`, `mind/begun:1031–1033`. |
| 28 | 66 | General | The picture result explicitly identifies uncertainty when reading blurred print. `camera/glimpse` · `mind/see:82–88`. |
| 29 | 67 | General | The model receives the captured image to read figures directly. There is no independent numeral verifier. `camera/glimpse` · `mind/see:98`, `mind/lib:4642–4645`. |
| 30 | 148 | General | The common interruption path dismisses ended turns containing no words. An outstanding look can continue. `hearing/turn` · `mind/lib:1132–1137`, `speak/desk:332–338`. |
| 31 | 149 | General | A picture is associated with its originating line and function-call ID. A newer answering turn supersedes the old one. `camera/glimpse` · `mind/lib:2614,4644–4645`. |
| 32 | 82 | General | The model chooses between setting a timer and reading the current timers. `schedule/call`, `world/state` · `schedule/tools:219`, `mind/begun:839–846,869`. |
| 33 | 83 | General | Actual reminders are described from World or obtained through the list action. `world/state`, `schedule/call` · `mind/begun:839–846`, `mind/acts:1379–1381`. |
| **34** | 84 | **Rule** | An exact instruction supplies “For how long?” when no duration was given. `schedule/call` · `schedule/tools:219,234`. |
| 35 | 86 | General | The model distinguishes a request for a reusable skill from ordinary work, then sends the complete wish. `skill-make.sock` · `mind/tasks:297–299,758–761`. |
| 36 | 87 | General | A recurring skill carries a schedule. A one-off skill runs immediately. `schedule/call`, `tasks/request` · `mind/tasks:409–415`, `mind/lib:4182–4204`. |
| 37 | 88 | Missing | Descriptions and execution exist. I found no ordinary Talk action for reading back the installed skill's detailed permissions without running it. `skills/brief` · `mind/bus_door:838–856`, `mind/tasks:404–415`. |
| **38** | 89 | **General** | The owner's made-skill examples become offered functions. The model selects the matching skill from its words. `tools.json` → `skills/run` · `mind/acts:534–561,1169–1177`. |
| **39** | 90 | **Rule** | Switching uses `turn_skills`. A disabled invocation returns a fixed refusal forbidding implicit reactivation. `skills/turn` · `skills/lib:645,12036`, `mind/acts:609–618`. |
| **40** | 91 | **Missing** | Existing skills and creation are both offered, but no step requires offering a matching installed skill before building another. `skills/brief`, `skill-make.sock` · `mind/tasks:297–299,409–415`. |
| **41** | 98 | **Missing** | Generic agent cancellation exists. The separate skill-building request accepts make and remove, with no corresponding amendment operation for an active build. `skill-make.sock` · `mind/tasks:758–763`, `mind/lib:4124–4130`. |
| 42 | 99 | General | Named agents and computers are offered as real destinations. The request carries the selected place. `tasks/request` · `mind/tasks:180–205`, `mind/lib:4207–4212`. |
| 43 | 105 | Missing | Skills records that it spoke, but the general action-result renderer does not carry that fact through to suppress a second narration by Talk. `act/progress` · `skills/main:2843–2848`, `mind/outcomes:416–441`. |
| **44** | 56 | **General** | Talk reads and describes actual lamp colour and level. `world/state` · `mind/now:218,427–428`, `mind/lib:804`. |
| **45** | 57 | **Missing** | Talk knows offered functions and computer destinations. I found no complete speaker-specific inventory of linked services and permitted sends in its question. `world/state` · `mind/begun:582–593,997–1047`. |
| 46 | 58 | General | An ordinary skill-state request omits `to` and reads its current switch without changing it. `skills/turn` · `mind/acts:609–618,1337–1343`. |
| **47** | 5 | **General** | Weather and other changing information are looked up through the search actor. `search/ask` · `mind/lib:1308–1311`, `mind/looked:441–450`. |
| 48 | 70 | Rule | The stream parser recognizes written function calls and removes them from speech, then tells the model what happened. `voice/line` · `mind/marks:388–395`, `mind/lib:2879–2902,5039–5047`. |
| 49 | 72 | General | An eligible tool-free answer is reconsidered against the deeds, with functions available to complete it. `mind/decision` · `mind/lib:2525–2535,2821–2828`. This is conditional on the model supporting the look back. |
| **50** | 76 | **Rule** | Eight rounds exhaust the tool loop. Failure becomes a spoken trouble line on an ordinary asked turn. `voice/line` · `mind/lib:2501,2675–2679,5022`, `mind/aloud:1313–1326`. |
| **51** | 78 | **Missing** | Recall is bounded at 400 ms and returns partial findings. That reduces waiting, but does not establish the required listening signal and two-second first word. `memory/recall` · `mind/lib:90,4716–4719`. |
| **52** | 120 | **Missing** | Talk receives loudness and wordlessness and may ask for repetition. No once-only retry state is supplied for this case. `hearing/line` · `mind/held:1232–1247,1271–1274`. |
| 53 | 140 | General | Wordless noise settles without a new answer. A genuine newer turn supersedes the earlier one. `hearing/turn`, `call/verdict` · `speak/desk:332–338`, `mind/lib:1129–1145,2731`. |
| **54** | 161 | **General** | Heard and unheard text are reconstructed from playback and placed beside the next request. `speaker/played`, `voice/now` · `mind/aloud:1166–1179`, `mind/held:1279–1291`, `mind/begun:990–995`. |
| 55 | 102 | Missing | First-meeting facts exist. The former guided setup walk, including the current Wi-Fi step and its fixed checks, was deliberately retired. `world/state` · `mind/now:473–507`, `hear-and-speak.md:339–341`. |
| **56** | 153 | **Rule** | Mind detects distress, obtains the regional line and separately carries it through speech when owed. `hearing/line` → `voice/line` · `mind/care:171–184,224–226`, `mind/aloud:920–926,1310–1312`. |

**The 13 earlier gaps**, using their grouped sequence numbers, now divide into general handling at **38, 44, 47, 54**, dedicated rules at **34, 39, 50, 56**, and remaining gaps at **40, 41, 45, 51, 52**.

The counts describe implementation paths. They do not certify model compliance or measured timing. The older standalone `voice-cases` file was unavailable, so the historical comparison assumes the grouped checklist order.
