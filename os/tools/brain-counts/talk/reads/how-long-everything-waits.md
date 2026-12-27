# How long everything waits

*A reading of 269def3381 (27 Dec 2026), by one of our two code readers; nothing was measured.*

Reading of `first/build-2000d` at `269def3381`. No changes or measurements on the lamp.

**The biggest opportunity is the work between hearing the last word and having something ready to say.** The lamp already begins drafting at the first pause. It then waits for permission to use that draft, checks parts of its context again, and sometimes starts over. A light command can require another complete model round after the light has changed.

I followed an ordinary conversation already under way, with the microphone open, warmed connections, nobody else speaking and no earlier answer in progress. Both lines are understood as addressed to the lamp. The Peru question needs no search. The light is initially at another level.

File references below are relative to `os/crates/`, with `src/` and `.rs` omitted.

## 1. From the microphone to the answer

Times are in milliseconds. A service deadline is the longest permitted wait at that point, not time necessarily spent there. Parallel rows must be counted together.

| Step | Where | What it waits for | Time in the code | What could begin earlier |
|---|---|---|---:|---|
| 1. Capture the last word | `audio/lib:41–45`, `sound/microphone:105–110,138–171` | The sound card supplies the next 160 samples at 16 kHz. | 10 per block | Already continuous. |
| 2. Send the microphone sound | `sound/serve:55–93,186–203` | Two successive blocks, including the version with the lamp's own sound removed. | 0–20 from a sample to its packet | The first block is held for the second. Hearing could take individual blocks. |
| 3. Read the sound | `hear/ear:909–923,968–1007` | `mic2/audio`, microphone permission and the matching sound over the lamp's voice. | 20 receive limit, wakes on arrival | Already streams while the person is speaking. |
| 4. Get the words | `hear/ear:274–292,320–326,515–536`, `hear/stream:95–109` | Streaming speech recognition. Nova in an existing conversation, Parakeet otherwise, according to configuration. | Provider-dependent. Nova endpointing parameter 300 | Already starts before the last word. The 300 is not an extra obligatory wait. |
| 5. Notice a pause | `hear/turn:17–44,343–405` | Twenty consecutive quiet blocks after the last block classified as speech. Speech score threshold 0.35. | **200 minimum** | The words and stable parts of the answer request could be prepared while speech continues. |
| 6. Local end-of-turn reading | `hear/turn:365–390` | The local end classifier has a recording to read. It is submitted after 200 quiet ms and at least 200 speech ms. | Runs alongside the next steps | Already concurrent. |
| 7. Ask whether somebody spoke | `hear/ear:390–401,480–488,835–848`, `hear/somebody:95–115`, `ears/somebody:83` | `ears/somebody` reads the recording and returns its confidence. | 1,000 service budget | Could begin on the recording before the pause. It is asynchronous today. |
| 8. Ask whose voice it was | `hear/ear:390–401,461–478,835–848` | `voices/whose` identifies the speaker. | 1,000 service budget | Can already begin once enough voice is available. No compulsory extra second. |
| 9. Settle the last words | `hear/reading:19,104–130,174–191,238`, `hear/words:176–183` | If settled words cover the last speech within 50 ms, use them immediately. Otherwise request final words. | 0–1,000 | The model could prepare from the latest words while the last reading settles. |
| 10. Publish the pause | `hear/ear:546–578,678–689` | A usable transcription and a listening judge. Publishes provisional `hearing/line`. | Next hearing-loop pass | The answer draft currently depends on this publication. |
| 11. Pick up the line | `mind/call/run:35,1254–1306,1490` | The call loop drains subscriptions, then sleeps. | 0–10 per pass | Wake directly on arrivals. |
| 12. Decide whom it was for | `mind/call/run:455–494`, `mind/for_me:666–685,703–722` | The talk model answers the address question. An unambiguous acoustic name can bypass that question. Neither example contains a name. | One small inference, possibly a fallback | Already runs alongside the answer draft. No need for the extra name-correction question in these examples. |
| 13. Decide whether they finished | `mind/call/run:687–725`, `mind/for_me:555–602` | The pause question receives words, silence and earlier evidence. | One small inference, possibly a fallback | Already overlaps the address question and drafting. |
| 14. Keep the pause open | `hear/turn:218–243,378–404`, `mind/call:938–958`, `msgs/brain_v3:1545–1550` | `call/pause` says finished, continuing, unknown or still being judged. | Initially 1,500 since last speech. A pending judgment can renew for another 1,500, every 500 | Close immediately on a valid finished answer. Preserve an existing judgment when unrelated facts change. |
| 15. Fall back when the judge cannot decide | `hear/turn:29–44,378–404` | Local end score and amount of speech. | **400, 600, 1,200 or 1,500** since last speech | These are alternative closing times. They are not added to the original 200. |
| 16. Close and publish the line | `hear/ear:382–401,1030–1068`, `hear/reading:325–374` | The next processing block takes the pause answer. Any remaining unsettled words are requested again. | Block alignment, possibly another 1,000 | Reuse the earlier final reading whenever the covered recording is identical. |
| 17. Give the verdict | `mind/call:1033–1054,1475–1506`, `mind/call/run:1327–1359,1431–1447` | Final words and circumstances agree with the provisional answer. Otherwise a fresh judgment may be needed. | Loop pass or another inference | Reuse the answer for every unchanged input. |
| 18. Whole-recording transcription | `hear/again:37–70,84–115`, `hear/reading:174–183`, `mind/aloud:758–815` | Parakeet lines addressed to the lamp can receive a second Nova reading. Settled Nova ordinarily needs none. | 0 on the warm example. Otherwise provider-dependent | The whole reading can begin at the pause, and sometimes does. |
| 19. Take the speaking turn | `mind/aloud:615–656,966–1007` | The answer mutex and any earlier answer. | Immediately when free. A displaced older line can recheck every 100 | Drafting can continue while the previous speaker finishes. Speaking must respect the turn. |

