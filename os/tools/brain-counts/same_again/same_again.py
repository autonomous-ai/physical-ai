#!/usr/bin/env python3
"""The same sound again and again at the same beat: how many lines are a machine's, and is a person ever taken for one?

    python3 -B same_again.py [--from HH:MM] FOLDER...   |   same_again.py --why UNTIL FOLDER...   |   same_again.py --test

FOLDER: mic2_audio, hearing_line and call_verdict, .jsonl or .jsonl.gz, as `pai-bus record` writes them. Needs numpy, as two-voices/ does. No model. Prints numbers and
clocks; no word and no sound.

Each line's sound, from 0.4 s before it began and for a second, is laid beside every sound that is remembered: the mean of those that went together, eight at most, forgotten
when nothing was like it for a minute. ALIKE says how much two have the same pitches at the same moments: 1 is the same, 0 nothing in common. A line is a machine's when it and
three before it went together and their sounds, not their lines, follow one beat. Where one in between is missing, or somebody else's, the beat goes on: up to four beats.

Where the two numbers come from: of 2,351 pairs of the same word said twice by the same person the most alike were 0.932; two tones of 413 and 618 Hz in a room at -50 dB
or quieter 0.953 at least. Free recordings of alarm clocks: 3 of 4 known; of dogs, knocks, coughs, laughter: 0 of 11.

The bars, written before any run: a beep's lines from the fourth on 95 of 100 · of lines for the lamp, and of those with three words or more, none.

The first run (29 Dec, 5:18): 69 of 761, missed. `--why`, over the first half of that hour, showed two faults of the script and none of the lamp's: the cut began 0.1 s before
the line, so many a beep had lost its beginning (0.4 s: 95 of 100 are alike to 0.93 and more), and the beat was taken from the lines, which begin up to 0.2 s late. Both are
mended, what is remembered takes the place of one other, and the bar is 0.90; chosen by that half and by people's words, and to be tried on the other half with `--from`.
`--why` looks at the lines before UNTIL (HH:MM) alone, so that what is chosen by it can be tried on the rest: where in its cut a sound begins and how long it is, with 0.1 s and with 0.4 s before the line; and how many are known when
each is held against one other, or against what is remembered of those that went together (their mean, at most eight), at four bars."""
import base64, datetime, gzip, json, os, sys, tempfile
import numpy as np

RATE, LONG, HOP = 16_000, 1024, 160
BANDS = slice(6, 256)  # 94 Hz to 4 kHz, 16 Hz apart
ALIKE, BEAT, BEFORE = 0.90, 0.05, 60.0
EARLY = 0.4  # s: a line is noticed late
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


def laid_on(memory, of):
    """How alike `of` is to what is remembered, and `of` laid where it fits that best."""
    best = -1.0, None
    for shift in range(-8, 9):
        a, b = max(shift, 0), max(-shift, 0)
        long = max(len(memory) + a, len(of) + b)
        x, y = np.zeros((long, of.shape[1])), np.zeros((long, of.shape[1]))
        x[a : a + len(memory)], y[b : b + len(of)] = memory, of
        placed, x, y = y[a : a + len(memory)], x - x.mean(), y - y.mean()
        how = float((x * y).sum() / np.sqrt((x * x).sum() * (y * y).sum() + 1e-9))
        if how > best[0]:
            best = how, placed.copy()
    return best


def by_memory(lines, bar):
    """Of each line (when, picture): the beat it follows, held against each sound that is remembered. One that nothing was like for a minute is forgotten."""
    known, beats, nearest = [], [], []
    for at, of in lines:
        known = [one for one in known if at - one["times"][-1] <= BEFORE]
        how, placed, best = max(((*laid_on(one["mean"], of), one) for one in known), key=lambda found: found[0], default=(0.0, None, None))
        nearest.append(how)
        if how < bar:
            known.append({"mean": of, "times": [at], "many": 1})
            beats.append(None)
            continue
        many = min(best["many"], 7)
        best["mean"], best["many"] = (best["mean"] * many + placed) / (many + 1), many + 1
        best["times"] = [*best["times"], at][-4:]
        beats.append(one_beat(best["times"]) if len(best["times"]) == 4 else None)
    return beats, nearest


def by_one(lines, bar):
    """[`machines`] at another bar."""
    global ALIKE
    was, ALIKE = ALIKE, bar
    try:
        return machines(lines)
    finally:
        ALIKE = was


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


def read(folder):
    """The sound, since when, of each line its name, when it began and how many words, which were for the lamp, and from the bus's clock to the wall's."""
    sound, begin = laid(folder)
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
    return sound, begin, sorted(((name, *one) for name, one in lines.items()), key=lambda one: one[1]), lamp, unix


def clock(at_us, unix):
    return datetime.datetime.fromtimestamp((at_us + unix) / 1e6, datetime.timezone(datetime.timedelta(hours=7))).strftime("%H:%M:%S")


