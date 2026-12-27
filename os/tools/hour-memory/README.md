# Monday's memory rehearsal

This is a disposable Ubuntu test for [the PM's step list](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8120529718)
and [Pipeline's BindPaths plan](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8120549481).
The base is `first/build-0200` at `43684295e7`. All people, observations
and conversations are synthetic. There are no real camera frames or voices.

1. Start the full virtual lamp under systemd, store Ben's face, one exchange
   and three facts, then stop the unit. Keep the path and exact bytes of
   every regular file in all nine directories. Each directory has a random
   witness file, even if the service is absent.
2. Start the same binaries at the same paths, with systemd `BindPaths` from
   fresh folders under `/run/pai-hour`. Check that the targets are empty,
   the running processes see the expected mounts, their file descriptors
   point into the right stores and the two forget marks agree.
3. Play the egg question from step 2, then steps 7–10 and 25. A 98-second
   jump in the empty part of the two-minute absence uses the scene clock.
   The models are scripted. The named-person check uses a generated
   128-number vector for each person, the real `pai_eyes::who::People`
   file and matcher, and a test adapter for the scene's face IDs. It never
   injects a scripted `known` event. No real image recognition is measured.
4. Stop the unit, compare every path and byte, then start the original
   lamp, asking the face and memory stores for Ben and Sam. Do the byte
   comparison **before** starting it again. An ordinary restart writes
   a journal and can change the SQLite files even when the entries agree.

The additional “please forget my face” request is a diagnostic **after**
the last “who am I?” of step 25. Its result is printed separately. The
isolation check can succeed when step 25 needed that additional request.

## Scope

The simulator launches its processes in one transient unit. It has its own
names for the folders, listed in [isolation.py](isolation.py). It uses a
tasks stand-in. Seen, Hermes and OpenClaw have mount witnesses only. The
test cannot establish the physical lamp's per-unit restart order, closed
hardware, accounts or the absence of every open handle on the device.

The names and example words occur in the synthetic test inputs, the
simulator's diagnostic transcripts and the separate rehearsal files.
Only the original persistent stores are compared. Nothing from the
runner's filesystem is uploaded as an artifact. The job prints counts,
hashes and the scripted dialogue. No actual user store is mounted.
