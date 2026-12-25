ROW | Somebody walks in, and it notices | 100 of 100 | virtual 100, lamp 0 | kinds: known, stranger, side, dark, passerby | build 44f30987a5

# Somebody walks in, and it notices

**100 distinct plays completed, 0 died.** The initial CI count was 99/100. Rechecking the same recordings with the ring's timestamps gave 100/100. The lamp did briefly turn after all ten distant passers had left.

| Kind | Right | Latest arrival event | Latest correct person or anonymous track | Response |
| --- | ---: | ---: | ---: | --- |
| Somebody known | 20/20 | First look | 800 ms | 20 light lifts |
| A stranger | 20/20 | First look | First look | 20 light lifts |
| From the side | 20/20 | First look | First look | 20 light lifts, then 20 turns towards the visitor |
| In the dark | 20/20 | 200 ms | 200 ms | 20 light lifts |
| Only passing by | 20/20 | First look | First look | 0 heads followed the crossing |

Each entry needed one `world/events` arrival and a matching `world/state.people` track with the right person ID or no ID within two seconds of scheduled entry. Identity came through the simulator's `eyes/known` service. Each visitor needed a brighter ring or a measured turn towards them. All 80 visitors got a rise from level 1 to 2 confirmed by `light/drawn` and `light/reached`. On the side arrivals the folded lamp first lit up, then turned after rising, 6.76–6.85 s after entry.

Dark scenes used synthetic frames of luma 10–29, the [eyes' actual lift and size filter](os/crates/eyes/src/dark.rs) and a scripted detector that needed the brighter frame to see the face. This tests the virtual response to dim scenes. Physical camera detection and biometric recognition remain untested.

## Play 61 · Results checker

The checker timed the light by [when the recorder read each message](os/crates/bus/src/record_all.rs#L35-L38). The recorder read the brighter draw 3.0 simulated seconds after entry and the confirmation at 3.71 s. The ring had already drawn it. World announced the arrival at the first look (record 4249) and gave the correct identity 200 ms later (4313).

| Record | Event | Host clock, µs |
| ---: | --- | ---: |
| 4036 | Last pre-entry draw, level 1 | 131710462 |
| 4283 | Request from the arrival notice | 132674208 |
| 4471 | Draw, level 2 | 132789440 |
| 4726 | Reached, level 2 | 133164147 |

The ring drew the lift 115 ms after the request. Even starting from the **previous** draw, the lift took at most 1.079 s and confirmation at most 1.454 s. The [corrected checker](os/tools/brain-v3-acceptance/check.py#L4915) uses that conservative two-second bound for all 100 recordings. It requires the matching notice and brighter draw on the same clock. A [regression test](os/tools/brain-v3-acceptance/walk-test.py) distinguishes late receipt from a late lift. No play was replaced or omitted.

## Attention and Body · glance after departure

The passerby scenes start with the lamp standing after a separate warm-up visit, then a new face crosses in 2.4–4 s, turned away, silent. Each distance has five crossings in each direction. Following means that the head measurably moves with the person across the picture. A glance towards the entry side alone doesn't count as following.

- **Near, plays 5, 10, 25, 30, 45, 50, 65, 70, 85, 90.** The lamp turned 250 servo counts towards the entry side and stayed there. The gaze commands crossed the middle, but the recorded base did not turn back across with the person.
- **Far, plays 15, 20, 35, 40, 55, 60, 75, 80, 95, 100.** The base stayed still throughout each crossing. At departure it gave a brief side-to-side glance. All ten had `move.look_at_face` dropped for `no_face`, then `move.called` completed. In play 20 the track left World at record 61876. Attention named it as newly arrived at 61878, the look was dropped at 61905 and the glance finished at 62383.

[Attention updates its map](os/crates/attention/src/lib.rs#L433-L454) when World has nobody in view. Its [recent sightings](os/crates/attention/src/lib.rs#L801-L836) still include the departed face for up to a second. When the map is empty the newest face can qualify as arrived without being near. [The body falls back to a glance](os/crates/body/src/body.rs#L8619-L8661) when the requested face is absent. All 20 passers also triggered the [arrival light](os/crates/expression/src/notice.rs#L10-L16). The row measures following, so it should not be read as the lamp ignoring passers.

## Reproduce

[World 99ae107ad6](https://github.com/autonomous-ai/physical-ai/commit/99ae107ad612ede37ef44043abbc814b58f3ae54) was already based on first/build-3-g, c8ecaa3a69. The [virtual build](https://github.com/autonomous-ai/physical-ai/actions/runs/51834689031) at 44f30987a5 adds only the [simulator inputs and build workflow](https://github.com/autonomous-ai/physical-ai/commit/44f30987a54f8a97a51b99e739312eb4b97e391d). No lamp program changed.

Four x86 Linux workers ran [1–20](https://github.com/autonomous-ai/physical-ai/actions/runs/51836377399) and [21–100](https://github.com/autonomous-ai/physical-ai/actions/runs/51837742381). For each artifact folder containing `cases.json`, run the following from this branch with Python 3.12 or later. Keep the CI logs unchanged and collect each new log under its own seed for `count-plays.py --planned 100`.

```sh
python3 -B -I os/tools/brain-v3-acceptance/check.py made-walk "$folder/rec.jsonl" --cases "$folder/cases.json"
```
