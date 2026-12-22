#!/usr/bin/env python3
"""Desk trial 6's Parakeet arms: NVIDIA's own .nemo releases through NeMo (MPS where it works, else CPU).

- eou120m: `nvidia/parakeet_realtime_eou_120m-v1`, cache-aware streaming (`conformer_stream_step`) in its own
  160 ms chunks, `<EOU>` taken out of the text; final_s is when the last word came out.
- tdt06b: `nvidia/parakeet-tdt-0.6b-v2`, which has no streaming mode: the audio so far is decoded again every
  HOP seconds (no right context); final_s is the decode of the whole clip after its last sample.

    stt_arm_parakeet.py eou120m|tdt06b SET_DIR OUT.tsv [LIMIT] [DEVICE]

Needs `nemo_toolkit[asr]` with torch 2.7 (2.16 lacks `torch.jit.script`); the .nemo files come from the
Hugging Face cache (`HF_HOME`).
"""
import glob
import os
import sys
import time

import numpy as np
import soundfile as sf
import torch

sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import stt_common as common  # noqa: E402

import nemo.collections.asr as nemo_asr  # noqa: E402
from nemo.collections.asr.parts.utils.streaming_utils import CacheAwareStreamingAudioBuffer  # noqa: E402

HUB = os.environ.get("HF_HOME", os.path.expanduser("~/.cache/huggingface")) + "/hub"
REPOS = {"eou120m": "models--nvidia--parakeet_realtime_eou_120m-v1",
         "tdt06b": "models--nvidia--parakeet-tdt-0.6b-v2"}
HOP = 0.48


def load(arm: str, device: str):
    path = glob.glob(f"{HUB}/{REPOS[arm]}/snapshots/*/*.nemo")[0]
    model = nemo_asr.models.ASRModel.restore_from(path, map_location=device)
    model.eval()
    model.preprocessor.featurizer.dither = 0.0
    model.preprocessor.featurizer.pad_to = 0
    # No timestamps: the arm keeps its own clock, and a streamed hypothesis merges its text only.
    from omegaconf import open_dict
    cfg = model.cfg.decoding
    with open_dict(cfg):
        cfg.compute_timestamps = False
        cfg.preserve_alignments = False
    model.change_decoding_strategy(cfg, verbose=False)
    return model


def clean(text: str) -> str:
    return " ".join(text.replace("<EOU>", " ").replace("<EOB>", " ").split())


def text_of(hyps) -> str:
    h = hyps[0] if isinstance(hyps, (list, tuple)) else hyps
    if isinstance(h, (list, tuple)):
        h = h[0]
    return clean(getattr(h, "text", h) or "")


def stream_eou(model, audio: np.ndarray):
    """(text, first_s, final_s, compute_s, eou_s) for one clip, streamed."""
    buf = CacheAwareStreamingAudioBuffer(model=model, online_normalization=False, pad_and_drop_preencoded=False)
    buf.append_audio(audio, stream_id=-1)
    hop_s = model.cfg.preprocessor.window_stride
    c_ch, c_t, c_len = model.encoder.get_initial_cache_state(batch_size=1)
    prev_hyp, prev_out = None, None
    clock, first, last, busy, eou, text = common.Clock(), None, None, 0.0, None, ""
    seen = 0.0
    for step, (chunk, lengths) in enumerate(iter(buf)):
        # This chunk's audio has all arrived once the feature frames read so far have (`buffer_idx`,
        # advanced as the chunk was taken).
        seen = min(len(audio) / 16000, buf.buffer_idx * hop_s)
        t0 = time.perf_counter()
        with torch.inference_mode():
            out = model.conformer_stream_step(
                processed_signal=chunk, processed_signal_length=lengths,
                cache_last_channel=c_ch, cache_last_time=c_t, cache_last_channel_len=c_len,
                keep_all_outputs=buf.is_buffer_empty(), previous_hypotheses=prev_hyp,
                previous_pred_out=prev_out, return_transcription=True,
                # As NeMo's own cache-aware example: nothing dropped from the first chunk.
                drop_extra_pre_encoded=0 if step == 0 else model.encoder.streaming_cfg.drop_extra_pre_encoded)
        prev_out, texts, c_ch, c_t, c_len, prev_hyp = out
        took = time.perf_counter() - t0
        busy += took
        at = clock.step(seen, took)
        raw = getattr(texts[0], "text", texts[0]) if texts else ""
        now = clean(raw or "")
        if "<EOU>" in (raw or "") and eou is None:
            eou = at
        if now and now != text:
            first = at if first is None else first
            last = at
            text = now
    return text, first, last, busy, eou


def decode(model, audio: np.ndarray) -> str:
    """The model's own features, encoder and greedy decoding over `audio`, as `transcribe` runs them,
    without its data loader for each call."""
    device = next(model.parameters()).device
    signal = torch.from_numpy(audio).unsqueeze(0).to(device)
    length = torch.tensor([signal.shape[1]], device=device)
    with torch.inference_mode():
        feats, feats_len = model.preprocessor(input_signal=signal, length=length)
        enc, enc_len = model.encoder(audio_signal=feats, length=feats_len)
        hyps = model.decoding.rnnt_decoder_predictions_tensor(encoder_output=enc, encoded_lengths=enc_len)
    return text_of(hyps)


def stream_tdt(model, audio: np.ndarray):
    """(text, first_s, final_s, compute_s) for one clip, decoded again every HOP s of audio."""
    clock, first, busy, text, final = common.Clock(), None, 0.0, "", None
    total = len(audio) / 16000
    marks = list(np.arange(HOP, total, HOP)) + [total]
    for at_audio in marks:
        piece = audio[: int(at_audio * 16000)]
        t0 = time.perf_counter()
        text = decode(model, piece)
        took = time.perf_counter() - t0
        busy += took
        at = clock.step(at_audio, took)
        if text and first is None:
            first = at
        final = at
    return text, first, final, busy


def main(arm: str, data: str, out: str, limit: int | None = None, device: str = "mps") -> None:
    model = load(arm, device)
    rows = []
    items = common.manifest(data)[:limit]
    # One line untimed first, so the device's first-call cost is no line's latency.
    warm, _ = sf.read(f"{data}/{items[0]['file']}", dtype="float32")
    (stream_eou if arm == "eou120m" else stream_tdt)(model, warm)
    for n, item in enumerate(items):
        audio, sr = sf.read(f"{data}/{item['file']}", dtype="float32")
        assert sr == 16000
        if arm == "eou120m":
            text, first, final, busy, _eou = stream_eou(model, audio)
        else:
            text, first, final, busy = stream_tdt(model, audio)
        f = lambda v: f"{v:.3f}" if v is not None else ""  # noqa: E731
        rows.append((item["file"], text, f(first), f(final), f"{busy:.3f}"))
        if n % 50 == 0:
            print(f"{n}/{len(items)}", file=sys.stderr, flush=True)
    common.write(out, rows)


if __name__ == "__main__":
    a = sys.argv
    main(a[1], a[2], a[3], int(a[4]) if len(a) > 4 and a[4] else None, a[5] if len(a) > 5 else "mps")
