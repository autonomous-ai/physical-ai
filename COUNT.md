ROW | You set it up with your phone — learning your face | 40 of 40 | virtual 40, lamp 0 | kinds: direct 10/10, closer 10/10, two people 10/10, skip then return 10/10 | build b7bb3b67f0 + 368b2fd142 + 0e1aed79

All 40 phones completed setup. The lamp recognized every returning person by name, and the same person ID reached the world on a new face track in every play. **Setup recorded the face milestone in 0 of 40.** The full scene checks passed 29 of 40. No play died or needed a rerun in the hosted count.

| Seeds | Phone and lamp | ID on return | Stored face timestamp | All scene checks |
| --- | ---: | ---: | ---: | ---: |
| 201–210, first request | 10/10 | 10/10 | 0/10 | 10/10 |
| 211–220, too far then closer | 10/10 | 10/10 | 0/10 | 0/10 |
| 221–230, two people then one | 10/10 | 10/10 | 0/10 | 10/10 |
| 231–240, skip then return | 10/10 | 10/10 | 0/10 | 9/10 |

The 20 iPhone profiles used WebKit and the 20 Android profiles used Chromium. Every distant or two-person attempt gave the expected refusal and succeeded after the retry. Each skip left the face unknown until the later request.

## How the plays ran

Each phone submitted the setup form, saved the name and created a new meeting record. The virtual lamp started from that record. The browser stayed open while the scripted speaker read the request shown on the phone. After the person left and returned, the test checked the name through `eyes/who` and compared the person ID and new face track with `world/state`. The phone then followed the home-network redirect. The guidance is static. It does not display a live recognition result.

These are the same seeds, timings, model turns and expectations as the [previous plays](https://github.com/autonomous-ai/physical-ai/commit/f2b4e26e). The radio, camera vectors and speech were simulated. No physical phone, lamp or real face was tested.

## Why the other checks differ

- The [simulator fix](https://github.com/autonomous-ai/physical-ai/commit/368b2fd142) gives the eyes a person ID and face track. [World](os/crates/world/src/view.rs#L1611-L1649) sets the separate `known` flag from [familiarity](os/crates/world/src/lib.rs#L166-L169). [Setup](os/crates/setup/src/meeting.rs#L131-L134) waits for that flag to stamp `face_ms`. The virtual eyes published zero `humans/familiar` messages in all 40 recordings. The flag stayed false, and the timestamp was absent on both the bus and disk.
- On seeds 211–220 the [gaze checker](os/tools/brain-v3-acceptance/check.py#L986-L994) requires a near face. [Attention](os/crates/attention/src/lib.rs#L970-L985) also looks at a distant caller. All 542 flagged aims had a distant face and a `called` focus at the preceding or following sample. There were 55 each on 211 and 217, and 54 on each other distant play.
- On seed 234, two empty camera frames (record numbers 12046 and 17302) never reached the recorded `world/state.signals.faces`. The [attention loop](os/crates/attention/src/world_in.rs#L55-L63) reads looks there. The next gaze commands came 400 ms later on the scene clock, past the 200 ms limit. The world and gaze sequence numbers were continuous. The recording cannot distinguish scheduling delay from coalescing at the world input.

[Per-seed evidence](os/tools/setup-plays/face-results.json) · [Build](https://github.com/autonomous-ai/physical-ai/actions/runs/51856662340) · [Four-machine run](https://github.com/autonomous-ai/physical-ai/actions/runs/51858522546) · [Phone change](https://github.com/autonomous-ai/physical-ai/commit/0e1aed79)