Two important exceptions are easy to mistake for ordinary latency.

- A judgment that the person is continuing can leave the recording open until another event changes that judgment. The recording ceiling is 120 seconds. That is a failure case for a complete question.
- `mind/call:109,1097–1125` has a 3,400 ms opportunity to see whether another person answers. It applies to the relevant other-person case. It is not charged to every question.

## 2. What the talk is doing during that wait

This starts alongside steps 12–14 when the first pause is usable.

| Step | Where | What it waits for | Time in the code | Earlier or unnecessary? |
|---|---|---|---:|---|
| 20. Start a provisional answer | `mind/call/run:1255–1284`, `mind/begun:365–396,436–469` | A provisional line and enough information to construct the request. | No deliberate delay | Good overlap already. It cannot perform the deed merely because it drafted one. |
| 21. Read the world | `mind/begun:663–670`, `mind/bus_door:1378` | Current world and the identity to use for personal information. | Local read | Time, tools and general settings need not stand behind this read. |
| 22. Collect context | `mind/begun:670–705`, `mind/bus_door:847–875,1460–1478,1724` | Time, memory, skills, applications, places, recent lines and learned facts. | Concurrent. Several individual service limits are 300–350 | Most are unchanged between consecutive questions. Cache by the writer's revision. |
| 23. Read remembered facts, then recall | `mind/remembered:345–366`, `mind/bus_door:1806–1851`, `mind/lib:5218–5246` | The first memory read finishes before the recall future is polled. | Up to 350 followed by up to 400 | **Unnecessary serialization.** Both already know the person and the line. |
| 24. Ask the answer model | `mind/model:305–345,780–805,927–944`, `mind/main:157–182` | Construct and send the streaming chat request, normally DeepSeek Flash with thinking disabled on that route. | 8,000 response-head limit, 8,000 initial body limit, 10,000 successive-read limit | The request begins provisionally. Keep its reusable opening stable. |
| 25. Check the route | `mind/model:735–770,850–917`, `cloud/relay_near:20–55,117–148` | The mind uses its own connection and known route. There is no necessary synchronous `pai-cloud` service round trip per question. | Warm connections maintained independently | Already overlaps. |
| 26. Accept the provisional answer | `mind/begun:532–630` | Wait for the provisional task, then read recent lines, world and skills again. Compare changed words, speaker, conversation and settings. | Another context-read interval. A changed request can cost another inference. | Read the revisions alongside the outstanding task. Rebuild only dependencies that changed. |
| 27. Deliver the first text | `mind/model:1340–1429`, `mind/lib:2885–2996,3123–3169,3259–3311` | A text fragment safe to send, after separating marks and possible tool syntax. | Provider-dependent | Already streams. Native function arguments are accumulated until completion. |
| 28. Check whether it promised something | `mind/lib:2614–2678,3032–3100,5450` | A separate model judgment and possibly a look back at the answer. | 3,000 budget for the relevant checks, with fallback paths | Usually outside the first-sound path. A short unfinished phrase can still depend on finalization. |