def begins_at(piece):
    """When in `piece` the sound itself begins, in s: where it is first within 14 dB of its loudest."""
    loud = np.sqrt(np.convolve(piece**2, np.ones(160) / 160, "valid")[::80])
    return float(np.argmax(loud > loud.max() / 5)) * 80 / RATE


def why(until, *folders, say=print):
    fifths = lambda some, form: " ".join(form % q for q in np.quantile(some, (0.05, 0.25, 0.5, 0.75, 0.95)))
    for folder in folders:
        sound, begin, lines, lamp, unix = read(folder)
        if begin is None:
            say(f"{os.path.basename(folder)}: no mic2/audio")
            continue
        some = [one for one in lines if clock(one[1], unix) < until]
        say(f"\n{os.path.basename(folder.rstrip('/'))}: {len(some)} of {len(lines)} lines are before {until}")
        for before in (0.1, 0.4):
            cut, begins = [], []
            for name, at, words in some:
                since = int((at - begin) / 1e6 * RATE - before * RATE)
                piece = sound[max(0, since) : since + int((before + 1) * RATE)]
                if since >= 0 and len(piece) > LONG and piece.any():
                    cut.append((name, at / 1e6, picture(piece), words))
                    begins.append((begins_at(piece) - before) * 1000)
            if not cut:
                continue
            say(f"  {before} s before the line: the sound begins, ms from the line's begin, at 5 25 50 75 95 of 100: {fifths(begins, '%.0f')} | it lasts, ms: {fifths([len(one[2]) * 10 for one in cut], '%.0f')}")
            only = [(at, of) for _, at, of, _ in cut]
            for way, how in (("one other", by_one), ("what is remembered", by_memory)):
                for bar in (0.94, 0.9, 0.85, 0.8):
                    beats, nearest = how(only, bar)
                    ours = [n for n, beat in enumerate(beats) if beat]
                    wrong = sum(bool(lamp.get(cut[n][0])) or cut[n][3] >= 3 for n in ours)
                    say(f"    {way:18} at {bar:.2f}: a machine's {len(ours)} of {len(cut)}, of those for the lamp or of three words {wrong} | how alike {fifths(nearest, '%.2f')}")


def main(*folders, since="00:00", say=print):
    told = []
    for folder in folders:
        sound, begin, lines, lamp, unix = read(folder)
        if begin is None:
            say(f"{os.path.basename(folder)}: no mic2/audio")
            continue
        cut = []
        for name, at, words in lines:
            first = int((at - begin) / 1e6 * RATE - EARLY * RATE)
            piece = sound[max(0, first) : first + int((EARLY + 1) * RATE)]
            if clock(at, unix) >= since and first >= 0 and len(piece) > LONG and piece.any():
                cut.append((name, at / 1e6 - EARLY + begins_at(piece), picture(piece), words))
        beats, nearest = by_memory([(at, of) for _, at, of, _ in cut], ALIKE)
        ours = [n for n, beat in enumerate(beats) if beat]
        say(f"\n{os.path.basename(folder.rstrip('/'))}: {len(sound) / RATE / 60:.1f} min, {len(cut)} lines; a machine's by this: {len(ours)}")
        if not cut:
            continue
        say("  how alike a line is to what is remembered, at 5 25 50 75 95 of 100: " + " ".join(f"{q:.2f}" for q in np.quantile(nearest, (0.05, 0.25, 0.5, 0.75, 0.95))))
        if ours:
            say(f"  from {clock(cut[ours[0]][1] * 1e6, unix)} to {clock(cut[ours[-1]][1] * 1e6, unix)}, the beat in the middle {np.median([beats[n] for n in ours]):.2f} s; of the {ours[-1] - ours[0] + 1} lines from the first to the last of them {len(ours)}")
        groups = (("for the lamp", lambda one: lamp.get(one[0])), ("of three words or more", lambda one: one[3] >= 3), ("of one or two words", lambda one: 0 < one[3] < 3), ("without words", lambda one: not one[3]))
        for name, which in groups:
            those = [n for n, one in enumerate(cut) if which(one)]
            wrong = [n for n in those if beats[n]]
            clocks = ": " + ", ".join(clock(cut[n][1] * 1e6, unix) for n in wrong[:8]) if wrong and "words" not in name[:7] and name != "of one or two words" else ""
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
            rows.append((at, {"line": f"l{n}", "final": True, "start_us": int((at + rng.uniform(0, 0.2)) * 1e6) + 5_000_000, "words": words}))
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
        out.clear()
        why("23:59", folder, say=out.append)
        assert len(out) == 19 and "of three words 0" in out[-1], out
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:2] == ["--why"] and len(sys.argv) > 3:
        why(*sys.argv[2:])
    elif len(sys.argv) < 2 or sys.argv[1] == "--why":
        sys.exit(__doc__)
    elif sys.argv[1] == "--from":
        main(*sys.argv[3:], since=sys.argv[2])
    else:
        main(*sys.argv[1:])
