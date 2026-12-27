# Can a change of voice end a line? (#13006)

The ordinary path asks whose voice it is once. If the second person starts
before the room goes quiet, both sentences can carry the first person's
number. In build `806fc3207a`, see `hear/src/ear.rs`, `asks_whose`.
The comparison of caller with later sound in `ear/called_beside.rs` needs
a call. None of these twenty questions uses the lamp's name.

## What was measured

This is an **offline test of a proposed boundary in a recorded pair**.
No microphone, transcription, bus, judge or firmware change. It looks at
the whole clip. It cannot measure how soon the lamp would reply.

Each WAV has a question and an immediate bystander statement, with a
continuous noise floor. The first six questions come from [noisy12](noisy12.md).
The gaps are 0, 40, 80 or 120 ms, five examples each. For each clip a
control says the same words in one voice. A second set uses twenty new
voices with the same scripts. Use the generated plans to play the WAVs.

1. Find interior dips by clustering 25 ms log frame energies into two groups.
   Choose the dip with the most summed inverse power and locate its
   inverse-power centre. No transcript, scripted times or voice labels
   enter the search. It assumes one candidate per pair. A deliberate
   pause or continuous background speech can defeat that assumption.
2. Compare the adjacent sound on the left and right, at most 1.8 s each.
   Abstain when either has less than 1.5 s. Never borrow from the other side.
   The filter banks follow `same-voice/src/lib.rs`. This uses the pinned
   CAM++ weights through ONNX Runtime. Only the cosine is reported.
3. **Raw** tests whether the two prints would get distinct numbers with
   empty history under `same-voice/src/lately.rs` (cosine below 0.30).
   The lamp normally has history and takes the beginning of a line.
   **Cohort** compares the cosine to two class means measured on other
   synthetic voices (20–59) reading two unrelated sentences. Each pair
   is assigned to the nearer mean. This explores how much the synthesizer
   matters. It is unsafe to apply this calibration to room speech.
4. Only then compare the proposed cut to the recorded end of A and
   beginning of B. Report cuts in that interval, and separately cuts
   within one analysis frame (25 ms) of the interval. Missing evidence,
   merged voices and misplaced cuts count against the full denominator.
   Any cut in a one-voice control is a false split.

## M2 results

| Set | Comparison | Cuts | Inside gap | Within one frame, including inside | False splits |
| --- | --- | ---: | ---: | ---: | ---: |
| First | Raw | 10 | 8/20 | 10/20 | 0/20 |
| First | Cohort | 17 | 12/20 | 16/20 | 0/20 |
| Fresh voices | Raw | 7 | 5/20 | 7/20 | 0/20 |
| Fresh voices | Cohort | 16 | 9/20 | 15/20 | 0/20 |

The first set was used to develop the gap finder. The fresh voices were
run after fixing the method. The two means were 0.3154 and 0.7186.
Both sets lacked enough sound after 01 and before 04. In the first set
the cohort also merged 09 and cut 20 early by 41 ms. With fresh voices
it merged 09 and 14 and cut 06 early by 26 ms. One control in each set
was too short to compare. Joining every pair of saved halves reproduced
its source samples exactly.

**The important negative control.** In the original synthetic kitchen
mix, isolate the two lines of 04 with 300 ms on each outside edge
(4.877–8.636 s). Leave the radio and tap in place. The question ends at
6.303 s and the next person starts at 6.803 s. Both comparisons found
6.604 s (cosine 0.2634). Remaking only the following sentence in the
questioner's voice gave 0.3839. Raw abstained. Cohort wrongly split it.
This test uses the playback mix, not a recording from the lamp. The
extra half-second in this scene makes both windows long enough. The
zero-gap copy of 04 in the main test lacks that sound.

The 16/20 target does **not** hold across sets. A change in the voice
is evidence to show the existing judge beside timed words. A split on
this evidence alone would interrupt some people and miss others.

## Reproduce

Start in this directory with the [noisy12 setup](noisy12.md#make-the-clips-on-the-playback-mac),
including rendering the original night plans. Keep its `work` directory
and virtual environment. The [CAM++ model](../../../docs/same-voice.md)
is Apache-2.0. The script verifies the deployed SHA-256 before use.

```sh
gh release download models-2026-11-04 -R autonomous-ai/lampOS \
  -p '3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx' -D "$work"
py="$work/v/bin/python"
"$py" -B voice20.py "$work" "$work/first"
"$py" -B voice20.py "$work" "$work/fresh" --fresh
"$py" -B voice20_test.py "$work/first" "$work/fresh" "$work" "$work/control"
"$py" -B cut20.py "$work" "$work" "$work/first" "$work/fresh" --pieces \
  --noisy "$work/night-plans" --noisy "$work/control"
"$py" -B voice20_test.py "$work/first" "$work/fresh" "$work" "$work/control"
```

Use new output folders. The last check verifies every written split.
Each suite contains `voice20.json`, `same20.json` and the matching WAV
folders. Keep model files and rendered sound out of Git. Only synthetic
speech is used. The [voice credits and CC BY 4.0 attribution](noisy12.md#sound-credits)
also apply to all additional LibriTTS-R speakers here.