The key detail is that `mind/aloud:990–1007` runs the answer and speech delivery together. A long answer can begin sounding well before the model finishes writing it.

For **“What's the capital of Peru?”**, “Lima.” can be available almost immediately after the answer stream begins. Whether it starts sounding immediately depends on the phrase boundary sent to the voice maker.

## 3. What “Turn your light to three” adds

The intended action is `light({"to":"3"})`, with no temporary duration. The action and the spoken acknowledgment have distinct completion points.

| Step | Where | What it waits for | Time in the code | Earlier or unnecessary? |
|---|---|---|---:|---|
| A. Finish the function call | `mind/model:1348–1376,1411–1429` | Complete tool name, arguments and end of the streamed model result. | Remaining inference time | Parse and validate as arguments arrive. Commit only when the call is final. |
| B. Check a possible correction | `mind/lib:3387–3468`, `mind/acts:1175–1196` | Whether a newer line supersedes the command. Light is outside the harmless-move exemption. | Zero normally. If pending, 50 ms checks up to 15,000 | The newer line's decision should release the waiter directly. |
| C. Ask the actor | `mind/acts:1397–1424,1644–1681,1980–1995` | `act/ask`, an action of kind `Call`, accepted under the person's request. | 3,000 service limit, plus possible client-lock contention | Prepare the request during inference. Keep authorization at execution. |
| D. Dispatch to light | `act/main:33,240`, `act/lib:688–700,3022–3042` | `pai-act` receives the request and sends `light/call`. | 10 loop interval, 1,500 inner service limit | The inner limit is contained in the outer service wait. |
| E. Resolve level three | `light/jobs:294–309,392–418`, `light/calls:223–258` | Current level and the requested level. If a change is needed, publish `light/command`. | Local work | Already at three can be answered without changing the ring. |
| F. Apply the command | `ring-loop/ring_worker:25,902–911,981–997`, `ring-loop/ring_light:533–567,677–686` | The ring worker takes the command and applies the requested state. | 2 worker tick plus physical drawing | No general 30 Hz delay follows from `--draws 30`. That argument is the channel brightness ceiling. |
| G. Confirm the change | `light/calls:35,181–208,368–414` | A matching `light/state`. Publishes `robot/outcome` and replies. | Up to 600 | Necessary evidence of the applied state. Physical drawing has its own receipt. |
| H. Confirm it again in the mind | `mind/lib:3814–3832,3868–3879,3918–3936`, `mind/outcomes:30,308` | The actor's matching outcome for the same ask ID. | Usually already present. Up to 1,500 otherwise | Carry the same authoritative outcome in the service reply. |
| I. Decide what to say | `mind/acts:191–209`, `mind/lib:2776–2855` | Whether existing speech has covered the completed operation. A tool-only result can require another model request. | Zero or another inference | A verified, ordinary level change can supply its own short acknowledgment. |

There are three possible timings for this command.

