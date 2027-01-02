#!/usr/bin/env python3
"""Desk trial 6's Kyutai arm: Kyutai STT 1B (`kyutai/stt-1b-en_fr-mlx`, Kyutai's own release, through its own
MLX runtime `moshi_mlx`), streamed in its 80 ms steps on the emulated real-time clock (`stt_common`). Greedy
decoding; each clip with the model's caches reset and a new audio tokenizer.

    stt_arm_kyutai.py SET_DIR OUT.tsv [LIMIT]

Needs `moshi_mlx` (with `rustymimi`, `sentencepiece`, `sphn`) on Apple silicon; the weights come from the
Hugging Face cache (`HF_HOME`).
"""
import json
import sys
import time

import mlx.core as mx
import numpy as np
import rustymimi
import sentencepiece
import sphn
from huggingface_hub import hf_hub_download
from moshi_mlx import models, utils

sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import stt_common as common  # noqa: E402

REPO = "kyutai/stt-1b-en_fr-mlx"
FRAME = 1920  # 80 ms at 24 kHz


def main(data: str, out: str, limit: int | None = None) -> None:
    cfg = json.load(open(hf_hub_download(REPO, "config.json")))
    stt = cfg["stt_config"]
    lm = models.Lm(models.LmConfig.from_config_dict(cfg))
    lm.set_dtype(mx.bfloat16)
    lm.load_weights(hf_hub_download(REPO, cfg.get("moshi_name", "model.safetensors")), strict=True)
    tok = sentencepiece.SentencePieceProcessor(hf_hub_download(REPO, cfg["tokenizer_name"]))
    other = models.LmConfig.from_config_dict(cfg).other_codebooks
    mimi_path = hf_hub_download(REPO, cfg["mimi_name"])
    lm.warmup(None)
    rows = []
    items = common.manifest(data)[:limit]
    for n, item in enumerate(items):
        pcm, _ = sphn.read(f"{data}/{item['file']}", sample_rate=24000)
        real = pcm.shape[-1]
        right = int((stt["audio_delay_seconds"] + 1.0) * 24000)
        left = int(stt.get("audio_silence_prefix_seconds", 0.0) * 24000)
        pcm = np.pad(pcm, [(0, 0), (left, right)])
        steps = pcm.shape[-1] // FRAME
        for c in lm.transformer_cache:
            c.reset()
        # A new audio tokenizer for each clip: its reset() leaves its own cache full, and it overflows at
        # 8192 steps across clips. Made before the clip's clock starts.
        mimi = rustymimi.Tokenizer(mimi_path, num_codebooks=other)
        gen = models.LmGen(model=lm, max_steps=steps + 1, text_sampler=utils.Sampler(temp=0.0),
                           audio_sampler=utils.Sampler(temp=0.0), check=False)
        clock, pieces, first, last, busy = common.Clock(), [], None, None, 0.0
        for i in range(steps):
            # Available when its last real sample would have arrived; the padding after the audio at once.
            end = min((i + 1) * FRAME, left + real)
            available = max(0, end - left) / 24000
            t0 = time.perf_counter()
            codes = mimi.encode_step(pcm[None, 0:1, i * FRAME:(i + 1) * FRAME])
            codes = mx.array(codes).transpose(0, 2, 1)[:, :, :other]
            token = gen.step(codes[0], None)[0].item()
            took = time.perf_counter() - t0
            busy += took
            at = clock.step(available, took)
            if token not in (0, 3):
                pieces.append(token)
                if tok.id_to_piece(token).replace("▁", " ").strip():
                    first = at if first is None else first
                    last = at
        # Decoded whole, so byte-fallback pieces make their characters.
        hyp = tok.decode(pieces).strip()
        rows.append((item["file"], hyp, f"{first:.3f}" if first is not None else "",
                     f"{last:.3f}" if last is not None else "", f"{busy:.3f}"))
        if n % 50 == 0:
            print(f"{n}/{len(items)}", file=sys.stderr, flush=True)
    common.write(out, rows)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else None)
