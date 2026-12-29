# Does the lamp get a word in?

Run on the machine that holds the recording. Python 3.9 or newer is enough.

```sh
python3 -B test_turns.py
python3 -IB turns.py --from 2026-12-29T08:02 --to 2026-12-29T09:02 "$RECORD"
```

Pass one or more JSONL files, plain or gzip. Times without an offset use UTC+7. The interval includes its start and excludes its end. Omit both flags for the full recording. Include the rest of the recording after the window to catch delayed speech.

## Reading the result

- **Attempts** counts each distinct `act/request` from Thought for a talk without an answer or a person's ask. The terminal outcome comes from `act/progress`, directly or through `mind/decision.says`. A parent and its speech line count once. A positive `heard` count means some characters played. A completed request without a count stays separate. A lamp playing words does not establish that someone heard them.
- **Original requests** groups only the writer's numbered retries (`-again-N`, see `thought/src/stream.rs`). A fresh choice of the same words is a fresh request. For each original inside the window, follow its recorded retries to the end of the input. A retry inside the window whose original came earlier counts only among attempts.
- **Overlapping checks** show how far the requests got. A decision can decline to speak. A speech end can say nothing played. A missing end can mean the record stopped early or missed a message. No retry observed leaves open whether the wish is waiting or was dropped.

A decision can name a numbered retry whose request is missing. For originals in the window, the checks count each such retry once and show its evidence separately, including speech linked through a child line. These gaps add no attempts. When no recorded retry was heard, the original shows whether the gap has positive playback evidence or remains unconfirmed. A missing request has no known start time, so leave it out of timing scores.

The script prints fixed labels and totals. It never prints speech, identifiers or timestamps. It does not call a model. A malformed input stops the count. Missing messages in an otherwise readable recording can still change the result.

## What the count cannot decide

One word heard out of 27 attempts is a delivery count. To judge timing, a reader on the record holder should first see the intended remark and the surrounding situation with the outcome hidden. Mark whether there was a reason to speak, a listener for it and a chance before the remark became irrelevant. Keep uncertain cases separate. Then reveal the outcome and count each opportunity once, including any retries.

Report both the opportunities taken while still useful and the occasions the lamp correctly kept quiet, with each denominator. Report interruptions, repeated deliveries and missing evidence separately. This still misses moments when the lamp never formed a wish. A score for those needs an independent sample of the day.
