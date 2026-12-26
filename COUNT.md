ROW | You set up a new lamp, learning a face | 15 of 20 | virtual 20, lamp 0 | kinds: 20 independent cases, 44 additional probes counted separately | World 718d717c2a + setup 45f3b6d77b + virtual tracks and speech 2536bb8a14

[All 64 decisions](https://github.com/autonomous-ai/physical-ai/actions/runs/51922844700/job/160543305805) · [Runner](https://github.com/autonomous-ai/physical-ai/commit/d8f9e4cb8e60c6fb92db1f8c787782709dec5881) · [Build and recognition tests, 5/5](https://github.com/autonomous-ai/physical-ai/actions/runs/51921204550/job/160528604754). No lost or interrupted trials. These start after the phone step.

**Case 15 needs attention.** A known person left, a stranger sat in the same place 600 ms later, and setup started when that person appeared. The camera tracker reused the id. World still showed the former person's identity 800 ms after the switch. Setup marked the step complete on the first tick of the stranger's appearance, without a save request. The first person's stored face was unchanged. The virtual recognition service holds a match for up to three seconds without a new result in `sim/src/who_here.rs`. Setup accepts a visible face with a person id in `setup/src/meeting.rs`. The trial shows a stale association crossing that boundary. It does not establish the duration on hardware.

## Independent cases

| Cases | What happened |
|---|---|
| 1–5 | Passed. Full affirmative phrase, direct request, refusal, no reply and deferral. |
| 6 | Turned away. No save. The reason was `not_them` and the reply asked the person to face the lamp again. It did not explain that the lamp could not see their face. |
| 7 | Far away. The same generic reply omitted the instruction to come closer. On approaching and asking again, the person was saved correctly. |
| 8–14 | Passed. A pair followed by a single face, offscreen consent, corrected name, nickname, Spanish name, memory of words alone, and a previously saved face on a new setup. |
| 15 | The stale identity described above completed the step for a stranger. |
| 16 | Passed with visit counting off. |
| 17 | The face was saved. The virtual eyes have no visits-on path to verify the second source of completion. Counted as a miss. |
| 18–19 | Passed. Forgetting survived restart, and interruption after consent did not record a save. |
| 20 | The shared slide also blocked hearing. No save or spoken direction. Setup ended. |

The requests for cases 6 and 7 had no usable in-line sample. The check in `who_here::Recognition::asked` returns `not_them` before the separate distance and visibility checks in `Taking`. The wording is the scripted response to the tool reason.

## Additional probes

| Answer or situation | First save | Repeat requested | Evidence |
|---|---:|---:|---|
| “Yes.” 200 ms | 0/4 | 4/4 | Two frames inclusive, one moving. World assigned no face. |
| “Yes.” 400 ms | 4/4 | 0/4 | Three frames inclusive, two moving. |
| “Yes.” 600, 800, 1000 ms | 12/12 | 0/12 | Four, five and six frames respectively. |
| “Yes.” 2000 ms control | 4/4 | 0/4 | Eleven frames. |
| Turned on arrival or before answering | 0/8 | 8/8 | No usable sample during the line, `not_them`. |
| Turned just after answering | 0/4 | 4/4 | No sample for saving, `no_face`. |
| Different person after the answer | 0/4 | 4/4 | Same id, visible gap, `not_them`. |
| Parent in front of seated child | 0/4 | 4/4 | Shared id throughout, parent alone speaking, child back in view before saving. Two each at 0.42 and 0.36 box overlap. All `not_them`. |

In this fixture the camera ticks every 200 ms. World requires three looks. The 400 ms answers include the closing frame. This is not a timing guarantee for other camera rates. The hearing input supplies the measured duration and leaves speaker attribution to World, just as the hearing service does. The lamp programs deciding whether to save are unchanged. The camera uses synthetic samples and the turned-head scenes withhold a usable sample while facing away.

## Previous runs

[Run 51919541892](https://github.com/autonomous-ai/physical-ai/actions/runs/51919541892/job/160533035540) on `e43cba7728` scored 6/20. Its simulator supplied a speaker but omitted the sound duration required by the new act. Even the two-second controls got `cant_tell_who_asked`. [Run 51915655249](https://github.com/autonomous-ai/physical-ai/actions/runs/51915655249/job/160519541507) on the earlier `bc7fc1edef` scored 16/20. Its short-answer successes used the older one-moving-mouth attribution and four handovers had no tool result. Both are excluded from the count above.

## What was measured

The [twenty independent cases](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8084748974) use a virtual lamp with the setup change `45f3b6d77b` and a test port of `368b2fd142` to expose the current face and stable identity to World. Four hosted Linux workers each run one scene at a time. The observations cover the speech and face inputs, the tool result returned to the talk, the name reported independently by the eyes, the people in World, the meeting record on disk and on the bus, and the spoken reply. All names and face samples are synthetic. The model choices and reply words are scripted. These runs cannot measure the accuracy of a camera, microphone, speech model or language model.

The brief-answer trials use exactly “Yes.” after “May I remember your face?” Each duration is the time for which the simulated mouth moves. A separate scripted addressee model assigns that answer to the lamp. The lamp still decides whose mouth moved, if it can tell, and whether it may save. A retry requires a refusal, an invitation to try again, no promise and no recorded identity. A missing decision is counted separately. Each of the four workers runs each duration once. The two-second controls and turned heads are separate from the twenty brief answers.

For a handover after “Yes.” the speaker goes out of view and a new person appears in the same spot before the tool request. The test checks for a gap and reuse of the same track in the recording. The person who arrives has a different synthetic face. The test never supplies a recognition result.

## Earlier build and fixture problems

[Run 51913008304](https://github.com/autonomous-ai/physical-ai/actions/runs/51913008304) on `2305a5c7e6` was superseded. [All 44 observations](os/tools/setup-plays/results-consent-6k/results.json) are kept here. The independent cases scored 17/20 including a refusal in case 9. Case 13 started the synthetic camera while the memory fixture already owned `eyes/who` and exited before play. Case 17 could not exercise visits on. Case 20 gave no spoken direction with the slide shut.

All 24 extra answers on that build reached the hearing record and none returned a tool result. The worker 0 trace includes the model input “Yes.” and `not_called` from the talk. The default scripted addressee treated the answer as meant for another person. These do not count as 24 refusals. The next runner leaves the memory fixture its own eyes and explicitly assigns “Yes.” to the lamp in the addressee script.
