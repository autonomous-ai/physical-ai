ROW | You come back, and it knows you | 100 of 100 | virtual 100, lamp 0 | kinds: after an hour 20/20, next morning 20/20, after a week 20/20, two people 20/20, a stranger 20/20 | build ed9cdff6c8 + f44460b194 (e48d14985e)

**Build 3 alone got 39/100. Welcome got 100/100.** All 200 virtual visits finished, with zero crashes or discarded attempts. Welcome added 60 spoken follow-ups. The remaining difference was one stranger visit where build 3 missed a gate update.

| Visit | Build 3 | With Welcome | What the visitor experienced with Welcome |
| --- | ---: | ---: | --- |
| After an hour | 0/20 | 20/20 | One follow-up about their earlier story |
| Next morning | 0/20 | 20/20 | One follow-up about their earlier story |
| After a week | 0/20 | 20/20 | One follow-up about their earlier story |
| Return with someone else | 20/20 | 20/20 | Light rose and head turned, no speech |
| Stranger in their place | 19/20 | 20/20 | Light rose and head turned, no speech |

A solo return needed exactly one spoken follow-up on the right topic. With company or a stranger, a neutral acknowledgment counted and personal speech failed. I scored the recorded voice lines, ring brightness and head position. The 60 Welcome lines ended 0.926–1.784 s after arrival (median 1.262 s). The ring rose within 272 ms on all 100 Welcome visits, although the head took over 2 s to start turning on 57. The earlier 61/100 measured what Talk was told when asked. This comparison measures what happened when someone came back silently.

**Why build 3 missed**