- **Speech before completion** is possible when the first model response contains words alongside the call. That speech cannot establish that the change succeeded.
- **The light itself** can change as soon as the completed call is accepted and applied.
- **A confirmed spoken answer** can be delayed by another complete inference after the light is already visibly different.

The third timing is the one I would count for a truthful spoken confirmation.

## 4. From the first usable words to the first sound

Shared by both examples.

| Step | Where | What it waits for | Time in the code | Earlier or unnecessary? |
|---|---|---|---:|---|
| 29. Send text to the actor | `mind/aloud:1285–1384`, `mind/acts:1829–1840,2107–2128` | Each `TalkPiece` goes through `act/ask`, with an acknowledgment before the next piece. | 3,000 per call. First-piece start deadline 8,000 | Several tiny pieces can be in flight under one accepted speech request. |
| 30. Give the voice its turn | `act/turns:1362–1404,2365–2388`, `act/voice:46–47,96,132–165` | Voice ownership and acceptance of the `voice/say` goal. | 1,500 service limit | Necessary once per answer. Subsequent text should follow the accepted goal cheaply. |
| 31. Make a speakable phrase | `speak/talk:130–179`, `speak/cut:1–43` | Four words, a sentence boundary with following whitespace, or completion of the answer. | Remaining generation time | “Lima.” can wait for its following space or completion. A definitive phrase boundary removes that dependency. |
| 32. Prepare the voice | `speak/serve:736–759` | A new `hearing/turn` causes the first voice connection to prepare. | Normally overlaps the person's speech | Good existing overlap. |
| 33. Make the first sound | `speak/service:72–82,321–325,354–401`, `speak/voices:145–189` | The voice maker accepts text and returns its first PCM samples. Product configuration selects `eleven_v4_turbo`. | 4,000 first-sound limit per ordinary attempt | Start on the earliest usable phrase. Connection preparation already happens early. |
| 34. Accumulate playable sound | `speak/way:10–21,165–180` | 8,400 samples at 24 kHz, or the complete shorter phrase. | **350 ms of audio**, variable elapsed time | The complete phrase and provider delivery rate are facts available to the player. |
| 35. Release the speaker | `speak/desk:473–493,556–565`, `speak/serve:350–410,659–697` | Permission to speak, no competing turn, usable samples. Publishes `speaker/play`. | 10 active loop interval. 100 idle receive ceiling, wakes on bus activity | Voice-worker completion could wake this loop directly. |
| 36. Send the first samples | `sound/serve:134–158`, `sound/card:17–19,113–136,157–190`, `sound/main:68–76` | The running sound card accepts the next render block. | 10 ms blocks, 10–20 ms queue target, 2 ms receive ceiling | Physical output scheduling remains. The initial 20 ms silence prime happens at device startup. |

The playback window of 160 ms in `speak/way:15–17` limits how far ahead the player sends sound. It is not another startup delay.

## 5. The sum

Let each duration below be elapsed wall time.

- **P** — last spoken sample through pause detection and usable provisional words.
- **J** — from that pause to the accepted final verdict and any necessary better reading.
- **D** — from that pause through context preparation and the first usable draft.
- **R** — additional validation or rebuilding after the verdict.
- **V** — first usable text through phrase formation, synthesis, buffering and physical output.
- **A** — complete light call through confirmed outcome.
- **C** — any additional model work to produce the confirmation.

| Exchange | Elapsed time |
|---|---|
| Peru, reusable draft | `P + max(J, D) + R + V` |
| Peru, discarded draft | `P + J + context re-read + replacement inference + V`, plus any unfinished provisional work it awaits |
| Light, visible change | `P + max(J, draft through complete call) + R + A` |
| Light, confirmed spoken answer | `P + max(J, draft through complete call) + R + A + C + V` |

### Best and usual

