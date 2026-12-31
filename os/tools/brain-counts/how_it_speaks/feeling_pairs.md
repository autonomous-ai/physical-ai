# How the same words sound with and without direction

This is one of the two measurements proposed for `feeling10` on 31 December.
It compares the speaker signal with examples of the voice’s five directions and its everyday delivery.
It cannot tell how a person felt or how the voice sounded across a room.

## Before the answers are measured

Use the recording Mac only. Do not export sound, transcripts or the two
readers’ individual predictions. Keep the key and each reader's output
away from the other reader. Use one voice, model, rate, volume and set of
synthesis settings throughout. Keep the phrase boundaries, words and
punctuation unchanged. No gain adjustments or music. If these conditions
cannot be established, leave the comparison open.

Use a separate folder of control recordings. Each of the following lines
is said seven times. Keep two independently generated plain takes and
the first complete take for each of the five directions. Do not select
the best of several. This proposal requires approval before recording.

1. The next train leaves from platform five.
2. I put the blue folder beside the window.
3. There are two cups on the kitchen table.

Each numbered folder in REFERENCES needs these files. Use the phrases
from `mind/src/marks.rs` at `9e7d172f76`.

| File | Direction before the sentence |
| --- | --- |
| `plain.wav` | None |
| `repeat.wav` | None, generated independently |
| `happy.wav` | `[happy]` |
| `excited.wav` | `[excited]` |
| `amused.wav` | `[amused]` |
| `playful.wav` | `[playfully]` |
| `sad.wav` | `[softly, sadly]` |

Calm has no direction. The second plain take checks that the method
recognizes an everyday delivery on its own. Comparing a plain take to
itself would give zero by construction.

The comparison uses mono 24 kHz, signed 16-bit PCM WAV files and Python
with NumPy. The following commands use local folders. The first command
never opens a test answer.

```sh
python3 -B -I feeling_pairs.py check REFERENCES
python3 -B -I feeling_pairs.py read REFERENCES CLIPS PLAIN
```

The control leaves out one sentence at a time. Each held-out rendition
must be classified from the other two sentences alone. Require at least
14 of 15 directed takes to match their group. Count `happy` and `excited`
together, and `amused` and `playful` together. Only `sad` matches `sad`.
An uncertain result never counts. All three independent plain takes must
return `plain`. The second plain takes never train the reader.

The grouping applies only to the control count. The reader still compares
each answer with five distinct directions and plain delivery. A tie still
returns `?`. If the control misses, leave the answers unjudged and do not
repeat the run. The control cannot show whether the voice sounds convincing.

CLIPS holds the ten original answers cut by `own_sound.py RUN CLIPS feeling`.
PLAIN holds the same replies said with no expressive direction, with the
same filenames, `feeling-01.wav` through `feeling-10.wav`. The pair must be
complete. Never substitute the question, a different voice or silence.
Reusing the same decoded audio anywhere among controls and pairs stops
the run before it prints any predictions. This check ignores file metadata
and zero padding. It cannot detect copies altered by gain or resampling.

## What is measured

Remove exact zero padding, then trim leading and trailing 10 ms blocks more than 40 dB below peak block
power. Preserve internal pauses. Compare each reply to its own plain version.

- Pitch is the median voiced frequency in semitones. Estimate the period
  from 50 ms frames spaced 10 ms apart, using normalized squared difference.
- Range is the difference between the 90th and 10th pitch percentiles.
- Speed is the percentage change in the reciprocal of duration. This
  comparison requires the same words on both sides.
- Level is the change in RMS level in dB, a proxy for loudness.

Use all four differences. Divide each by its standard deviation in the
training examples. Choose the nearest mean direction by Euclidean distance.
If unchanged delivery is uniquely nearest, return `plain`. A tie,
incomplete pair or unusable scale gives `?`.

This script reports resemblance only. It cannot establish which direction
the lamp requested. Keep the answer key and the requested directions away
from the reader. Freeze both results independently before joining by case ID.
A comparison of requested and measured delivery would test whether the voice
followed its direction. It would still leave open whether someone could
name the feeling. Missing evidence never counts as a pass.
