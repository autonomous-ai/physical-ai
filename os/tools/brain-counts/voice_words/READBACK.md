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
