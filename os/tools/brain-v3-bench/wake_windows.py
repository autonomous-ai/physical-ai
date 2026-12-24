#!/usr/bin/env python3
"""The recording day's windows: a few seconds of the lamp's own microphone around each name event,
kept on the lamp, labelled by what the voice did with it. The PM's 17:12 on #12233 (21 Dec): real
calls as candidate 3's positives, "narrowly: keep only the few seconds around each name event (heard
or near), on the lamp's own machine and the wake data folder. Nothing is uploaded, posted or played
aloud. Each window is labelled from the call's outcome."

On the lamp, as root, with wake_side.py beside it:

    python3 -I wake_windows.py --out DIR [--hours H] [--segment-s 60] [--min-free-mb 2048]

records `mic2/audio` in short segments into DIR/.segments (`pai-bus record`), and once the journal is
past a segment, reads pai-name's and pai-voice's rows for it (wake_side.events: times, scores and
classes only, never words). For each hearing at the bar (`heard`) or near it (`near`), from PRE_S
before it began to POST_S after, it writes DIR/w-<began_ms>.wav (16 kHz mono 16-bit) and a row in
DIR/windows.tsv. Then that segment is deleted, keeping only its last PRE_S in memory for the next one's
first window.

The room's sound is kept whole as well (the PM's 09:06 on #12238, 22 Dec: the product owner's rule is
to keep all the data, with privacy in a later pass). It gives the wake gate the office hours its false
wakes a day are measured on. Each segment's span goes into DIR/part-<first_ms>.wav, a part of up to
PART_S of unbroken sound, and each part closed is a row of DIR/starts.tsv:
FILE<TAB>first_ms<TAB>last_ms<TAB>lost_ms (the lamp's clock; lost_ms is silence written for blocks that
never came). That is what `wake_gate.py --office` reads. A part also ends where the recording broke. The
disk's free space is read before each part. Under --min-free-mb, no part is begun, no segment is
recorded and the run ends as it would at its hours.

Every file is root's alone (0600 in a 0700 folder). On any stop (the hours done, the disk low, an
error, Ctrl-C or SIGTERM) the recorders are stopped, the part in hand is closed and listed, and
DIR/.segments is removed; one left by a run that was killed outright is removed when the next starts.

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
import shutil
import signal
import stat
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
PART_S = 20 * 60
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


def private_file(path, flags=0):
    """A new file only root reads, never through a link; FileExistsError if it's there."""
    return os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_NOFOLLOW", 0) | flags, 0o600)


