# How the same words sound with and without direction

This is one of the two measurements proposed for `feeling10` on 31 December.
It compares the speaker signal with examples of four kinds of delivery.
It cannot tell how a person felt or how the voice sounded across a room.

## Before the answers are measured

Use the recording Mac only. Do not export sound, transcripts or the two
readers’ individual predictions. Keep the key and each reader's output
away from the other reader. Use one voice, model, rate, volume and set of
synthesis settings throughout. Keep the phrase boundaries, words and
punctuation unchanged. No gain adjustments or music. If these conditions
cannot be established, leave the comparison open.

Use a separate folder of control recordings. Each of the following lines
is said five ways, plain and with each of the four directions. Keep the
first complete rendition of each. Do not select the best of several.

1. The next train leaves from platform five.
2. I put the blue folder beside the window.
3. There are two cups on the kitchen table.

Each numbered folder in REFERENCES needs `plain.wav`, `glad.wav`,
`gentle.wav`, `amused.wav` and `calm.wav`. The comparison uses mono
24 kHz, signed 16-bit PCM WAV files and Python with NumPy. The following
commands use local folders. The first command never opens a test answer.

```sh
python3 -B -I feeling_pairs.py check REFERENCES
python3 -B -I feeling_pairs.py read REFERENCES CLIPS PLAIN
```

The control leaves out one sentence at a time. Each held-out rendition
must be classified from the other two sentences alone. At least 11 of
12 must match their direction for the comparison to go ahead. This
checks whether the directions can be distinguished on other words.
The control cannot show whether they sound convincing.

CLIPS holds the ten original answers cut by `own_sound.py RUN CLIPS feeling`.
PLAIN holds the same replies said with no expressive direction, with the
same filenames, `feeling-01.wav` through `feeling-10.wav`. The pair must be
complete. Never substitute the question, a different voice or silence.

## What is measured

Trim leading and trailing 10 ms blocks more than 40 dB below peak block
power. Preserve internal pauses. Compare each reply to its own plain version.

- Pitch is the median voiced frequency in semitones. Estimate the period
  from 50 ms frames spaced 10 ms apart, using normalized squared difference.
- Range is the difference between the 90th and 10th pitch percentiles.
- Speed is the percentage change in the reciprocal of duration. This
  comparison requires the same words on both sides.
- Level is the change in RMS level in dB, a proxy for loudness.

Use all four differences. Divide each by its standard deviation in the
training examples. Choose the nearest mean direction by Euclidean distance.
If unchanged delivery is nearest, there is a tie, the measurements are
incomplete, or the control cannot separate a feature, return `?`.

The second reader runs independently on the original clips. Fix its label
mapping before either run. Only after both sets of marks are final may the
scorer use the answer key. A case counts only if both identify the requested
feeling and the same ID passes timing. A single match is uncertain. Missing
evidence is never a pass. The target is nine of ten. Keep an unmeasurable
run separate from a measured miss.
