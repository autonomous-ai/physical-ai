# Eight hours on the virtual lamp

Use a short, unused path in your own private home folder. The simulator checks its socket parents.
On M2 with the Rust toolchain, a populated cargo cache and Python 3.11 or later, from the repository root:

```sh
export CARGO_TARGET_DIR=/tmp/devsh-night-target
bash os/tools/night-count/build.sh
caffeinate -i python3 -B -u os/tools/night-count/night.py "$HOME/.night7" "$CARGO_TARGET_DIR/debug"
```

In another terminal once current.json appears, run
`python3 -B -u os/tools/night-count/scene-count.py "$HOME/.night7"`.
Use `--smoke` on night.py for a single short visit. Leave scene-count.py off for that one.
No microphone or audio output, real names, outside models, bus recording or saved model requests.
The lamp uses its own private runtime data, including normal simulated memory.
Only the numerical summaries belong in a report.

* h0 through h8 are cumulative samples by wall hour. Subtract adjacent counts for each hour.
  current and final include the RSS in KiB, peak, PID changes (sampled about every five seconds),
  and the larger of successive receive intervals in milliseconds for each topic.
  producer_gap_ms uses the publisher clock within a source and boot. Neither includes silence
  before the first or after the last message. A single event has no inter-message interval.
* same means adjacent identical payloads, including normal heartbeats. The bus separately drops
  nonincreasing sequence numbers. back counts publisher time going backwards within a stream.
  lost is the subscriber's reported sequence gap. A change of publisher is not a process restart.
  Private service calls are counted from their public completion receipts. A zero means no event
  was observed on this path, not a passing test of the feature.
* matched compares the final words and settled open/closed decisions with world history by line.
  stale counts distinct mismatches still visible after a second. No text or fingerprints are written.
  changed counts actual revisions. This script speaks complete sentences, so overwritten interim
  transcriptions are not guaranteed. regressed also checks selected terminal states and revisions.
* counts.json gives completed visits against the scene clock. Use these rather than the early
  wall-time alerts or late_pending when the host falls behind. A visit is four calls,
  four settled judgments, one timer due, five replies including the ring, one arrival and one exit.
  The lamp stays up through quiet periods. Report incomplete visits and elapsed time on both clocks.

Run `python3 -B os/tools/night-count/inline.py "$HOME/.night7"` while the lamp is up to count
settled decisions already part of a heard entry (no separate judgment is then published).
These are counted by line, independently of the separate-judgment comparisons.
Print the table with `python3 -B os/tools/night-count/report.py "$HOME/.night7"`.
The supervisor also counts body exits even if restarts fall between two process samples.

## Recovery diagnostic on macOS

On 7-s, two runs ended after a virtual servo timeout. Each body went through
five failed first reads on the same PTY before the supervisor stopped the lamp.
For the third run only, the monitor flag asks the simulator to renew its PTY
after a body exit and before the normal supervisor retry. The same servo bus,
pose and all lamp programs stay in place. The body deadlines and supervisor
retry limit are unchanged. Count exits, respawns and missing acknowledgements
separately. A successful recovery is still a body restart.