def write(out_dir, w, found):
    """Writes the window's WAV; None if a window of that name is already there (a run started again)."""
    data, lost = cut(found, w["start_ms"], w["end_ms"])
    name = "w-%d.wav" % w["began_ms"]
    try:
        fd = private_file(os.path.join(out_dir, name))
    except FileExistsError:
        return None, lost
    with os.fdopen(fd, "wb") as raw, wave.open(raw, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(data)
    return name, lost


def row(w, name, lost):
    return [str(int(w["start_ms"])), str(int(w["end_ms"])), w["label"], str(int(w["began_ms"])), w["kind"],
            "%.3f" % w["score"], "" if w["request"] is None else str(w["request"]), ",".join(w["hearings"]),
            str(lost), name]


class Parts:
    """The room's sound kept whole: PART_S parts of unbroken sound, each listed in starts.tsv once closed."""

    def __init__(self, out_dir, min_free_bytes, part_s=PART_S):
        self.out, self.min_free, self.part_s = out_dir, min_free_bytes, part_s
        self.index = os.path.join(out_dir, "starts.tsv")
        try:
            with os.fdopen(private_file(self.index), "w") as f:
                f.write("# file\tfirst_ms\tlast_ms\tlost_ms\n")
        except FileExistsError:
            pass
        self.raw = self.wav = None
        self.low = False

    def add(self, found, from_ms, to_ms):
        """Keep [from_ms, to_ms)'s sound, trimmed to the blocks there are. False once the disk is low."""
        if self.wav is None:
            free = shutil.disk_usage(self.out).free
            if free < self.min_free:
                if not self.low:
                    print("wake_windows: %d MB free, under %d: no more parts" % (free >> 20, self.min_free >> 20),
                          file=sys.stderr)
                self.low = True
                return False
        if not found:
            self.close()
            return True
        first = min(at - len(samples) // 2 * 1000.0 / RATE for at, _, samples in found)
        lo, hi = max(from_ms, first), min(to_ms, max(at for at, _, _ in found))
        if hi <= lo:
            self.close()
            return True
        if self.wav is not None and lo != self.last:
            self.close()  # the recording broke: a part is unbroken sound
        if self.wav is None:
            name = "part-%d.wav" % lo
            try:
                fd = private_file(os.path.join(self.out, name))
            except FileExistsError:
                return True
            self.raw = os.fdopen(fd, "wb")
            self.wav = wave.open(self.raw, "wb")
            self.wav.setnchannels(1)
            self.wav.setsampwidth(2)
            self.wav.setframerate(RATE)
            self.name, self.first, self.lost = name, lo, 0
        data, lost = cut(found, lo, hi)
        self.wav.writeframes(data)
        self.last, self.lost = hi, self.lost + lost
        if self.last - self.first >= self.part_s * 1000:
            self.close()
        return True

    def close(self):
        if self.wav is None:
            return
        self.wav.close()
        self.raw.close()
        self.wav = self.raw = None
        with open(self.index, "a") as f:
            f.write("%s\t%d\t%d\t%d\n" % (self.name, int(self.first), int(self.last), self.lost))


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
        if name:
            rows.append(row(w, name, lost))
    return rows


def remove(folder):
    if folder and os.path.isdir(folder):
        for leftover in os.listdir(folder):
            os.remove(os.path.join(folder, leftover))
        os.rmdir(folder)


def out_dir(path):
    """--out, made if missing, kept to its owner; SystemExit if it is another's or others may write it."""
    os.makedirs(path, mode=0o700, exist_ok=True)
    st = os.stat(path)
    if st.st_uid != os.geteuid() or st.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
        raise SystemExit("wake_windows: %s must be this user's own and not writable by others" % path)
    os.chmod(path, 0o700)
    return path


def stop(pending):
    for _, _, rec in pending:
        if rec.poll() is None:
            rec.terminate()
    for _, _, rec in pending:
        try:
            rec.wait(timeout=10)
        except subprocess.TimeoutExpired:
            rec.kill()
            rec.wait()


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--out", required=True)
    p.add_argument("--hours", type=float, default=8.0)
    p.add_argument("--segment-s", type=int, default=60)
    p.add_argument("--pai-bus", default="pai-bus")
    p.add_argument("--min-free-mb", type=int, default=2048, help="no part is begun with less free than this")
    args = p.parse_args(argv)
    os.umask(0o077)
    out = out_dir(args.out)
    seg_dir = os.path.join(out, ".segments")
    if os.path.lexists(seg_dir):
        print("wake_windows: removing %s, left by a run that was stopped" % seg_dir, file=sys.stderr)
        shutil.rmtree(seg_dir)
    os.mkdir(seg_dir, 0o700)
    index = os.path.join(out, "windows.tsv")
    try:
        with os.fdopen(private_file(index), "w") as f:
            f.write("\t".join(HEAD) + "\n")
    except FileExistsError:
        pass
    parts = Parts(out, args.min_free_mb << 20)
    until = time.time() + args.hours * 3600
    pending = []  # [(dir, started_ms, recorder)], oldest first
    tail = []  # the last PRE_S of the segment cut last: the pre-roll of a hearing early in the next
    done_to_ms = None
    n = 0
    before = signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    try:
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
            # The oldest segment is cut once it and the next have ended (the next holds a window's tail) and
            # the journal has logged its lines' verdicts.
            while pending and pending[0][2].poll() is not None and (len(pending) == 1 and time.time() >= until
                                                                     or len(pending) > 1 and pending[1][2].poll() is not None):
                d, started, _ = pending.pop(0)
                to_ms = pending[0][1] if pending else time.time() * 1000 - (LINE_AFTER_S + JOURNAL_LAG_S) * 1000
                from_ms = started if done_to_ms is None else done_to_ms
                paths = [folder and os.path.join(folder, "mic2_audio.jsonl") for folder in (d, pending[0][0] if pending else None)]
                found = merged(tail, *[blocks(path) for path in paths if path and os.path.exists(path)])
                raw = journal(from_ms - LINE_AFTER_S * 1000, to_ms + (LINE_AFTER_S + JOURNAL_LAG_S) * 1000)
                rows = take(out, raw, found, from_ms, to_ms)
                if not parts.add(found, from_ms, to_ms):
                    until = min(until, time.time())  # the disk is low: record no more, and end as at the hours
                with open(index, "a") as f:
                    f.writelines("\t".join(r) + "\n" for r in rows)
                done_to_ms = to_ms
                tail = [b for b in found if to_ms - PRE_S * 1000 - 1000 <= b[0] <= to_ms + 1000]
                remove(d)
    finally:
        signal.signal(signal.SIGTERM, before)
        stop(pending)
        parts.close()
        shutil.rmtree(seg_dir, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
