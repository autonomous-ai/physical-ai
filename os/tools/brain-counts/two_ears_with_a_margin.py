#!/usr/bin/env python3
"""The lamp's name over its own voice: does a second ear on `mic2/over_voice`, held against the sound the lamp is playing, reach the bar (Seventh's way, banana's shape, #13196, 8211428580)?

    python3 two_ears_with_a_margin.py NAME_REPLAY MODELS_DIR ECHO_DIR

NAME_REPLAY: `pai-name`'s example at `8aaa132eab`. MODELS_DIR: the lamp's three files, name.onnx d09ea533d033a688 (the one in the repo is another). ECHO_DIR: recordings of the test lamp of 26 and 27 December; they stay on their Mac.
Three sounds go through the same ear, each with a state of its own: `mic2/audio` as today, `mic2/over_voice`, and what the speaker played. The second counts from BAR on, and with the margin only 0.3 above the highest the ear gives the played sound within 0.4 s, the echo's 0.16 s taken off.
Calls: a piece counts as heard from 0.2 s before the call begins to 1.6 s after it.
  33 real calls      over its voice, two sounds each. What was played isn't kept with them: so without the margin alone, and as a margin only takes away, that's the most the way can reach.
  17 names           said over its voice, all three sounds (sound1227-names)
False: hearings in stretches with its own voice, all three sounds, away from every line somebody played. A second hearing within 2 s is the same one. Only while it speaks: something was played in the second before.
The bar, set on 27 December and by banana before this: 34 of 42 calls, at most 6 false in 62 minutes."""
import base64, collections, csv, json, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf
from scipy.signal import resample_poly

TOOL, MODELS, ECHO = sys.argv[1:4]
BARS, MARGIN, NEAR, ECHO_S = (0.6, 0.8, 0.9), 0.3, 0.4, 0.16
hold = tempfile.TemporaryDirectory()
at = lambda *p: os.path.join(ECHO, *p)


def scores(job):
    """(time, score) at each step."""
    name, sound = job
    path = os.path.join(hold.name, name + ".raw")
    np.asarray(sound, "<i2").tofile(path)
    out = subprocess.run([TOOL, MODELS, "--scores", "--step-ms", "10", path], capture_output=True, text=True, check=True).stdout
    os.remove(path)
    rows = [row.split("\t") for row in out.splitlines()]
    return np.array([(float(r[2]), float(r[3])) for r in rows if r[1] == "step"])


def slow(x, rate):
    x = np.asarray(x, float)
    return np.clip(resample_poly(x, 16_000, rate) if rate != 16_000 else x, -32768, 32767).astype("<i2")


def wav(path):
    x, rate = sf.read(path, dtype="int16")
    return slow(x, rate)


def topics(folder):
    """A bus record: the two microphone sounds end to end, the played pieces laid by their own times on the same clock, from their ids' levels only if the sound itself is kept."""
    out = {}
    for name in ("mic2_audio", "mic2_over_voice"):
        parts, first = [], None
        for row in open(at(folder, name + ".jsonl")):
            row = json.loads(row)
            if "payload_b64" in row:
                head, _, pcm = base64.b64decode(row["payload_b64"]).partition(b"\n")
                first = first or row["header"]["at_us"]
                parts.append(np.frombuffer(pcm, "<i2"))
        out[name] = np.concatenate(parts)
    return out, first


def spans(folder_lines):
    return [(a - 0.5, b + 2.5) for a, b in folder_lines]


work, facts = [], {}
pieces = [json.loads(row) for row in open(at("calls-42/echo-calls/pieces.jsonl"))]
for p in pieces:
    for s in ("audio", "over_voice"):
        work.append((f"c{p['piece']}.{s}", wav(at(f"calls-42/echo-calls/{p['piece']}.{s}.wav"))))
for name in ("names", "alone"):
    d = f"sound-1227/sound1227-{name}/{name}"
    lines = list(csv.DictReader(open(at(d, "lines.csv"))))
    facts[name] = [(float(r["from_s"]), float(r["to_s"])) for r in lines]
    for s, f in (("audio", "mic2_audio"), ("over_voice", "mic2_over_voice"), ("played", "played")):
        work.append((f"{name}.{s}", wav(at(d, f + ".flac"))))