| Measure | Peru | Light to three |
|---|---|---|
| Best structural path | About 200 ms of required quiet, capture and loop alignment, the longer of judgment and drafting, then voice generation and output | Same opening, then completed function arguments, light application and confirmation |
| Idealized local scheduling floor | Approximately 0.21–0.27 s before charging actual inference and synthesis, assuming an immediately usable reading | Similar, plus the actor and ring dispatch. No obligatory 600 ms confirmation delay |
| Earlier real-lamp reference supplied for the preceding build | 3.4 s median, 6.1 s at the 90th percentile for questions generally | 4.0 s reported for deeds generally |
| Usual duration on `269def3381` | Requires a recording of this build | Requires a recording of this build, including whether the second inference occurred |

The earlier lamp measurements had a median closure of 1.1 s, another 1.5 s to first model words, and another 0.4 s to sound. Those are separate population measurements. Adding their medians does not reconstruct the median of individual exchanges.

There is no fixed usual inference or synthesis duration in this source. A sum of all the timeouts would be particularly misleading because several protect the same outstanding operation.

## 6. The ten places I would take time out

Ordered by potential impact on an ordinary exchange, with exceptional cases identified. The figures are opportunities or limits, not measured savings.

| Priority | Lost time | Clock or fact | Smallest change |
|---:|---|---|---|
| 1 | **A second full inference to acknowledge an ordinary successful light change.** `mind/lib:2776–2855` | Fact | Let the actor's confirmed result carry a short speakable acknowledgment in the configured language. Reserve another inference for uncertainty, explanation or further requests. |
| 2 | **Throwing away an answer already being written.** `mind/begun:532–630` | Fact | Record which facts the draft depended on. Rebuild only when one of those changes materially. Keep speaker, withdrawal and privacy checks. |
| 3 | **Waiting for a complete model stream before dispatching a simple function.** `mind/model:1348–1376` | Fact | Release the call on the provider's definitive function-completion signal. Continue collecting usage and trailing stream information independently. |
| 4 | **A settled reading requested again at closure, or a whole reading begun late.** `hear/reading:104–130,174–191,325–374` | Fact | Give every transcription an explicit last-covered sample and recording revision. Reuse it exactly when those match. Potentially avoids a second 1,000 ms allowance. |
| 5 | **Remembered facts followed by recall.** `mind/remembered:359–366` | Fact | Start the independent recall future alongside the remembered-facts read. Removes up to roughly 350 ms of avoidable serial work. |
| 6 | **Preparing unchanged tools, settings and context anew, then validating them again.** `mind/begun:549–590,663–705` | Fact | Carry revision numbers from the producers. Prepare the stable portion continuously and validate revisions alongside the first inference. |
| 7 | **Waiting for a phrase separator after the answer is already complete in meaning.** `speak/cut:21–43`, `mind/lib:3123–3128` | Fact | Send an explicit completed-phrase event from the text parser. Particularly useful for “Lima.” and short numeric answers. |
| 8 | **Waiting for a fixed amount of synthesized speech before playback.** `speak/way:165–180` | Clock, measured in audio samples | Use the completed phrase, available samples and observed delivery progress to decide when continuous playback is possible. Preserve protection against broken-up audio. |
| 9 | **Waiting for the same successful light outcome through two paths.** `light/calls:368–414`, `mind/lib:3918–3936` | Fact | Include the authoritative outcome and ask ID in the service response. Keep the published outcome for observers. Usually small, up to 1,500 ms when the second copy lags. |
| 10 | **Repeated loop sleeps between programs that already have an answer.** `mind/call/run:1490`, `mind/lib:3413`, `act/main:240`, `speak/serve:350–410` | Clock | Wake the receiving loop on the actual result, including worker completion and a newer line's verdict. Retain periodic work only for housekeeping. |

**First measurement I would make:** for each real line, record the first pause, draft start, draft first text or completed call, final verdict, draft kept or discarded, confirmed action, first speakable phrase, first synthesized sample and first played sample. The most useful number is how long a usable answer already existed before the lamp was allowed to use it. That separates time spent understanding the person from time spent waiting between programs.
