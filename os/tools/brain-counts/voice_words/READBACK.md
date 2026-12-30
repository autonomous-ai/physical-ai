# Eight languages on the test lamp

Pipeline plays each block once under the lamp lock. Each has ten original lines. Allow two minutes per block for speech, plus time to select, check and restore each language. Keep each recording and transcript on the recording Mac. Do all listening after releasing the lamp.

1. Use the current Python kit and the same build throughout. Before each block, check the room is empty and the test lamp is free. Record its current settings. Leave a personal voice or a mute alone. Pipeline alone selects the block’s language and confirms the usual voice is ready. The runner never changes settings. Keep volume unchanged.
2. Start a fresh native bus capture of `act/progress`, `speaker/play` and `speaker/played`. Keep the corresponding speech journal to check which provider served every line. Do not include microphone topics. Use a separate private destination per block.
3. In `os/tools/brain-counts/voice_words` set BLOCK to the selected language code. Use each of `en vi ja zh ko fr da es` once. Use a new OUT directory name, the test lamp address in LAMP, a nonidentifying test label in LABEL and the exact build in BUILD.

```sh
python3 -B -I readback.py play "$BLOCK" "$LAMP" "$OUT" --lamp "$LABEL" --build "$BUILD"
```

4. Stop the capture. Restore and verify the earlier settings before releasing the lamp, including on failure. A refusal ends the block. Never replay a failed prompt to replace it. If a person enters, stop the run and leave the rest unmeasured.

## Read each line back privately

BUS is the matching native JSONL or JSONL.gz capture or a directory containing only that block’s captures. Use an installed multilingual whisper.cpp model. The reader gets one isolated clip at a time and its language. It gets no prompt. The optional comparison shows both readings **after** all clips, only on a private terminal. Without `--compare`, output contains only IDs and measures.

```sh
python3 -B -I readback.py check "$OUT" "$BUS" --model "$MODEL" --cli "$WHISPER_CLI" --compare
```

A listener who knows the language can instead type each line after hearing it on headphones. Enter leaves a case open. Use this for uncertain readings, including names, and when there is no local model.

```sh
python3 -B -I readback.py check "$OUT" "$BUS" --listen --compare
```

## Decide before publishing

- Match the exact SDK speech start and complete played samples to the independent recording. The clip comes from the lamp’s digital output and cannot prove how the room sounded. The language and provider come from Pipeline’s settings check and journal. Unconfirmed identity, a missing clip or an uncertain word stays open.
- Compare every spoken word in order, counting additions, omissions and substitutions. Ignore punctuation and case. Keep accents. For Chinese and Japanese the screen compares characters without spaces. A fluent listener judges words, including alternate written forms. A reader discrepancy alone does not establish a voice error.
- Report each language separately out of ten, including unplayed and uncertain IDs. A clean line needs the intended language, all words right, first nonzero playback within 1,000 ms of the ask and no audible break. Review any unexplained gap of at least 5 ms. The printed timing count is a diagnostic. The board requires a real lamp and an independent checker. Report only aggregate counts, case IDs, build and uncertainty on the issue.

## ElevenLabs names and numbers

Use the same procedure with `BLOCK=names`, English and the usual ElevenLabs voice. Reserve two minutes. Every line contains a name and a number or time. Four words or fewer keep it in a single request. The ten distinct character lengths let us check the order without writing speech to the journal.

Keep the unfiltered `pai-speak` journal for just this block in short-unix format, from after the voice is ready until the last reply ends. Use a separate bus capture as above. Run on the recording Mac.

```sh
python3 -B -I readback.py journal "$OUT" "$JOURNAL"
python3 -B -I readback.py check "$OUT" "$BUS" --listen --compare
```

D3 uses the service clock. Add connect, answer and first audio as in Sounds’ `took.py`. Count requests within 200 ms, including exactly 200. A mixed, retried or incomplete block cannot establish ten cleanly attributable measurements. Keep failures and missing IDs in the report. Do not rerun them. Verify the capture covers the right slot before counting. Report playback and pronunciation separately. A number spoken with the same value or a name spelled differently but pronounced correctly is fine. A wrong person, time, amount or unit is a miss.

## Phonon on the test lamp

For the four [D22 kinds](https://github.com/autonomous-ai/physical-ai/issues/13122#issuecomment-8187461709) use ten per kind, one build, one lamp, one local voice. Allow about ten minutes of playback plus setup and restoration. **Pipeline only, once, under the lock.** If the approved paired D22 run is already scheduled, keep that run and its original IDs for the paired comparison. Do not replace those clips with this shorter list or count the same play twice.

| BLOCK | Content | Earlier comparison |
|---|---|---|
| ph-short | Ten short replies | D22 core 01–10 |
| ph-long | Ten longer sentences | D22 core 13–22 |
| ph-names | A name and a number in each | Same ten as ElevenLabs names, same order |
| ph-mixed | English sentences containing five German and five Vietnamese phrases | D22 core 57–61 and 69–73 |

Phonon on this build supports English. Keep the language on English and mark **ph-mixed as mixed speech**. This cannot establish fluency in German or Vietnamese. Have a speaker of each language judge its five phrases. A correct English transcription alone cannot certify them.

1. Follow the [D22 preflight](LAMP.md). Never select Phonon on a lamp with a personal voice saved. Check that Phonon is ready. Keep the original settings for restoration. Have a private native capture of the same three topics and the speech journal for each block. Use separate output directories under a fresh ROOT. Stop on any refusal.
2. For each BLOCK in the table, run the play command once. Finish its capture before the next one. Restore and verify the original settings after the last block or an early exit.
3. Use that block’s BUS file and listen on the recording Mac. Check the selected provider throughout. Exclude fallback and stock cached lines, since neither a quiet journal nor a good transcript proves a local render. Mark uncertain cases open. The [D22 scoring rules](LAMP.md) apply to each line, including the audible gap check.

```sh
python3 -B -I readback.py play "$BLOCK" "$LAMP" "$ROOT/$BLOCK" --lamp "$LABEL" --build "$BUILD"
```

```sh
python3 -B -I readback.py check "$ROOT/$BLOCK" "$BUS" --listen --compare
```

Use the optional blind model read from above for a second opinion. Report the number correct out of ten in each block along with open and missed IDs. Keep ph-names results distinct from the ElevenLabs block even though the prompt IDs match.
