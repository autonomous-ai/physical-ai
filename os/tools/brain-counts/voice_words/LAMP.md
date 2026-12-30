# D22 • Phonon on the test lamp

Pipeline runs this from the Mac under the test lamp lock. Allow 12 minutes for the core block. It uses the lamp's speaker through the SDK's `robot.say` once per line, with no retry. It never changes a setting. The Mac stays silent. Each prompt plays on its own without any lead-in or interruption. Leave the volume as it is.

## Paired word check for Sounds

[The paired check](https://github.com/autonomous-ai/physical-ai/issues/13165#issuecomment-8206070746) needs two core blocks on the same lamp and build, one per voice. Budget 24 minutes at the lamp plus local reading time. With just one slot, keep the run for timing and leave the comparison unmeasured. Never switch a lamp with a saved personal voice.

1. Follow the checks and run command below for each core block. Use separate private output folders. Keep the same volume, language, SDK and build throughout. Only Pipeline selects the voice, in the approved slot with the room empty.
2. **Before each block**, start a separate native `pai-bus record` capture of `act/progress`, `speaker/played` and **`speaker/play`**. Check that all three are being recorded. The SDK cannot supply the last one. Keep the full `pai-speak` journal for each block. Restore and verify the prior settings before releasing the lamp.
3. Keep each capture on the recording Mac. Use a JSONL or JSONL.gz file or a folder of those files per block. Include each topic once. Do not mix in another run. No room recording or private speech transcript is needed.
4. Check both providers. For Phonon, require the selected, ready local voice, an uninterrupted journal with no other maker, no fallback and no matching saved line. [The saved-line check](https://github.com/autonomous-ai/physical-ai/issues/13165#issuecomment-8199838648) covers only stock lines on `bdf4432363`. Recheck that exclusion on a different build. For the usual voice confirm the intended provider throughout, with no fallback or saved playback. Missing or ambiguous evidence leaves the comparison unverified.
5. On the recording Mac, point PHONON and USUAL at the two runner folders and the BUS variables at their respective captures. Use the same local whisper.cpp CLI and model for every clip. Add `--verified-pair` only after the provider checks above. Without it, the report is diagnostic and the verdict stays incomplete.

```sh
python3 -B -I test_lamp_pair.py
python3 -B -I lamp_pair.py --phonon "$PHONON" --usual "$USUAL" \
  --phonon-bus "$PHONON_BUS" --usual-bus "$USUAL_BUS" \
  --model "$MODEL" --cli "$WHISPER_CLI"
```

The reader checks the exact speech ID, start and duration of the request against the bus. It uses only the samples confirmed played to a whole end. Ambiguous, missing, failed, silent or incomplete clips get `?`. Both voices use the same 24 to 16 kHz conversion, English decoding and fresh context per line. Nothing gives the reader the prompt. Both reads finish before the scorer loads the text. Audio and recognized words stay in memory. Share only aggregate counts, case numbers and the build.

**How to read the result**

- The order is Phonon / usual. Match by prompt ID. First sound and largest gap are milliseconds on the playback clock. Check gaps only over continuous sample ranges. A gap of 5 ms or more is worth flagging under the current voice check. The speaker signal cannot establish what someone across the room heard.
- Word error counts are minimum substitutions, insertions and deletions against the prompt. Ignore punctuation and case. Expand digits, common clock readings, currency and percentages before alignment. The 40 English prompts give 367 normalized words. Unusual readings or a reader mistake can affect either side. This measures a difference in recognition, without proving which words a person would hear.
- The English check needs both providers verified and at least 36 of the 40 pairs read. It has two bars, set before anything had played:
  - **Wrong words:** at most one more per 100 with Phonon than with the usual voice is `held` (three more at 367 words). If it is more, count every possible swap of the two readings within each prompt. If over 1 in 20 assignments give at least this much excess, it is `not to be said`. Otherwise it is `missed`.
  - **A word left out with Phonon alone:** the reader only finds these prompts, and prints their IDs. Somebody listens to each of those clips and says whether the word is there: add `--heard 14=said 27=missing`. Give one decision per ID. Duplicate entries stop the check. One missing word is `missed`. Until every one has been heard it is `open`.
  - `held` for both needs both. `not to be said` and `open` are not a pass. Tied alignments prefer more exact matches, then earlier deleted positions.
- The five German and five Vietnamese probes are reported separately, with no pass awarded. The comparison never changes `review.tsv` or awards a lamp score. The earlier manual word check below remains separate.

### Listen to flagged Phonon lines on the recording Mac

Use this only after the paired reader prints English IDs to check. Leave the approved scorer and its recordings in place. On the same Mac, in a private terminal, put on headphones. Use the same Phonon folder and original Phonon bus capture as in the paired command. Replace the example IDs with the flagged IDs, keeping leading zeros.

```sh
python3 -B -I lamp_listen.py --phonon "$PHONON" --phonon-bus "$PHONON_BUS" --ids 14 27
```

- This uses the Mac's Swift command line tools. It plays only the selected Phonon lines through the current audio output, at the current volume. It sends no request to the lamp or speech services. The player reads WAV data from memory and saves no clips.
- Listen once before the script shows the original test sentence. Press Enter to hear it again. Type `s` if every word was present, `m` for a missing word, or `?` if unsure. Check for missing words only. An unclear or unconfirmed clip stays open.
- Append the printed `--heard` arguments to the original paired command for the **same recordings** and rerun it. Use each ID once. No output means no decisions. Keep the test sentences, bus records and audio on the recording Mac.

## Before the slot

Use the Python environment with the team's current `pai` SDK. From this folder, these checks use no lamp. The SDK test uses local loopback.

```sh
python3 -B lamp_list.py
python3 -B test_lamp.py
```

- Core has 40 English lines. They cover short and long lines, names, times and numbers. Ten more probe German or Vietnamese words inside English sentences. Phonon on this build is English-only. These are pronunciation checks, not a test of fully German or Vietnamese speech.
- The optional `more` block gives 50 different prompts in the same four groups. Use it only if there is time for the whole block and restoration.
- Only Pipeline should select the voice. First check that this test lamp has no saved personal voice. [Choosing Phonon removes other custom voices](../../../docs/phonon.md). If a custom voice is stored, leave it alone and defer. Check the lamp language, selected voice and model readiness, and reserve time to restore and verify the original setting even on failure.
- For a manual review only, use the approved private recording at the desk to check the actual sound. Keep room audio, logs and addresses off GitHub. The runner neither makes a microphone recording nor reads private speech. Keep the lamp journal and voice diagnostics for the run to distinguish local synthesis from a fallback. A selected voice alone cannot establish which provider made a line.

## Run

Set LAMP to the test address, LABEL to its nonprivate label, BUILD to the actual build SHA, and OUT to a fresh private output directory. First confirm that the separate bus recorder is running and collecting both `act/progress` and `speaker/played`. No need for the private `voice/saying` topic.

```sh
python3 -B lamp_run.py "$LAMP" "$OUT" --lamp "$LABEL" --build "$BUILD" --block core --minutes 12 --bus-recording
```

With `--bus-recording`, if the Mac misses playback, the runner keeps going when it has exactly one speech start. Without that flag it halts on missing playback. Never repeat a prompt to fill a gap.

For the optional second block use a new folder and `--block more`. The runner stops starting new cases before the budget runs out. Stop it sooner if another person or lamp joins. Do not run two copies. Restore the prior setting and verify it before releasing the lamp.

## Manual review and single-block timing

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
