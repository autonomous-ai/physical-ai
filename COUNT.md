ROW | You set up a new lamp | 40 of 60 | virtual 60, lamp 0 | kinds: ordinary 10/10, slow 10/10, wrong password 10/10, wrong then slow 10/10, reopen while joining 0/10, reopen after joining 0/10 | build 6-b 7538a5cd2d + #12975 5d2f9ad7db

# Phone setup after the retry fix

[Run 51897697957](https://github.com/autonomous-ai/physical-ai/actions/runs/51897697957) · [60 observations](os/tools/setup-plays/results-6b/results.json) · [All 20 misses with screenshots](os/tools/setup-plays/results-6b/README.md)

**Every wrong-password retry recovered.** All 60 lamps connected. The phone showed the correct progress, completion and first-talk instructions in 40 journeys. No journey died. Against [the same 60 inputs on 5-h](https://github.com/autonomous-ai/physical-ai/blob/484fcecbbf0d1a2d8c5a717df534dbd749bc3bea/COUNT.md), 20 recovered and none regressed. The builds differ. The page here matches #12975 at 0769edab85 byte for byte.

| Journey | iPhone, WebKit | Android, Chromium | What the person saw |
| --- | ---: | ---: | --- |
| Ordinary | 5/5 | 5/5 | Joining, then the invitation to speak |
| Slow | 5/5 | 5/5 | Joining until connected |
| Wrong password | 5/5 | 5/5 | Rejection, same network, joining, success |
| Wrong password then slow | 5/5 | 5/5 | Correct progress even 19.7 seconds into the retry |
| Reopen while joining | 0/5 | 0/5 | Fresh form through the return visit |
| Reopen after joining | 0/5 | 0/5 | Fresh form on an already connected lamp |
| **Total** | **20/30** | **20/30** | |

The remaining failure is on [initial page load](os/crates/setup/src/page.html#L222-L234). The normal link reads the report preference and scans for networks. Only a redirect carrying `?after=` resumes the join. The test closed the tab and reopened the original link in the same browser context. [Seed 341 at completion](os/tools/setup-plays/results-6b/341-end.png) still offered to set up the lamp. All 20 lamps joined in one attempt. Their phones missed the invitation to talk.

## What the lamp did afterwards

All 60 answered the first greeting and accepted the explicit request to remember a fictional face. The recognition service gave the correct name, gave no name after departure and returned the correct name again. In 0/60 did World receive the matched identity or setup record a face timestamp. This separate diagnostic stayed unchanged. The 60 use the original phone verdict, including a failure whenever the phone lost progress. The face change and the simulated track change are both absent here.

## Reproduction

[6-b](https://github.com/autonomous-ai/physical-ai/commit/7538a5cd2db7de29893bc2f8ac16ffaf1c235e94) with [the page port](https://github.com/autonomous-ai/physical-ai/commit/5d2f9ad7db1488563b11fa829a3c651ae4f5330f) and two test binaries from [the hosted build](https://github.com/autonomous-ai/physical-ai/actions/runs/51896277824). The [plan](os/tools/brain-v3-acceptance/plays.json) runs seeds 301–360, four Linux workers, one lamp at a time per worker. [Playwright](os/tools/setup-plays/phone-face.cjs) uses touch and mobile viewports in WebKit and Chromium. The radio, credentials, names, face vectors, speech and model replies are synthetic. The [scene](os/tools/setup-plays/face-scenes.py) continues with the phone's saved setup record through the return visit. No physical phone, camera, Wi-Fi or lamp was tested.
