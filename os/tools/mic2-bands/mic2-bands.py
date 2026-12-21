#!/usr/bin/env python3
"""mic2/audio's level and spectrum, as numbers only, from a `pai-bus record` file.

    pai-bus record DIR mic2/audio --seconds 600
    python3 -I mic2-bands.py DIR/mic2_audio.jsonl [--gate -45] [--from HH:MM:SS] [--to HH:MM:SS]

What `pai-name` hears (the voice's mic2/audio, 16 kHz mono S16LE, 20 ms blocks): for each loud stretch
(a run of blocks over `--gate` dBFS, at least 0.3 s, gaps under 0.3 s joined), its local start time, its
length, its level and its level in seven octave bands, and the same in the quiet between stretches. It never
writes a sample, a word or anything to disk: only these numbers, on standard output. Two builds' passes of the
same lines can then be set side by side: a filter or a gain in one shows as a band that differs in every line.

Lost blocks (a step in `sequence`) are counted. With numpy the spectrum is numpy's FFT; without it, a plain
one over the loud stretches only.
"""
import argparse
import array
import base64
import cmath
import json
import math
import sys
import time

RATE = 16_000
FRAME = 512
# Octave bands, by their edges in Hz: centres about 125, 250, 500, 1k, 2k, 4k and 7k.
EDGES = (88, 177, 355, 710, 1420, 2840, 5680, 8000)
BANDS = ("125", "250", "500", "1k", "2k", "4k", "7k")
FULL = 32768.0

try:
    import numpy
except ImportError:  # the lamp may have none
    numpy = None


