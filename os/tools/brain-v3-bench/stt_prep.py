#!/usr/bin/env python3
"""Desk trial 6's sets: clips and a manifest (`stt_common`), made where the recordings are kept.

    stt_prep.py played RECORD.jsonl PLAYED.tsv OUT_DIR
        A played sitting on the lamp's microphone (`pai-bus record DIR mic2/audio`), with the play list on
        the lamp's clock (UNIX_MS, VOICE, KIND, TEXT, as wake training's `played.tsv`). One clip an English
        line, from 0.3 s before it began to 0.6 s after it ended, its length taken from the same macOS voice
        saying the same line (`say`, on a Mac). "Lamp ơi" lines (`oi`) are left out.
    stt_prep.py ami PARQUET MEETING OUT_DIR
        A meeting from AMI's single distant microphone (`edinburghcstr/ami`, `sdm/test-*.parquet`, CC BY 4.0),
        its segments of 1 s or more, as 16-bit PCM. Needs `pyarrow` and `soundfile`.

The clips are recordings: they stay on the machine that made them, and never go in the repository.
"""
import base64
import io
import json
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

LEAD, TAIL = 0.3, 0.6
HEAD = "file\tvoice\tkind\ttext\tspeech_end_s"


def recording(path):
    """A `pai-bus record` of mic2/audio: its 16-bit samples (a lost block as silence) and the Unix ms of its
    first sample."""
    blocks, first_ms, last_seq = [], None, None
    for line in open(path, encoding="utf-8"):
        row = json.loads(line)
        if "payload_b64" not in row:
            continue
        head, _, raw = base64.b64decode(row["payload_b64"]).partition(b"\n")
        seq = json.loads(head)["sequence"]
        if first_ms is None:
            first_ms = float(row["header"]["at_unix_ms"]) - 1000.0 * (len(raw) // 2) / 16000
        if last_seq is not None and seq > last_seq + 1:
            blocks.append(b"\x00\x00" * (len(raw) // 2) * (seq - last_seq - 1))
        last_seq = seq
        blocks.append(raw)
    return b"".join(blocks), first_ms or 0.0


def spoken_seconds(voice, text):
    """How long the macOS voice `voice` takes to say `text`."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "s.wav"
        subprocess.run(["say", "-v", voice, "-o", str(out), "--data-format=LEI16@16000", text], check=True)
        with wave.open(str(out)) as w:
            return w.getnframes() / w.getframerate()


def write_wav(path, pcm):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(16000)
        w.writeframes(pcm)


def played(record, plays, out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    audio, start_ms = recording(record)
    rows = [HEAD]
    lines = [l for l in open(plays, encoding="utf-8") if l.strip() and not l.startswith("#")]
    for n, line in enumerate(lines):
        at_ms, voice, kind, text = line.rstrip("\n").split("\t")[:4]
        if kind == "oi":
            continue
        spoken = spoken_seconds(voice, text)
        a = int((float(at_ms) - start_ms) / 1000.0 * 16000 - LEAD * 16000)
        b = a + int((LEAD + spoken + TAIL) * 16000)
        if a < 0 or b * 2 > len(audio):
            continue
        clip = f"l{n:03d}.wav"
        write_wav(out / clip, audio[a * 2 : b * 2])
        rows.append(f"{clip}\t{voice}\t{kind}\t{text}\t{LEAD + spoken:.3f}")
    (out / "manifest.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(rows) - 1} lines into {out}", file=sys.stderr)


def ami(parquet, meeting, out):
    import numpy as np
    import pyarrow.parquet as pq
    import soundfile as sf

    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    segs = sorted((r for r in pq.read_table(parquet).to_pylist()
                   if r["meeting_id"] == meeting and r["end_time"] - r["begin_time"] >= 1.0),
                  key=lambda r: r["begin_time"])
    rows = [HEAD]
    for n, r in enumerate(segs):
        # The release's WAVs are floating point: read as such, then made 16-bit (read straight as 16-bit,
        # they come out silent).
        a, sr = sf.read(io.BytesIO(r["audio"]["bytes"]), dtype="float64")
        a = a[:, 0] if a.ndim > 1 else a
        if sr != 16000:
            raise SystemExit(f"segment {n}: {sr} Hz")
        pcm = np.clip(np.round(a * 32767), -32768, 32767).astype("<i2").tobytes()
        clip = f"a{n:04d}.wav"
        write_wav(out / clip, pcm)
        rows.append(f"{clip}\t{r['speaker_id']}\tmeeting\t{r['text']}\t{len(pcm) / 2 / 16000:.3f}")
    (out / "manifest.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(rows) - 1} segments into {out}", file=sys.stderr)


if __name__ == "__main__":
    {"played": played, "ami": ami}[sys.argv[1]](*sys.argv[2:5])
