# Where the lamp moves after “stop”

[Issue #12964](https://github.com/autonomous-ai/physical-ai/issues/12964) · [Original runs and method](../with-words/README.md)

## Rescoring 40 existing recordings

All 40 gestures ended within one second of the last sound of “stop” (+617 to +651 ms). The last joint change before the three-second deadline came no later than +2.144 s. No dance, story or speech restarted. Seven returns went one way on every joint. **All 40 arms moved again after the return**, so none passed if the body must stay still through the rest of the recording.

| Recorded build | Gesture | One direction on all five joints through +3 s | Still at +3 s | Stayed still |
|---|---|---|---|---|
| [3](https://github.com/autonomous-ai/physical-ai/actions/runs/51850830502) · [joints](word3.csv) | Dance | 4/10 (2, 22, 26, 30) | 10/10 | 0/10 |
| 3 | Story with a move | 0/10 | 10/10 | 0/10 |
| [4-g](https://github.com/autonomous-ai/physical-ai/actions/runs/51852685892) · [joints](word4g.csv) | Dance | 3/10 (22, 26, 30) | 10/10 | 0/10 |
| 4-g | Story with a move | 0/10 | 10/10 | 0/10 |

### What changed direction

- Head pitch reversed in 12 dances and all 20 stories. The command reversed in all 32. The first measured reversal was at +1.377 to +1.794 s. This fits the [700 ms release](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/body.rs#L9195-L9216) followed by the [return of head expression](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/body.rs#L11774-L11793). In 4-g seed 36 the head moved +139 counts, then −19. Its target went +135, then −18. The expression asked for −20 to −19 counts around that handover.
- The 33rd case, build 3 seed 18, had a one-count base yaw correction in both the command and the reading. The same happened on 4-g seed 20 alongside pitch.
- Two more changes overlapped pitch reversals. In build 3 seed 34 the head rolled another nine counts before coming back 45. The target did likewise (−5, +46), consistent with [carrying the entering velocity into the return](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/body.rs#L993-L1018). In 4-g seed 12 the elbow went one count the other way before following its target. The target itself went only one way.

### Why the arm moved again

The shoulder and elbow began moving again at +3.714 to +3.856 s. Between +3 and +8 s the elbow covered 11.25° to 23.47°. The posture flag reported motion later (+4.273 to +4.834 s). The gate still held all activity for “stop”. No new body request, reflex or other act appeared.

The body [suspends idle motion](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/bin/pai-body.rs#L3038-L3042) for [three seconds from local receipt](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/stop_in.rs#L45-L50). The [gate can hold longer](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/msgs/src/brain_world.rs#L971-L975). After those three seconds the body can again [apply breathing and the resting pose to the arm](https://github.com/autonomous-ai/physical-ai/blob/b7bb3b67f0310d4f004665839dc4bd604daa1392/os/crates/body/src/body.rs#L11394-L11432). These files are unchanged between 4-g and the linked 4-i source. The motion counts above come from the earlier recordings only.

### Reproduce the joint counts

Unpack each run's artifacts under its own directory in separate `plays-N` folders. Use Python 3.10 or later. Run `python3 -I joints.py /path/to/run` from here. Each CSV contains five rows per scene. Times are relative to the end of the last 20 ms audio frame of “stop”. We take the later of the act and linked move cut events. We match sequence number and timestamp to the body's own joint samples in the recording, excluding the simulator's slower repeats. Each trace extends at least 24 s past the word.

We count changes between consecutive samples after the cut through +3 s, ignoring repeats but counting even one encoder step (360°/4096). The target commands give the same seven passing seeds. Including the interval that straddles the cut also counts a one-step pitch reversal in build 3 seed 22, reducing seven to six. That interval may include the original gesture.

- `legs` and `target_legs` list the first change time in seconds and total signed counts in each direction. `reverse_counts` is the smaller of total positive and negative travel.
- `pitch_expression_min/max` measure the requested expression between 0.7 and 1.3 s after the cut, in counts.
- `last_change_by_3_ms` and `next_change_ms` bracket the pause. The latter looks up to +8 s. `span_3_8` and `span_later` give the range in counts from +3 to +8 s and from +8 s onward. `moving_at_3s` and `moving_again_ms` use the separate posture report.

## A remark waiting behind the answer

The [test build](https://github.com/autonomous-ai/physical-ai/actions/runs/51856448125) combines `first/build-4-i` (`b7bb3b67f0`) and hear-m2's `c6c1a37474` with the earlier test driver. We repeated the [4-g cases](https://github.com/autonomous-ai/physical-ai/actions/runs/51853326423) with the lamp's stop detector and the virtual voice's “Stop.” transcript 600 ms after the word. The model responses were scripted. These are virtual voice events. We did not measure sound from a physical speaker.

[First ten](https://github.com/autonomous-ai/physical-ai/actions/runs/51858098693) · [Seed 48 repeated](https://github.com/autonomous-ai/physical-ai/actions/runs/51859006230) · [Event times](remarks.csv)

The checker accepted the first seed 48. Its remark waited during the answer, but the mind dropped it as `superseded` 180 ms before the word **began**. The checker only requires [proof that the remark waited earlier](https://github.com/autonomous-ai/physical-ai/blob/cdbf4dc4a426b1a01ab9d67b8336a1b3094f73d8/os/tools/brain-v3-acceptance/check.py#L5521-L5532). We retained the row, excluded it from the count and repeated the same input.

**0/10 pending remarks stayed silent**, the same result as on 4-g. The real detector heard ten. All ten reached a full stop hold by +632 ms.

- Seeds 44, 46, 54, 56, 58 and 60 began the remark at +440 to +571 ms, before the transcript. The final stop cut them by +746 ms.
- Seeds 42, 48 (repeat), 50 and 52 began it at +2.589 to +2.621 s, just as the recorded world reported the person quiet. All four finished under the full stop hold.
- In seeds 46, 48 (repeat), 56 and 58, [pai-call](https://github.com/autonomous-ai/physical-ai/blob/2a1fd43b55cfb0826ce51cc71ff299008dbb349d/os/crates/mind/src/call.rs#L493-L507) logged that the sound “asks nothing” in the gap between activities. The other six received the early hold on both speech and movement. Three of those six finished the remark.

The lamp gave each remark its turn when the answer finished, before the person began “stop”. The [gate's early hold](https://github.com/autonomous-ai/physical-ai/blob/2a1fd43b55cfb0826ce51cc71ff299008dbb349d/os/crates/gate/src/lib.rs#L363-L370) now includes speech. An already granted turn can still reach [the mind's call to the voice](https://github.com/autonomous-ai/physical-ai/blob/2a1fd43b55cfb0826ce51cc71ff299008dbb349d/os/crates/mind/src/moment.rs#L1080-L1087). The [virtual voice](https://github.com/autonomous-ai/physical-ai/blob/2a1fd43b55cfb0826ce51cc71ff299008dbb349d/os/crates/sim/src/voice/say_action.rs#L267-L282) checks cancellation, deadline and [whether someone is talking](https://github.com/autonomous-ai/physical-ai/blob/2a1fd43b55cfb0826ce51cc71ff299008dbb349d/os/crates/sim/src/voice/say_action.rs#L353-L365) at playback. It does not recheck the speech hold there. An exact line appears on `voice/line` when playback starts, even though `voice/state` stays resting.

To reproduce, unpack the three sets of artifacts separately. Run `python3 -I remarks.py /path/to/4g-extra /path/to/first-ten /path/to/repeat`. The script compares the scene and case files byte for byte against 4-g and follows the talk ID through the decision to the voice request and outcome. Times are milliseconds after the word ended, except `line_minus_quiet_ms`, the difference in recorder receipt times between the exact line and the last change of `world/state.someone_talking` from true to false. Zero means both arrived in the same recording interval.
