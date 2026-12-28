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

## What if the box stays put?

This is a test of evidence only. The lamp's programs are unchanged.
When an established face stays under one id, `Ids::printed` leaves a
reading below `HOLD_LIKENESS` out of its sum. It still keeps the
timestamped reading for speech. `Ids::unlike` only compares separate ids.

In the lab we give two successive rejected samples their own box for
comparison. Does `Ids::print_of` agree that they go together, and does
`Ids::unlike` say the preceding box belonged to somebody else? We do
not give World that answer. A true result only tells us the evidence
exists. The check uses the existing bars in Eyes.

```sh
cargo test --bin box-proof -- --nocapture
python3 controls.py /path/to/Gesture-Recognition-Dataset/val /path/to/models
```

* For the controls use [the 100 validation folders](https://github.com/imsparsh/Gesture-Recognition-Dataset/tree/0ab9ba7f24ffbfd250e6df7f53a13a0ebc26aaac),
  the YuNet 2023mar and SFace 2021dec ONNX files pinned in
  `os/deploy/product/models.json`, OpenCV 4.11.0 and NumPy 1.26.4.
  Run Cargo first. The Python script feeds only a local child over a
  pipe, without writing pictures or face vectors.
* Count a series once if the comparison fires anywhere. Require four
  eligible pictures, with just one detected face at least a tenth of
  the picture height in each. Try every eligible picture, then remove
  pixel duplicates within the series. The stable subset also requires
  that `Ids::of` on the detected boxes returns one id throughout,
  advancing 250 ms per original frame index. This is a stress test.
  The source has no frame rate, labels gestures rather than people,
  and provides no ground truth for identity changes.

The four synthetic misses still have the same camera id in all 32
runs. The alternative comparison is positive in 32/32, at a next look
2.25–4 seconds after the return, and in 0/32 each for a steady sitter
and one bad sample. Two mutually inconsistent readings also fail it.

| Control | Eligible | One rejection | Adjoining rejections | Pair agrees and differs from earlier face |
|---|---:|---:|---:|---:|
| All series | 95/100 | 19 | 7 | 5 |
| Pixel duplicates removed | 95/100 | 19 | 7 | 5 |
| One camera id throughout | 91/93 | 15 | 5 | 4 |
| One id, duplicates removed | 91/93 | 15 | 5 | 4 |

Four apparently continuous tracks give the same signal. This is a
reason to keep the comparison off the live path until tested with
labelled departures, returns and handovers at the lamp's cadence.
No measured improvement to the 26/30 result is claimed.
