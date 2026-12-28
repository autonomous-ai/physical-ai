#!/usr/bin/env python3
"""The same sound again and again at the same beat: how many lines are a machine's, and is a person ever taken for one?

    python3 -B same_again.py FOLDER...   |   same_again.py --test

FOLDER: mic2_audio, hearing_line and call_verdict, .jsonl or .jsonl.gz, as `pai-bus record` writes them. Needs numpy, as two-voices/ does. No model. Prints numbers and
clocks; no word and no sound.

Each line's sound, from when it began and a second long at most, is laid beside those of the minute before it. ALIKE says how much two have the same pitches at the same
moments: 1 is the same, 0 nothing in common. A line is a machine's when it and three before it are alike and their times fit one beat. Where a line in between is missing,
or somebody else's, the beat goes on: an interval may be up to four beats.

Where the two numbers come from: of 2,351 pairs of the same word said twice by the same person the most alike were 0.932; two tones of 413 and 618 Hz in a room at -50 dB
or quieter 0.953 at least. Free recordings of alarm clocks: 3 of 4 known; of dogs, knocks, coughs, laughter: 0 of 11.

The bars, written before any run: a beep's lines from the fourth on 95 of 100 · of lines for the lamp, and of those with three words or more, none."""
import base64, collections, datetime, gzip, json, os, sys, tempfile
import numpy as np

RATE, LONG, HOP = 16_000, 1024, 160
BANDS = slice(6, 256)  # 94 Hz to 4 kHz, 16 Hz apart
ALIKE, BEAT, BEFORE = 0.94, 0.05, 60.0
WINDOW = np.hanning(LONG)


