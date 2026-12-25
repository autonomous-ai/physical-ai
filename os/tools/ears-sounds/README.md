# Sounds for the ears' count

Does the lamp's own sound model (YAMNet, [sound-events.md](../../docs/sound-events.md)) tell a knock, keys, a cup, a door or a cough from the room?

1. **On the Mac beside the lamp:** `python3 play.py get`, then `python3 play.py play`. It plays 50 short sounds, ten of each kind, and writes when each began and ended.
2. **On the lamp meanwhile:** `pai-bus record DIR mic1/audio ears/sudden ears/classes --max-mb 2048`, with `PAI_BUS_AUDIO=on` in `pai-ears`. That sound is of a room with people in it: it needs a yes, stays off GitHub, and goes when it is counted.
3. **Where the recording is:** `python3 count.py MODEL_DIR DIR/*.jsonl --played played-TIME.csv`. Without `--played` it counts an hour of the plain room. It prints counts only.

## Does the lamp take its own moves for a knock?

`own.py` counts what the layer of [names.rs](../../crates/ears/src/names.rs) names while the lamp moves, just after, and while it is still. Record with nobody in the room: `pai-bus record DIR mic1/audio body/joint_states voice/state --max-mb 2048`, with `PAI_BUS_AUDIO=on` in `pai-ears`. Then `python3 own.py MODEL_DIR names.csv DIR/*.jsonl`, where `names.csv` is `os/crates/ears/src/names.csv` of the head to count. It prints counts only; the sound goes after.

40 clips are of the public [ESC-50](https://github.com/karolpiczak/ESC-50) set, only those whose own licence is CC0 or CC-BY; `clips.json` has each one's credit and checksum, and no sound is in Git. The "doors" are creaking ones, as the set has no closing door. The ten cups are made up by `play.py`, not recorded.
