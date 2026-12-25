ROW | You touch it, and it reacts | 39 of 120 | virtual 120, lamp 0 | kinds: tap, three pats, moving stroke, resting hand, both hands, long hold, button, held button, slide, nobody | build 9ae03697d5b579cfa253c3e16a971c87c2af6790
ROW | pai-controls | 102 of 120 | virtual 120, lamp 0 | kinds: tap, three pats, moving stroke, resting hand, both hands, long hold, button, held button, slide, nobody | build 9ae03697d5b579cfa253c3e16a971c87c2af6790

# Touch on build 3d

**120 distinct plays, zero died, zero missing.** Both rows use the same 120 recordings. The main limit on the reaction count is the virtual lamp. Its ring film omits the hand input on this build. All 72 head-contact plays missed the warmth check. These results cannot establish whether the physical ring works.

[Virtual lamp build](https://github.com/autonomous-ai/physical-ai/actions/runs/51824253926) · [Four machines, 30 starts each](https://github.com/autonomous-ai/physical-ai/actions/runs/51825665764) · [One line per seed](os/tools/brain-v3-acceptance/controls.csv) · [Touch's table](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8069608765)

| Hand or input | Controls | Reaction | What the recording shows |
|---|---:|---:|---|
| One tap | 11/12 | 0/12 | All 12 looked up. |
| Three pats | 11/12 | 0/12 | All 12 looked up. Eleven registered three taps. |
| Stroke across the pads | 12/12 | 0/12 | All 12 recognized a pet and looked up. None leaned in. |
| Rest one hand | 10/12 | 0/12 | All 12 leaned in. |
| Both hands | 10/12 | 0/12 | Eleven leaned in. |
| Hold about four seconds | 9/12 | 0/12 | Nine requested sleep 3,001–3,005 ms after contact began on the reader clock. |
| Press the button | 10/12 | 10/12 | Eleven stop requests reached the gate and held all outputs. |
| Hold the button | 9/12 | 9/12 | Nine software mute requests reached the controls latch. |
| Close and reopen the slide | 11/12 | 11/12 | All 12 closed and reopened the gate. The first close took 1–16 ms, reopening 2–22 ms. |
| Nobody there | 9/12 | 9/12 | Zero false contacts, gestures or touch reactions. Three readers lost readiness. |

## Where each miss occurred

- **Virtual ring, every seed ending in 1–6.** [The film](os/crates/sim/src/ring_film.rs#L86) feeds mood, breathing and the selected light to the face. It never feeds [the held hand](os/crates/ring-loop/src/ring_face.rs#L422). Zero of 72 raised red by two counts over the previous second within 200 ms. Only 4 and 43 crossed later, at 883 and 1,097 ms. A late color change alone does not establish a touch response. Head pitch crossed Touch's movement threshold at a median 290 ms. Autonomous drift can also cross it.
- **Controls and Expression, every seed ending in 3.** On all 12 moving strokes, `controls/pet` arrived and `held_us` was absent after one second. [Controls](os/crates/controls/src/touch.rs#L768) clears that duration for a pet so the hand cannot ask for sleep. [Expression](os/crates/expression/src/alive.rs#L1280) uses the same duration to keep the lean. The recorded behaviors show a look and no lean. The virtual voice does not prove the sound or the post-release wiggle.
- **Controls, nine incomplete gestures.** Seed 6 lost the long hold entirely, 16 missed its sleep request, and 26 stopped after the initial touch. Seed 15 lost the two-hand stroke after the initial touch. Seed 92 registered one touch without the taps. Button 7 and held buttons 8, 18 and 28 produced no button event or latch.
- **Controls, nine further readiness failures.** The source disarmed before contact on 4, 25 and 84, after release on 17, 29 and 61, and during quiet on 10, 20 and 30. Both slide edges reached the gate on 29, then it briefly closed again on `slide_fault`. None of these nine received credit.
- **Timing evidence across those 18.** Their controls journals report loop pauses of 90–403 ms. Touch state showed stale input or overflow around each interruption. On 6, 10 and 18 the gap between states exceeded their 300 ms lifetime. Fifteen of the 18 ran on machine 0. The recordings establish loss of readiness, not the cause of the host delays.

## Counting and limits

[The runner](os/tools/brain-v3-acceptance/controls-play.py) used the unmodified build's real `pai-controls serve`, product pad names and timings, file-backed switch, button and pad readings, and a new simulator process per seed. The reset pin was omitted. No model service or physical lamp was used. The controls row requires the correct events, intents and latches, fresh state and continuous arming from one second before the input to three seconds after release. **111/120** had the intended event sequence or switch readings before the readiness requirement.

The reaction row also checks the gate for a stop or slide, absence of phantom reactions, and the head, expression and ring for hand contacts. It counts the mute request at the latch. The [stand-in voice](os/crates/sim/src/voice.rs#L192) reports unmuted, so [Expression clears sleep requests](os/crates/expression/src/alive.rs#L1395). No actual sleep, waking, voice interruption, audible response or microphone muting is certified.

**Audit correction.** Actions initially reported 38 reactions and the original checker gave 101 controls passes. Its fractional input times put a new switch reading in the previous interval on 29 and 79. The bus timestamps only whole milliseconds. Excluding the shared edge millisecond from the prior interval corrected both readings. Only 79 changed verdict. Seed 29 retained the independent readiness failure. No play was repeated or dropped.

To reproduce the audit while the seven-day artifacts are available, download the four `plays-*` folders into one directory and run

```sh
python3 -I os/tools/brain-v3-acceptance/controls-audit.py DOWNLOADED
```

Each CSV row retains the original reaction verdict. The longest logged loop pause covers the whole simulator session, including startup. Blank values mean no observation or no applicable check.
