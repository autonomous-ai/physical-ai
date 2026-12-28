# What the two voices say

Use the same 80 lines once per voice. All lines are invented. Keep recordings in a private directory outside the checkout. The voices get the third column of `lines.tsv` verbatim, without directions. The two readers get only audio. They never see these lines as a prompt.

## Record

For ElevenLabs, the runner with approved service access sets `BASE`, `VOICE`, `MODEL`, `KEY` as in `../voice_ways/ways.py` and points `OUT` at a fresh private directory. Run `python3 -BI eleven.py`. The first two columns of `first-ms.tsv` identify the line and kind. The next three give model, time to first PCM sample in milliseconds and sample count. This includes connection setup. The script stops at the first refusal. An unfinished recording leaves a marker so it cannot trigger an automatic retry. Run `python3 -BI eleven.py --test` for a local file and restart check.

For Phonon, use the verified q8 folder with the Freya voice from the pins in `os/crates/msgs/src/phonon.rs`. From this directory, with `MODEL_DIR` set to the folder containing `config.json` and `OUT` set to a fresh private directory, run the lamp's engine in a temporary Rust project.

```sh
work=$(mktemp -d)
mkdir -p "$work/src" "$OUT"
cp phonon.rs "$work/src/main.rs"
cp ../../../crates/phonon/src/engine.rs "$work/src/engine.rs"
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "speakbench"
version = "0.1.0"
edition = "2024"
[dependencies]
ptts = { version = "=0.7.1", default-features = false, features = ["hf"] }
xn = "=0.2.15"
TOML
cargo run --manifest-path "$work/Cargo.toml" --release -- "$MODEL_DIR" "$OUT" < lines.tsv >> "$OUT/first-ms.tsv"
```

One tensor thread, CPU, English, Freya. The engine stays loaded. The log gives line ID, time to first callback in milliseconds, total synthesis time in milliseconds and sample count. The first line includes the cold start after model load. The lamp normally warms the engine with an extra word. These timings do not measure a physical lamp. Both recorders keep mono 24 kHz signed 16-bit samples.

## Read back

Use ffmpeg and two independent speech readers. The first groups consecutive recordings in order with half a second between them to fit a short Whisper window. The second starts a separate stream for every recording.

```sh
python3 -BI read.py "$OUT" "$WHISPER_MODEL" --reader "$WHISPER_CLI"
python3 -BI second.py "$OUT" "$PARAKEET_DIR" > "$OUT/parakeet.tsv"
```

- Whisper.cpp v1.8.2, multilingual large-v3-turbo q5_0, English as the surrounding language. The GGML file used had SHA-256 `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2`. Read the timestamped transcripts in `$OUT/groups/*.srt` alongside the text files.
- [NVIDIA Parakeet TDT 0.6B v3, sherpa-onnx int8 export](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tree/1b9656b62082e659d631466eedad15e7fa75b2e0), CC BY 4.0. Use its three ONNX files and `tokens.txt` with sherpa-onnx 2.0.4 and NumPy. Vietnamese is outside this reader's language list.

## Decide by ear

Read both transcripts next to each original. Listen to the recording, especially for proper names, words from another language and words whose spelling hides a pronunciation difference. Count clear substitutions, missing words and additions. Count a number or clock time once by value. Ignore punctuation, capitalization, equivalent spelling and a recognizable accent. Flag uncertain sounds separately. A transcript disagreement alone does not establish a voice error.

For `score.py`, make a private tab-separated review file without a header. Each row gives the two-digit ID, what was heard, the number of wrong words and a note. Run `python3 -BI score.py review.tsv`. The denominator is the original 639 whitespace-separated words. The limit is three errors per voice. A clean line has zero errors. This checks word accuracy only. Naturalness, expression and response time on a lamp require separate evidence.
