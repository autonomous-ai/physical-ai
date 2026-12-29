# Can the next sitter inherit a drink?

Run in this directory with Rust and Python 3. The standalone crate uses the
checkout's Eyes, World, messages and Seen. The first check uses synthetic inputs. The two optional video checks below
use local copies of public data. None contacts a lamp.

```sh
cargo test
cargo run --quiet | python3 summarize.py
```

## Replacement after a missing look

Compared 85b4a9b6cc with Rooms 16's experiment e4f150e063. This directory
adds only a counter. See #13080, comments 8169022707 and 8169437761.
Take the old drink as a trace of the first sitting. A replacement passes
if the second sitting is open without that drink at eight seconds.
A return passes if the original drink stays through the return.

| Empty looks between sitters | Replacement before | Replacement with experiment | Return | Return with first sample wrong |
|---|---:|---:|---:|---:|
| None | 2/3 | 2/3 | 3/3 | 3/3 |
| At least one | 24/27 | 27/27 | 27/27 | 27/27 |
| All | 26/30 | 29/30 | 30/30 | 30/30 |

The gains are at the same spot after 1, 3 and 5 empty looks. With no
empty look the same spot still fails. Without any prints the drink
always persists. Every replacement initially had access to the old
drink. World separated 232 of 240 phase runs after 2.25–4 seconds.
None of those showed the old drink after the track changed.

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

## What counts as a missing look?

Select the same controls as the earlier probe at d15256c5cc. In parallel
give Eyes **all** detected boxes at every look, including empty looks.
Mark a gap if the first id goes missing between samples in the geometry
tracker. A skipped print alone does not count. Count a split if taking
a print gives the face a new id in the experiment. The old probe compared
two adjoining rejected prints to the preceding face with no gap required.
It never fed the result to Eyes or Seen.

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

| Missing original id | Stable series | Missing sample | Earlier probe fired | Actual split |
|---|---:|---:|---:|---:|
| No | 86 | 9 | 4 | 0 |
| Yes | 5 | 5 | 0 | 0 |

Removing duplicate pixels gives the same counts. The five actual gaps
showed changes of at most 9.1 in mean frame brightness (0–255) between
the surrounding samples. No light switch is labelled. These series
give little evidence about a sudden light change.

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

| Placement | Same person right | Replacement right |
|---|---:|---:|
| Same spot, no empty looks | 3/3 | 0/6 |
| Same spot, 1, 3 or 5 empty looks | 9/9 | 15/18 |
| Same spot, 6 empty looks | 3/3 | 6/6 |
| 150 px away, all five gaps | 15/15 | 30/30 |

At the same spot after a short interruption, 564/576 phase runs passed.
The three misses were all the right position followed by the middle one,
at (empty looks, phase) = (1, 6), (3, 0), (5, 2), all four delivery offsets.
First returning print similarities of 0.350, 0.343 and 0.349 clear the
interruption at HOLD_LIKENESS = 0.30. The next two prints are then too
late to split the id, even where both are rejected. The first two new
prints agree at 0.560 and their combined similarity to the earlier face
is only 0.261–0.263. This isolates a limitation of taking a single
positive reading as confirmation.

## Abrupt gain change

```sh
python3 -B exposure.py /path/to/HandWaveExample.webm /path/to/models
```

Keep the alignment from the original detection. Multiply the aligned
8-bit SFace input channels by the specified gain with saturation, before
or after the gap. Count a split if a new camera id appears in **any** of
the 32 phase runs, at the same position after 1, 3 or 5 empty looks.
Each gain direction covers three people at three gaps. These are
controlled changes in the model input. Real lights can change shadows,
white balance, noise and the detector itself.

At gains of 0.25, 0.5, 1.5 and 2 relative to the source, in both
directions, 0/72 cases split (0/2,304 phase runs). The nine unchanged
cases also had no split. These reuse the same three people throughout.

## One extra missed detection

On the lookup fix b37f17ee6f and the follow-up 6360f28707, use this
directory from the same counter revision in both worktrees.

```sh
cargo build
python3 -B controls.py /path/to/val /path/to/models --dropout > counts.txt
```

Each row gives the zero-based sorted folder index, hidden frame index,
clock phase and split flag. Phases 0–7 take one print every eight frames.
Phase 8 takes every eligible sample. Keep original detections except for
one eligible look replaced by an empty look. Require two readings on
each side, the same id by geometry alone, and no split without the added
gap. This is a sensitivity check. The trials overlap heavily.

| Reading schedule | Eligible clips | Old splits | New splits | Clips with at least one split |
|---|---:|---:|---:|---:|
| Every two seconds at four looks per second | 80 | 28/3,052 | 35/3,052 | 1 → 1 |
| Every eligible look | 91 | 17/2,183 | 19/2,183 | 4 → 5 |

The seven extra scheduled splits are one sequence in folder index 14,
phase 1. Hiding any one of looks 10–16 leaves the same four readings
at 1, 9, 17 and 25. The first reading after the gap scores 0.356 against
the old sum. The two together score 0.269 against it and 0.423 against
each other. The two extra dense splits are in folder index 41 at 25 and
26. The series labels do not establish identity.

On unmodified detections both versions split 0/91 controls and 0/72 gain
changes. The film switches with 1, 3 or 5 empty looks improved from
15/18 to 18/18 on 6360f28707. The other 2,868 film runs were identical.

## Do the extra splits reach the sitting?

Use the same counter directory over each checkout. Generate the selection
once on 6360f28707. Keep that file for both comparisons so that the two
versions see exactly the same 54 placements. Use absolute paths for the
input and output files when changing directories.

