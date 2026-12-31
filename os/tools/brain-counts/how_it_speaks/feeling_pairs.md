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

## Record each take at its source

1. After approval, use one session on one build at one volume. From
   `os/tools/brain-counts/how_it_speaks`, set `RUN` to the recording folder and `ROOT` to a
   fresh private folder for this session, both absolute paths. Record
   `act/request` and `voice/phrase` as well as `cases.jsonl`, `mind/decision`,
   `act/progress`, `speaker/play` and `speaker/played`. Keep the digest list
   on the recording Mac with the WAVs. Use Python with NumPy for the checks.
2. Use mono 24 kHz, signed 16-bit PCM. Name each take from the case or
   control request that produced it. As each file closes, append its SHA-256
   and relative path before moving on. The path binds the role and case
   to the sound. A list made after sorting cannot detect an earlier swap.

```sh
log_feeling_take() {
    (cd "$ROOT" && shasum -a 256 "$1" >> takes.sha256)
}
```

3. For example, run `log_feeling_take PLAIN/feeling-01.wav` immediately
   after writing that plain reply, and `log_feeling_take REFERENCES/1/happy.wav`
   after that control. Use all 21 control paths above. Cut the originals
   directly into the new `CLIPS` folder with
   `python3 -B -I own_sound.py "$RUN" "$ROOT/CLIPS" feeling`. Log each
   cutter output under its original name immediately, before any handling.
   Use the same ten names in `CLIPS` and `PLAIN`, from `feeling-01.wav`
   through `feeling-10.wav`. The plain reply must contain exactly the same
   words without expressive direction. Never substitute the question,
   another voice or silence.

## Verify before counting

Require **ten whole pairs and both topics**. Confirm that the ten plain
requests completed and the cutter reported ten complete answers. Just
before counting, run the following check from this script directory.
It checks the 41 paths, digests and WAV files, both topics and the
playback ends. A digest cannot establish that a take was named correctly at source.

```sh
python3 -B - "$RUN" "$ROOT" <<'CHECK'
from hashlib import sha256
from pathlib import Path
import sys
from feeling_requested import IDS, own
from feeling_pairs import STYLES, samples

run, root = map(Path, sys.argv[1:])
styles = ("plain", "repeat", *STYLES)
expected = {f"REFERENCES/{n}/{s}.wav" for n in (1, 2, 3) for s in styles}
expected.update(f"{role}/{case}.wav" for role in ("CLIPS", "PLAIN") for case in IDS)
for entry in (root / "takes.sha256").read_text().splitlines():
    digest, name = entry.split()
    if name not in expected or sha256((root / name).read_bytes()).hexdigest() != digest:
        raise SystemExit("Incomplete or mismatched takes. No verdict.")
    if not samples(root / name).any():
        raise SystemExit("Empty or silent WAV. No verdict.")
    expected.remove(name)
if expected:
    raise SystemExit("Missing take. No verdict.")
events = list(own.V.rows(str(run)))
if not {"act/request", "voice/phrase"} <= {topic for _, topic, _ in events}:
    raise SystemExit("Missing direction topic. No verdict.")
for case, _, ends, why in own.matched(run, IDS, events):
    if why or not ends or any(end["ended"] != "whole" for end in ends.values()):
        raise SystemExit(f"{case} incomplete. No verdict.")
print("41 files verified, both topics present, ten whole answers.")
CHECK
```

Stop on any error. Mark the run **incomplete** even if nine available
pairs agree. Only a missing take may be collected during the same session
before scoring. Keep the original digests and never rebuild the list from
the files being checked. If the session has ended, leave it incomplete.

## Run the controls and reader

Only continue after verification succeeds. The first command below
checks the controls alone.

```sh
python3 -B -I feeling_pairs.py check "$ROOT/REFERENCES" &&
python3 -B -I feeling_pairs.py read "$ROOT/REFERENCES" "$ROOT/CLIPS" "$ROOT/PLAIN"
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
