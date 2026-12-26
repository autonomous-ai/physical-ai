ROW | You set up a new lamp | 60 of 60 | virtual 60, lamp 0 | kinds: ordinary 10/10, slow 10/10, wrong password 10/10, wrong then slow 10/10, reopen while joining 10/10, reopen after joining 10/10 | build 6-b 7538a5cd2d + page c2f37a63ff + setup 45f3b6d77b + virtual tracks 368b2fd142

# Setup on a phone

**60/60 on the virtual lamp.** All 20 closed tabs recovered. No case regressed, stopped early or lacked evidence. There were no failures to photograph. The [earlier 20 misses](https://github.com/autonomous-ai/physical-ai/tree/100a14cd9d20d4542529d40f3d0c506018136c51/os/tools/setup-plays/results-face-6b) each have three screenshots. This is virtual evidence only. No physical phone, lamp, Wi-Fi network or real face was used.

[60 observations](os/tools/setup-plays/results-resume-6b/results.json) · [GitHub Actions run](https://github.com/autonomous-ai/physical-ai/actions/runs/51906300263) · [Build and 98 setup library tests](https://github.com/autonomous-ai/physical-ai/actions/runs/51903337246/job/160471685797)

| Journey | iPhone WebKit | Android Chromium | What was verified |
| --- | ---: | ---: | --- |
| Ordinary | 5/5 | 5/5 | One join, settings kept, first talk |
| Slow network | 5/5 | 5/5 | Progress while waiting and completion on connection |
| Wrong password | 5/5 | 5/5 | Failed attempt rolled back, same network offered, second attempt connected |
| Wrong then slow | 5/5 | 5/5 | Correct progress through a slow retry |
| Closed during join | 5/5 | 5/5 | Reopening the original link showed joining and then success |
| Closed until connected | 5/5 | 5/5 | Reopening showed success and the invitation to speak |
| **Total** | **30/30** | **30/30** | |

## Why reopening works

The original page used a run number in a redirect URL to resume progress. Someone reopening the original URL got the form again, even when the lamp had already connected. The [page change](https://github.com/autonomous-ai/physical-ai/commit/c2f37a63ffc30f9ce11e7fe31bbefcc0440b5126) on top of [the retry fix](https://github.com/autonomous-ai/physical-ai/commit/5d2f9ad7db1488563b11fa829a3c651ae4f5330f) reads the status the lamp already serves. It shows the corresponding screen before allowing input. A failed status read offers another check. A failed join allows another network. A completed lamp directs Wi-Fi changes to the app because the service refuses another setup. The redirects use plain /setup.

[Rooms 16’s independent cases](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8085860790) improved from 8/20 to 20/20 in Chromium with simulated HTTP responses. The 60 above use the setup server and a virtual radio on GitHub. The [same seeds](os/tools/brain-v3-acceptance/plays.json), mobile profiles, fictional inputs and delays were used for [5-h, 20/60](https://github.com/autonomous-ai/physical-ai/blob/484fcecbbf0d1a2d8c5a717df534dbd749bc3bea/COUNT.md), [the retry fix on 6-b, 40/60](https://github.com/autonomous-ai/physical-ai/blob/d0209949c6f220e842799267697043d2cd76383c/COUNT.md), [the face step, 40/60](https://github.com/autonomous-ai/physical-ai/blob/100a14cd9d20d4542529d40f3d0c506018136c51/COUNT.md) and this run. Only seeds 331–350 changed verdict from the preceding run. All improved.

## Recognition and the limit of this count

[Four hosted workers](.github/workflows/lampos-brain-v3-plays.yml) each ran 15 [mobile journeys](os/tools/setup-plays/phone-face.cjs) on the [combined build](https://github.com/autonomous-ai/physical-ai/commit/08d5038fce1413f07f23c8fa9a2a544fd5d8667b). Slow joins waited 25–43 seconds. The page stayed open through the [first conversation and return](os/tools/setup-plays/face-scenes.py). In all 60, setup recorded the recognized face once, the saved timestamp matched the bus, the eyes saw nobody after departure and the same person returned on a new face track. No visit event was needed. The spoken lines and model requests were scripted, and the recognition vectors were synthetic.

A single-person encounter cannot test whether the consenting speaker owns a face in view. [The separate bystander case](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8085527139) demonstrated an incorrect enrollment. This run does not include the upstream speaker fix or establish that issue is resolved.
