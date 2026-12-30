# Independent readings by Learn

Keep this folder out of the scored set. Each CSV here records one independent viewing of the same cut. The group owner keeps the agreed sheet. An empty sheet here means there was no event to mark.

## Look-up

The cuts are the 13 in [the source list at b2e77dfeec](https://github.com/autonomous-ai/physical-ai/blob/b2e77dfeec80f57b096890312a7bf3fe78f785ba/os/tools/brain-counts/films/look-up/films.jsonl). Keep the two different crops of the tree footage. Times are relative to the cut, including any shot changes. The whole cut was reviewed without sound, using a timeline, the largest change in each second across the decoded frames and closer views around events. No model answers were used.

To compare on the original cuts, run from `os/tools/brain-counts/films` after placing the first viewer’s CSVs and original manifest together in `look-up/`. Give the second viewer’s name on a temporary copy of the manifest.

```sh
work=$(mktemp -d)
python3 -I -c 'import json,sys
for line in sys.stdin:
    print(json.dumps(dict(json.loads(line), second="Learn")))' < look-up/films.jsonl > "$work/both.jsonl"
python3 -BI truth.py "$work/both.jsonl" --sheets look-up --second independent/learn/look-up
```

Open any flagged interval together before using it to judge the lamp. A camera cut can look like a person entering. An edit is never an arrival.