def messages(folder, name):
    for path in (f"{folder}/{name}.jsonl", f"{folder}/{name}.jsonl.gz"):
        if os.path.exists(path):
            with (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
                for line in lines:
                    message = json.loads(line)
                    if "header" in message:
                        yield message["header"], base64.b64decode(message["payload_b64"])
            return


def picture(sound):
    """Its pitches over time, in dB over 30 under the loudest, from its begin to its end."""
    sound = np.pad(sound, (0, max(0, LONG + 3 * HOP - len(sound))))
    frames = np.stack([sound[at : at + LONG] * WINDOW for at in range(0, len(sound) - LONG + 1, HOP)])
    loud = 10 * np.log10(np.abs(np.fft.rfft(frames, axis=1))[:, BANDS] ** 2 + 1e-9)
    top = loud.max()
    on = np.flatnonzero(loud.max(1) > top - 15)
    return np.maximum(loud[on[0] : on[-1] + 1][:100] - top, -30) + 30


def alike(one, other):
    """The best of all shifts of up to 50 ms; what only one of them has counts against it."""
    best = 0.0
    for shift in range(-5, 6):
        a, b = max(shift, 0), max(-shift, 0)
        long = max(len(one) + a, len(other) + b)
        x, y = np.zeros((long, one.shape[1])), np.zeros((long, one.shape[1]))
        x[a : a + len(one)], y[b : b + len(other)] = one, other
        x, y = x - x.mean(), y - y.mean()
        best = max(best, float((x * y).sum() / np.sqrt((x * x).sum() * (y * y).sum() + 1e-9)))
    return best


def one_beat(times):
    """Do these four follow one beat? Its length in seconds, or nothing."""
    gaps = np.diff(times)
    beat = gaps.min()
    many = np.round(gaps / beat)
    if beat < 0.1 or many.max() > 4:
        return None
    beat = gaps.sum() / many.sum()
    return beat if np.abs(gaps - many * beat).max() <= BEAT * beat else None


def machines(lines):
    """Of each line (when, picture): the beat it follows, or None. And how alike each is to the most alike before it."""
    beats, nearest = [], []
    for n, (at, of) in enumerate(lines):
        same, most = [], 0.0
        for when, before in reversed(lines[:n]):
            if at - when > BEFORE:
                break
            how = alike(of, before)
            most = max(most, how)
            if how >= ALIKE:
                same.append(when)
                if len(same) == 3:
                    break
        beats.append(one_beat([*reversed(same), at]) if len(same) == 3 else None)
        nearest.append(most)
    return beats, nearest


def laid(folder):
    """The head's microphone in one piece, quiet where some is missing, and since when, in us."""
    parts, begin, last = [], None, None
    for header, payload in messages(folder, "mic2_audio"):
        at = header["at_us"]
        begin = at if begin is None else begin
        if last is not None and at - last > 50_000:
            parts.append(bytes(640 * max(0, round((at - last) / 20_000) - 1)))
        last = at
        parts.append(payload.partition(b"\n")[2])
    return np.frombuffer(b"".join(parts), "<i2").astype(np.float32) / 32768, begin


def main(*folders, say=print):
    told = []
    for folder in folders:
        sound, begin = laid(folder)
        if begin is None:
            say(f"{os.path.basename(folder)}: no mic2/audio")
            continue
        lines, lamp, unix = {}, {}, 0
        for header, payload in messages(folder, "hearing_line"):
            line = json.loads(payload)
            unix = header["at_unix_ms"] * 1000 - header["at_us"]
            if line.get("final") and line.get("start_us") and line["line"] not in lines:
                lines[line["line"]] = line["start_us"], len((line.get("words") or "").split())
        for _, payload in messages(folder, "call_verdict"):
            verdict = json.loads(payload)
            if verdict.get("settled"):
                lamp[verdict["line"]] = bool((verdict.get("called") or {}).get("open"))
        cut = []
        for name, (at, words) in sorted(lines.items(), key=lambda one: one[1][0]):
            # 0.1 s before it: a line is noticed a little late.
            since = int((at - begin) / 1e6 * RATE)
            piece = sound[max(0, since - RATE // 10) : since + RATE]
            if since >= 0 and len(piece) > LONG and piece.any():
                cut.append((name, at / 1e6, picture(piece), words))
        beats, nearest = machines([(at, of) for _, at, of, _ in cut])
        clock = lambda at: datetime.datetime.fromtimestamp((at * 1e6 + unix) / 1e6, datetime.timezone(datetime.timedelta(hours=7))).strftime("%H:%M:%S")
        ours = [n for n, beat in enumerate(beats) if beat]
        say(f"\n{os.path.basename(folder.rstrip('/'))}: {len(sound) / RATE / 60:.1f} min, {len(cut)} lines; a machine's by this: {len(ours)}")
        if not cut:
            continue
        say("  how alike a line is to the likest of the minute before, at 5 25 50 75 95 of 100: " + " ".join(f"{q:.2f}" for q in np.quantile(nearest, (0.05, 0.25, 0.5, 0.75, 0.95))))
        if ours:
            say(f"  from {clock(cut[ours[0]][1])} to {clock(cut[ours[-1]][1])}, the beat in the middle {np.median([beats[n] for n in ours]):.2f} s; of the {ours[-1] - ours[0] + 1} lines from the first to the last of them {len(ours)}")
        groups = (("for the lamp", lambda one: lamp.get(one[0])), ("of three words or more", lambda one: one[3] >= 3), ("of one or two words", lambda one: 0 < one[3] < 3), ("without words", lambda one: not one[3]))
        for name, which in groups:
            those = [n for n, one in enumerate(cut) if which(one)]
            wrong = [n for n in those if beats[n]]
            clocks = ": " + ", ".join(clock(cut[n][1]) for n in wrong[:8]) if wrong and "words" not in name[:7] and name != "of one or two words" else ""
            say(f"  lines {name}: {len(those)}, a machine's by this: {len(wrong)}{clocks}")
        told.append((len(cut), len(ours)))
    return told


def test():
    rng = np.random.default_rng(1)
    turns = lambda hz, long: np.sin(2 * np.pi * np.cumsum(np.broadcast_to(hz, long)) / RATE)
    def beep():
        long = int(RATE * 0.2)
        return 0.04 * turns(413, long) + 0.024 * turns(618, long)
    def voice():
        long = int(RATE * rng.uniform(0.3, 0.6))
        pitch = rng.uniform(100, 220) * (1 + rng.uniform(-0.2, 0.2) * np.linspace(0, 1, long))
        return 0.02 * sum(turns(pitch * k, long) * rng.uniform(0.2, 1) for k in range(1, 9))
    with tempfile.TemporaryDirectory() as folder:
        sound, rows, verdicts = 0.0005 * rng.standard_normal(RATE * 120), [], []
        # Forty beeps each 2.7 s, but for two that nobody noticed; a person between them; and the same word four times at no beat.
        events = [(1 + 2.7 * n, beep(), "beep") for n in range(40) if n not in (9, 22)] + [(2.2 + 2.7 * n + rng.uniform(0, 0.5), voice(), "a voice said this") for n in range(3, 40, 7)]
        again = voice()
        events += [(at, again, "again") for at in (110.0, 111.1, 113.4, 115.2)]
        for n, (at, what, words) in enumerate(sorted(events, key=lambda one: one[0])):
            sound[int(at * RATE) : int(at * RATE) + len(what)] += what
            rows.append((at, {"line": f"l{n}", "final": True, "start_us": int(at * 1e6) + 5_000_000, "words": words}))
            verdicts.append((at, {"line": f"l{n}", "settled": True, "called": {"open": words != "beep"}}))
        def put(name, some):
            with gzip.open(f"{folder}/{name}.jsonl.gz", "wt") as file:
                for at, payload in some:
                    file.write(json.dumps({"header": {"at_us": int(at * 1e6) + 5_000_000, "at_unix_ms": 1_798_500_000_000 + int(at * 1000)}, "payload_b64": base64.b64encode(payload).decode()}) + "\n")
        pcm = (np.clip(sound, -1, 1) * 32767).astype("<i2")
        put("mic2_audio", ((n * 0.02, b"{}\n" + pcm[n * 320 : n * 320 + 320].tobytes()) for n in range(len(pcm) // 320)))
        put("hearing_line", ((at + 1, json.dumps(row).encode()) for at, row in rows)), put("call_verdict", ((at + 1, json.dumps(row).encode()) for at, row in verdicts))
        out = []
        told = main(folder, say=out.append)
        assert told == [(48, 35)], (told, out)
        assert any("for the lamp: 10, a machine's by this: 0" in line for line in out), out
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2:
        sys.exit(__doc__)
    else:
        main(*sys.argv[1:])
