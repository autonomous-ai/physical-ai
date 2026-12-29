# Sound, and stops

Counts over what a test lamp recorded, for the rows `pai-sound`, `mic2/audio`, `pai-gate` and `pai-speak`. Plain Python, nothing to install, for no build. They print counts, times and ids, and no words. Each takes one or more folders: a played list (`bus`, `cases`, `run.json`, `lamp/`), or, where it says so, the sorted day.

| | what it counts | bar, set before the run |
|---|---|---|
| `sound_day.py DAY` | `mic2/audio` and `pai-sound` over a day: sound lost, a microphone that failed, a program begun anew or silent over 3 s, the speaker run dry | eight hours in one stretch, nothing lost and nothing begun anew; the speaker never dry over at least ten minutes of its voice |
| `nobodys_rate.py LISTS` | lines that nobody said, per minute: in silence, in the pauses of its voice, while it sounds | while it sounds at most 1 in 10 minutes; in the pauses no more a minute than in silence, same lists |
| `pause_len.py LISTS` | the same lines by the length of the pause, and whether a joint moved in it | none, it looks for a cause |
| `whole_by_length.py LISTS` | whole answers: no hole of 5 to 100 ms in the sound, no line of nobody's over it; by length | no hole; the long ones counted by themselves |
| `stop_parts.py LISTS` | a stop said over its voice, link by link: sound heard, word read, judged, asked for, silent | 9 of 10 silent within 0.2 s |
| `own_stop.py LISTS` | a stop that nobody said, and how many minutes the lamp spoke | at most one an hour of its voice, over half an hour or more |
| `warned.py LISTS or DAY` | its own remarks: did one stand still as somebody began to speak, and was it sent as a warning with nobody in danger | plain ones all stand still; of those let out by a worry at most 1 in 10 a warning. Under ten cases only shown |

**What they can't see:**
- "Nobody's" means that no test voice was playing. In a room with people that says nothing: only for lists played in an empty room.
- `sound_day.py`: a power cut parts the day into two pieces with two `boot` ids; each is to be read by itself.
- `whole_by_length.py` and `own_stop.py` go by the clock of the Mac that recorded; the edges are half a second to a few seconds wide.
