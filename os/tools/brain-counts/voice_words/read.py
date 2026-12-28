"""Transcribe numbered clips in order. The reader sees only sound, never lines.tsv."""
import argparse
from pathlib import Path
import subprocess
import wave


def batches(folder):
    """Pack consecutive clips with half a second of silence between them."""
    batch = []
    size = 0
    for i in range(1, 81):
        src = folder / f"{i:02}.wav"
        extra = []
        if not src.exists():
            src = src.with_suffix(".pcm")
            extra = ["-f", "s16le", "-ar", "24000", "-ac", "1"]
        audio = subprocess.check_output(["ffmpeg", "-loglevel", "error", *extra, "-i", src,
                                         "-ar", "16000", "-ac", "1", "-f", "s16le", "-"])
        if not audio:
            raise ValueError(f"Empty recording {i}")
        if batch and size + len(audio) > 24 * 32000:
            yield batch
            batch = []
            size = 0
        batch.append((i, audio))
        size += len(audio) + 16000
    if batch:
        yield batch


def transcribe(folder, model, reader):
    dest = folder / "groups"
    dest.mkdir(exist_ok=True)
    todo = []
    for batch in batches(folder):
        dst = dest / f"{batch[0][0]:02}-{batch[-1][0]:02}.wav"
        with wave.open(str(dst), "wb") as w:
            w.setparams((1, 2, 16000, 0, "NONE", "NONE"))
            w.writeframes(bytes(16000).join(audio for _, audio in batch))
        todo.append(dst)
    subprocess.run([reader, "-m", model, "-t", "5", "-otxt", "-osrt",
                    "-l", "en", "-mc", "0", *todo], check=True)
    for path in todo:
        if not path.with_suffix(".wav.txt").exists():
            raise ValueError(f"No transcript for {path}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("model", type=Path)
    parser.add_argument("--reader", default="whisper-cli")
    args = parser.parse_args()
    transcribe(args.folder, args.model, args.reader)