- **60 solo returns.** The lamp recognized the visitor, turned and lit up, then stayed silent. [Thought stream.rs:1654–1676](https://github.com/autonomous-ai/physical-ai/blob/ed9cdff6c8bf301adc7824d21e65a45bbace98bf/os/crates/thought/src/stream.rs#L1654-L1676) describes the current scene and newly heard lines. The previous topic was absent from the newest message in all 60. The [stand-in, lib.rs:255–269](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/model-standin/src/lib.rs#L255-L269) only reads that message, and the [shared script, made-scene.py:520–528](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/tools/brain-v3-acceptance/made-scene.py#L520-L528) stays quiet without the topic. Welcome adds the person to the moment in [stream.rs:1650–1653](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/thought/src/stream.rs#L1650-L1653) and adds the last exchange to that message only when the person is alone in [who.rs:55–69](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/thought/src/who.rs#L55-L69).
- **Stranger, seed 65.** The lamp saw an unknown person (record 14490). Act dropped both the look and the light as `held` (14568, 14599). The last open gate update was 1.8 s before arrival and the decisions were 1.6 s after, a 3.4 s gap. The next update came after both drops. [Act lib.rs:1291–1306](https://github.com/autonomous-ai/physical-ai/blob/ed9cdff6c8bf301adc7824d21e65a45bbace98bf/os/crates/act/src/lib.rs#L1291-L1306) discards stale state after [3 s, start_asks.rs:14](https://github.com/autonomous-ai/physical-ai/blob/ed9cdff6c8bf301adc7824d21e65a45bbace98bf/os/crates/ipc/src/start_asks.rs#L14) and [start_asks.rs:81–86](https://github.com/autonomous-ai/physical-ai/blob/ed9cdff6c8bf301adc7824d21e65a45bbace98bf/os/crates/ipc/src/start_asks.rs#L81-L86) blocks output when gate state is missing. With Welcome the light rose at 43 ms and the turn began at 174 ms. The recording does not establish why the update was late.

**Scope.** Both builds used simulated identities, skipped time and the same scripted models. In visits with company or a stranger, the earlier story remained in [older messages, stream.rs:645–653](https://github.com/autonomous-ai/physical-ai/blob/ed9cdff6c8bf301adc7824d21e65a45bbace98bf/os/crates/thought/src/stream.rs#L645-L653) while the visitor was in view. That happened in 35/40 Welcome visits (18/20 with company, 17/20 with strangers) and 38/40 controls. No personal line was spoken in those visits. The scripted model ignores those older messages. A live model can read them, so privacy with a live model remains unverified. These plays also do not test camera recognition or spoken estimates of time away.

**Other checks.** 72/100 Welcome and 25/100 control plays passed every check. Separate from the visitor verdict, 22 Welcome plays and 26 controls flagged missing signals around a time jump. Eight Welcome plays and 14 controls missed the gaze deadline. Welcome seed 45 also logged two outcomes for one fold before the stranger arrived. These groups overlap.

## What ran

| Build | Virtual lamp | Seeds 1–10 | Seeds 11–100 |
| --- | --- | --- | --- |
| Build 3, `first/build-3-l` | [dc5b2690f1](https://github.com/autonomous-ai/physical-ai/actions/runs/51843739487) | [Control 1–10](https://github.com/autonomous-ai/physical-ai/actions/runs/51845693401) | [Control 11–100](https://github.com/autonomous-ai/physical-ai/actions/runs/51846659892) |
| Build 3 with Welcome through `f44460b194` | [e48d14985e](https://github.com/autonomous-ai/physical-ai/actions/runs/51843710163) | [Welcome 1–10](https://github.com/autonomous-ai/physical-ai/actions/runs/51845412386) | [Welcome 11–100](https://github.com/autonomous-ai/physical-ai/actions/runs/51846527065) |

The [merge](https://github.com/autonomous-ai/physical-ai/commit/1b8f79a7aafbb3e6d4f88dad9e8a2e9e3c109739) joins the full Welcome branch through the requested commit to build 3. The final commit on that branch restricts what Memory returns to Thought. Both builds use the same simulator additions for identity and accelerated absence. Each build used two Linux x86 workers. Each seed started with a fresh virtual lamp. I compared the hashes of both model scripts and the scene for each pair. All matched across builds.

The [generator](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/tools/brain-v3-acceptance/made-scene.py#L493-L531) pairs ten stories with arrivals from either side. At 18:00 Ana tells the lamp a story and gets a reply. She leaves. The simulator skips the absence, then supplies a new face track. The visitor says nothing for 14 seconds. The first three kinds start at an hour, 15 hours or a week plus an hour away, with 0–19 minutes added. In the fourth, Ana returns with a second person present. In the fifth, an unknown visitor arrives instead.

The [visitor check](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/tools/brain-v3-acceptance/check.py#L5016-L5068) requires the first story to have been answered. It reads the lamp’s completed `voice/line`, a rise in `light/drawn` within 3 s and a turn toward the visitor of at least five encoder counts in `body/joint_states` within 10 s. In the company and stranger cases, any of the turn, light or a neutral hello suffices. Each personal follow-up also had a completed `say` outcome. The same topic-based stand-in rule applies with one or two people in view. The script uses fixed replies keyed to the topic. It never reads the seed or visitor category.

## Other recording findings

- **World and simulator.** [check.py:677–710](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/tools/brain-v3-acceptance/check.py#L677-L710) looks for a matching signal within two seconds. All 35 missing signals on Welcome and 36 on control were within two seconds of a [simulated clock jump, scene.rs:1647–1652](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/sim/src/scene.rs#L1647-L1652). There were zero World snapshots inside the window for all 35 on Welcome and 34 of 36 on control. The remaining two were control Mind updates with snapshots but no match.
- **Attention.** [main.rs:183–198](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/attention/src/main.rs#L183-L198) publishes a gaze for the latest look. [check.py:879–925](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/tools/brain-v3-acceptance/check.py#L879-L925) found no corresponding aim within 200 ms for 8 looks on Welcome, all before the return, and 27 on control, 4 after the return. The recordings do not distinguish scheduling delays from lost messages.
- **Act and Body, Welcome seed 45.** One fold began before the simulated absence. After the clock jump, [moves.rs:68–72](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/act/src/moves.rs#L68-L72) treated the body update as stale. [Act lib.rs:1507–1514](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/act/src/lib.rs#L1507-L1514) reported `failed/not_known` (13752), then [Body claims.rs:988–1012](https://github.com/autonomous-ai/physical-ai/blob/d8f66d34bac54bb92d204da986efd9071f8c0dac/os/crates/body/src/claims.rs#L988-L1012) reported success for the same request (15493). Both were before arrival.

<details>
<summary>Paired results for all 100 seeds</summary>

Times are milliseconds from arrival, using the recorder clock. Each timing cell gives ring rise / turn / end of spoken follow-up. A dash means none observed. Flags give other failed checks. The last column identifies each pair of scene recordings inside the CI artifacts.

| Seed | Visit | Control | Welcome | Control flags | Welcome flags | Control / Welcome recording |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | hour, left | **miss** · 53 / 5103 / – | pass · 42 / 167 / 1784 | — | — | rs-25204659 / rs-25204440 |
| 2 | morning, left | **miss** · 42 / 5200 / – | pass · 22 / 200 / 1200 | — | — | rs-25204816 / rs-25204556 |
| 3 | week, left | **miss** · 0 / 200 / – | pass · 22 / 5200 / 1283 | — | — | rs-25204932 / rs-25204712 |
| 4 | two, left | pass · 22 / 5123 / – | pass · 23 / 164 / – | — | — | rs-25205048 / rs-25204828 |
| 5 | stranger, left | pass · 42 / 163 / – | pass · 28 / 5104 / – | — | — | rs-25205204 / rs-25204945 |
| 6 | hour, left | **miss** · 22 / 124 / – | pass · 42 / 5104 / 1282 | — | gaze | rs-25204700 / rs-25204439 |
| 7 | morning, left | **miss** · 43 / 200 / – | pass · 63 / 200 / 1283 | — | — | rs-25204817 / rs-25204556 |
| 8 | week, left | **miss** · 43 / 5200 / – | pass · 22 / 5200 / 1303 | signal | — | rs-25204935 / rs-25204714 |
| 9 | two, left | pass · 23 / 5083 / – | pass · 43 / 124 / – | — | — | rs-25205052 / rs-25204831 |
| 10 | stranger, left | pass · 312 / 7200 / – | pass · 22 / 123 / – | signal | — | rs-25205209 / rs-25204949 |
| 11 | hour, left | **miss** · 63 / 5082 / – | pass · 63 / 144 / 1200 | — | signal | rs-25205524 / rs-25205413 |
| 12 | morning, left | **miss** · 42 / 200 / – | pass · 122 / 5400 / 1222 | — | gaze | rs-25205643 / rs-25205531 |
| 13 | week, left | **miss** · 63 / 200 / – | pass · 63 / 200 / 1164 | — | — | rs-25205802 / rs-25205650 |
| 14 | two, left | pass · 42 / 5042 / – | pass · 63 / 165 / – | — | — | rs-25205920 / rs-25205808 |
| 15 | stranger, left | pass · 23 / 5042 / – | pass · 63 / 5062 / – | — | — | rs-25210039 / rs-25205926 |
| 16 | hour, left | **miss** · 24 / 5042 / – | pass · 63 / 5083 / 1264 | signal | — | rs-25210157 / rs-25210045 |
| 17 | morning, left | **miss** · 64 / 5200 / – | pass · 63 / 5200 / 1222 | — | — | rs-25210314 / rs-25210201 |
| 18 | week, left | **miss** · 0 / 200 / – | pass · 42 / 5000 / 926 | — | signal, gaze | rs-25210430 / rs-25210318 |
| 19 | two, left | pass · 23 / 5043 / – | pass · 43 / 164 / – | — | — | rs-25210547 / rs-25210434 |
| 20 | stranger, left | pass · 43 / 164 / – | pass · 27 / 5043 / – | — | — | rs-25210703 / rs-25210551 |
| 21 | hour, left | **miss** · 63 / 5082 / – | pass · 43 / 5042 / 1324 | — | — | rs-25210820 / rs-25210707 |
| 22 | morning, left | **miss** · 43 / 5200 / – | pass · 22 / 5200 / 1363 | — | — | rs-25210937 / rs-25210825 |
| 23 | week, left | **miss** · 42 / 5200 / – | pass · 22 / 200 / 1246 | — | — | rs-25211055 / rs-25210942 |
| 24 | two, left | pass · 43 / 5083 / – | pass · 22 / 124 / – | — | signal | rs-25211212 / rs-25211100 |
| 25 | stranger, left | pass · 23 / 124 / – | pass · 22 / 5022 / – | — | — | rs-25211330 / rs-25211217 |
| 26 | hour, left | **miss** · 43 / 165 / – | pass · 23 / 5062 / 1255 | — | signal | rs-25211447 / rs-25211335 |
| 27 | morning, left | **miss** · 43 / 5200 / – | pass · 22 / 200 / 1200 | — | — | rs-25211606 / rs-25211453 |
| 28 | week, left | **miss** · 63 / 200 / – | pass · 54 / 5200 / 1262 | — | — | rs-25211724 / rs-25211612 |
| 29 | two, left | pass · 23 / 5063 / – | pass · 272 / 5566 / – | — | signal, gaze | rs-25211843 / rs-25211730 |
| 30 | stranger, left | pass · 43 / 164 / – | pass · 43 / 5000 / – | — | signal | rs-25212002 / rs-25211849 |
| 31 | hour, left | **miss** · 45 / 167 / – | pass · 59 / 5043 / 1222 | — | — | rs-25212120 / rs-25212008 |
| 32 | morning, left | **miss** · 43 / 200 / – | pass · 44 / 200 / 1222 | — | — | rs-25212237 / rs-25212124 |
| 33 | week, left | **miss** · 63 / 200 / – | pass · 43 / 200 / 1242 | — | — | rs-25212353 / rs-25212240 |
| 34 | two, left | pass · 45 / 5042 / – | pass · 22 / 164 / – | — | — | rs-25212510 / rs-25212357 |
| 35 | stranger, left | pass · 22 / 164 / – | pass · 22 / 5062 / – | — | — | rs-25212626 / rs-25212514 |
| 36 | hour, left | **miss** · 63 / 5103 / – | pass · 100 / 221 / 1242 | — | signal | rs-25212743 / rs-25212630 |
| 37 | morning, left | **miss** · 22 / 200 / – | pass · 105 / 200 / 1766 | — | signal | rs-25212900 / rs-25212748 |
| 38 | week, left | **miss** · 43 / 200 / – | pass · 24 / 200 / 1763 | — | — | rs-25213018 / rs-25212905 |
| 39 | two, left | pass · 43 / 5083 / – | pass · 43 / 124 / – | signal | — | rs-25213135 / rs-25213023 |
| 40 | stranger, left | pass · 24 / 5082 / – | pass · 22 / 184 / – | — | signal | rs-25213253 / rs-25213140 |
| 41 | hour, left | **miss** · 44 / 5045 / – | pass · 43 / 5042 / 1343 | — | — | rs-25213411 / rs-25213258 |
| 42 | morning, left | **miss** · 63 / 200 / – | pass · 43 / 5200 / 1171 | — | — | rs-25213529 / rs-25213416 |
| 43 | week, left | **miss** · 44 / 5200 / – | pass · 24 / 200 / 1764 | — | signal | rs-25213648 / rs-25213535 |
| 44 | two, left | pass · 63 / 165 / – | pass · 63 / 165 / – | — | signal | rs-25213806 / rs-25213653 |
| 45 | stranger, left | pass · 22 / 164 / – | pass · 0 / 6800 / – | — | fold | rs-25213925 / rs-25213811 |
| 46 | hour, left | **miss** · 0 / 5063 / – | pass · 56 / 5063 / 1690 | — | — | rs-25214043 / rs-25213930 |
| 47 | morning, left | **miss** · 25 / 5200 / – | pass · 0 / 5200 / 1262 | — | — | rs-25214200 / rs-25214046 |
| 48 | week, left | **miss** · 23 / 5200 / – | pass · 43 / 200 / 1763 | — | — | rs-25214316 / rs-25214203 |
| 49 | two, left | pass · 44 / 5043 / – | pass · 24 / 5062 / – | — | signal | rs-25214433 / rs-25214319 |
| 50 | stranger, left | pass · 44 / 5043 / – | pass · 22 / 6800 / – | — | gaze | rs-25214549 / rs-25214435 |
| 51 | hour, right | **miss** · 43 / 5083 / – | pass · 43 / 5083 / 1242 | signal | — | rs-25214706 / rs-25214552 |
| 52 | morning, right | **miss** · 24 / 5200 / – | pass · 22 / 5200 / 1262 | — | gaze | rs-25214823 / rs-25214710 |
| 53 | week, right | **miss** · 22 / 5200 / – | pass · 43 / 5200 / 1323 | — | — | rs-25214941 / rs-25214827 |
| 54 | two, right | pass · 43 / 124 / – | pass · 64 / 5083 / – | — | — | rs-25215058 / rs-25214944 |
| 55 | stranger, right | pass · 23 / 5083 / – | pass · 42 / 5022 / – | — | — | rs-25215216 / rs-25215102 |
| 56 | hour, right | **miss** · 43 / 5123 / – | pass · 43 / 144 / 1242 | — | signal | rs-25205525 / rs-25205414 |
| 57 | morning, right | **miss** · 23 / 5000 / – | pass · 43 / 5200 / 1303 | — | — | rs-25205643 / rs-25205532 |
| 58 | week, right | **miss** · 43 / 5200 / – | pass · 22 / 5000 / 1430 | signal | signal | rs-25205802 / rs-25205651 |
| 59 | two, right | pass · 23 / 165 / – | pass · 43 / 5042 / – | signal, gaze | — | rs-25205921 / rs-25205809 |
| 60 | stranger, right | pass · 23 / 5063 / – | pass · 23 / 185 / – | signal | signal | rs-25210039 / rs-25205928 |
| 61 | hour, right | **miss** · 23 / 5042 / – | pass · 43 / 165 / 1221 | — | — | rs-25210157 / rs-25210046 |
| 62 | morning, right | **miss** · 43 / 5200 / – | pass · 43 / 5200 / 1223 | — | — | rs-25210314 / rs-25210203 |
| 63 | week, right | **miss** · 22 / 200 / – | pass · 43 / 400 / 1282 | signal, gaze | signal | rs-25210430 / rs-25210319 |
| 64 | two, right | pass · 63 / 5042 / – | pass · 63 / 5054 / – | signal | — | rs-25210547 / rs-25210436 |
| 65 | stranger, right | **miss** · – / – / – | pass · 43 / 174 / – | — | — | rs-25210703 / rs-25210552 |
| 66 | hour, right | **miss** · 43 / 4925 / – | pass · 43 / 5022 / 1302 | — | — | rs-25210821 / rs-25210708 |
| 67 | morning, right | **miss** · 43 / 5200 / – | pass · 43 / 5200 / 1164 | — | — | rs-25210938 / rs-25210826 |
| 68 | week, right | **miss** · 22 / 200 / – | pass · 22 / 5200 / 1144 | signal, gaze | — | rs-25211056 / rs-25210943 |
| 69 | two, right | pass · 400 / 600 / – | pass · 23 / 5083 / – | — | signal | rs-25211213 / rs-25211101 |
| 70 | stranger, right | pass · 143 / 163 / – | pass · 0 / 200 / – | — | signal | rs-25211330 / rs-25211218 |
| 71 | hour, right | **miss** · 43 / 5043 / – | pass · 44 / 186 / 1185 | — | — | rs-25211448 / rs-25211336 |
| 72 | morning, right | **miss** · 43 / 4400 / – | pass · 63 / 5200 / 1302 | gaze | — | rs-25211607 / rs-25211454 |
| 73 | week, right | **miss** · 43 / 200 / – | pass · 63 / 5200 / 1263 | signal | — | rs-25211726 / rs-25211613 |
| 74 | two, right | pass · 44 / 4963 / – | pass · 25 / 5042 / – | signal, gaze | — | rs-25211845 / rs-25211731 |
| 75 | stranger, right | pass · 0 / 5124 / – | pass · 104 / 5043 / – | signal | — | rs-25212003 / rs-25211850 |
| 76 | hour, right | **miss** · 200 / 5442 / – | pass · 43 / 5063 / 1282 | signal, gaze | — | rs-25212122 / rs-25212008 |
| 77 | morning, right | **miss** · 63 / 200 / – | pass · 43 / 5200 / 1585 | — | — | rs-25212238 / rs-25212125 |
| 78 | week, right | **miss** · 43 / 200 / – | pass · 43 / 5200 / 1324 | — | — | rs-25212355 / rs-25212241 |
| 79 | two, right | pass · 22 / 164 / – | pass · 154 / 5284 / – | gaze | — | rs-25212511 / rs-25212358 |
| 80 | stranger, right | pass · 0 / 5124 / – | pass · 22 / 164 / – | signal | — | rs-25212628 / rs-25212514 |
| 81 | hour, right | **miss** · 22 / 5082 / – | pass · 44 / 125 / 1200 | — | — | rs-25212744 / rs-25212631 |
| 82 | morning, right | **miss** · 22 / 5200 / – | pass · 23 / 5200 / 1262 | signal | — | rs-25212901 / rs-25212748 |
| 83 | week, right | **miss** · 57 / 5800 / – | pass · 43 / 200 / 1242 | signal, gaze | signal | rs-25213019 / rs-25212905 |
| 84 | two, right | pass · 22 / 5000 / – | pass · 43 / 124 / – | — | — | rs-25213137 / rs-25213023 |
| 85 | stranger, right | pass · 23 / 5000 / – | pass · 43 / 5022 / – | — | — | rs-25213255 / rs-25213141 |
| 86 | hour, right | **miss** · 22 / 5042 / – | pass · 43 / 164 / 1242 | — | signal | rs-25213412 / rs-25213258 |
| 87 | morning, right | **miss** · 22 / 200 / – | pass · 43 / 200 / 1144 | gaze | — | rs-25213531 / rs-25213417 |
| 88 | week, right | **miss** · 63 / 5000 / – | pass · 22 / 200 / 1682 | signal | gaze | rs-25213649 / rs-25213536 |
| 89 | two, right | pass · 22 / 166 / – | pass · 23 / 165 / – | signal, gaze | — | rs-25213807 / rs-25213654 |
| 90 | stranger, right | pass · 0 / 5123 / – | pass · 22 / 164 / – | gaze | — | rs-25213926 / rs-25213813 |
| 91 | hour, right | **miss** · 43 / 165 / – | pass · 63 / 168 / 1164 | — | — | rs-25214045 / rs-25213931 |
| 92 | morning, right | **miss** · 377 / 800 / – | pass · 108 / 5400 / 1303 | signal | — | rs-25214201 / rs-25214048 |
| 93 | week, right | **miss** · 1700 / 8600 / – | pass · 43 / 200 / 1200 | signal, gaze | — | rs-25214318 / rs-25214204 |
| 94 | two, right | pass · 43 / 185 / – | pass · 43 / 124 / – | signal | — | rs-25214434 / rs-25214320 |
| 95 | stranger, right | pass · 62 / 163 / – | pass · 0 / 5000 / – | signal | — | rs-25214550 / rs-25214437 |
| 96 | hour, right | **miss** · 24 / 5083 / – | pass · 43 / 5022 / 1344 | signal, gaze | — | rs-25214707 / rs-25214553 |
| 97 | morning, right | **miss** · 44 / 5200 / – | pass · 43 / 5200 / 1164 | — | — | rs-25214824 / rs-25214711 |
| 98 | week, right | **miss** · 61 / 7000 / – | pass · 22 / 5200 / 1566 | gaze | signal | rs-25214942 / rs-25214828 |
| 99 | two, right | pass · 43 / 5083 / – | pass · 44 / 5083 / – | signal | — | rs-25215059 / rs-25214946 |
| 100 | stranger, right | pass · 178 / 282 / – | pass · 22 / 5083 / – | — | signal, gaze | rs-25215216 / rs-25215103 |

</details>
