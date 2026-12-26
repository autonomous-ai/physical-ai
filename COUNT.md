ROW | You set up a new lamp | 20 of 60 | virtual 60, lamp 0 | kinds: ordinary 10/10, slow 10/10, wrong password 0/10, wrong then slow 0/10, reopen while joining 0/10, reopen after joining 0/10 | build 5-h eeb4ade3ea

# Setting up a lamp from a phone

**All 60 lamps joined Wi-Fi. In 40 runs the phone gave the person the wrong information.** The same two problems occurred on both phone profiles. No play died. [All 40 failures with screenshots](os/tools/setup-plays/results-5h/README.md) · [Per-run observations](os/tools/setup-plays/results-5h/results.json) · [GitHub Actions run](https://github.com/autonomous-ai/physical-ai/actions/runs/51889981320)

| What the person did | iPhone, WebKit | Android, Chromium | What the phone showed |
| --- | ---: | ---: | --- |
| Chose the home network and joined | 5/5 | 5/5 | Progress, then the invitation to say “Hey Lamp” |
| Joined a slow network | 5/5 | 5/5 | Progress until connected |
| Corrected a wrong password | 0/5 | 0/5 | A different network, then the old failure while joining |
| Corrected a wrong password on slow Wi-Fi | 0/5 | 0/5 | The same error still visible after 19.7 seconds of retrying |
| Closed and reopened during the join | 0/5 | 0/5 | The initial setup form, even after the lamp joined |
| Closed and reopened after the join | 0/5 | 0/5 | The initial form on an already set-up lamp |
| **Total** | **10/30** | **10/30** | |

## What went wrong

1. **Retry.** All 20 wrong passwords produced a matching rejection and rollback. [Try again](os/crates/setup/src/page.html#L196) [rebuilds the list in signal order](os/crates/setup/src/page.html#L85-L100), losing the chosen network. The test recorded that miss, reselected the correct network and entered the new password. On submission [the page shows the previous progress panel](os/crates/setup/src/page.html#L186-L193) with its old error heading. [The poller](os/crates/setup/src/page.html#L124-L136) changes it only on success or failure. All 20 retries succeeded on attempt two. [Network changed](os/tools/setup-plays/results-5h/311-correct.png) · [Still showing failure while connecting](os/tools/setup-plays/results-5h/352-still-waiting.png)
2. **Reopen.** The person closed the page after submitting and opened the original link in a new tab in the same browser context, either during the join or after it. [The normal link reads the saved reports choice and scans again](os/crates/setup/src/page.html#L198-L216). Only an explicit `?after=` redirect resumes progress. All 20 lamps finished on the original attempt. The phones stayed on the form and lost the invitation to speak. [Phone after success on the lamp](os/tools/setup-plays/results-5h/341-end.png)

## First conversation and face

The lamp portion continued independently when the phone lost its place. In 60/60 the new lamp answered “Hey Lamp, can you hear me?”, the scripted speaker consented by name, the face tool succeeded, and the recognition service matched the name. The person left, the service reported nobody, then it matched the same name on return. Every first conversation was recorded. The page itself gave no face instruction. The scripted reply asked for consent.

**The separate face milestone stayed empty in 60/60.** [This build’s virtual eyes](os/crates/sim/src/who_here.rs#L240-L251) report the name without a face track. No world person ID, familiarity event or known flag appeared. [Setup waits for the world’s known flag](os/crates/setup/src/meeting.rs#L126-L137) before recording a face time. The user-facing recognition check uses the name reported after a verified absence. It does not establish that setup recorded recognition.

## Scope and reproduction

- [Build 5-h](https://github.com/autonomous-ai/physical-ai/commit/eeb4ade3ea25843d1e5cd17d3b085941219bcea4) with two test binaries added at [6b3d13ff8d](https://github.com/autonomous-ai/physical-ai/commit/6b3d13ff8d881ecfaefa49bae5ecc7c2f133cf55). The product page and lamp sources stayed unchanged. No separate setup fixes were added.
- The [workflow](.github/workflows/lampos-brain-v3-plays.yml) ran [seeds 301–360](os/tools/brain-v3-acceptance/plays.json) on four hosted Linux machines, one lamp at a time per machine. Each browser used mobile viewport, touch, time zone and display settings. Playwright ran WebKit and Chromium. The radio, credentials, names, face vectors, speech and model turns were synthetic. No physical phone, real Wi-Fi, microphone, camera or lamp was used.
- Each play compared the page with the setup service and saved marker, checked persisted settings, then gave the same lamp's meeting record to the simulator. The slow radio waited 25–43 seconds. The [journey](os/tools/setup-plays/phone-face.cjs) and [scene](os/tools/setup-plays/face-scenes.py) kept the browser open through the return. All [checks](os/tools/setup-plays/count-face.py) count each seed once. Independent progress or identity diagnostics are reported separately.
