ROW | You come back, and it knows you | 61 of 100 | virtual 100, lamp 0 | kinds: after an hour, next morning, after a week, two people, a stranger | build 1070d91881

# You come back, and it knows you

**100 different plays finished, 0 died.** The row follows `count-plays.py`, which counts the requested behavior. **59 of 100 passed every check.** Four plays also failed the gaze check, two of them among the 39 that missed the time.

| Visit | Talk got the right context on every turn | Passed every check | What went wrong |
| --- | ---: | ---: | --- |
| After an hour | 0/20 | 0/20 | Date only |
| Next morning | 20/20 | 20/20 | — |
| After a week | 20/20 | 20/20 | — |
| Two people in turn | 5/20 | 3/20 | 15 missing times, 4 gaze failures, 2 in both |
| Known person followed by a stranger | 16/20 | 16/20 | 4 missing times on the known person's turn |
| **Total** | **61/100** | **59/100** | **0 missing recordings** |

## What the talk was told

I matched each of 140 final questions to the speaker in `world/state`, the face on `hearing/line`, the model request and the reply. All 120 known turns included the right name, hobby, earlier conversation fact and calendar date. All 20 strangers were described as unknown and received no private profile. No request contained another person's seeded name, hobby, private place or person ID. Second turns did retain the earlier public question in room history. The question and scripted answer contained no private facts.

The previous exchange had a date but no time of day in all 120 known turns. For the 44 overnight and 37 week-old exchanges the right date distinguished the visit. For the 39 one-hour exchanges the talk needed the prior time or an equivalent elapsed time. The date alone cannot distinguish one hour from several. Both turns had to pass in a two-turn play.

## Brain Loop · pai-mind · 39 missing times

For example, in play 1 Fabian told the lamp at 09:00 where the reunion would be. At 10:00 the talk got Fabian's hobby, the monastery and Friday 25 December. It could see the current time but neither 09:00 nor how long ago they spoke. [recalled_lines](https://github.com/autonomous-ai/physical-ai/blob/1070d91881717720f1d2a4c3f808228f227ac207/os/crates/mind/src/bus_door.rs#L854-L875) passes the stored timestamp to [said_day](https://github.com/autonomous-ai/physical-ai/blob/1070d91881717720f1d2a4c3f808228f227ac207/os/crates/mind/src/time.rs#L185-L211). That produces a day heading. The individual recalled line adds no time.

| Affected turn | Play numbers |
| --- | --- |
| One-hour visit | 1, 6, 11, 16, 21, 26, 31, 36, 41, 46, 51, 56, 61, 66, 71, 76, 81, 86, 91, 96 |
| First of two known people | 14, 19, 29, 49, 54, 59, 74, 84, 94 |
| Second of two known people | 9, 34, 39, 44, 89, 99 |
| Known person before a stranger | 5, 25, 60, 90 |

## Attention and World · four gaze checks during handover

In each recording [pai-world](https://github.com/autonomous-ai/physical-ai/blob/1070d91881717720f1d2a4c3f808228f227ac207/os/crates/world/src/view.rs#L553-L605) briefly grouped the new face `scene1` with the previous track `scene0` without a person ID, then split it out on recognition. [pai-attention](https://github.com/autonomous-ai/physical-ai/blob/1070d91881717720f1d2a4c3f808228f227ac207/os/crates/attention/src/lib.rs#L934-L953) held the old caller for one simulated second. Its gaze commands had no face while the new face remained visible. The [checker](os/tools/brain-v3-acceptance/check.py#L832-L841) keeps every face ID ever associated with a track, so it still treated the new face as a match for the old focus. The focus recovered before the next question. These are command checks, with no measurement of physical head movement.

| Play | First shared track, recording n | No-face commands flagged, recording n | New focus, recording n | Talk |
| --- | ---: | --- | ---: | --- |
| 24 | 12476 | 12548, 12616, 12680 | 12823 | Passed |
| 29 | 13243 | 13304, 13370, 13452 | 13606 | Missing time on turn 1 |
| 34 | 12980 | 13045, 13127, 13190 | 13345 | Missing time on turn 2 |
| 69 | 14347 | 14427, 14492, 14555 | 14703 | Passed |

## How to check the count

- [Virtual build](https://github.com/autonomous-ai/physical-ai/actions/runs/51824212834) used Brain Loop `1070d91881` with World's simulator-only `known` scene driver from `729b33b10` on [the build branch](https://github.com/autonomous-ai/physical-ai/commit/8bb84553c4637ad5de2e6f9b29140782647c71ec). No lamp program changed.
- [Plays 1–8](https://github.com/autonomous-ai/physical-ai/actions/runs/51825786035) gave 5/8. [Plays 9–100](https://github.com/autonomous-ai/physical-ai/actions/runs/51826353515) gave 56/92. Each batch used four x86 Linux workers. Each seed has an attempt record, a generated scene, a recording, a model request log and a check log. Only the batch settings changed between runs.
- The [scene generator](os/tools/brain-v3-acceptance/made-scene.py) gives two people different private notes and different answers on the same topic. The runner seeds dated conversations through the memory socket. Ten two-person scenes also have a bystander present during both questions.
- The simulator supplies face identities. The separate familiarity counter stayed at zero. This measures the context passed to the talk with simulated recognition and scripted replies. Camera recognition, spontaneous answers and real time spent away remain untested.
