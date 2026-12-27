# Twelve requests in a noisy kitchen

Use the same single-WAV runner as `people4.json`. Two people talk, one
of those voices addresses the lamp, then they go back to each other.
A third voice on the radio overlaps the whole request. The six scenes
repeat with only “Hey Lamp” added or removed. The order of the two
conditions is balanced. The second half repeats the first half's order
of scenes. Give the runner a fresh output folder for each recording.

## Make the clips on the playback Mac

Run from this directory. Python 3.12, no service, account, key, microphone
or lamp connection. The renderer verifies the pinned model and configuration
before loading them. It writes the matching plan beside the clips. Always
play that generated plan in case speech timing differs on another machine.

```sh
work=$(mktemp -d)
python3.12 -m venv "$work/v"
"$work/v/bin/python" -m pip install piper-tts==1.3.0 onnxruntime==1.23.2 numpy==2.3.5
base=https://huggingface.co/rhasspy/piper-voices/resolve/6992629d6fdfcf57cbf19cae34e747a532a390f6/en/en_US/libritts_r/medium
for file in en_US-libritts_r-medium.onnx en_US-libritts_r-medium.onnx.json
do
  curl -fLsS "$base/$file" -o "$work/$file"
done
"$work/v/bin/python" -B noisy12.py "$work" "$work/night-plans"
python3.12 -B noisy12_test.py "$work/night-plans"
echo "$work/night-plans/noisy12.json"
```

Keep `noisy/` beside `noisy12.json` under the runner's plan root. Each
case uses one 22,050 Hz mono 16-bit WAV and an empty `say`. No audio or model
files go in Git. The checked-in JSON gives the Mac reference times.

## Read the results

| Pair | Kitchen | Request over radio and kitchen | People resume | Answer |
|---|---|---:|---|---|
| 01 | running tap | 16 dB | soon | three teaspoons |
| 02 | dishes | 16 dB | later | forty-eight |
| 03 | frying pan | 12 dB | later | yellow |
| 04 | running tap | 12 dB | soon | the lamp's name |
| 05 | dishes | 8 dB | soon | Lisbon |
| 06 | frying pan | 8 dB | later | 120 minutes |

The ratios are RMS over the request excluding the greeting, before room
acoustics. “Soon” is half a second after the request. “Later” is four
seconds after the radio finishes. The kitchen continues. Each clip is a
single mix, so there is no physical separation of the speakers.

Count called and plain separately out of six. Each case should get one
correct spoken answer to the line with `role=lamp` and none to either
person's other lines or to the radio. Use `from` and `to` in milliseconds
from playback start. `request_ms` starts the common words in both clips.
Check the words as well as the times because the radio overlaps. Record
the name detection, words heard, first verdict, any retry and final spoken
answer separately. Count an interruption even if the request also succeeded.

## Sound credits

All dialogue and news copy are original. The fan, running water, clinks
and frying sounds are synthesized in `kitchen()`. The radio is synthetic
speech filtered to 300–3400 Hz. No broadcasts, music or recorded conversations
are used. Voices 0, 3 and 4 use the [Piper LibriTTS-R medium model](https://huggingface.co/rhasspy/piper-voices/blob/6992629d6fdfcf57cbf19cae34e747a532a390f6/en/en_US/libritts_r/medium/MODEL_CARD)
by Michael Hansen. Its source corpus is [LibriTTS-R](https://www.openslr.org/141/),
Yuma Koizumi et al., *LibriTTS-R: A Restored Multi-Speaker Text-to-Speech Corpus*
(2023), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Keep these
credits with any shared clips.
