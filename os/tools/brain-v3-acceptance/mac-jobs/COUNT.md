ROW | It does a job on your computer | right 8 of 30 | virtual 30, lamp 0 | kinds: find 1/5, list 2/5, edit 1/5, script 2/5, expected failure 2/5, stop 0/5 | build eeb4ade3ea

## What happened

Each of 30 first attempts started a fresh native virtual lamp on a shared Mac. All 30 test sessions stayed up. The virtual conversation used the test model and a silent speaker. A local test adapter dispatched real processes against fresh scratch projects. The scores include the conversation, effects on disk, and actual termination. No live agent or paired-device service was involved.

| First attempt | Count | User-visible effect |
| --- | ---: | --- |
| Complete, once | 8 | Heard the question, gave approval, received the right result. |
| Question never spoken | 13 | The model generated the question. No completed question reached the room, so the driver gave no approval and no job ran. |
| Prepared only | 5 | The person said yes. Three starts timed out and two lost the status response. No worker started. |
| Accepted despite timeout | 2 | The start tool timed out. Each worker ran once and the correct result came later. The script gave an extra fallback reply, failing the strict check. |
| Still running after stop | 2 | Both workers were waiting at stop. The lamp said it could not stop them. Only cleanup terminated them. |

The 17 completed questions got 17 yeses. Twelve workers ran. All ten that finished on their own produced the expected files, exit and spoken result, including three intentional failures. No launch was duplicated.

## Where to look

- **Speech**. All 13 silent cases logged `no_answer` followed by `quiet unsaid`. The speech handoff runs through [aloud.rs](../../../crates/mind/src/aloud.rs#L1179) and [acts.rs](../../../crates/mind/src/acts.rs#L1020). The latter waits twice the 1.5 s ask limit and also maps an unreadable response to the same code. The log alone cannot distinguish the two. The first request came during startup. This was a debug build on a shared host.
- **Starting**. [tasks.rs](../../../crates/act/src/tasks.rs#L94) shares one [3.5 s budget](../../../crates/act/src/tasks.rs#L32) across preparation, status and sending the run goal. A lost status becomes `no_status` at line 99. Lines 105–116 send the goal with the remaining time and can report failure after sending. The final store and worker evidence distinguish a prepared task from a running one. Retrying blindly after a timeout could repeat the operation. The fallback wording belongs to the stand-in.
- **Stopping**. [engine.rs](../../../crates/tasks/src/engine.rs#L3084) returns `remote` for active computer work outside a lamp-owned direct session. The [stop tool](../../../crates/mind/src/tasks.rs#L109) describes that limitation. No close request reached either active worker. Of the other three stop cases, two missed the question and one stayed prepared.
- **Consent**. The measured script holds the tool call until approval. In a separate direct-request control, one request and no yes started and completed a search. The [tool definition](../../../crates/mind/src/tasks.rs#L85) allows immediate work and [the action layer](../../../crates/act/src/tasks.rs#L4) treats that same line as confirmation. These trials cannot establish that a real model always asks first.

## Controls

The adapter-only control passed 30 of 30 on fresh copies, including all five blocked workers terminated by an explicit close. These controls add no points to the row.

**Readiness check, 5 of 6.** All six third fixtures had missed their question in the first batch. Repeating those same fixtures with the same binaries after observing both the action library and the world service gave six questions, six approvals and six starts. All five jobs with a result passed. Stop still returned `remote` and the process remained alive until cleanup. The first batch started after the senses opened and the mind configuration appeared. The action library was announced after the call in all 13 silent cases. This points to startup timing on this host. The repeat changed the time of the request and ran later under potentially different load, so it cannot identify a single slow component or estimate a hardware failure rate.

See [the case records](cases.json) and [the reproduction steps](README.md).
