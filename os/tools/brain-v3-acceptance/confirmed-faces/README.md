# Face confirmation replay

For #12964, compare 7538a5cd2db7de29893bc2f8ac16ffaf1c235e94 (6-b) and 72da01dd815d5286775b204b285b12c9260d62d1. Use separate checkouts and a working lampOS Rust toolchain. Run from this folder.

```sh
python3 count.py /path/to/6-b /path/to/confirmed-faces
```

The optional third argument is a numeric trace. Supply one line per picture with an integer time in microseconds, then zero or more groups of five values, xmin ymin xmax ymax confidence, as fractions. Use a separate trace per camera session. Keep recordings local.

## What the two programs count

- `replay.rs` runs the eyes' tracker, face messages, face-only presence and world changes. A single box in each of 480 empty scenes varies in size, confidence and position. Both builds use identical input, including empty looks. There is no speech or body evidence.
- The arrival sweep puts a moving face at 240 different arrival times at each camera rate. It uses the build's first-sight pace and counts the first published face and each world event. The modeled turn is the next 20 ms body step after three sightings. Each look costs 55 ms, as in the existing pace test. This measures scheduling, not hardware latency or heat.
- `boxes.rs` replays the [October recording](../../../docs/verification/still-face-lamp-4ace-20261014/README.md) at the original times. Those are published boxes only. It lacks empty pictures and camera motion. The replay cannot recover detections the camera never took. It checks every repeated ID remains present.
- Each comparison runs the same reader against each checkout's libraries. No recognition, voice, head aiming or detector inference runs in the replay.

## Results

| Measurement | 6-b | Confirmed |
|---|---:|---:|
| Isolated boxes reported, of 480 | 480 | 0 |
| Those scenes with a face_came | 400 | 0 |
| Arrivals with exactly one face_came, of 480 | 480 | 480 |
| First face, mean at 25 fps | 357 ms | 437 ms |
| First face, mean at 15 fps | 422 ms | 502 ms |
| Turn, mean / max at 25 fps | 602 / 900 ms | 602 / 900 ms |
| Turn, mean / max at 15 fps | 667 / 965 ms | 667 / 965 ms |
| October tracks seen in multiple pictures | 326 | 326 |
| October tracks seen just once | 534 | 0 |
| October boxes at 01:00–05:59 local time | 55 | 9 |

On the old recording the median gap to the first match was 546.5 ms. In the made arrival sweep confirmation takes one extra look, 80 ms. A matching false detection can still pass. A real person seen only once drops out too.

## Pipeline's empty-room trace

Use [the 26 December trace](https://github.com/autonomous-ai/physical-ai/tree/095baff1a889dcdaafeedc7817683fb8799edf1d/os/docs/verification/faces-empty-room-20261226) as the third argument, `frames.jsonl`. The reader also accepts this format directly.

- Recorded on the lamp, 16,540 looks with 84 boxes and 11 face_came events. Six of the eleven were on tracks that never matched in another picture. There are 63 distinct ID strings, 53 with one reading. Three IDs (f1, f2, f3) were reused across restarts, giving 66 tracks with 56 single readings. Keeping the original associations would publish 18 boxes on 7 tracks.
- Replaying the boxes through the tracker from scratch, 84 → 17 published boxes, 67 → 6 tracks and 12 → 5 face_came events. Each single sight disappears. The false detections which the tracker matches still get through.
- The replay starts at already published boxes. It cannot restore camera motion, raw candidates, missing frames or the original rhythm of other senses. The two f124 boxes no longer overlap without the lamp's turn. The face-only baseline adds an event at f32. Its first box is near and starts presence in this replay. In the actual recording the room was already occupied according to the world. Four of the eleven original events have a corresponding event in the new replay. The fifth is f32. Do not read this as a measurement of a new build on the lamp.
