#!/usr/bin/env python3
"""Desk trial 6's reference arm: Whisper large-v3-turbo (OpenAI's own `openai-whisper` package and weights),
not streaming: each clip transcribed whole once its last sample has arrived, so first_s = final_s = the
clip's length + the time it took.

    stt_arm_whisper.py SET_DIR OUT.tsv [LIMIT] [DEVICE]

The weights go to `WHISPER_MODELS` (default whisper's own cache).
"""
import sys
import time

import soundfile as sf
import whisper

sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import stt_common as common  # noqa: E402

MODELS = __import__("os").environ.get("WHISPER_MODELS")


def main(data: str, out: str, limit: int | None = None, device: str = "cpu") -> None:
    model = whisper.load_model("turbo", download_root=MODELS, device=device)
    rows = []
    items = common.manifest(data)[:limit]
    # One line untimed first, as every arm.
    model.transcribe(sf.read(f"{data}/{items[0]['file']}", dtype="float32")[0], language="en", fp16=False)
    for n, item in enumerate(items):
        audio, sr = sf.read(f"{data}/{item['file']}", dtype="float32")
        assert sr == 16000
        t0 = time.perf_counter()
        text = model.transcribe(audio, language="en", fp16=False, temperature=0.0,
                                condition_on_previous_text=False)["text"].strip()
        took = time.perf_counter() - t0
        done = len(audio) / 16000 + took
        rows.append((item["file"], text, f"{done:.3f}", f"{done:.3f}", f"{took:.3f}"))
        if n % 50 == 0:
            print(f"{n}/{len(items)}", file=sys.stderr, flush=True)
    common.write(out, rows)


if __name__ == "__main__":
    a = sys.argv
    main(a[1], a[2], int(a[3]) if len(a) > 3 and a[3] else None, a[4] if len(a) > 4 else "cpu")
