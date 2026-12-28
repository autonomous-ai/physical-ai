"""Parakeet TDT 0.6B v3, one new stream per file. Never read the reference."""
from pathlib import Path
import subprocess
import sys

import numpy as np
import sherpa_onnx


def read(folder, model):
    rec = sherpa_onnx.OfflineRecognizer.from_transducer(
        encoder=str(model / "encoder.int8.onnx"),
        decoder=str(model / "decoder.int8.onnx"),
        joiner=str(model / "joiner.int8.onnx"),
        tokens=str(model / "tokens.txt"),
        num_threads=2, feature_dim=128, model_type="nemo_transducer",
    )
    for i in range(1, 81):
        src = folder / f"{i:02}.wav"
        extra = []
        if not src.exists():
            src = src.with_suffix(".pcm")
            extra = ["-f", "s16le", "-ar", "24000", "-ac", "1"]
        data = subprocess.check_output(["ffmpeg", "-loglevel", "error", *extra,
                                       "-i", src, "-ar", "16000", "-ac", "1", "-f", "s16le", "-"])
        samples = np.frombuffer(data, dtype="<i2").astype(np.float32) / 32768.0
        stream = rec.create_stream()
        stream.accept_waveform(16000, samples)
        rec.decode_stream(stream)
        print(f"{i:02}\t{stream.result.text.strip()}", flush=True)


if __name__ == "__main__":
    read(Path(sys.argv[1]), Path(sys.argv[2]))
