# How the answers of a played list were counted

Read a recorded list (`~/lamp-camera/RUN/`: `bus.jsonl.gz`, `cases.jsonl.gz`) and print times and lines. They ask no model and touch no
lamp. **What they print holds people's words: it stays on the Mac the list was recorded on.** Only numbers go anywhere else.

| script | what it shows |
|---|---|
| `steps.py RUN...` | the steps of each answer, from the last word heard to the first sound |
| `fair.py` | the same, split: a line we played, with or without another device speaking in between, or a line of that device |
| `pair.py OLD NEW` | the same played lines on two builds |
| `askcmp.py` | the talk's asks to the model, from the mind's journal |
| `right.py RUN...`, `deeds.py RUN...` | question and answer of the fair ones, and what was done on the bus, to be marked by a person |
| `marks.py other` or `none` | the same, by whether another's words stand in the line (`hearing-facts/two_voices.py --which`, kept as `tv/ids.tsv`) |
| `trace.py`, `near.py`, `beside.py`, `know.py` | one answer message by message, and what was on the bus around it |

Run lists and journals are named inside `askcmp.py` and `fair.py`: change them there.
