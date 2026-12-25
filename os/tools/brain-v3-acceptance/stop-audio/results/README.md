# Saying “stop” during a reply, a dance or a light show

[Issue #12964](https://github.com/autonomous-ai/physical-ai/issues/12964) · [100 plays](https://github.com/autonomous-ai/physical-ai/actions/runs/51838529355) · [Build 3 results](build-3.csv)

The virtual lamp ran `first/build-3-h` at `d5f23d0e95` with the [audio test build](https://github.com/autonomous-ai/physical-ai/actions/runs/51835186308) at `7225a5bac5`. The build adds a clock adapter for the simulated bus and a microphone driver. The detector, models and decision rules are unchanged. The runner and cases are at `a3c9932103`.

Each group of five seeds uses one of 20 synthetic voices held out of detector training. A short answer, a body wave and a light show get the same recording of “stop”. The fourth case uses the same samples attenuated by 12 dB. The fifth pairs the original request with a different speaker. Both of the latter cases interrupt the short answer.

The input starts at `mic2/over_voice`, after echo cancellation. Only the opening request has a transcript. The virtual lamp uses scripted answers and has no live transcriber. This measures the sound path with clean clips. It cannot establish how a physical microphone, room noise, echo removal or a final transcript would affect the result.

## Reading a row

- The pass rule requires the activity to end within one second and stay stopped. The runner checks that an act was cut. A pause alone fails. Each row names the artifact and recording directory. The seed also identifies the case in the runner logs.
- Times are milliseconds relative to the end of the trimmed “stop” audio. Negative values mean the lamp reacted before the last sample. The driver sends 20 ms blocks and timestamps receipt on one host clock. These are observed state changes. They include scheduling and publication delays.
- A blank detection means there was no `stop/heard`. For those misses, `near_moving` is the score printed to three decimals by the detector for the run that stayed below its threshold. A printed 0.900 can be below 0.9 before rounding.
- The verdict is from `call/verdict`. The stop request is an explicit `act/request` of kind `stop`. Hold and release come from `gate/hold` with reason `maybe_stop` and the following empty scopes.
- Quiet or still means the first resting voice or the first still dance posture after the word began. Resumed means that speech or dance motion returned. A movement after the dance has finished is excluded. A light show must give the ring back. The change counts use distinct successive pixel arrays belonging to the act, excluding repeated frames. The second count starts one second after the word ends. Both stop at hold release. The next pixel time is the first change after release.
- Outcome comes from `robot/outcome`. A completed dance reports `did`. The watch time is the last observation. Empty cells mark absent events or inapplicable measurements.

To regenerate the CSV, unpack each run's four artifacts into separate `plays-0` through `plays-3` folders under one directory. Run `python3 -I read.py /path/to/directory` from this folder. The script reads the CI verdict and derives the measurements from the recordings.

## Matched replay on Touch

[40 recordings](https://github.com/autonomous-ai/physical-ai/actions/runs/51844382786) · [Touch results](touch.csv)

The second run uses `touch/maybe-stop-holds-all` at `414e5304a0`, [test build](https://github.com/autonomous-ai/physical-ai/actions/runs/51842324446) `f22198aa1d` and runner `cca5f5101c`. This branch is based on build 4. The first 100 remain the build 3 count. The 40 act cases and scenes match the first run byte for byte, including the planned delays and the audio filenames. Both runs use the same PCM files. The show is `light_show`, which moves the lamp too.

In all 18 shows that received a hold, the picture stayed fixed until release. On build 3 each had 42–76 pixel changes during the hold. On Touch all 18 changed again within 41 ms of release. Seeds 43 and 83 never received a hold. The paired dances missed the same two voices at seeds 42 and 82. All 18 other dances resumed. This comparison tests a temporary pause without a transcript. None of the 40 acts ended in response to the sound alone.
