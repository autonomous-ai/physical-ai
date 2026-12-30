# Following the evening’s requests after the door change

Use the same reader and options as Rooms 16’s evening count on #13196. This fixture checks the recording boundaries before the second run. It makes no calls and reads no recordings.

Run `python3 -I boundary.py sample` in this directory. Give the reader `sample/bus/01.jsonl` then `sample/bus/02.jsonl` as **one** recording. For a reader of recorder rows, use the two files in `sample/rec` instead. If the reader accepts a single file, concatenate the two in that order.

| Synthetic input | Requests | No independent act | Ends expected | Done | Failed | Stopped | End unobserved | Ends without a request here |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 01 alone | 4 | 1 | 3 | 0 | 1 | 1 | 1 | 1 |
| 01 then 02 | 5 | 1 | 4 | 1 | 1 | 1 | 1 | 1 |

- The fifth request starts but has no recorded end. The first ends across the file boundary. The same total of unobserved ends therefore refers to **different requests**. The single end without a request belongs to neither.
- The second request waits and is stopped before starting. The third fails. Both have an end. The fourth is a note, excluded by `Ended::of` in `os/crates/act/src/lib.rs`.
- For a complete control, omit the last two rows of 02. The two files together then have 3 of 3 expected ends, one in each terminal state. The note and the earlier end stay separate.

## Run on existing evidence

1. Confirm the deployed build includes the door and record its exact commit, the same reader commit as the first count, the lamp’s time zone and the actual start and end. Keep the pre-change build, a replay, and any mixed interval separate.
2. Use all consecutive files for the evening on that build. Check that both topics are present. Keep recording gaps and restarts visible. Trace requests by ID across file boundaries. When later progress is available, use it to settle only the requests from the interval. Keep new requests after the cutoff out of that denominator.
3. Reconcile all request IDs with the reader’s exclusions, terminal outcomes, conflicting ends and unresolved requests. Identify repeats separately. Report missing coverage as unknown. A failed or stopped act with a valid end counts as traced. Report its outcome separately from completion.
4. Publish counts and coverage only on #13196. No words, request IDs, raw rows, or machine paths. No score from the fixture.
