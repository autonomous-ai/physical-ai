`ROOM.npy`: the echo of the test lamp's room alone, 0.5 s of answer to one click at 16 kHz, numbers of falling loudness; reckoned by `real_room.py` from clean clips of computer voices and what the lamp's microphone made of them on 26 December. No stretch of any recording is in it.

The set of 31 December again, on a Mac with the ten voices of `calls_mixed.py`:
- Meetings: `ES2004a`, `IS1009a`, `TS3003a`, each as `NAME.wav` in one folder, from `https://groups.inf.ed.ac.uk/ami/AMICorpusMirror/amicorpus/NAME/audio/NAME.Array1-01.wav`; their words from `ami_public_manual_1.6.2.zip` (AMI, CC BY 4.0).
- Film: `https://archive.org/download/his_girl_friday/his_girl_friday.mp3` (public domain), `ffmpeg -i his_girl_friday.mp3 -t 3600 -ac 1 -ar 16000 film.wav`.
- `calls_mixed.py make OUT --ami DIR --words DIR --film film.wav --room ROOM.npy`. `OUT/places.json` must be `places.json` here.
- `SUMS.txt`: the sums of my files. The calls may differ in a few samples with another macOS; places and wordings may not.
- `yes_or_no.csv`: for each call and loudness, today's ear and the new pair in my Python copy.
