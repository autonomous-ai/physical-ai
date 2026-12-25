ROW | You touch it, and it reacts | 83 of 120 | virtual 120, lamp 0 | kinds: tap, three pats, moving stroke, resting hand, both hands, long hold, button, held button, slide, nobody | build 885f5bdcab7037f060d7e09bb60e90961576e1dd
ROW | pai-controls | 83 of 120 | virtual 120, lamp 0 | kinds: tap, three pats, moving stroke, resting hand, both hands, long hold, button, held button, slide, nobody | build 885f5bdcab7037f060d7e09bb60e90961576e1dd

# Touch replay on 885f5bdcab

**120 scored plays, 30 separate diagnostics, zero deaths or missing recordings.** Both rows use the same 120. All 150 input files matched their [originals](https://github.com/autonomous-ai/physical-ai/blob/e8539f28a15582cc022e5dffa9e69bc149e0b77a/COUNT.md) byte for byte. Rechecking the recordings raised the reaction count from 39 to 83 across builds. The reader count fell from 102 to 83. All 37 misses on the new build lost reader readiness.

[Touch build](https://github.com/autonomous-ai/physical-ai/actions/runs/51827607303) · [Replay jobs](https://github.com/autonomous-ai/physical-ai/actions/runs/51829725361) · [Scored seeds](os/tools/brain-v3-acceptance/controls-touch.csv) · [Separate repeats](os/tools/brain-v3-acceptance/controls-repeats.csv) · [Touch's reference](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8069608765)

## What changed

The [player](os/tools/brain-v3-acceptance/controls-play.py) starts Touch's binaries with `--pads --ring-film` in real time. It supplies the file-backed privacy slide alongside the simulator's pads so the same scenes exercise the real reader. Touch's [film](https://github.com/autonomous-ai/physical-ai/blob/885f5bdcab7037f060d7e09bb60e90961576e1dd/os/crates/sim/src/ring_film.rs#L93) passes the live hand to the face. The [ring](https://github.com/autonomous-ai/physical-ai/blob/885f5bdcab7037f060d7e09bb60e90961576e1dd/os/crates/ring-loop/src/ring_head.rs) and [Expression](https://github.com/autonomous-ai/physical-ai/blob/885f5bdcab7037f060d7e09bb60e90961576e1dd/os/crates/expression/src/world_in.rs) now follow a moving pet even after its sleep countdown clears. This branch changes the player, checks and evidence only. No lamp code changed.

**65 of 72** head contacts warmed the ring within 200 ms, up from zero. All 11 recognized moving strokes leaned and stayed warm, up from zero leans. All 50 head-contact plays with a continuously ready reader passed. Their ring response ranged from 29 to 164 ms with a median of 49.5 ms.

## Every miss by kind

Each row counts 12. Every listed seed had a `pai-controls` input interruption. Where the expected output arrived anyway, failure means readiness was lost during the check window. There were no additional reaction failures after the gate timestamp audit below.

| Input | Both rows | Failed seeds | What went wrong |
|---|---:|---|---|
| Tap | 10 | 31, 91 | 31 lost the tap. 91 registered it. |
| Three pats | 7 | 32, 42, 52, 92, 112 | 52 saw nothing. 92 only saw an initial touch and warmed after 692 ms. The others registered all three. |
| Moving stroke | 9 | 43, 93, 103 | 93 lost contact entirely. 43 and 103 recognized a pet, leaned and warmed. |
| Rest one hand | 8 | 44, 94, 104, 114 | 104 lost contact. The other three leaned. |
| Both hands | 7 | 45, 55, 95, 105, 115 | 95 lost contact. The other four leaned. |
| Long hold | 9 | 46, 56, 116 | 56 missed the hand. 116 saw only the initial touch. 46 did request sleep. Ten requests in all came after 3,000–3,004 ms on the controls clock. |
| Button | 8 | 47, 97, 107, 117 | 47 missed the stop. The other three reached the gate's stop hold. |
| Held button | 8 | 48, 58, 98, 108 | 48 and 108 missed the mute latch. 58 and 98 set it. |
| Privacy slide | 8 | 49, 59, 99, 109 | All 12 closed and reopened the gate. On these four the head reader disarmed and the gate also reported a transient slide fault. |
| Nobody | 9 | 60, 110, 120 | Reader continuity failed. No false gestures or touch reactions in any of the 12. |

## Same inputs on different runners

**The misses depend on runner conditions.** The original machine 0 label is a job slot, not a persistent host. Every one of its 15 failed seeds passed on two new machines, including the main rerun on slot 0. The identical extra inputs failed ten times on slot 1, while slot 2 passed all 15. The inputs do not reproduce a deterministic gesture error. The reader still loses real contacts when it stalls, so all such plays remain failures.

| Runner | Main passes | Extra passes | Longest controls/state gap during main checks |
|---|---:|---:|---:|
| 0 | 30/30 | — | 25 ms |
| 1 | 14/30 | 5/15 | 406 ms |
| 2 | 30/30 | 15/15 | 23 ms |
| 3 | 9/30 | — | 302 ms |

- Both extra batches used **4, 6, 7, 8, 10, 15, 16, 17, 18, 20, 25, 26, 28, 29, 30**. On runner 1, seed 6 lost the hold after touch, 25 missed both hands and 28 missed the mute. Seeds 4, 8, 10, 15, 16, 20 and 29 lost readiness despite the intended events or silence.
- Across the 37 scored misses and 10 repeat misses, `controls/touch_state` showed stale input and overflow during or immediately before the check. The reader disarmed. In the scored batch **11** sequences were incomplete and **26** otherwise correct plays lost readiness. The 200 ms ring deadline is unchanged.
- On 35 of the 37 scored misses, `controls/state` had a gap over 100 ms. The body joint stream also had a gap over 100 ms in 19 of them. The player's largest input timing deviations occurred on runner 3, up to 101 ms. Sampled runnable CPU waits for the controls process were at most 7.1 ms per observation. This evidence does not identify the underlying host or blocking call. It does not justify blaming CPU starvation or claiming a physical pad defect.

## Scoring and audit

Controls must give the expected events, intents and latches with fresh state and continuous arming from one second before input through three seconds after release. Reaction also checks head pitch, expression and warmth on head contact, gate response to a stop or slide, and absence of unwanted gestures. A held button is counted at the software mute latch. The simulated voice cannot certify actual mute, sleep, wake, audible feedback or interruption of speech. No hardware was exercised.

Actions initially counted **81** reactions. On slides 19 and 29 my checker missed the preceding open gate message because it looked back one second. [GateSenses](os/crates/msgs/src/brain_world.rs#L855) is published about once a second and valid for three. I used its declared lifetime for the pre-contact gate state and rechecked all recordings. Only these two verdicts changed. No reader, ring or post-contact threshold changed. The CSV retains both verdicts. The previous build's audited scores were unchanged.

Download the four `plays-*` artifacts into one directory while retained. To regenerate both CSVs from the recordings, run

```sh
python3 -I os/tools/brain-v3-acceptance/controls-audit.py DOWNLOADED
python3 -I os/tools/brain-v3-acceptance/controls-audit.py DOWNLOADED --repeats
```

The CSV's session maxima include startup. The state and joint gaps use the check window. Source faults include one extra second before it to cover rearming. Blank timing fields mean no observation or no applicable check.
