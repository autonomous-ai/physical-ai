# How `pai-ears` learned a knock, a clap and glass

`learn.py` makes [names.csv](../../crates/ears/src/names.csv), the small layer over YAMNet that names a sudden sound
([ears.md](../../docs/ears.md), "A knock, a clap or glass breaking, by name"). No sound is in Git.

- **Sounds:** the 704 files of [ESC-50](https://github.com/karolpiczak/ESC-50) named in `sounds.csv`, each with its author, its licence (only CC0 and CC-BY) and where it came from.
- **Talk:** every second file, by path, of [Mini LibriSpeech](https://www.openslr.org/31/)'s `dev-clean-2` (CC BY 4.0): 544 lines, 26 speakers.
- **Room:** noise and echo are made up by the script. Each sound is heard at four loudnesses, down to -36 dBFS, and in every second from its beginning to its end, as the lamp hears it.
- **Kinds:** a cough is in "other", not a kind of its own, as a person's body sounds were named nowhere on the lamp (#7685) when it was made.

```sh
python3 -m venv venv && venv/bin/pip install numpy onnxruntime scikit-learn
venv/bin/python learn.py MODEL_DIR ESC_WAVS SPEECH_WAVS names.csv
```

Both folders hold 16 kHz mono 16-bit WAV (`ffmpeg -i IN -ar 16000 -ac 1 OUT.wav`). It takes about six minutes and prints, sound by
sound, how right it was on recordings and speakers it had not heard. **To count `pai-ears` fairly, use none of these recordings.**
