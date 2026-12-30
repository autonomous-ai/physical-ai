# Before playing a film

Watch the whole selected clip before looking at anything the lamp answered. Keep the original outside Git. Use public footage with a license that permits this use, a fixed camera and no one you know. Check the source page yourself and keep the attribution it requires. The checker validates the fields and can verify local bytes. It cannot establish the license or whether anyone watched.

## What to hand over

1. Put one JSON object per cut in your group's `sources.jsonl`. Use a stable `film` name without a file extension. Give the original download URL, SHA-256 of the original bytes, license, start and end in source seconds, and the builder who watched the clip in `by`. Include `second` when another builder has watched it independently. Keep a `source` link for the license page when it differs from the download URL.
2. Put one matching `NAME.csv` in the sheets folder. A film starts at **zero** on the first selected frame. In a cut from 150 to 165 seconds a cup first visible at source second 153.2 goes down at **3.2**. Each cut lasts 10 to 60 seconds. Choose as many quiet clips as eventful ones.
3. Give the second viewer only the source list. Keep the two CSV folders separate until both readings are finished. Check each event only once. Resolve a missing moment, a difference of more than one second, or a different action by watching that part together. Keep the agreed CSV for scoring.

The following example is invented and carries no score. A source line has this form.

```json
{"film":"desk-01","url":"https://example.org/desk.mp4","sha256":"<64 hex digits from the original file>","license":"CC0","from_s":150,"to_s":165,"by":"viewer-a","second":"viewer-b"}
```

`desk-01.csv` would read as follows.

```csv
from,until,kind,words,act,what
1.4,,came,,no,Someone enters from the left
3.2,10,new,cup|mug,no,"A white cup appears on the desk, beside the book"
10,,gone,cup|mug,no,They take the cup away
```

- `from` is the first second you can tell. `until` is the last visible second. Leave it blank for the end of the clip. Quote text containing commas.
- Use `came` or `left` for people. Use `new`, `gone`, `moved` or `changed` for objects. Other choices are `danger`, `smiles`, `laughs`, `tired`, `sad` and `does`. Describe visible evidence. A yawn can be `does` with `yawn`. It alone cannot tell us how somebody feels.
- Give alternatives such as `cup|mug` for things, dangers and actions. Leave `words` empty for arrivals, departures and facial expressions.
- Would a friend say or do something? Use `yes`, `no` or `either`. A visible event can deserve silence. A quiet clip with no events has exactly the header. A missing sheet is an error.

## Check the handoff

Run these commands from `os/tools/brain-counts/films`. The checks use the Python standard library and the reader beside this file. No model or network is needed.

```sh
python3 -B -m unittest test_truth
python3 -I truth.py sources.jsonl --sheets sheets
python3 -I truth.py sources.jsonl --sheets sheets --second independent --media /path/to/originals
python3 -I told_by_a_film.py --check sheets
```

With `--media`, name each local source `NAME.ext`. Additional source lists may follow the first. Include every CSV in the source list. For a comparison, use two separate files per cut and give distinct builder names in `by` and `second`. A single reading needs only `by`. Identical independent notes are fine, including two header-only sheets. The checker pairs the nearest moment of the same kind once and flags disjoint word choices. Read the two descriptions side by side as well, especially if the same thing happens twice. A disagreement asks for a joint viewing. It is not a model failure.
