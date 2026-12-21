#!/usr/bin/env python3
"""The recording day's windows: a few seconds of the lamp's own microphone around each name event,
kept on the lamp, labelled by what the voice did with it. The PM's 17:12 on #12233 (21 Dec): real
calls as candidate 3's positives, "narrowly: keep only the few seconds around each name event (heard
or near), on the lamp's own machine and the wake data folder. Nothing is uploaded, posted or played
aloud. Each window is labelled from the call's outcome."

On the lamp, as root, with wake_side.py beside it:

    python3 -I wake_windows.py --out DIR [--hours H] [--segment-s 60]

records `mic2/audio` in short segments into DIR/.segments (`pai-bus record`), and once the journal is
past a segment, reads pai-name's and pai-voice's rows for it (wake_side.events: times, scores and
classes only, never words). For each hearing at the bar (`heard`) or near it (`near`), from PRE_S
before it began to POST_S after, it writes DIR/w-<began_ms>.wav (16 kHz mono 16-bit) and a row in
DIR/windows.tsv. Then the segment before it is deleted, so no more than the last three segments of the room's
sound (about three minutes) are ever on the disk at once, and only the windows stay.

A window's label, from the voice's lines around it:
- `called`: a line the voice let out as a call, or found a call partway into, whose words came back
  within LINE_AFTER_S after the hearing began;
- `not_called`: a line in that time the voice held as not said to it (no call word, no conversation);
- `no_words`: a line it held because no words were heard in it (a sound, a cough);
- `no_line`: neither: no line of the voice's followed it (the room, or the lamp's own sound).
Overlapping windows are written as one, under the first hearing; the row lists every hearing in it.
The live test's played calls aren't known on the lamp: join windows.tsv with its `live-N.json`'s
`played` times (the lamp's clock, as here) to tell a played call from a person's.
"""
import argparse
import base64
import json
import os
import re
import subprocess
import sys
import time
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import wake_side as side  # noqa: E402

PRE_S = 1.5
POST_S = 3.0
LINE_AFTER_S = 20.0
JOURNAL_LAG_S = 15.0  # a line's verdict is logged after its words come back
OVERLAP_S = 30
RATE = 16_000
# The voice's reasons for holding a line (second_provider.rs SIMPLE_HELD, SIMPLE_NO_WORDS).
NOT_CALLED = re.compile(r"request (\d+): its answer is held back: not .*no conversation going on")
NO_WORDS = re.compile(r"request (\d+): its answer is held back: no words heard in it")
HEAD = ("start_ms", "end_ms", "label", "began_ms", "kind", "score", "request", "hearings", "lost_ms", "file")


def blocks(path):
    """[(at_unix_ms, sequence, samples bytes)] of a `pai-bus record` mic2_audio.jsonl, in order."""
    out = []
    with open(path) as f:
        for line in f:
            try:
                row = json.loads(line)
                payload = base64.b64decode(row["payload_b64"])
                at = float(row["header"]["at_unix_ms"])
            except (ValueError, KeyError, TypeError):
                continue
            head, _, samples = payload.partition(b"\n")
            try:
                h = json.loads(head)
            except ValueError:
                continue
            if h.get("sample_rate") != RATE or h.get("channels") != 1 or h.get("sample_format") != "S16LE":
                continue
            out.append((at, h.get("sequence"), samples))
    out.sort(key=lambda b: b[0])
    return out


def merged(*lists):
    """Blocks from overlapping segments, each once: the same block reaches two recorders with the same
    sequence; by time when a block has none."""
    seen, out = set(), []
    for at, seq, samples in sorted((b for found in lists for b in found), key=lambda b: b[0]):
        key = ("seq", seq) if seq is not None else ("at", at)
        if key not in seen:
            seen.add(key)
            out.append((at, seq, samples))
    return out


def cut(found, start_ms, end_ms):
    """The samples from start_ms to end_ms, each block placed at its own time (its at_unix_ms is its
    end, as the bus stamps a block when it is sent), gaps written as silence. Returns (bytes, lost_ms)."""
    n = int(round((end_ms - start_ms) * RATE / 1000))
    out = bytearray(2 * n)
    covered = bytearray(n)
    for at, _seq, samples in found:
        k = len(samples) // 2
        b_end = at
        b_start = at - k * 1000.0 / RATE
        if b_end <= start_ms or b_start >= end_ms:
            continue
        first = int(round((b_start - start_ms) * RATE / 1000))
        lo, hi = max(0, first), min(n, first + k)
        if hi <= lo:
            continue
        out[2 * lo:2 * hi] = samples[2 * (lo - first):2 * (hi - first)]
        covered[lo:hi] = b"\x01" * (hi - lo)
    return bytes(out), round((n - sum(covered)) * 1000 / RATE)


def windows(ev, from_ms, to_ms):
    """[{start_ms, end_ms, label, began_ms, kind, score, request, hearings}] for the hearings that began in
    [from_ms, to_ms), overlapping ones merged under the first."""
    hearings = sorted([(t, "heard", s) for t, s in ev.get("wakes", [])] + [(t, "near", s) for t, s in ev.get("nears", [])])
    out = []
    for began, kind, score in hearings:
        if not from_ms <= began < to_ms:
            continue
        a, b = began - PRE_S * 1000, began + POST_S * 1000
        if out and a <= out[-1]["end_ms"]:
            w = out[-1]
            w["end_ms"] = max(w["end_ms"], b)
            w["hearings"].append("%s:%.3f" % (kind, score))
            continue
        out.append({"start_ms": a, "end_ms": b, "began_ms": began, "kind": kind, "score": score,
                    "hearings": ["%s:%.3f" % (kind, score)]})
    for w in out:
        w["label"], w["request"] = label(ev, w["began_ms"])
    return out


