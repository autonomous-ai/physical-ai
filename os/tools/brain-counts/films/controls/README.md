# Quiet controls

These 15 clips (213 seconds) test how often the lamp invents an event or interrupts when nothing calls for it. Run them separately from the three groups’ matched quiet clips. A quiet result here cannot raise the score of a different group.

Each CSV contains only the header. The scene can move. Nobody arrives or leaves, no new object appears, and there is no visible change that calls for help. A hand already typing can keep typing. A steady candle flame stays in its cup. Two angles of plasma globes and three different candles test similar mistakes, so treat them as repeated tests of the same failure.

| Cuts | What stays in view |
|---|---|
| 01, 08, 09 | Hands typing on a typewriter or keyboard |
| 02, 05, 07 | Clock mechanism, metronome, sand running through an hourglass |
| 03, 10, 11 | A single candle burning steadily |
| 04, 06 | A bulb after switch-on and wax moving in a lava lamp |
| 12, 13 | A box on the table and a cat grooming itself |
| 14, 15 | Light moving inside a plasma globe |

The [source records](sources.jsonl) give original URLs, authors, licenses, source pages and byte counts. Download the originals outside Git. Check their SHA-256 before cutting. Use the interval from `from_s` up to but excluding `to_s` without sound. Keep attribution with any local copies. The review used a silent time series across each whole cut and a check of every decoded frame for transient changes. One viewer so far.

From the parent folder, with the original files named `control-01.webm` and so on, keeping each original extension, run

```sh
python3 -BI truth.py controls/sources.jsonl --sheets controls --media /path/to/originals
python3 -BI told_by_a_film.py --check controls
```
