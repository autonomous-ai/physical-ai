ROW | You set up a new lamp | 40 of 60 | virtual 60, lamp 0 | kinds: ordinary 10/10, slow 10/10, wrong password 10/10, wrong then slow 10/10, reopen while joining 0/10, reopen after joining 0/10 | build 6-b 7538a5cd2d + 5d2f9ad7db + 368b2fd142 + 45f3b6d77b

# Face recognition during setup

[Hosted run](https://github.com/autonomous-ai/physical-ai/actions/runs/51902624186) · [Observations](os/tools/setup-plays/results-face-6b/results.json) · [Every failure with screenshots](os/tools/setup-plays/results-face-6b/README.md)

**60/60 first face timestamps, previously 0/60.** This run combines the simulated track correction and the setup change. It keeps the [earlier phone page](https://github.com/autonomous-ai/physical-ai/blob/d0209949c6f220e842799267697043d2cd76383c/COUNT.md). The same 20 reopened tabs showed the initial setup form, with no invitation to talk. All lamps joined. No seed regressed, no play died. The phone score stayed 20/30 on iPhone WebKit and 20/30 on Android Chromium. The page change c2f37a63ff has a separate run.

| Observation, once per journey | Earlier | This run |
| --- | ---: | ---: |
| First call and reply | 60 | 60 |
| Correct tool result and name after absence | 60 | 60 |
| Matching identity in World | 0 | 60 |
| Same identity on a different face track after return | Unavailable | 60 |
| Setup time on the bus and on disk | 0 | 60 |
| Visit events or familiarity flag | 0 | 0 |

The simulated eyes now report the matched track with the remembered identifier. [Setup](os/crates/setup/src/meeting.rs) accepts World’s identity for a visible face in addition to the existing familiarity flag. The timestamp remains the first one. The [checker](os/tools/brain-v3-acceptance/check.py) compares the eyes and World on both visits. The observations retain the comparison results without the identifiers. The six meeting tests passed in [the build](https://github.com/autonomous-ai/physical-ai/actions/runs/51897894253/job/160454248840).

The 60 scripted, single-person journeys use fictional inputs, synthetic camera vectors and virtual Wi-Fi. They check that the timestamp follows recognition. They do not establish that the right speaker gave permission. [Builder 3’s independent cases](https://github.com/autonomous-ai/physical-ai/tree/ba5b1ba8916db38809757ed6d51e363fc66975a9/os/tools/setup-plays/results-hard-6b) exposed a silent bystander being saved. That upstream issue remains separate.