def blocks(path):
    """(at_unix_ms, sequence, samples) for each mic2/audio block, in the file's order."""
    with open(path, "rb") as lines:
        for raw in lines:
            raw = raw.strip()
            if not raw:
                continue
            row = json.loads(raw)
            header = row.get("header")
            if not header or "payload_b64" not in row or header.get("topic") != "mic2/audio":
                continue
            payload = base64.b64decode(row["payload_b64"])
            end = payload.index(b"\n")
            meta = json.loads(payload[:end])
            if meta.get("sample_rate") != RATE or meta.get("channels") != 1 or meta.get("sample_format") != "S16LE":
                raise SystemExit(f"not 16 kHz mono S16LE: {meta}")
            pcm = payload[end + 1:]
            pcm_samples = array.array("h")
            pcm_samples.frombytes(pcm[: len(pcm) // 2 * 2])
            if sys.byteorder == "big":
                pcm_samples.byteswap()
            samples = pcm_samples.tolist()
            yield header.get("at_unix_ms", 0), meta.get("sequence", 0), samples


def db(power):
    return 10 * math.log10(power) if power > 1e-12 else -120.0


def rms_db(samples):
    if not samples:
        return -120.0
    return db(sum(s * s for s in samples) / len(samples) / (FULL * FULL))


def fft(values):
    """A radix-2 FFT of a list whose length is a power of two."""
    n = len(values)
    if n == 1:
        return [complex(values[0])]
    even, odd = fft(values[0::2]), fft(values[1::2])
    out = [0j] * n
    for k in range(n // 2):
        t = cmath.exp(-2j * math.pi * k / n) * odd[k]
        out[k], out[k + n // 2] = even[k] + t, even[k] - t
    return out


HANN = [0.5 - 0.5 * math.cos(2 * math.pi * i / FRAME) for i in range(FRAME)]
HANN_POWER = sum(w * w for w in HANN)


def band_powers(samples):
    """Mean power in each band over the stretch's frames (half overlapping), as a share of full scale."""
    sums, frames = [0.0] * len(BANDS), 0
    starts = range(0, max(len(samples) - FRAME, 0) + 1, FRAME // 2)
    for start in starts:
        frame = samples[start:start + FRAME]
        if len(frame) < FRAME:
            break
        if numpy is not None:
            spectrum = numpy.abs(numpy.fft.rfft(numpy.array(frame, dtype=float) * numpy.array(HANN))) ** 2
            power = spectrum.tolist()
        else:
            spectrum = fft([s * w for s, w in zip(frame, HANN)])
            power = [abs(c) ** 2 for c in spectrum[:FRAME // 2 + 1]]
        for b in range(len(BANDS)):
            low = int(EDGES[b] * FRAME / RATE)
            high = int(EDGES[b + 1] * FRAME / RATE)
            # One-sided, so twice the half spectrum over the frame and the window's power: a mean square.
            sums[b] += 2 * sum(power[low:high]) / (FRAME * HANN_POWER * FULL * FULL)
        frames += 1
    return [s / frames if frames else 0.0 for s in sums]


def clock(ms):
    return time.strftime("%H:%M:%S", time.localtime(ms / 1000)) if ms else "?"


def seconds_of(text):
    h, m, s = (int(x) for x in text.split(":"))
    return h * 3600 + m * 60 + s


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("recording")
    parser.add_argument("--gate", type=float, default=-45.0, help="a loud block's level, dBFS (default -45)")
    parser.add_argument("--from", dest="start", help="local HH:MM:SS to begin at")
    parser.add_argument("--to", dest="stop", help="local HH:MM:SS to end at")
    args = parser.parse_args(argv)

    def within(ms):
        t = time.localtime(ms / 1000)
        now = t.tm_hour * 3600 + t.tm_min * 60 + t.tm_sec
        return (args.start is None or now >= seconds_of(args.start)) and (args.stop is None or now < seconds_of(args.stop))

    stretches, quiet, lost, count, last_seq = [], [], 0, 0, None
    current, gap = None, 0
    for at_ms, seq, samples in blocks(args.recording):
        if not within(at_ms):
            continue
        count += 1
        if last_seq is not None and seq > last_seq + 1:
            lost += seq - last_seq - 1
        last_seq = seq
        loud = rms_db(samples) > args.gate
        if loud:
            if current is None:
                current = {"at": at_ms, "samples": []}
            current["samples"].extend(samples)
            gap = 0
        elif current is not None:
            gap += 1
            current["samples"].extend(samples)
            if gap * 20 >= 300:
                current["samples"] = current["samples"][:len(current["samples"]) - gap * len(samples)]
                stretches.append(current)
                current, gap = None, 0
        else:
            quiet.extend(samples)
    if current is not None:
        stretches.append(current)
    stretches = [s for s in stretches if len(s["samples"]) >= 0.3 * RATE]

    head = "start     secs  level  " + " ".join(f"{b:>6}" for b in BANDS) + "   (dBFS, each band too)"
    print(f"blocks={count} lost={lost} loud_stretches={len(stretches)} gate={args.gate:g} numpy={'yes' if numpy else 'no'}")
    print(head)
    rows = []
    for s in stretches:
        bands = [db(p) for p in band_powers(s["samples"])]
        level = rms_db(s["samples"])
        rows.append((level, bands))
        print(f"{clock(s['at'])} {len(s['samples']) / RATE:5.1f} {level:6.1f}  " + " ".join(f"{b:6.1f}" for b in bands))
    if rows:
        median = lambda xs: sorted(xs)[len(xs) // 2]
        print("median         " + f"{median([r[0] for r in rows]):6.1f}  "
              + " ".join(f"{median([r[1][b] for r in rows]):6.1f}" for b in range(len(BANDS))))
        print("tilt (each band less the 500 Hz band, median): "
              + " ".join(f"{BANDS[b]}={median([r[1][b] - r[1][2] for r in rows]):+.1f}" for b in range(len(BANDS))))
    if quiet:
        quiet = quiet[: 60 * RATE]  # a minute of the quiet is enough for its floor
        print("quiet          " + f"{rms_db(quiet):6.1f}  " + " ".join(f"{db(p):6.1f}" for p in band_powers(quiet)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
