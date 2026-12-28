# A raised hand in pai-eyes

Two counts and a control, all read-only. None needs the camera, a service or a model key.
The 28 December bars are on [#13038](https://github.com/autonomous-ai/physical-ai/issues/13038#issuecomment-8149999647).

## Did six looks fit?

Run `python3 -B -I looks.py PATH` on a bus recording or its folder. Use one
copy of each recording. The three topics are `humans/faces/tracked`,
`humans/gestures` and `humans/hands/tracked`. The last is published only
when a computer requests tracking. Its absence tells us nothing about palms.

Each near look starts an opportunity. Count it only if the observed run
continues for 1.5 seconds or more. At least 90% of those starts should fit
six looks within 1.5 seconds, including the first. No verdict under 100
opportunities. A face below a tenth of frame height by itself, a gap over
700 ms or a clock restart breaks the run. The same person may account for
many starts. This measures the clock available before inference. The bus
cannot show how many times the NPU answered. Check the minute totals in
`pai-eyes: hands:` separately.

## What changed when we sampled the same video twice as often?

Use Python 3 with NumPy and the two reference modules in the
[11607 release](https://github.com/autonomous-ai/physical-ai/releases/tag/lampos-rows-11607).
Use the copy from that release to match the earlier measurement.
Starting in this directory with the archive already unpacked, run

```sh
export PYTHONPATH=/path/to/lampos-rows-11607/tools
python3 -B test_video.py
python3 -B video.py /path/to/lamp-vision-evals
```

The three inputs under that root are
`data/gestures-wave-20261216/final-all/jester-features-all.jsonl`,
`data/gestures-wave-20261216/hibye/video-features-15fps.jsonl` and
`datasets/hibye/aligned.tsv`. Only counts and medians leave the program.

Use the same nearest frames, initial phase and windows as
`raised_video_recall.py`. Score the whole Jester clip. For hi/bye, merge
adjacent identical labels within 50 ms and count from 1 s before each
open gesture to 1.5 s after it. Tracks persist across the windows.
No verdict for a set unless 4 Hz reproduces its earlier score.

| Rate | Looks held | Time from first to last | Question |
| --- | ---: | ---: | --- |
| 4 Hz | 6 | 1.25 s | Baseline |
| 8 Hz | 6 | 0.625 s | Does a shorter hold help? |
| 8 Hz | 11 | 1.25 s | Does faster sampling help at the same hold duration? |

For each set separately, call cadence the main loss only if the last row
recovers **more than half the baseline misses**, after subtracting lost
hits. Motion is still checked at each look, so faster sampling can reduce
displacement per look. A shorter hold would need a new false-positive
count before any change to the lamp.

The first count reports the furthest stage seen anywhere in each window.
The second reports the first condition that never held for six successive
looks in a missed window. For example, five open hands and a gap can
mean the palm detector found nothing in the gap, or that it found a palm
but the landmarks failed. Separate those only when the frame records
the palm detections. An empty list means zero palms. An absent field
leaves that distinction unknown.

Six candidates could be different hands. Movement, a track change or
rearming can still break a hold. A track can start before a hi/bye
window. These are observations inside the window, not proof of cause.
The size estimate uses the widest detected palm in reach each look,
then the median over the window, scaled to the detector's 192-pixel
square around the face (whole image when the crop would be too large).
A missing hand has no measured size. Smaller hands among misses would
motivate another crop on the same frames, without establishing causation.

Run `python3 -B test_looks.py` for the bus fixtures. The video tests
use invented landmarks and include a short stationary hold and a moving
hand that only passes when sampled more often.

## What would perfect landmarks still miss?

From this folder, compile the two actual pai-eyes modules in isolation.

```sh
out=$(mktemp -d)
rustc --edition 2024 hold.rs -o "$out/hold" && "$out/hold"
```

The control gives the finger rules an upright open hand at every look,
then passes its pose to the gesture tracker beside a near face. Each
phase is a different start time, one millisecond apart. At 4 Hz there
are 250 phases. At 8 Hz there are 125. The last instant of the hold
belongs to the next pose. These are deterministic cases, not videos.

With a still hand, six looks fit in 1.5 s at 4 Hz. Lose any one of those
six and the hold fails. A 1 s gesture cannot fit six. A 16 pixel/s drift
moves 4 pixels between looks. In a 640 pixel wide frame this breaks the
hold for a 12 pixel palm (limit 3) and passes for a 48 pixel palm (limit
12). At the same speed in palm lengths per second, both sizes give the
same result. The program asserts these controls before printing the counts.

This run keeps the product's six looks at both rates. Only the video
comparison above also keeps elapsed time unchanged. The control cannot
tell us how often a real hand was small, moving or missed.

## How many searches actually started?

If the saved journal is available, run
`python3 -B -I journal.py PATH` on one plain or gzipped text copy.
The minute counters in `hands_look.rs` omit intervals with no searches
or gestures. Count only the reports present. A search is an entry into
`search`, which can end before any accelerator call. Failures include
requests skipped when the circuit breaker was open or time had run out.

Each search keeps up to two palms. Ten palms across ten searches can
mean zero to five searches without a palm. The script bounds that
number separately in each report and adds the bounds. It does the same
for hands with landmarks. People in the room may have had no hand
raised. These totals by themselves cannot measure recall.

## What does one extra look between two ordinary ones cost?

The last video comparison keeps the 4 Hz grid. Only when the track
already has an open hand in position and has yet to announce it does
it take a sample halfway to the next ordinary look. It stops as soon
as that evidence is gone or the judge speaks. A missed extra sample
can break a hold that would otherwise pass. Count gains and losses.

Count frames once per source video, including time between labels.
Each extra frame needs one palm search and up to two landmark runs.
Missing palm rows give only a lower bound on requests, from the hands
with landmarks. At normal heat each operation has two slots per
rolling 250 ms. Flag adjacent 125 ms samples needing more than two
landmark runs between them. These pairs can overlap. They indicate
contention, not a count of refusals. The comparison assumes perfect
timing, no computer tracking and every request served. The saved rows
use the face found on each frame. They cannot test reusing an earlier
face crop, fresh JPEG decode time or chip contention.

For one still, correctly found hand, an ordinary look at 0 ms leads
to extra searches at 125, 375 and 625 ms. The sixth look confirms the
hand. With no candidate, no extra search runs. Continuous new
candidates can cost four more frames each second. The saved features
of positive examples cannot establish false raises per hour. Recheck
the held-out desk, AMI and Charades videos at the source frame rate
before changing the lamp. Do not duplicate 4 Hz samples.
