# Saying “stop” with the words available

[Issue #12964](https://github.com/autonomous-ai/physical-ai/issues/12964) · [Earlier sound-only tests](../README.md)

| Virtual lamp | Test build | Cases | Recordings | Results |
|---|---|---|---|---|
| Build 3, `c7d7b0bfb4` | `2e2c14bd13` | `be0b175ca` | [40 plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51850830502) | [20 passed](word3.csv) |
| Build 4-g, `03804ffef8` | `5cdf7b9bfb` | `0c361e897` | [40 plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51852685892) | [20 passed](word4g.csv) |
| Two additional situations on 4-g | `8aac486a17` | `59b2b4036` | [20 plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51853326423) | [0 passed](wordedge.csv) |

Each main run used ten synthetic speakers. Each speaker interrupted a short reply, a body wave, a light show and a lighthouse story with a scanning motion. The same PCM stop clips, cases and scenes went to both builds. The original detector listened to clean PCM on the post-echo microphone topic. The virtual voice supplied the specified finished transcript on `voice/heard` 600 ms after the last sample. The lamp produced its own `hearing/line`, verdict, stop request and hold. This tests the chain with a scripted transcript and scripted language models. It does not measure live transcription accuracy.

## Scoring

The deadline was one second after the word ended. Replies had to go silent, dances had to stand still, light shows had to give the ring back and stories had to fall silent and stand still. The stopped activity had to stay stopped through the recording, with no spoken reply. All 80 main plays were watched for at least 24 seconds after the word. All 60 main acts ended as cut, and none started again.

The strict motion test uses the lamp's `body/posture.moving`. “Body resumed” in the CSV means that flag returned after a still reading. It does not imply the original act resumed. `pai-posture` waits for 400 ms of low joint speed before reporting still. To distinguish that delay from continued movement, the CSV also gives the biggest range of any joint in degrees between +1 and +3 seconds. The flag `active_body_after_1s` checks for an ask, reflex or other activity in `body/now` after +1 s. The voice and ring tests score their own outputs. Even in those cases the virtual body can move as it settles or breathes.

For a concrete example, build 3 seed 38 ends the dance at +627 ms. No body ask returns, yet a joint traverses 19.2° between +1 and +3 s. The [body's stop path](https://github.com/autonomous-ai/physical-ai/blob/c7d7b0bfb4c2b80f1438bd1632dbd0f503c18e3f/os/crates/body/src/body.rs#L9178-L9199) clears the paused gesture and starts easing out. [Build 4-g](https://github.com/autonomous-ai/physical-ai/blob/03804ffef87d37be34ecb9734a15ce4afc185151/os/crates/body/src/body.rs#L9195-L9216) does the same.

## Additional situations

- Odd seeds 41–59 say “stop” over the show but supply “So.” or “Solve.” to the virtual voice, five of each. The early pause arrived in every case. No stop request followed. The same show appeared again before another action outranked it.
- Even seeds 42–60 say “stop” about 200 ms after an answer. Laughter during the answer prompted the lamp's thought program to ask for a remark. Each recording shows the ask waiting, gaining its turn after the answer and then producing a line. In six plays the line began before the final transcript and was cut. In four the line went ahead after the stop hold and completed. [Control seed 40](https://github.com/autonomous-ai/physical-ai/actions/runs/51852685779/artifacts/17874164183) omits the interruption so the waiting remark can be heard. All pilots and the control are excluded.

## Checking a recording

Download the run's artifacts into separate `plays-N` folders under one directory. Use `python3 -I read.py /path/to/directory` to regenerate its CSV. The recording column names the folder under that directory. The script extracts outcomes from `check.log` and event times from `audio.log`. The detector startup is checked against `detector.log`. Each CI checker was also rerun locally on the bus recordings.

Times are in milliseconds from the trimmed word end, except the gap from the answer to the start of the interruption. Negative values are earlier than the word end. Empty cells indicate an absent event or an inapplicable measure. The three remark timestamps are the turn waiting, being given and the mind's decision to speak. `later_line_ms` is the later voice line itself.
