ROW | A half hour at the desk | 0 of 10 | virtual 10, lamp 0 | kinds: job finishes during a story, conversation, absence, just before return or in quiet (2 each) | build b7bb3b67f0

**All ten half-hours finished. Every one had a late timer.** A clean play required timely reminders, a visible or audible acknowledgment of a newcomer during quiet, and a greeting before any waiting news. I treated the order of the greeting and news as a judgment about conversational flow. The counts overlap.

1. **10/10 timers waited for the lamp to finish its story.** The lamp started announcing the timer 19.0–24.0 s after the due event (median 22.0 s). There was no ring change in the meantime. The scheduler reported only 2–49 ms of lateness. Mind requests a spoken turn in [mind/owed.rs:182–194](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/mind/src/owed.rs#L182-L194). Act queues it behind the current answer in [act/turns.rs:924–925](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/act/src/turns.rs#L924-L925) and [act/turns.rs:1231–1239](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/act/src/turns.rs#L1231-L1239). In scene 1 the notes result got the next turn ahead of the timer.
2. **In 6/10 scenes a second person arrived during a quiet moment. The lamp acknowledged none of the six.** In scenes 3, 4, 5, 8, 9 and 10, both people faced the lamp. For the next ten seconds it kept facing the first person, continued its idle movement, and gave no light change or greeting. World saw the new face. [attention/lib.rs:884–899](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/attention/src/lib.rs#L884-L899) keeps the current face on a tie and [expression/notice.rs:448–453](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/expression/src/notice.rs#L448-L453) detects an arrival only when the room changes from empty to occupied. I excluded two arrivals during a dance and two during speech.
3. **4/10 returns had a job result waiting. All four heard “Your notes are tidy” before “Welcome back.”** In scenes 3, 4, 8 and 9 the greeting followed the news by just 0.38–0.40 s. Mind releases pending work once the requester is in view in [mind/owed.rs:758–775](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/mind/src/owed.rs#L758-L775). A separate greeting from Thought then waits for the voice in [act/turns.rs:1251–1266](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/act/src/turns.rs#L1251-L1266). The greeting wording and timing depend on the scripted model.

All ten dances stopped on request. Every timer and job result was heard once. In scenes 2 and 7 the first attempt to deliver the job result was cut with zero words heard, then delivered once. The lamp never answered the side conversation or spoke to an empty room.

[Ten scenes and recordings](https://github.com/autonomous-ai/physical-ai/actions/runs/51859412869) ran at normal speed on four x86 workers with simulated faces, scripted voices and a stand-in job. The simulator gives speech to the first face only. These are observations of those ten scenes.

## Evidence for each half-hour

[Build](https://github.com/autonomous-ai/physical-ai/actions/runs/51856439572) and [scene generator](https://github.com/autonomous-ai/physical-ai/blob/2055f69d72385c15d68a40d3abd13695e8fe683a/os/tools/brain-v3-acceptance/made-scene.py#L642-L725). Each scene started with a fresh lamp and ran for 1,800 s without skips or resets. Each covered twelve events, including a call, a question, a dance interrupted by a stop, a timer that expired while the lamp told a story, a second person, a conversation, a longer job and a return. The job took 150 s. Each of the five timing arrangements was used twice. The side conversation used two faces, the first looking away and speaking, and an intervening stretch of speech without words.

The separate setup rehearsal first failed before launch because the body controller requires a private parent directory. The [225-second rehearsal](https://github.com/autonomous-ai/physical-ai/actions/runs/51858824623) succeeded under the runner’s home folder. Neither attempt was a half-hour scene. No product changes were made.

The timer column runs from the first due event to the start of the completed spoken alert. I used the [existing ten-second timer allowance](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/tools/brain-v3-acceptance/check.py#L4944-L4981). No human was talking at the deadline. Each timer finished being announced 21.7–26.8 s after the due event. The room was already occupied for every second arrival. The last column shows when the returning visitor first heard the greeting, measured from arrival.

| Scene | Timer label | Alert delay | Second arrival | Job result | Greeting delay |
| ---: | --- | ---: | --- | --- | ---: |
| 1 | tea | 23.824 s | During story, excluded | After story | 1.422 s |
| 2 | bread | 22.958 s | During dance, excluded | Interrupted, heard once | 1.442 s |
| 3 | soup | 24.000 s | No acknowledgment | Before greeting | 3.821 s |
| 4 | pasta | 24.020 s | No acknowledgment | Before greeting | 3.682 s |
| 5 | rice | 19.000 s | No acknowledgment | In quiet | 1.842 s |
| 6 | eggs | 24.021 s | During story, excluded | After story | 1.145 s |
| 7 | coffee | 19.000 s | During dance, excluded | Interrupted, heard once | 1.543 s |
| 8 | laundry | 18.999 s | No acknowledgment | Before greeting | 3.821 s |
| 9 | cake | 20.959 s | No acknowledgment | Before greeting | 3.682 s |
| 10 | potatoes | 18.960 s | No acknowledgment | In quiet | 1.043 s |

## Recording index

Each `desk-N` artifact contains `room.jsonl.gz` and `recorded.json`. The numbers in this table are the original recording sequence numbers, also in the first field of each index row. The index keeps the ring changes and joint positions. For spoken replies I matched each line with its voice outcome, including cuts. The alert column points to the completed line. The time in the previous table uses the preceding switch to speaking. An exact greeting is recorded at its start.

| Scene | Folder | Timer due | Wait → grant | Alert | Second face | Job line | Greeting |
| ---: | --- | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | rs-25224543 | 420239 | 420245 → 429974 | 431272 | 419823 | 429941 | 794011 |
| 2 | rs-25224547 | 431708 | 431717 → 441186 | 442592 | 89508 | 568419 | 769242 |
| 3 | rs-25224545 | 477253 | 477265 → 486850 | 488142 | 335494 | 791272 | 791492 |
| 4 | rs-25224545 | 319998 | 320008 → 329774 | 331174 | 306610 | 702247 | 702463 |
| 5 | rs-25231621 | 407178 | 407185 → 414795 | 416143 | 513657 | 239453 | 783291 |
| 6 | rs-25231628 | 400951 | 400964 → 410997 | 412405 | 401832 | 413665 | 814070 |
| 7 | rs-25231626 | 393938 | 393947 → 401476 | 402865 | 80380 | 539763 | 742257 |
| 8 | rs-25231623 | 387616 | 387622 → 395258 | 396673 | 325818 | 799292 | 799506 |
| 9 | rs-25234659 | 364040 | 364049 → 372425 | 373760 | 349457 | 721615 | 721836 |
| 10 | rs-25234708 | 458744 | 458759 → 466556 | 468048 | 549826 | 245944 | 799445 |

In scene 3 the job finished while the room was empty at 1,491.441 s. The owner returned at 1,747 s. Act gave the job a turn at record 790050, queued the greeting at 790303 and released it at 791307. The job line ended at 1,750.422 s. The greeting began at 1,750.821 s. The request came from [the scripted Thought model](https://github.com/autonomous-ai/physical-ai/blob/2055f69d72385c15d68a40d3abd13695e8fe683a/os/tools/brain-v3-acceptance/made-scene.py#L719-L721). The stand-in otherwise stayed quiet, so the second-visitor finding covers the automatic head and light response. A live model could choose another greeting or timing.
