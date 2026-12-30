#!/usr/bin/env python3
"""The laptop team's pair for its name ("lamp", `yes`) beside today's ear, over the lamp's own voice, on the same sound (8221115607).

    python3 pair_over_its_voice.py PAIR_CHECK SHEET FOLDER RUNTIME NAME_REPLAY MODELS_DIR ECHO_DIR

PAIR_CHECK: `pai-name`'s example at 499fdbe4ed. SHEET: the sum of the folder's own list. The rest as in two_ears_with_a_margin.py, whose sounds and windows these are, `mic2/audio` alone: that is what a lamp's ear is given.
Files go in whole, and the marks stay as they come. Times are laid back by the second the example puts before each file.
  33 real calls   of the 42; the others weren't kept
  18 names        said over its voice, by a Mac
False: its own voice taken for its name, away from all that somebody played, only while it speaks; two within 2 s are one.
Bars, set on 30 December before this ran: 27 of 33 calls, at most 6 false in 62 minutes.
Prints numbers alone. They go on no page before the pair has been on a lamp."""
import csv, json, os, subprocess, sys, tempfile, wave
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf
from scipy.signal import resample_poly

CHECK, SHEET, FOLDER, RUNTIME, TOOL, MODELS, ECHO = sys.argv[1:8]
at = lambda *p: os.path.join(ECHO, *p)
hold = tempfile.TemporaryDirectory()


def sound_of(path):
    x, rate = sf.read(path, dtype="int16")
    return np.clip(resample_poly(x.astype(float), 16_000, rate) if rate != 16_000 else x, -32768, 32767).astype("<i2")


def today(name):
    path = os.path.join(hold.name, name + ".raw")
    sound[name].tofile(path)
    out = subprocess.run([TOOL, MODELS, "--scores", "--step-ms", "10", path], capture_output=True, text=True, check=True).stdout
    return [(float(r[2]), float(r[3])) for r in (row.split("\t") for row in out.splitlines()) if r[1] == "step"]


def pair(names):
    paths = {}
    for name in names:
        path = os.path.join(hold.name, name + ".wav")
        with wave.open(path, "wb") as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(16_000), w.writeframes(sound[name].tobytes())
        paths[path] = name
    out = subprocess.run([CHECK, FOLDER, RUNTIME, *paths], capture_output=True, text=True, env={**os.environ, "PAIR_SHEET": SHEET, "PAIR_THREADS": "1"})
    if out.returncode:
        raise SystemExit(out.stderr[-600:])
    heard = {name: [] for name in names}
    for file, when, word, first, second, score, verdict in (row.split("\t") for row in out.stdout.splitlines()):
        if word == "lamp":
            heard[paths[file]].append((float(when) - 1, float(score), verdict == "Yes"))
    return heard


sound, played, facts = {}, {}, {}
pieces = [json.loads(row) for row in open(at("calls-42/echo-calls/pieces.jsonl"))]
for p in pieces:
    sound[f"c{p['piece']}"] = sound_of(at(f"calls-42/echo-calls/{p['piece']}.audio.wav"))
for name in ("names", "alone"):
    d = f"sound-1227/sound1227-{name}/{name}"
    facts[name] = [(float(r["from_s"]), float(r["to_s"])) for r in csv.DictReader(open(at(d, "lines.csv")))]
    sound[name], played[name] = sound_of(at(d, "mic2_audio.flac")), sound_of(at(d, "played.flac"))
name = "t2-1315"
sound[name], played[name] = sound_of(at(name, "mic2-audio.flac")), sound_of(at(name, "played.flac"))
wall = float(sum(float(x) * k for x, k in zip(open(at(name, "clock.txt")).read().split("wall ")[1].split(":"), (3600, 60, 1))))
facts[name] = [((r["start"] + 7 * 3600) % 86400 - wall, (r["end"] + 7 * 3600) % 86400 - wall) for r in map(json.loads, open(at(name, "played-by-mac.jsonl")))]

long, calls = list(played), [n for n in sound if n not in played]
with ThreadPoolExecutor(6) as pool:
    T = dict(zip(sound, pool.map(today, sound)))
    P = {}
    for got in pool.map(pair, [[n] for n in long] + [calls[i::3] for i in range(3)]):
        P.update(got)

ears = {f"today, from {b}": {n: [t for t, v in rows if v >= b] for n, rows in T.items()} for b in (0.5, 0.9)}
ears["the pair"] = {n: [t for t, _, yes in rows if yes] for n, rows in P.items()}
over = facts["names"][:18]


def calls_heard(E, behind):
    return [any(p["begins_ms"] / 1000 - .2 <= t <= p["begins_ms"] / 1000 + behind for t in E[f"c{p['piece']}"]) for p in pieces]


def false(E, name):
    once = []
    for t in E[name]:
        if not (once and t - once[-1] < 2):
            once.append(t)
    loud = lambda t: np.abs(played[name][int(max(0, t - 1) * 16_000):int(t * 16_000)].astype(int)).max(initial=0) >= 200
    return sum(loud(t) and not any(a - .5 <= t <= b + 2.5 for a, b in facts[name]) for t in once)


def speaks(name):
    x = np.abs(played[name].astype(int)); n = len(x) // 16_000
    clear = [not any(a - .5 <= i <= b + 2.5 for a, b in facts[name]) for i in range(n)]
    return ((x[:n * 16_000].reshape(n, -1).max(1) >= 200) & clear).sum() / 60


minutes = sum(map(speaks, long))
print(f"{len(pieces)} calls, {len(over)} names, its own voice for {minutes:.1f} minutes\n\n| ear | calls within 1.6 s of their beginning | within 3 s | names | " + " | ".join(f"false, {n}" for n in long) + " | in 62 min |\n|---|---:|---:|---:|" + "---:|" * (len(long) + 1))
for ear, E in ears.items():
    wrong = [false(E, n) for n in long]
    names = sum(any(a - .2 <= t <= b + 1.6 for t in E["names"]) for a, b in over)
    print(f"| {ear} | {sum(calls_heard(E, 1.6))} | {sum(calls_heard(E, 3))} | {names} | " + " | ".join(map(str, wrong)) + f" | {sum(wrong) * 62 / minutes:.0f} |")
a, b = calls_heard(ears["today, from 0.9"], 3), calls_heard(ears["the pair"], 3)
print(f"\ncalls, today from 0.9 against the pair: both {sum(x and y for x, y in zip(a, b))}, only today {sum(x and not y for x, y in zip(a, b))}, only the pair {sum(y and not x for x, y in zip(a, b))}, neither {sum(not x and not y for x, y in zip(a, b))}")
asked = [[s for t, s, _ in P[f"c{p['piece']}"]] for p in pieces]
quiet = [any(a - .2 <= t <= b + 1.6 for t in ears["the pair"]["names"]) for a, b in facts["names"][18:]]
print("control, names said while it keeps still, heard by the pair:", sum(quiet), "of", len(quiet))
print("of the calls the pair missed, asked about at all:", sum(bool(s) for s, y in zip(asked, b) if not y), "of", len(b) - sum(b))
