#!/usr/bin/env python3
"""The ear for the lamp's name by recordings: a hundred calls laid at known seconds into free meeting and film sound, no lamp needed.

    calls_mixed.py make OUT --ami DIR --words DIR --film WAV    the backgrounds, the calls and where each lies (macOS, `say` into a file; nothing is played)
    calls_mixed.py ear OUT MODELS [--jobs 8]                          MODELS: melspectrogram.onnx, embedding_model.onnx, name.onnx, as on the lamp
                                                                     NOT models/name/name.onnx of this repository (f376e964…): the lamp has another, d09ea533…. `ear` prints the sum of the one it used
    calls_mixed.py pair OUT FOLDER PAIR_FILES.py [--jobs 8]           the laptop team's pair, by pair_files.py
    calls_mixed.py tell OUT RESULT.json

Each call is heard alone, and at 10, 5 and 0 dB over the talk around it (loudness of speech against speech), the same call at the same second each time.
False calls: the same sound without any call, whole. Sound: AMI meetings (CC BY 4.0), far microphone, real people; His Girl Friday (1940, public domain).
The calls are computer voices with the room of the test lamp, worked out by `real_room.py` (`--room`), or else a made-up echo (`--echo`): the numbers hang on it, so take the real one. Half run straight on into the question, half pause behind the name.
As the lamp: eight grids 10 ms apart, the best of each 80 ms; 0.9 is sure, 0.5 a first sign. Late: from the end of "Lamp" to that step; the lamp's own working time comes on top.

BARS, written before any run (31 Dec 2026, 8:05): sure of 90 in 100 at 10 dB, in the meetings and in the film; nine in ten of those within 0.5 s; at most one sure false call an hour in each."""
import sys, os, json, wave, subprocess, random, argparse, collections, time, concurrent.futures as cf
import numpy as np
RATE, STEP, CHUNK, WINDOW, LEVEL = 16000, 1280, 1760, 32480, -15.8
VOICES = ["Samantha", "Daniel", "Karen", "Moira", "Tessa", "Rishi", "Reed (English (US))", "Flo (English (UK))", "Sandy (English (US))", "Rocko (English (UK))"]
CALLS = ["Hey Lamp", "Hey Lamp", "Hey Lamp", "Hey Lamp", "Hey Lamp", "Hi Lamp", "Hi Lamp", "Hello Lamp", "Hello Lamp", "Good morning Lamp"]
ASKS = ["what time is it?", "how are you today?", "can you turn on the light?", "tell me a story.", "what is the weather tomorrow?", "set a timer for ten minutes.", "what can you see?", "how old is the moon?", "are you there?", "please look at me."]
LOUD = ("alone", 10, 5, 0)

def pcm(path):
    with wave.open(path) as w: assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (RATE, 1, 2), path; return np.frombuffer(w.readframes(10 ** 9), "<i2").astype(np.float32)
def put(path, x):
    with wave.open(path, "wb") as w: w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(np.clip(x, -32768, 32767).astype("<i2").tobytes())
