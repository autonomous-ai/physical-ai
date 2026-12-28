# Can the next sitter inherit a drink?

Run in this directory with Rust and Python 3. The standalone crate uses the
checkout's Eyes, World, messages and Seen. The first check uses synthetic inputs. The two optional video checks below
use local copies of public data. None contacts a lamp.

```sh
cargo test
cargo run --quiet | python3 summarize.py
```

On 963b1bf81a the check uses Readings::tracked to carry the full FacesAged
message to Seen. The original synthetic results at 0cdfc2eb68 repeat on
this revision. The first sitter drinks once. Count whether the sitting is open with the expected value of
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

## Swapping people at a fixed position

Use the models above and a local copy of
[HandWaveExample.webm by NMu11er](https://commons.wikimedia.org/wiki/File:HandWaveExample.webm)
(CC BY-SA 4.0). The script checks the movie digest and streams the
measurements directly to the Rust process. No face readings are printed.

```sh
cargo build
python3 -B pairs.py /path/to/HandWaveExample.webm /path/to/models | python3 score_pairs.py
```

Three people stand together in the frame. Use their left-to-right
positions to label six ordered switches and three no-switch controls.
Take two interleaved five-second sequences from the same clip, at frame
indices floor(30i/4) and floor(30i/4)+1 for i = 0…19. This lets the same
position supply different pictures for both halves. Require three
nonoverlapping face boxes on every sampled frame.

The readings come from video. We place them in an invented near desk box
to test identity continuity independent of size, pose or detector motion.
We do not run the lamp's enrolment path. The switch, empty looks and
camera placement are simulated. There is one film and only three people.

At four looks per second, the recognition clock runs every two seconds
without restarting at the switch. Deliver World numbers to Seen once a
second. Each pair and placement must pass all eight recognition phases
and all four delivery offsets. One last look carries any final reading.
Count an open seat with no prior drink five seconds after a switch.
For the same person require the original drink throughout and an open
seat at the end. The data stop before message publication.

| Placement | Same person right | Replacement right | Probe after rejection | Probe at every cut |
|---|---:|---:|---:|---:|
| Same spot, 0/1/3/5 empty looks | 12/12 | 0/24 | 22/24 | 24/24 |
| Same spot, 6 empty looks | 3/3 | 6/6 | 6/6 | 6/6 |
| 150 px away, all five gaps | 15/15 | 30/30 | 28/30 | 30/30 |

The last two columns are offline comparisons on replacements. Neither
feeds Seen. Both are silent on the 30 controls from this clip. Every
replacement initially had access to the old drink in an open seat.
Where a split occurred, World first distinguished them 2.25–4 seconds
after the return.

Two phases on the same ordered switch account for the probe's shortfall
at the same spot. Neither has even one rejected sample. Read separately,
the two groups differ. Read in sequence, each new reading stays close
enough to the running sum to enter it. As a diagnostic, `any_cut` asks
the same question of every prefix and its last pair with at least two
earlier samples, including those without a single rejected sample.

Testing every cut recovers both misses. On the independent gesture
controls it also signals a possible change in 5/95 eligible series
and 4/91 with a single camera id throughout, with or without repeated
pictures. The labels do not establish which are false splits. The
clip experiment isolates the effect of box assignment. It cannot
establish a field error rate or justify changing a live identity.