```sh
# On 6360f28707
cargo build
python3 -B controls.py "$VAL" "$MODELS" --dropout > "$OUT/splits.txt"
python3 -B controls.py "$VAL" "$MODELS" --seats-from "$OUT/splits.txt" > "$OUT/new.csv"
# On b37f17ee6f
cargo build
python3 -B controls.py "$VAL" "$MODELS" --seats-from "$OUT/splits.txt" > "$OUT/old.csv"
python3 score_seats.py "$OUT/old.csv" "$OUT/new.csv"
```

Replay each selected case with and without hiding the look. Use the
detected boxes and the same print times, once for each offset of the
one-second delivery to Seen. Mark the first open sitting with a drink.
At look 29 the film ends. Keep the final box for four looks without a
print to allow the last comparison to reach Seen. Replay the first 16
looks of the clip in place, then repeat them after eight unprinted looks
either holding the last box or leaving the picture empty. Room presence
stays true. Everything after look 29 is a controlled extension.

| Reading rate | Newly split cases × offsets | Original mark gone after delivery, b37f17ee6f | Same, 6360f28707 | Still gone after holding box and replaying | Still gone after empty looks and replaying |
|---|---:|---:|---:|---:|---:|
| Every two seconds | 7 × 4 | 0 | 28 | 28 | 0 |
| Every eligible look | 2 × 4 | 0 | 8 | 8 | 0 |

All 216 matched replays without the added missing look kept the mark.
The 36 extra losses are from only two series. This selection measures
which splits propagate, not how often people lose a sitting in a day.
In series 14 the same four readings account for all 28 scheduled losses.
The decision is made at look 25, published at 26, and the open sitting
has lost the drink at 26–29 depending on delivery. A clear reading at
the same position cannot by itself undo a split. When the original
World track returns after the empty interval, Seen restores its history.

## Can two clear readings recover an interrupted sitting?

Use this same counter directory over each test head. First freeze two
dropout files, one from b37f17ee6f and one from 6360f28707, with the
command above. Use those same two files on every candidate. Re-selecting
cases after a fix could silently drop one of the failures.

```sh
cargo build
python3 -B controls.py "$VAL" "$MODELS" --recover-from "$OUT/b37.txt" "$OUT/636.txt" > "$OUT/return.csv"
python3 score_recovery.py < "$OUT/return.csv"
python3 -B pairs.py "$MOVIE" "$MODELS" --stay > "$OUT/stay.csv"
python3 score_recovery.py --stay < "$OUT/stay.csv"
```

* **Recovery.** The nine added splits use two clips, across four
  deliveries each. Verify that the open sitting first lost its marker.
  Keep the last box visible for four unprinted looks, then use source
  frames 0 and 2 at the next two sampling slots. These two prints agree
  at 0.991 and 0.934 respectively in the two clips. The earlier replay of
  the first 16 frames sampled a mixed pair in the scheduled case.
  With no more prints, allow four looks for publication and delivery.
  Require the original World track, visit and open sitting with its
  drink in all 36 trials. Check that zero or one clear print never
  restored either the track or the drink.
* **Replacement.** Use the six ordered film switches at one position,
  with 1, 3 and 5 empty looks. Require an open sitting for the newcomer
  without the old drink. Keep the box visible for eight unprinted looks,
  then play the newcomer's column of the first section, continuing the
  print clock. Repeat with only the first due print taken from the
  original sitter. Check every look for a leaked drink and the final
  open sitting and track after four unprinted looks. All eight phases
  and four offsets must pass in each case.

At 6360f28707 the recovery check fails as expected (0/36 after two
clear prints). The replacement checks pass in 576/576 trials each.
These are controlled extensions of recorded inputs, with no estimate
of the frequency of a wrong split at a real desk.

### When a sitting comes back late

Repeat the recovery command above with `--delay 100` and `--delay 130`.
These runs hold the last box in view without a print for that many
extra seconds. They emit only the two-print rows. Sum the columns
`track,visit,open,drink` separately. A return of the original track
need not mean a return of the visit or of what Seen held aside.

### Can a mistaken split leave a visitor?

In a clean checkout of the candidate, restore this directory from
`customize/gap-check` and run here:

```sh
cargo run --quiet --features visitor -- --visitor > visits.jsonl
```

Five offsets in the eight-look cycle, three scenes each. Each has the
same known sitter for 30 simulated minutes, a spoken reply, a recent
drink and one missed look. Prints are invented unit vectors, one per
two seconds. In `poor` the next two prints are orthogonal to the
sitter's, then two clear ones. In `clear` all four are clear. In
`pair` they are clear and a second face is actually beside the first
for four seconds. Recognition supplies the original person's identifier
at the start and after the fourth print. A split gets no name.

* `hello_ms` counts visible time at 4 Hz with a visit returned by
  `WorldVisit::without_a_word`, the input to a possible greeting
  when a thought starts. No thought or spoken reply is generated.
* `spoken` checks that no such visit remains one second after the
  last print. `same_visit` and `drink` check World and Seen then.
* `now` and `later` give Mind's actual history for the known speaker
  then and 65 seconds later. Compare each `poor` with its `clear`
  and `pair` at that phase. An extra visitor belongs only in `pair`.
  A model reading identical histories cannot use that history to
  distinguish a visitor from a wrong split.

`python3 score_visits.py < visits.jsonl` checks all 15 trials, including
equal histories to the clear control and different histories from the
real pair. It reports greeting exposure separately. Only a spoken run
can answer whether a hello was actually said.