def level(x):
    """dB of the speech in it: the tenths of a second over a twentieth of the loudest"""
    e = np.sqrt((x[:len(x) // 1600 * 1600].reshape(-1, 1600) ** 2).mean(1)); return 20 * np.log10(np.sqrt((e[e > e.max() * .05] ** 2).mean()) + 1e-9) - 90.3
def even(x):
    """as loud all along as the lamp's ear is given it, 150 s at a time"""
    N = 150 * RATE; return np.concatenate([x[i:i + N] * 10 ** ((LEVEL - level(x[i:i + N + 2 * RATE])) / 20) for i in range(0, len(x), N) if len(x) - i > RATE])
def spoken(folder, meeting):
    """[(from, to)] of every word of every person in it, by AMI's own words/*.xml"""
    import glob, xml.etree.ElementTree as X
    return [(float(w.get("starttime")), float(w.get("endtime"))) for f in glob.glob(f"{folder}/{meeting}.*.words.xml") for w in X.parse(f).getroot() if w.tag == "w" and w.get("starttime") and w.get("endtime") and w.get("punc") != "true"]
def say(voice, text, path):
    subprocess.run(["say", "-v", voice, "-o", path, "--data-format=LEI16@16000", text], check=True); return pcm(path)
def name_ends(x):
    """where the made pause of 0.6 s behind the name begins"""
    n = 80; e = np.abs(x[:len(x) // n * n].reshape(-1, n)).max(1) > 200; on = np.flatnonzero(e); gaps = [(int(b - a), int(a)) for a, b in zip(on, on[1:]) if (b - a) * n > .4 * RATE]
    return (max(gaps)[1] + 1) * n if gaps else None

def make(a):
    os.makedirs(a.out, exist_ok=True); r = random.Random(1231); g = np.random.default_rng(1231); places = []
    for m in sorted(f[:-4] for f in os.listdir(a.ami) if f.endswith(".wav")):
        x = even(pcm(f"{a.ami}/{m}.wav")); put(f"{a.out}/{m}.wav", x); T = np.zeros(len(x) // 1600 + 1, bool)
        for s, e in spoken(a.words, m): T[int(s * 10):int(e * 10) + 1] = True
        end = len(x) / RATE; seconds = np.arange(10, end - 12, 1.0)
        over = [s for s in seconds if T[int(s * 10):int(s * 10) + 25].mean() > .8]; gap = [s for s in seconds if not T[int(s * 10) - 5:int(s * 10) + 15].any()]
        for kind, S, n in (("over their talk", over, 9), ("in a gap", gap, 9)):
            took = []
            for s in r.sample(S, len(S)):
                if len(took) < n and all(abs(s - t) > 12 for t in took): took.append(s)
            places += [{"on": m, "kind": kind, "at": s} for s in took]
        print(m, round(end / 60, 1), "min; talk over", round(100 * T.mean()), "% of it; places", len(over), len(gap))
    r.shuffle(places); meet = [p for p in places if p["kind"] == "over their talk"][:25] + [p for p in places if p["kind"] == "in a gap"][:25]
    x = even(pcm(a.film)); put(f"{a.out}/film.wav", x); end = int(len(x) / RATE); took = r.sample(range(60, end - 30, 13), 50); P = meet + [{"on": "film", "kind": "a film", "at": float(t)} for t in took]
    print("film", round(end / 60, 1), "min"); calls = [(v, i) for v in VOICES for i in range(10)]; r.shuffle(calls)
    by = collections.defaultdict(list); [by[i % 2].append(c) for i, c in enumerate(sorted(calls, key=lambda c: (c[1], c[0])))]; r.shuffle(by[0]); r.shuffle(by[1]); order = by[0] + by[1]   # each voice and wording alike in meetings and film
    echo = g.standard_normal(int(.4 * RATE)) * 10 ** (-3 * np.arange(int(.4 * RATE)) / (.4 * RATE)); echo[:32] = 0; echo *= 10 ** (-a.echo / 20) / np.sqrt((echo ** 2).sum()); echo[0] = 1.0; echo = np.load(a.room) if a.room else echo
    for k, (p, (v, i)) in enumerate(zip(P, order)):
        t = f"{a.out}/t.wav"; y = say(v, f"{CALLS[i]}, [[slnc 600]] {ASKS[i]}", t); z = name_ends(y); assert z, (v, i); b = int(np.flatnonzero(np.abs(y) > 200)[0]); on = i % 2 == 0
        if on:  # straight on: cut down to a breath of 60 ms, the name's sound is the same
            rest = np.flatnonzero(np.abs(y[z + 1600:]) > 200)[0] + z + 1600; y = np.concatenate([y[:z + 960], y[rest:]])
        y = np.convolve(y[b:], echo)[80 * bool(a.room):][:len(y) - b + 4000]; put(f"{a.out}/c{k}.wav", y * 10 ** ((LEVEL - level(y)) / 20))
        p.update(n=k, voice=v, call=CALLS[i], on_and_on=on, ends=(z - b) / RATE)
    os.remove(f"{a.out}/t.wav"); json.dump(P, open(f"{a.out}/places.json", "w")); print(len(P), "calls")

def piece(out, p, loud, before=5.0):
    """the call and what's around it, from `before` seconds ahead of it; the call itself always equally loud"""
    y = pcm(f"{out}/c{p['n']}.wav"); w = int(before * RATE); n = w + len(y) + 2 * RATE
    if loud == "alone": x = np.random.default_rng(p["n"]).standard_normal(n).astype(np.float32) * 8
    else: s = int(p["at"] * RATE) - w; x = pcm(f"{out}/{p['on']}.wav")[s:s + n] * 10 ** (-loud / 20); x = np.pad(x, (0, n - len(x)))
    x[w:w + len(y)] += y; return np.clip(x, -32768, 32767)

E = None
def begin(folder):
    global E; import onnxruntime as o; os.nice(15); o.set_default_logger_severity(3); q = o.SessionOptions(); q.intra_op_num_threads = q.inter_op_num_threads = 1
    E = [o.InferenceSession(f"{folder}/{f}.onnx", q, providers=["CPUExecutionProvider"]) for f in ("melspectrogram", "embedding_model", "name")]
def ask(s, x, each):
    n = s.get_inputs()[0].name
    try: return np.concatenate([s.run(None, {n: x[i:i + each]})[0] for i in range(0, len(x), each)])
    except Exception: return np.concatenate([s.run(None, {n: x[i:i + 1]})[0] for i in range(len(x))])
def scores(x):
    """[(second from the piece's begin, score)] for each grid's step, best of eight told at the step of 80 ms behind it"""
    x = np.concatenate([np.zeros(WINDOW - STEP, np.float32), x.astype(np.float32)]); best = collections.defaultdict(float)
    for off in range(0, STEP, 160):
        h = x[off:]; n = (len(h) - CHUNK) // STEP + 1; c = np.lib.stride_tricks.sliding_window_view(h, CHUNK)[::STEP][:n]
        f = np.concatenate([E[0].run(None, {E[0].get_inputs()[0].name: r[None]})[0].reshape(8, 32) for r in c]) / 10 + 2
        w = np.lib.stride_tricks.sliding_window_view(f, 76, axis=0)[::8].transpose(0, 2, 1)[..., None].astype(np.float32); e = ask(E[1], np.ascontiguousarray(w), 64).reshape(-1, 96)
        s = np.lib.stride_tricks.sliding_window_view(e, 16, axis=0).transpose(0, 2, 1); v = ask(E[2], np.ascontiguousarray(s), 64).reshape(-1)
        for i, q in enumerate(v):
            end = off + (i + 24) * STEP + CHUNK - (WINDOW - STEP); best[-(-end // STEP)] = max(best[-(-end // STEP)], float(q))
    return [(k * .08, v) for k, v in sorted(best.items())]
def hearings(S, least=.5):
    """as `Telling`: over once 0.32 s stayed nearer to the least than to its best. [(first sign, first sure or None, best)]"""
    out, cur, high = [], None, 0
    for t, v in S:
        if cur is None:
            if v >= least: cur = [t, t if v >= .9 else None, v]; high = t
        else:
            cur[2] = max(cur[2], v)
            if v >= .9 and cur[1] is None: cur[1] = t
            if v >= (least + cur[2]) / 2: high = t
            if t - high >= .32: out.append(cur); cur = None
    return out + ([cur] if cur else [])
def one(j):
    if j[0] == "call": out, p, loud = j[1:]; return ["call", p["n"], str(loud)], hearings(scores(piece(out, p, loud))), 0
    out, on, s, n = j[1:]; x = pcm(f"{out}/{on}.wav")[max(0, s - WINDOW):s + n]; back = min(s, WINDOW)
    return ["none", on, s], [[h[0] - back / RATE + s / RATE, h[1] and h[1] - back / RATE + s / RATE, h[2]] for h in hearings(scores(x)) if h[0] > back / RATE], 0
def grounds(out): return sorted(f[:-4] for f in os.listdir(out) if f.endswith(".wav") and not (f[0] == "c" and f[1:-4].isdigit()))
def ear(a):
    import hashlib; print("name.onnx", hashlib.sha256(open(f"{a.models}/name.onnx", "rb").read()).hexdigest())
    P = json.load(open(f"{a.out}/places.json")); J = [("call", a.out, p, l) for p in P for l in LOUD]; hours = {}
    for on in grounds(a.out): n = len(pcm(f"{a.out}/{on}.wav")); hours[on] = n / RATE / 3600; J += [("none", a.out, on, s, 60 * RATE) for s in range(0, n, 60 * RATE) if not a.none]
    t = time.time(); R = []
    with cf.ProcessPoolExecutor(a.jobs, initializer=begin, initargs=(a.models,)) as e: R = list(e.map(one, J, chunksize=4))
    json.dump({"hours": hours, "calls": [[k[1], k[2], [[h[0] - 5, h[1] and h[1] - 5, h[2]] for h in H]] for k, H, _ in R if k[0] == "call"], "none": json.load(open(a.none))["none"] if a.none else [[k[1], *h] for k, H, _ in R if k[0] == "none" for h in H]}, open(a.result, "w")); print(len(J), "pieces in", round(time.time() - t), "s")
def begin_pair(folder, script):
    global E; import importlib.util; os.nice(15); sys.path.insert(0, ""); argv, sys.argv = sys.argv, ["x", "a", "b"]; s = importlib.util.spec_from_file_location("pf", script); m = importlib.util.module_from_spec(s); s.loader.exec_module(m); sys.argv = argv; E = m.Pair(folder)
def one_pair(j):
    f = lambda x: [[t - 1, t - 1 if y else None, v] for t, v, y in E.file(x) if v >= .3]
    if j[0] == "call": out, p, loud = j[1:]; return ["call", p["n"], str(loud)], f(piece(out, p, loud)), 0
    out, on, s, n = j[1:]; back = min(s, 5 * RATE); return ["none", on, s], [[h[0] - back / RATE + s / RATE, h[1] and h[1] - back / RATE + s / RATE, h[2]] for h in f(pcm(f"{out}/{on}.wav")[s - back:s + n]) if back / RATE < h[0] <= (back + n) / RATE], 0
def pair(a):
    P = json.load(open(f"{a.out}/places.json")); J = [("call", a.out, p, l) for p in P for l in LOUD]; hours = {}
    for on in grounds(a.out): n = len(pcm(f"{a.out}/{on}.wav")); hours[on] = n / RATE / 3600; J += [("none", a.out, on, s, 60 * RATE) for s in range(0, n, 60 * RATE) if not a.none]
    t = time.time()
    with cf.ProcessPoolExecutor(a.jobs, initializer=begin_pair, initargs=(a.models, a.script)) as e: R = list(e.map(one_pair, J, chunksize=2))
    json.dump({"hours": hours, "calls": [[k[1], k[2], [[h[0] - 5, h[1] and h[1] - 5, h[2]] for h in H]] for k, H, _ in R if k[0] == "call"], "none": json.load(open(a.none))["none"] if a.none else [[k[1], *h] for k, H, _ in R if k[0] == "none" for h in H]}, open(a.result, "w")); print(len(J), "pieces in", round(time.time() - t), "s")
def tell(a):
    P = {p["n"]: p for p in json.load(open(f"{a.out}/places.json"))}; R = json.load(open(a.result)); G = collections.defaultdict(dict)
    for n, loud, H in R["calls"]:
        e = P[n]["ends"]; near = [h for h in H if e - .6 <= h[0] <= e + 1.5]; sure = [h[1] - e for h in near if h[1] is not None]
        G[loud][n] = (max((h[2] for h in near), default=0), min(sure) if sure else None, any(h[1] is not None and not e - .6 <= h[0] <= e + 1.5 for h in H))
    def row(name, N):
        c = []
        for l in map(str, LOUD): s = sorted(G[l][n][1] for n in N if G[l][n][1] is not None); c.append(f"{len(s)}" + (f" · {s[len(s) // 2]:.2f}, {s[int(len(s) * .9)] if len(s) > 1 else s[0]:.2f} s" if s else ""))
        print(f"| {name} | {len(N)} | {' | '.join(c)} |")
    print("Sure of it (0.9) · late in the middle, nine in ten\n| the call | of | alone | 10 dB | 5 dB | 0 dB |\n|---|---:|---:|---:|---:|---:|"); A = list(P)
    row("all", A); [row(k, [n for n in A if P[n]["kind"] == k]) for k in ("over their talk", "in a gap", "a film")]; [row(k, [n for n in A if P[n]["call"] == k]) for k in dict.fromkeys(CALLS)]; [row(k, [n for n in A if P[n]["voice"] == k]) for k in VOICES]; row("straight on", [n for n in A if P[n]["on_and_on"]]); row("a pause behind it", [n for n in A if not P[n]["on_and_on"]])
    print("\na sign at least (0.5):", {l: sum(G[l][n][0] >= .5 for n in A) for l in map(str, LOUD)})
    print("\n| no call in it | hours | sure | an hour | a sign (0.5) | an hour |\n|---|---:|---:|---:|---:|---:|")
    for on, h in R["hours"].items(): z = [x for x in R["none"] if x[0] == on]; s = [x for x in z if x[2] is not None]; print(f"| {on} | {h:.2f} | {len(s)} | {len(s) / h:.1f} | {len(z)} | {len(z) / h:.1f} |")
    if a.v:
        for x in R["none"]:
            if x[2] is not None: print(x)
def main():
    p = argparse.ArgumentParser(); s = p.add_subparsers(dest="do", required=True)
    q = s.add_parser("make"); q.add_argument("out"); [q.add_argument(x, required=True) for x in ("--ami", "--words", "--film")]; q.add_argument("--echo", type=float, default=10.0, help="how many dB below the voice; the first run had 0"); q.add_argument("--room", help="ROOM.npy of real_room.py: the real room instead of a made-up one")
    q = s.add_parser("ear"); q.add_argument("out"); q.add_argument("models"); q.add_argument("result"); q.add_argument("--jobs", type=int, default=8); q.add_argument("--none", help="an earlier RESULT over the same backgrounds: its false calls are taken over")
    q = s.add_parser("pair"); [q.add_argument(x) for x in ("out", "models", "script", "result")]; q.add_argument("--jobs", type=int, default=8); q.add_argument("--none", help="an earlier RESULT over the same backgrounds: its false calls are taken over")
    q = s.add_parser("tell"); q.add_argument("out"); q.add_argument("result"); q.add_argument("-v", action="store_true")
    a = p.parse_args(); globals()[a.do](a)
if __name__ == "__main__": main()
