# D22 • Phonon on the test lamp

Pipeline runs this from the Mac under the test lamp lock. Allow 12 minutes for the core block. It uses the lamp's speaker through the SDK's `robot.say` once per line, with no retry. It never changes a setting. The Mac stays silent. Each prompt plays on its own without any lead-in or interruption. Leave the volume as it is.

## Before the slot

Use the Python environment with the team's current `pai` SDK. From this folder, these checks use no lamp. The SDK test uses local loopback.

```sh
python3 -B lamp_list.py
python3 -B test_lamp.py
```

- Core has 40 English lines. They cover short and long lines, names, times and numbers. Ten more probe German or Vietnamese words inside English sentences. Phonon on this build is English-only. These are pronunciation checks, not a test of fully German or Vietnamese speech.
- The optional `more` block gives 50 different prompts in the same four groups. Use it only if there is time for the whole block and restoration.
- Only Pipeline should select the voice. First check that this test lamp has no saved personal voice. [Choosing Phonon removes other custom voices](../../../docs/phonon.md). If a custom voice is stored, leave it alone and defer. Check the lamp language, selected voice and model readiness, and reserve time to restore and verify the original setting even on failure.
- Use the approved private recording at the desk to check the actual sound. Keep room audio, logs and addresses off GitHub. The runner neither makes a microphone recording nor reads private speech. Keep the lamp journal and voice diagnostics for the run to distinguish local synthesis from a fallback. A selected voice alone cannot establish which provider made a line.

## Run

Set LAMP to the test address, LABEL to its nonprivate label, BUILD to the actual build SHA, and OUT to a fresh private output directory. First confirm that the separate bus recorder is running and collecting both `act/progress` and `speaker/played`. No need for the private `voice/saying` topic.

```sh
python3 -B lamp_run.py "$LAMP" "$OUT" --lamp "$LABEL" --build "$BUILD" --block core --minutes 12 --bus-recording
```

With `--bus-recording`, if the Mac misses playback, the runner keeps going when it has exactly one speech start. Without that flag it halts on missing playback. Never repeat a prompt to fill a gap.

For the optional second block use a new folder and `--block more`. The runner stops starting new cases before the budget runs out. Stop it sooner if another person or lamp joins. Do not run two copies. Restore the prior setting and verify it before releasing the lamp.

## Read

`plays.jsonl` keeps the ids and timing. Match the desk recording by `line_ns` and `line_done_ns` (Mac Unix nanoseconds). Use only a recording from this run. Check the first sound, gaps and words by ear. Compare the numbered prompts from `lamp_list.py` after listening. Count clear wrong, added and missing words. Accept the same number or time spoken another way. Do not copy what anyone in the room said.

Fill the four tab-separated columns already in `review.tsv`. Leave uncertain evidence as `?`.

| Column | Entry |
|---|---|
| id | Keep the supplied id as printed |
| voice | phonon if verified, other on fallback |
| wrong | Count of clear errors in the target sentence |
| gap | yes for an audible break in the sound, no for clean playback |

```sh
python3 -B lamp_score.py "$OUT"
```

If the Mac missed playback, set BUS to the same run's local bus JSONL or JSONL.gz file. It can contain either `t` and `b` or the recorder's `header` and `payload_b64`.

```sh
python3 -B lamp_score.py "$OUT" --bus "$BUS"
```

Only an empty playback trace can be filled. The speech start must match exactly once by ID, start time and request duration. Overlap with other playback prevents recovery. The scorer marks each recovered row and leaves the original files alone. A partial trace still needs inspection. Keep records on the recording Mac.

A clean case requires verified Phonon, first sound within 1,000 ms, a whole line with continuous sample numbers and no audible gap and zero word errors. An unverified case cannot pass. The word count also shows the earlier one-in-200 bar, using space-separated source words and keeping the English subset separate. A missing review never becomes a zero-error line.

- First sound uses the speech start in `act/progress` and the first nonzero `speaker/played` block for that id. It measures the interval from the speech request to the card's estimate. It excludes the network trip to the lamp. It cannot measure acoustic delay past the card.
- `largest_step_ms` reports the largest forward step between card timestamps. A missing sample range may mean the recorder missed a message. Check the bus record. A terminal `failed` or a missing `whole` cannot pass.
- Count every attempted target once. Show any unplayed cases separately. Combine group counts across completed blocks. English, German and Vietnamese lines are breakdowns, not extra trials. Only real-lamp cases can go on the board. Publish counts, the lamp label and build only.
