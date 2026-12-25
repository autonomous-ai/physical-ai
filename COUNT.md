ROW | You set it up with your phone — learning your face | 0 of 40 on build 3-l, 40 of 40 with the page fix | virtual 40, lamp 0 | kinds: direct 10, far then closer 10, two people 10, skip then return 10 | build ed9cdff6c8bf301adc7824d21e65a45bbace98bf

## Where the phone left people

The original page finished at “In a minute, say ‘Hey Lamp’.” It gave no face request or instructions for a retry or a return. All 40 phones connected, but the person needed the test script to tell them the next step. This is why the original score is zero even though all 40 names matched on return.

The [one-file change on devsh/face-handoff](https://github.com/autonomous-ai/physical-ai/commit/0e1aed79dff0c3fa65e0eebb95c910a8f75ec61c) gives a spoken example, explains that this is optional and says how to retry. A name typed on the phone appears as text in the example. A redirected phone shows “[your name]”. These are instructions only. The phone never promises a face has been saved.

| Seeds | What the lamp did | Original guidance | Changed guidance | Name matched on return |
| --- | --- | ---: | ---: | ---: |
| 201–210 | Accepted the first request | 0/10 | 10/10 | 10/10 |
| 211–220 | Refused the distant face, then accepted it closer | 0/10 | 10/10 | 10/10 |
| 221–230 | Refused two faces, then accepted the person alone | 0/10 | 10/10 | 10/10 |
| 231–240 | Waited through a skip and accepted a request after the person returned | 0/10 | 10/10 | 10/10 |

## What the count covers

No play was lost or stuck. For each seed the phone was exercised before and after, on the completion screen and its home-network redirect. The 40 matching conversations ran separately on the virtual lamp with scripted speech and synthetic camera input. Each returning person had a new passing track. The independent recognition service named the right person on at least 17 probes per return. There was no physical camera, phone, or radio. Static phone guidance and the lamp's replies were checked separately. This does not establish a live connection from the lamp's eyes to the phone or what a real first-time user understands.

The requested checks were page guidance, completion and the returned name. The wider scene suite passed 30/40. Its only failure was `aims-the-focus` on all ten distant calls. It [requires a near face](os/tools/brain-v3-acceptance/check.py#L967), while [attention also allows a distant caller](os/crates/attention/src/lib.rs#L984). All 541 flagged distant aims had a `called` focus at the adjacent sample. Both verdicts remain in the results.

The earlier simulator limitation also remains. The name was present without a stable person ID or track in the recognition reply. `setup/meeting.face_ms` stayed unset on all 40. A match by name does not verify the wider world-state integration.

[Per-seed results](os/tools/setup-plays/face-results.jsonl) · [Test method](os/tools/setup-plays/README.md) · [Four-machine run](https://github.com/autonomous-ai/physical-ai/actions/runs/51850888670). The Rust setup serving tests passed 45, with one ignored manual fixture writer.
