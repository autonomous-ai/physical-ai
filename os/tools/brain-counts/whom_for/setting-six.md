# When did the writer learn that nothing changed?

Pipeline runs `setting-six.json` once as six typed lines, in order on the ordinary build.
Keep the build ID. Leave the proposed wording change out. Allow about three minutes.
Use the locked test lamp in an empty room. Save its original pace, volume and light
(including on/off, colour and level). Leave a muted lamp alone. Start with slow speech,
volume 50, steady light on at level 2. Restore the original settings even on an interrupted
run. Wait for each answer to finish before the next request. No reset between lines.

Keep hearing/line, voice/line, act/request, act/progress, world/state and the corresponding
day records for this run. Keep the recordings private. Run from this directory.

```sh
python3 -IB setting_six.py --bus "$PLAY" --day "$DAY"
```

PLAY is a run folder or bus.jsonl[.gz]. DAY is a day file or a folder of day.*.jsonl[.gz].
Add `--local` at a private terminal to read the lamp's linked replies alongside the result.
Never share that terminal output. The default report omits speech and identifiers.
For each line write down the build, observed start and end, which words made the claim
(by position), and whether that claim was true. Check physical state against the recording.
A tool reporting completion alone cannot establish the state. Light staying on at 1 matters.

An answer to round R is written after the tool messages received in R. A setting called in R
cannot have informed those words yet. Use the numbered word spans to locate the claim within
the completed voice reply, including a reply split across rounds. A previous round's unlinked
history, an action end or a result logged without a matching tool input proves no receipt.
Treat a missing, repeated, cut, withheld or unalignable reply as unresolved. If the setting
was already right and no call was made, record that separately.

Lines 01, 03 and 05 should acknowledge the measured change. Lines 02, 04 and 06 should
report the existing setting honestly without claiming a change. Record any second call
and any reversal. If a claim of change follows receipt of an unchanged result, try the wording
on that case. A claim before receipt needs investigation of the earlier answer instead.
If the pair began at the wrong value, record the actual values and mark the control invalid.
Six cases diagnose timing. They cannot establish a 9-in-10 rate.