for name in ("t2-1231", "t2-1315"):
    for s, f in (("audio", "mic2-audio"), ("over_voice", "mic2-over_voice"), ("played", "played")):
        work.append((f"{name}.{s}", wav(at(name, f + ".flac"))))
    try:
        wall = float(sum(float(x) * k for x, k in zip(open(at(name, "clock.txt")).read().split("wall ")[1].split(":"), (3600, 60, 1))))
        facts[name] = [((r["start"] + 7 * 3600) % 86400 - wall, (r["end"] + 7 * 3600) % 86400 - wall) for r in map(json.loads, open(at(name, "played-by-mac.jsonl")))]
    except FileNotFoundError:
        facts[name] = []
sound = dict(work)
with ThreadPoolExecutor(6) as pool:
    S = dict(zip((n for n, _ in work), pool.map(scores, work)))


def best(rows, a, b):
    got = rows[(rows[:, 0] >= a) & (rows[:, 0] <= b)]
    return got[:, 1].max() if len(got) else 0.0


print("33 real calls over its voice (all the way to 42 are the ones not kept)")
A = np.array([best(S[f"c{p['piece']}.audio"], p["begins_ms"] / 1000 - .2, p["begins_ms"] / 1000 + 1.6) for p in pieces])
O = np.array([best(S[f"c{p['piece']}.over_voice"], p["begins_ms"] / 1000 - .2, p["begins_ms"] / 1000 + 1.6) for p in pieces])
for today in (0.5, 0.9):
    print(f"  today from {today}: {(A >= today).sum()};", "with the second ear, no margin, from " + ", ".join(f"{b}: {((A >= today) | (O >= b)).sum()}" for b in BARS))
print("  the record's own score of the same sound, against mine:", [(p["name_score_over_voice_sound"], round(float(o), 2)) for p, o in zip(pieces[:6], O)])


def second(name, bar, margin):
    """When the second ear hears its name, once each."""
    out = []
    for t, v in S[name + ".over_voice"]:
        if v < bar or (out and t - out[-1] < 2):
            continue
        play = sound[name + ".played"][int(max(0, t - 1 - ECHO_S) * 16_000):int(t * 16_000)]
        if not len(play) or np.abs(play.astype(int)).max() < 200:
            continue
        if margin and v < best(S[name + ".played"], t - ECHO_S - NEAR, t - ECHO_S + NEAR) + MARGIN:
            continue
        out.append(float(t))
    return out


def first(name, bar):
    out = []
    for t, v in S[name + ".audio"]:
        if v >= bar and not (out and t - out[-1] < 2):
            out.append(float(t))
    return out


over = [(a, b) for a, b in facts["names"][:18]]
hit = lambda heard, lines: sum(any(a - .2 <= t <= b + 1.2 for t in heard) for a, b in lines)
print(f"\n{len(over)} names over its voice, all three sounds: today from 0.5 {hit(first('names', .5), over)}, from 0.9 {hit(first('names', .9), over)}")
print("\n| from | margin | names of %d | " % len(over) + " | ".join(f"false, {n}" for n in ("alone", "t2-1231", "t2-1315", "names")) + " | minutes it spoke | in 62 min |\n|---|---|---:|" + "---:|" * 6)
def speaks(name):
    x = np.abs(sound[name + ".played"].astype(int)); n = len(x) // 16_000
    level = x[:n * 16_000].reshape(n, -1).max(1) >= 200
    clear = np.array([not any(a <= i <= b for a, b in spans(facts[name])) for i in range(n)])
    return (level & clear).sum() / 60
minutes = sum(speaks(n) for n in ("alone", "t2-1231", "t2-1315", "names"))
for how in ("today 0.5", "today 0.9", *((b, m) for b in BARS for m in (False, True))):
    row = []
    for n in ("alone", "t2-1231", "t2-1315", "names"):
        heard = first(n, float(how.split()[1])) if isinstance(how, str) else second(n, *how)
        play = sound[n + ".played"]
        row.append(sum(not any(a <= t <= b for a, b in spans(facts[n])) and np.abs(play[int(max(0, t - 1) * 16_000):int(t * 16_000)].astype(int)).max(initial=0) >= 200 for t in heard))
    names = "" if isinstance(how, str) else hit(second("names", *how), over)
    print(f"| {how if isinstance(how, str) else how[0]} | {'' if isinstance(how, str) else ('0.3' if how[1] else 'none')} | {names} | " + " | ".join(map(str, row)) + f" | {minutes:.1f} | {sum(row) * 62 / minutes:.0f} |")
print("\nhow sure the ear is of the played sound itself, highest:", {n: round(float(S[n + '.played'][:, 1].max()), 2) for n in ("alone", "t2-1231", "t2-1315", "names")})
