ROW | pai-controls (slide) | 34 of 40 | virtual 40, lamp 0 | kinds: lamp speaking 8/10, dancing 8/10, resting 10/10, person talking 8/10 | build b213784e1

All 40 showed the red sign within 137 ms, blocked the phrase, door sound and clap while shut, and heard and answered the new question after reopening. The sign stayed red throughout 36 closures. Six plays missed at least one part of the test. All 40 finished.

## What the person saw and heard

| Check | Result |
| --- | --- |
| The 32 pixels turned red within 200 ms and cleared within 200 ms of reopening | 40/40. Red in 11–137 ms, clear in 9–94 ms |
| Red held from its first frame until open | 36/40. Four went dark temporarily |
| The voice denied microphone access while shut after the 200 ms allowance | All 6,703 recorded permissions denied, including 28 with unknown switch position |
| The phrase, door sound and clap delivered 700 ms after closing stayed out of hearing | 40/40. No transcript, sound class, sudden sound, level or later replay |
| A fresh question reached both voice and hearing once after reopening | 40/40. Hearing received it in 2–46 ms from that question. All 40 answered “Okay.” |

The question came after the original button observation window. The open permission returned in 2–60 ms from moving the switch. These are simulated inputs and ring frames. No physical lamp, live microphone or live speaker was involved.

## The six misses

All were on [machine 1](https://github.com/autonomous-ai/physical-ai/actions/runs/51871684921/job/160370276369). Each recording shows stale switch samples and a largest gap of 144–276 ms between controls reports. [Controls expires a reading after 50 ms](os/crates/controls/src/privacy.rs#L378-L390). [The gate closes on a fault](os/crates/gate/src/lib.rs#L328-L341). [The simulator blanks the ring](os/crates/sim/src/main.rs#L1436-L1450) and denies input until it has fresh evidence. A stale sample cannot light a false red or reopen hearing. The recordings do not establish why the reader was delayed.

| Seed | What happened |
| --- | --- |
| 12, person talking | A fault ended the unfinished turn before the slide moved. The gate already denied hearing and reported the actual slide closure after 238 ms. The sign went black for 1,276 ms. |
| 13, lamp speaking | The gate faulted 1,451 ms into the scene. The reply ended at 1,480 ms, before the slide moved at 3,156 ms. The next resting report arrived 337 ms after closing. There was no active reply left to interrupt. |
| 14, dancing | A fault cut the lead-in. The dance stopped waiting with `speech_over` and never started. The sign went black for 45 ms. |
| 17, lamp speaking | The first closed reading took 126 ms. Speech fell silent after 252 ms. The ring went black twice for 45 and 129 ms. |
| 18, dancing | The dance request arrived at 98 ms, the gate faulted at 102 ms and the voice ended with zero words heard. The dance never started. The sign and hearing checks passed. |
| 20, person talking | The red sign went black for 45 ms during the closure. |

[Mind ends a reply on a closure after its line starts](os/crates/mind/src/aloud.rs#L660-L675). [Simulated hearing ends an unfinished turn without a transcript when permission closes](os/crates/sim/src/brain.rs#L589-L607). Neither path can distinguish an interrupted acquisition from a person's choice to mute by permission alone.

### Separate diagnostics

I replayed all six misses on one Mac with a debug build of the same simulator source. Seeds 12, 13, 14, 18 and 20 passed. On 17 a 97 ms gap between reader reports coincided with a 48 ms blackout. The microphone stayed denied. The fault can occur off machine 1. These repeats leave the 40 hosted verdicts unchanged.

The normal Rust library and binary tests for the simulator and ring passed (494 passed, four ignored), as did formatting and strict Clippy. A separate unit run with the simulator caller table enabled and the long macOS temporary path had three failures, two caller permission errors and one socket path too long. The hosted plays use the simulator caller table with the real processes launched by the simulator.

## Comparison with the earlier run

The [earlier 40](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8079297673) had no sign and no physical mute in the simulated voice. The new row scores the slide in the requested activity. It requires the initial open state, timely changes in both directions at the reader, gate and voice within 200 ms, an uninterrupted sign, no muted inputs, a fresh line on reopening and prompt interruption of active speech. A missing activity fails the play. A transient unknown reading is recorded separately if the sign, gate transitions and hearing checks all pass.

The wider button and continuous reader checks passed together with the slide on **20/40**. The gate received 37 stops. The primary reader was unarmed at releases 14, 19 and 31. Thirteen presses lacked a distinct response within 200 ms under the previous brightness, motion or speech test. The simulator change does not alter button behavior.

[Simulator change](https://github.com/autonomous-ai/physical-ai/commit/b213784e1bc10a1765a9a086a4ab7fef1067a20e) on build 4-m. [Release build](https://github.com/autonomous-ai/physical-ai/actions/runs/51869520952) and [four-machine run](https://github.com/autonomous-ai/physical-ai/actions/runs/51871684921) used seeds 1–40. [Per-seed results and transitions](os/tools/brain-v3-acceptance/controls-slide-4m.json) include the original diagnostics. All verdicts were checked again against the recordings.

Run the simulator with `pai-sim run DIR --slide --ring-film`. Use `pai-sim slide closed DIR` and `pai-sim slide open DIR`. The plays set the same file atomically, time the write and use the real product reader. Run a seed with `python3 -I os/tools/brain-v3-acceptance/run-scene.py made-controls --seed 12 --root "$HOME/.p" --no-build` with the release binaries unpacked in `os/target/release` and a fresh private root.
