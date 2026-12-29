# The lamp's name and short words: the scripts of the counts

Handed to the laptop team on 29 December 2026. Each script says in its first lines what it counts and how it is run. They print counts; what `-v` prints is people's words and stays on the Mac it is on.

- `RUNS`: the folder that holds the played lists, each with `cases.jsonl` and `bus.jsonl` (packed or not). `SESSIONS`: the folder with the lamp's recordings. `RELAY_ENV`: the file with the relay's address and key, for the scripts that ask a reader. `NAME_REPLAY`: `pai-name`'s replay program, for `other_names3.py`.
- numpy is needed by `onset.py`, `bare_room.py`, `tv_pieces.py` and `other_names3.py`. Nothing else is.

| question | script |
|---|---|
| I call it by "Hey Lamp": did it take the line and keep it? | `called.py RUN...` |
| among people: what was taken for a call, and what became of it | `real_calls.py`, `false_calls.py DAY.bus.jsonl.gz` |
| asleep: did it wake, and what did each opening of its ears come to | `tonight.py`, `ears.py`, `first_words.py` |
| a television and nobody there | `tv_hour.py`, then `tv_pieces.py` |
| is the name written, in the line or in the piece up to the name | `half_heard.py`, `cuts21.py`, `is_call.py` |
| a bare "Hey Lamp." with more or less of the room around it | `bare_lamp.py`, `bare_room.py` |
| other people's names that sound like its own | `other_names3.py` |
| when did a played voice really begin, when do the ears say so | `onset.py RUN...` |
| stop words that nobody said | `invented.py RUN...`, `arms.py` |
| the sound of a stop word, to each live reader | `stop_read.py` |
