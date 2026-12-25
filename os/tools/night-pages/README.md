# night-pages

What the lamp's own nights write about people from a made-up month, beside the
lines each entry came from, so that a person can say which are right. The lines
are kept as Brain v3 keeps them: with the room, with who said each (contract
[0.278](../../docs/contract/0.278.md)).

It takes a real `pai-memory` and `pai-voice` of the head to be counted, and the
second route's own file of whoever holds the key (`docs/second-voice.md`). The
tool hands that file's name to `pai-voice` and never opens it. Nobody in the
month is real (`memory-arms/harder.py`), so what is written may be shown.

```sh
cargo build -p pai-memory -p pai-voice          # from os/, on the head to be counted
python3 harder.py /tmp/month 8000               # from bench-m2-b/memory-arms
python3 night_pages.py target/debug/pai-memory target/debug/pai-voice SECOND.json /tmp/month/lines.jsonl OUT 10
```

The last number is the days, each read for everybody who spoke on it.

- `OUT/pages.md`: one row an entry, with two empty columns to fill in: is it
  right, and is it about the person whose page it stands on?
- The line it prints counts what a program can tell: entries that rest on
  another person's line, and on a line nobody was seen saying. Both must be 0.
- `OUT/nights.log`: how each day ended. A day the model did not answer counts
  as `not read`.

`fake_voice.py` in the place of `pai-voice` tries the whole way with no model.
