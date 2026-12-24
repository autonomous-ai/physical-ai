# stop.onnx

The lamp's listener for "stop", "wait" and "hold on" ([docs/stop-word.md](../../os/docs/stop-word.md)).
Ours: trained for lampOS on 2026-12-24. The one before it, of 2026-10-14,
had SHA-256 `5fe07569e3d7c5adcdf496770deb306701b057ab8adce1d03ce901db3ce72d41`;
the first one of 2026-12-24, `1e21ff488b6a59dee646cad4d1feb26bd7d9206d968e96104b3ea471a8724d51`.

| | |
|---|---|
| File | `stop.onnx`, 816,471 bytes |
| SHA-256 | `3e658282ce7512939e6fcce3f9bd0614a82a78bcf8a05782004bc11f3546afb7` |
| Input | `input`, float32 `[1, 16, 96]`: the newest sixteen openWakeWord embeddings, exactly as `crates/name/src/hear.rs` makes them for `name.onnx` |
| Output | `output`, float32 `[1, 1]`: a score from 0 to 1 that one of the three was just said |
| Graph | ONNX opset 13, IR 8: three models side by side, each Transpose, Conv, Relu, Conv, Relu, ReduceMax over time, Gemm; then Add and Sigmoid. The first is the model of 2026-10-14 (64 wide), the other two are 128 wide. 203,716 weights |
| Runs under | tract-onnx 0.23.8 (default features off), through `hear.rs` itself: on macOS. The model before it, of the same operations but the Add, gave the same scores as onnxruntime 1.31 to within 6e-6, there and in a Linux ARM64 container; that wasn't measured again |
| Front end it needs | openWakeWord v0.5.1 `melspectrogram.onnx` (SHA-256 `ba2b0e0f8b7b875369a2c89cb13360ff53bac436f2895cced9f479fa65eb176f`) and `embedding_model.onnx` (`70d164290c1d095d1d4ee149bc5e00543250a7316b59f31d056cff7bd3075c1f`), as the name already uses. Not in this directory |

## What it was trained on, and under which licences

| Source | Used for | Licence |
|---|---|---|
| Speech Commands v0.02 (Warden 2018) | "stop" from 1,230 speakers; 34 other words; its background noise | CC BY 4.0 |
| Multilingual Spoken Words Corpus, English (MLCommons, from Common Voice), via Hugging Face `MLCommons/ml_spoken_words`, not gated | "stop" (1,488 speakers), "wait" (1,213), near misses ("stopped", "stopping", "stops", "waited", "waiting", "holding"), about 8,900 other words | CC BY 4.0 |
| LibriSpeech dev-clean, dev-other (openslr 12) | The other voice; read "stop", "wait", "hold on" | CC BY 4.0 |
| LibriSpeech train-clean-100, via Hugging Face `openslr/librispeech_asr`, not gated | 25.6 h of talk to train against (no targets) | CC BY 4.0 |
| Speech generated with Piper's `en_US-libritts-high` voice (791 of its 904 speakers), from rhasspy/piper-voices | Phrases with the targets, near misses, short replies, long talk; "Hey Lamp" alone and before a question (not a stop), and before a target | The voice was trained from scratch on LibriTTS train-clean-360, CC BY 4.0; the voices repository is MIT. Generated with `piper-tts` 1.8.0 |
| FLEURS, Vietnamese, its train split, via Hugging Face `google/fleurs`, not gated | Vietnamese talk to train against (no targets) | CC BY 4.0 |
| Two hours of an office through a lamp's own microphone (December 2026), people talking in it at times | The room to train against, and the room the words are said in | Ours. **Not in the repository** and never published; only the weights are |
| wav2vec 2.0 base 960 h (torchaudio `WAV2VEC2_ASR_BASE_960H`) | Only to find where words are in recordings; nothing of it is in the model | MIT |

Not used: macOS voices; Common Voice itself (it needs an account now);
openWakeWord's own negative features (CC BY-NC-SA 4.0); Piper's
`libritts_r-medium` voice (fine-tuned from a voice whose data is licensed
for research only). The test sets (Speech Commands' testing list, the
held-out MSWC and Piper speakers, LibriSpeech test-clean and test-other,
AMI meetings under CC BY 4.0) were not trained on.

Each downloaded file's SHA-256 is in
[`models/training/stop/downloads.sha256`](../../models/training/stop/downloads.sha256), and
`make.sh` checks them.

## The command that made it

From `models/training/stop/`; the first model on an Apple M2 Max laptop
(macOS 26.6), the other two on another Mac's GPU,
Python 3.12 from `uv sync` (`uv.lock`):

    sh make.sh

which, after the downloads, does:

    sh run.sh unpack.py mswc test-clean test-other dev-clean dev-other
    sh make_speech.sh
    sh run.sh clips.py sc mswc words libri more vi piper
    sh make_inputs.sh words calls talk talk-more talk-vi check check-talk office
    sh run.sh train.py --talk 'talk-[0-9m]*' --words 'words-[0-9]*' --out first.onnx
    sh run.sh train.py --device mps --hidden 128 --office 0.3 --over 0.6 --out short.onnx
    sh run.sh train.py --device mps --hidden 128 --against 6 --seed 2 --office 0.3 --over 0.75 --heard=0 --out faint.onnx
    sh run.sh average.py ../../models/stop/stop.onnx --bar 0.906 0.34:first.onnx 0.33:short.onnx 0.33:faint.onnx

The office needs `STOP_OFFICE`, a folder of a lamp's room sound.
`average.py` averages the three sums before the sigmoid. `--bar 0.906` writes
every score a little lower, so that what was 0.906 reads 0.9, the lamp's bar. This file
was made with the first model as it was on 2026-10-14, not trained again, and the
"calls" inputs in six parts. Made again, it will not be the same file to the bit: Piper
draws its own noise when it speaks, and another number of threads changes
the order of sums. Its measurements are in the document.
