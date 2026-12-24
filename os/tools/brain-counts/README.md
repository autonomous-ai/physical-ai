# The brain's counts

What the lamp's two models do with the words they are given, counted off the lamp. Kept here so that anybody can go on
with them; not part of the product, and not to be joined. The results are on #12831.

Every line in them is invented. No key, no address and no picture is in here.

## To run one

- `LAMP_SENSOR_RELAY_BASE` is the full address the script posts to, `/chat/completions` included, and
  `LAMP_SENSOR_RELAY_KEY` its key. Both are read when it runs and never printed.
- `stream/` needs the stream's route, `talk/` the talker's. **The routes differ:** a count made on the other one says
  nothing about the lamp.
- At most 10 asks at once on the stream's route and 8 on the talker's: they are the test lamp's own, and it gets slower.
- `stream/` needs a still picture of somebody at a desk and one of an empty desk (`P` and `E` in `lost.py`).
- Paths were changed when these were copied (`../opening/...`), so look at the ones a script opens first.

## What each counts

| Script | Counts |
|---|---|
| `stream/forme_18.py` | "was this said to me?": 18 follow-ups, and 12 lines to somebody else, told six ways |
| `stream/taken3.py` | does a step see how somebody took what the lamp did? `ARMS`, `SCN`, `RUNS`, `OPDIR` (which opening) |
| `stream/note_words3.py` | which words make it write notes; `Q3` adds an opening |
| `stream/attention3.py` | what the thinking does while the voice answers, with and without being told |
| `stream/lean2.py` | does it say "sit back" again, once it has said it? |
| `stream/pick3.py` | hello and music, chosen by the mind itself |
| `stream/night.py`, `night2.py` | does the night find a routine, and only where there is one? (the talker's route) |
| `talk/asked_test.py` | `from_now_on` and `not_any_more` |
| `talk/calm.py` | does "You feel calm." change the answers? |

**Run the two versions side by side, and again half an hour later, before anybody acts on a gap.** One gap of 45 against 61
of 64, side by side at 02:20, was gone at 03:05: 53 and 51.
