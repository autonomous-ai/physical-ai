# Where the virtual lamp is on build 4-m

[Build c2dbd01bae](https://github.com/autonomous-ai/physical-ai/actions/runs/51863241892) supplied the unmodified virtual lamp. [The plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51865659286) ran on three Ubuntu x64 workers. Each of the 30 seeds started a fresh lamp. A separate three-play pilot is excluded.

All 30 plays passed on rechecking the recordings. The 833 reports agreed with the measured joints for yaw, pitch and arm extension. In 750 of those reports at least one measured value differed from the command.

| Situation | Plays | Reports matched | Observation |
| --- | ---: | ---: | --- |
| Turned aside | 10/10 | 211/211 | The five left and five right turns reached −42.19° and +42.19° respectively. |
| Mid-dance | 10/10 | 505/505 | Each dance showed motion. Every report matched the measured joints even as the targets changed. |
| After a push | 10/10 | 117/117 | The base was at +13.18° at each checkpoint. All ten first settled reports after release said `by_hand`. |

**Why CI counted 29.** In seed 1, [the original comparison](https://github.com/autonomous-ai/physical-ai/blob/81855702b4cc4c8a507f821da138edc8bb7d62e5/os/tools/brain-v3-acceptance/measure-posture.py#L89-L92) allowed 1 ms for clock alignment. That admitted joint sample 270 at 1798242100687 ms for report 136 at 1798242100686 ms. It was one pitch count ahead. Sample 269 at 1798242100684 ms was the latest available, and its 2.373° pitch agrees with the report. The recheck excludes any joint reading published after the report, across all seeds. Only this pair changed. The `ci_*` columns preserve the original comparison. No recording, angle tolerance or lamp code changed.

**Between reports.** The checkpoint on seed 8 fell about 1.3 ms after a new joint sample and before the next posture report. The last published pose was 65.7 ms old and differed by 1.32° yaw and 2.46° pitch. The recorder received that new joint sample about 2 ms after the checkpoint. The nine other dance midpoints agreed in all three values. After the turns, pitch drifted by up to 1.23° from the last published pose. All ten post-push checkpoints agreed in all three values.

## What each play checks

[The runner](../play-posture.py) uses the normal simulator clock and records the bus. Scripted speech and a task helper cue the acts. The simulator supplies the push at the servo. The lamp's own programs produce the joint, hand and posture messages. The cue moves 210 ms later on each repetition of a kind.

- **Turned aside.** Five left turns and five right turns. Check from the start of the move through 1.5 seconds after it ends. Require a standing pose more than 15° to the requested side.
- **Mid-dance.** Five runs each of `dance_body_wave` and `dance_529`. Check the middle half of the recorded act, including at least one moving joint above 0.1 rad/s.
- **Hand push.** Ten pushes of the base. Check eight seconds from the cue. Require the body to sense the hand, the base to turn more than 10°, and the first settled posture after 2.6 seconds to say `by_hand`. The [simulated hand](../../../crates/sim/src/servo.rs#L298-L306) lets go after 2.5 seconds.

[The check](../measure-posture.py) compares every posture report in each window with the measured positions on `body/joint_states`. It converts positions to servo counts (4,096 per turn) and uses `body/limits` for the reference poses. Base yaw and head pitch are offsets from home. Arm extension is the rounded mean percentage of travel from folded to standing for the shoulder and elbow, each limited to 0–100%. Both angle errors must be below 0.0000001 radians and the integer percentage must agree exactly. Any recorded joint speed above 0.1 rad/s requires the matching report to say `moving`.

The body uses uptime and [posture timestamps the latest reading when it receives it](../../../crates/posture/src/main.rs#L211-L240). For each publisher we take the median difference between its wall time and its own clock. We use the difference of those offsets to find the latest joint sample by the report's observation time. Wall stamps resolve milliseconds, so a sample up to 1 ms ahead counts as simultaneous only if its wall stamp is no later than the report’s. The match uses timestamps alone.

## Read the evidence

[reports.csv](reports.csv) pairs joint and posture sequence numbers within each seed. Angles are degrees and arm extension is a percentage. Plain columns are measurements, `said_*` are the report and `target_*` are the requested positions. `delay_ms` measures from the aligned joint sample to the posture observation, and `publish_delay_ms` from observation to publication.

[plays.csv](plays.csv) includes a separate check of which pose was last published between updates. At 0.5 seconds after a turn, halfway through a dance and 3.5 seconds after a push, compare the newest published posture with the newest joint reading at that instant. `cached_age_ms` is the age of the observation at that checkpoint. [The publisher](../../../crates/posture/src/lib.rs#L492-L523) sends stand changes immediately, other changes at least 100 ms apart and a heartbeat every second. An aim change alone must exceed 0.05 radians. A cached pose can therefore lag a moving joint.

This tests the virtual lamp's yaw, pitch and arm extension. Head roll is outside the posture message. The recordings cannot establish physical sensor accuracy.

## Reproduce the comparison

Unpack the three artifacts as `plays-0`, `plays-1` and `plays-2` under one folder. From this directory, use Python 3.11 or later with the standard library. [compare.py](compare.py) reproduces the original CI verdicts and numeric rows, then runs the corrected comparison and writes the two tables.

```sh
python3 -I ../count-plays.py /path/to/recordings --planned 30 --row pai-posture --build c2dbd01bae
python3 -I compare.py /path/to/recordings .
```
