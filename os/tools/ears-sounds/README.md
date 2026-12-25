# Sounds for the ears' count

Does the lamp's own sound model (YAMNet, [sound-events.md](../../docs/sound-events.md)) tell a knock, keys, a cup, a door or a cough from the room?

1. **On the Mac beside the lamp:** `python3 play.py get`, then `python3 play.py play`. It plays 50 short sounds, ten of each kind, and writes when each began and ended.
2. **On the lamp meanwhile:** `pai-bus record DIR mic1/audio ears/sudden ears/classes --max-mb 2048`, with `PAI_BUS_AUDIO=on` in `pai-ears`. That sound is of a room with people in it: it needs a yes, stays off GitHub, and goes when it is counted.
3. **Where the recording is:** `python3 count.py MODEL_DIR DIR/*.jsonl --played played-TIME.csv`. Without `--played` it counts an hour of the plain room. It prints counts only.

40 clips are of the public [ESC-50](https://github.com/karolpiczak/ESC-50) set, only those whose own licence is CC0 or CC-BY; `clips.json` has each one's credit and checksum, and no sound is in Git. The "doors" are creaking ones, as the set has no closing door. The ten cups are made up by `play.py`, not recorded.
