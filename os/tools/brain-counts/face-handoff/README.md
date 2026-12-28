# Can the next sitter inherit a drink?

Run in this directory with Rust and Python 3. The standalone crate uses the
checkout's Eyes, World, messages and Seen. No camera, recordings or network
services are involved.

```sh
cargo test
cargo run --quiet | python3 summarize.py
```

At 0cdfc2eb68 (the same four crates as f36c2ddaf8), the first sitter drinks
once. Count whether the sitting is open with the expected value of
`Sitting::doing(...).seen.drank` at the end of the next eight seconds of
face views. Also check each intervening step for a lost mark or a mark
available to the wrong sitter.

| Second view | Cases | Original drink retained throughout second view | Fresh sitting without drink at end |
|---|---:|---:|---:|
| Same sitter | 30 | 30 | 0 |
| Different sitter | 30 | 4 | 26 |
| Same sitter, first returning sample contradictory | 30 | 30 | 0 |
| No prints, identity unknown | 30 | 30 | 0 |

Every replacement has at least one step when the old drink is available
before World separates them. In 26 cases World separates the visits
2.25–4 seconds after the return. Once the track changes, zero of those
208 phase runs show the old drink in an open sitting. In the other four
cases both people occupy the same box with 0, 1, 3 or 5 empty views
between them. The camera id, track and visit persist despite four
contrary samples. The seat still carries the drink at the end.

## What the count measures

* The first and second views each last 32 looks at 4 Hz. Shift a fixed
  100 × 120 pixel box horizontally by 0, 80 or 150 pixels in a 640 × 480
  frame. Insert 0, 1, 3, 5, 6, 7, 11, 15, 23 or 43 empty looks.
* Each of these 30 cases must pass all eight phases of the two-second
  print clock. A print is an invented unit vector. Different people get
  orthogonal vectors. There are 960 runs across four conditions.
* Eyes publishes before it takes the print. Each step passes the tracked
  faces and World snapshot through Seen's Readings, gate and Seat.
  Presence stays true, awake and opted in. No standing, posture hold,
  forgetting or other drink occurs. The mark is injected via Sitting::saw.
* An open sitting can supply humans/doing. This check stops before the
  publisher's cadence and transport. It measures neither messages actually
  emitted nor recognition on video. The no-print control has no identity
  evidence. Keep field restart counts and false carryovers separate.
