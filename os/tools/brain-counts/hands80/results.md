# Hands on 80 clips, 29 December

**Missed. 2/40 correctly named, 5/40 false reports.** The lamp would have to
name 36, with no false reports. This is a host replay of the tracker on
`cbce64e725`. The three source files for Hands are identical on `c456126940`.
[Split, control runs and reproduction](README.md).

## Where it stops

Counts are clips with at least one observation at 4 Hz. In the last
column only a report of the intended kind earns credit.

| Ground truth | Clips | Near face | Palm | Hand points | Open palm | Thumb up | Meets raised position | Reported raised | Correct target |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Stop | 15 | 15 | 15 | 15 | 14 | 0 | 10 | 2 | 2 |
| Thumb up | 15 | 15 | 15 | 15 | 0 | 15 | 0 | 0 | 0 |
| Wave, filmed | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 0 | 0 |
| Wave, synthetic | 9 | 8 | 7 | 7 | 6 | 0 | 6 | 2 | 0 |
| One-way swipe | 40 | 40 | 40 | 38 | 36 | 0 | 34 | 5 | — |

- **Stop.** Of 15, one never has an open palm. Four more never meet the
  neck and beside-face geometry. Of the ten left, seven lack six consecutive
  qualifying frames, one has the frames but fails the track or stillness
  check, two pass. A Stop shown towards the camera need not be beside a face.
- **Thumb.** All 15 reach `hands::Pose::ThumbsUp` and 13 have runs of at least
  six such frames. [The tracker](../../../crates/eyes/src/gestures.rs)
  cannot say that kind. The [existing desk test](../../../docs/eyes.md)
  measured 1.1 false thumbs an hour against a budget of one. This short set
  cannot lift that restriction.
- **Wave.** Eight have landmarks. One synthetic scene lacks a near face and
  one has a near face but no palm. There is no wave classifier in this path.
  Two synthetic waves elicit a raised hand. Both count as wrong.
- **Swipe.** All five false reports begin with six qualifying frames and fire
  on frame index five, before seeing the rest of the swipe. Seeing a stationary
  start is ambiguous. A complete-clip classifier gets future evidence here.

[The message](../../../crates/msgs/src/lib.rs) has the three names already.
[World](../../../crates/world/src/view.rs) explicitly drops every kind except
`RaisedHand`. Enabling a name in Eyes alone would leave that gap.

## Time and scale

| Tracker | Right /40 | False /40 | Other positive clips called raised |
|---|---:|---:|---:|
| 4 Hz | 2 | 5 | 2 |
| 4 Hz starting 125 ms later | 2 | 3 | 2 |
| 8 Hz | 8 | 15 | 1 |

The same six looks take half as long at 8 Hz. None of the 40 positives
gains its first hand detection at that rate. The whole-image search finds
both missing synthetic hands and loses two others. The four closer crops
find both and lose one synthetic hand and one thumb. Neither change can
supply the 25 unsupported labels. Real lamp distance and real-time NPU cost
remain unmeasured.

Photo time matters. Here are the 15 Stop and 40 swipe series alone with
duplicate source pictures blacked out. The nine duplicate sampled slots at
10 photos/s are all in swipes.

| Photos/s | 4 Hz right / false | 4 Hz shifted | 8 Hz |
|---:|---:|---:|---:|
| 10 | 2 / 5 | 2 / 3 | 8 / 14 |
| 15 | 1 / 1 | 2 / 1 | 7 / 12 |
| 30 | 0 / 0 | 0 / 0 | 1 / 1 |

## Alternative temporal model

MobileNetV2 TSM, pretrained on Jester, with one decision at the end of the
clip. “Shaking Hand” is credited as a wave for this experiment only.

| Rate | Stop /15 | Thumb /15 | Real wave /1 | Synthetic wave /9 | Right /40 | False /40 |
|---|---:|---:|---:|---:|---:|---:|
| 4 Hz | 5 | 15 | 0 | 1 | 21 | 0 |
| 8 Hz | 13 | 15 | 0 | 0 | 28 | 5 |

At 4 Hz nine Stops become “Pushing Hand Away”. At 8 Hz five swipes
become “Shaking Hand”. The 4 Hz model is a stronger segmented baseline
with zero target calls on these swipes. Neither result qualifies it for a lamp.

## Learning from the current hand points

The [motion control](README.md#can-the-existing-landmarks-carry-a-better-answer)
at 4 Hz gets **28/40 with 2/40 false reports**. It reads 14/15 Stops and
14/15 thumbs. One of each becomes Thumb Down. The filmed wave becomes a
swipe. Four synthetic waves become swipes, three become Stops and two lack
a hand. Of the 40 swipes, 36 stay swipes, two have no hand and two become
Stops. The model fits 133 training clips with observations plus 40 reversed
swipe pairs. A reversed swipe is a poor substitute for an actual wave.

## Decision

Keep the present runtime. The immediate loss is between pose and reporting.
A faster loop or a closer search cannot express a thumb or a wave. Lowering
the hold already has a counterexample in the swipe starts. For the next
test, teach a temporal head on real continuous waves, held palms, thumbs,
one-way swipes and unprompted desk activity, with separate people for testing.
Require a causal decision and recheck the desk false rate before proposing
new events to World. Do not use this 80 again as a blind acceptance set.
