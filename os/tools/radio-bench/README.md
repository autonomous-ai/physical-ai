# The radio bench

Does the lamp answer a person while a radio or a TV goes on talking, and never the radio itself?

```sh
python3 os/tools/radio-bench/make.py OUT       # on a Mac: 20 mixes and 5 of the radio alone, as files
python3 os/tools/radio-bench/play.py RUN_DIR OUT/mixes/mix01.wav --ends 5.33
```

- **`make.py`** has computer voices ask seven questions over one of two voices reading made-up news, 18, 10 and 4 dB
  under the person. `OUT/mixes/index.json` says when each question begins and ends.
- **`play.py`** gives one sound to a virtual lamp's microphone in real time (`pai-sim run --page-audio`) and says when
  the lamp spoke, counted from the question's end.
- Nothing is played on the computer. The sounds are clean mixes: no room, no echo, no person. Twenty right here don't
  stand for a lamp; ten on the test lamp do.