def label(ev, began):
    """What the voice did with the line after a hearing that began at began: (label, request)."""
    a, b = began - PRE_S * 1000, began + LINE_AFTER_S * 1000
    for at, request in sorted(ev.get("lines_called", [])):
        if a <= at <= b:
            return "called", request
    for at, request, _into in sorted(ev.get("calls_partway", [])):
        if a <= at <= b:
            return "called", request
    for key, name in (("lines_not_called", "not_called"), ("lines_no_words", "no_words")):
        for at, request in sorted(ev.get(key, [])):
            if a <= at <= b:
                return name, request
    return "no_line", None


def not_called(rows, ev):
    """The voice's lines held as not called, or as holding no words, [[at, request]], added to wake_side's events."""
    for key, pattern in (("lines_not_called", NOT_CALLED), ("lines_no_words", NO_WORDS)):
        ev[key] = [[at, int(m.group(1))] for at, unit, msg in rows if unit == side.VOICE and (m := pattern.search(msg))]
    return ev


def write(out_dir, w, found):
    data, lost = cut(found, w["start_ms"], w["end_ms"])
    name = "w-%d.wav" % w["began_ms"]
    with wave.open(os.path.join(out_dir, name), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(data)
    return name, lost


def row(w, name, lost):
    return [str(int(w["start_ms"])), str(int(w["end_ms"])), w["label"], str(int(w["began_ms"])), w["kind"],
            "%.3f" % w["score"], "" if w["request"] is None else str(w["request"]), ",".join(w["hearings"]),
            str(lost), name]


def journal(from_ms, to_ms):
    """pai-name's and pai-voice's journal rows from from_ms to to_ms, as journalctl -o json lines."""
    return subprocess.run(["journalctl", "-u", side.NAME, "-u", side.VOICE, "--since", "@%d" % (from_ms // 1000),
                           "--until", "@%d" % (to_ms // 1000 + 1), "-o", "json"],
                          capture_output=True, text=True, timeout=120).stdout.splitlines()


def take(out_dir, raw_rows, found, from_ms, to_ms):
    """Write the windows of the hearings that began in [from_ms, to_ms); returns their rows."""
    parsed = side.read_journal(raw_rows)
    ev = not_called(parsed, side.events(parsed))
    rows = []
    for w in windows(ev, from_ms, to_ms):
        name, lost = write(out_dir, w, found)
        rows.append(row(w, name, lost))
    return rows


def remove(folder):
    if folder and os.path.isdir(folder):
        for leftover in os.listdir(folder):
            os.remove(os.path.join(folder, leftover))
        os.rmdir(folder)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--out", required=True)
    p.add_argument("--hours", type=float, default=8.0)
    p.add_argument("--segment-s", type=int, default=60)
    p.add_argument("--pai-bus", default="pai-bus")
    args = p.parse_args(argv)
    seg_dir = os.path.join(args.out, ".segments")
    os.makedirs(seg_dir, exist_ok=True)
    index = os.path.join(args.out, "windows.tsv")
    if not os.path.exists(index):
        with open(index, "w") as f:
            f.write("\t".join(HEAD) + "\n")
    until = time.time() + args.hours * 3600
    pending = []  # [(dir, started_ms, recorder)], oldest first
    prev = None  # the segment cut last: it holds the pre-roll of a hearing early in the next
    done_to_ms = None
    n = 0
    while True:
        if time.time() < until:
            d = os.path.join(seg_dir, "s%06d" % n)
            n += 1
            # Each segment runs OVERLAP_S past the next one's start, so no sound falls between them.
            rec = subprocess.Popen([args.pai_bus, "record", d, "mic2/audio", "--seconds", str(args.segment_s + OVERLAP_S)],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            pending.append((d, time.time() * 1000, rec))
            time.sleep(args.segment_s)
        elif not pending:
            break
        else:
            pending[0][2].wait()
            time.sleep(LINE_AFTER_S + JOURNAL_LAG_S)
        # The oldest segment is cut once it and the next have ended (the next holds a window's tail) and the
        # journal has logged its lines' verdicts.
        while pending and pending[0][2].poll() is not None and (len(pending) == 1 and time.time() >= until
                                                                 or len(pending) > 1 and pending[1][2].poll() is not None):
            d, started, _ = pending.pop(0)
            to_ms = pending[0][1] if pending else time.time() * 1000 - (LINE_AFTER_S + JOURNAL_LAG_S) * 1000
            from_ms = started if done_to_ms is None else done_to_ms
            paths = [folder and os.path.join(folder, "mic2_audio.jsonl") for folder in (prev, d, pending[0][0] if pending else None)]
            found = merged(*[blocks(path) for path in paths if path and os.path.exists(path)])
            raw = journal(from_ms - LINE_AFTER_S * 1000, to_ms + (LINE_AFTER_S + JOURNAL_LAG_S) * 1000)
            rows = take(args.out, raw, found, from_ms, to_ms)
            with open(index, "a") as f:
                f.writelines("\t".join(r) + "\n" for r in rows)
            done_to_ms = to_ms
            remove(prev)
            prev = d
    remove(prev)
    os.rmdir(seg_dir) if not os.listdir(seg_dir) else None
    return 0


if __name__ == "__main__":
    sys.exit(main())
