"""judge_ear.py REPLAY OLD_DIR [NEW_DIR [NEW_REPLAY]] --calls DIR --others DIR --film WAV: two ears for the lamp's name over the same sound: 220 played calls as the lamp's head heard them, 352 made sentences to somebody
else ("Hey, Liam", "Hey, man"), an hour of an invented film. A DIR holds melspectrogram.onnx, embedding_model.onnx, name.onnx. Printed: how many pass 0.6, 0.8, 0.9; and for a new ear the calls it hears at the
marks where it hears as many of the others and the film as the old one does at its own. Numbers only.
The calls are ones today's ear heard at 0.5 or more, or the lamp would have kept no piece: that favours the old one."""
import sys, os, json, hashlib, wave, bisect, argparse, tempfile, collections, subprocess as sp, concurrent.futures as cf, numpy as np
p = argparse.ArgumentParser(); p.add_argument("dirs", nargs="+"); [p.add_argument(x, required=True) for x in ("--calls", "--others")]; p.add_argument("--film"); p.add_argument("--alike", help="words alike, by make_alike.py: shown, and in no price"); p.add_argument("--sentences", action="store_true", help="the words alike alone, sentence by sentence"); p.add_argument("--keep", help="a file for the old ear's scores: read if it is there and over the same sound, else written"); p.add_argument("--jobs", type=int, default=6); a = p.parse_args()
LEVEL, BARS, MARKS = -15.8, "0.1,0.3,0.5,0.6,0.7,0.8,0.9,0.95,0.98", (.6, .8, .9); T = tempfile.TemporaryDirectory(); J, K = [], {}
def put(kind, name, of, x, at=0.0): f = f"{T.name}/{kind}_{name}.pcm"; np.clip(x, -32768, 32767).astype("<i2").tofile(f); J.append(f); K[os.path.basename(f)] = (kind, of, at)
def level(x): f = x[:len(x) // 1600 * 1600].reshape(-1, 1600); e = np.sqrt((f ** 2).mean(1)); return 20 * np.log10(np.sqrt((e[e > e.max() * .05] ** 2).mean())) - 90.3
def heard(x): return np.concatenate([np.zeros(28800), x * 10 ** ((LEVEL - level(x)) / 20), np.zeros(8000)])
for l in [] if a.sentences else open(a.calls + "/read.jsonl"):
    c = json.loads(l); y = np.frombuffer(open(f"{a.calls}/{c['file']}", "rb").read(), "<i2").astype(float); put("calls", c["hearing"], c.get("voice"), np.concatenate([np.tile(y[:4800], 7)[-28800:], y, np.zeros(8000)]))
for kind, d in (("others", None if a.sentences else a.others), ("alike", a.alike)):
    for i, j in enumerate(json.load(open(d + "/m.json")) if d else []): put(kind, i, j["t"] if a.sentences else j["n"], heard(np.frombuffer(wave.open(f"{d}/{j['f']}").readframes(10 ** 9), "<i2").astype(float)))
hours = 1
if a.film: w = wave.open(a.film); r = w.getframerate(); y = np.frombuffer(w.readframes(10 ** 9), "<i2").astype(float).reshape(-1, w.getnchannels()).mean(1)
if a.film and r != 16000: n = int(len(y) * 16000 / r); k = max(1, r // 16000); y = np.interp(np.arange(n) * r / 16000, np.arange(len(y)), np.convolve(y, np.ones(k) / k, "same"))
N = 150 * 16000
if a.film: hours = len(y) / 16000 / 3600; [put("film", i // N, "film", heard(y[i:i + N + 32000]), i / 16000 - 1.8) for i in range(0, len(y), N)]
J.sort(key=lambda f: -os.path.getsize(f))
def ear(replay, d):
    def rep(c): q = sp.run(["nice", "-n", "15", replay, d, "--step-ms", "10", "--bars", BARS] + c, capture_output=True, text=True); assert not q.returncode, q.stderr[-300:]; return [l.split("\t") for l in q.stdout.splitlines()]
    with cf.ThreadPoolExecutor(a.jobs) as e: rows = [x for q in e.map(rep, [J[k::a.jobs] for k in range(a.jobs)]) for x in q]
    best, film = collections.defaultdict(float), {}
    for q in rows:
        if q[1] != "hearing": continue
        kind, of, at = K[os.path.basename(q[0])]; v = float(q[4])
        if kind == "film": t = round(at + float(q[5]), 1); film[t] = max(film.get(t, 0), v)
        else: best[os.path.basename(q[0])] = max(best[os.path.basename(q[0])], v)
    out, last = [], -9.0
    for t in sorted(film):   # one hearing once: its peak, and a second one only 1.5 s later
        if t - last < 1.5: out[-1] = max(out[-1], film[t])
        else: out.append(film[t])
        last = t
    return {k: [(best[n], of) for n, (q, of, _) in K.items() if q == k] for k in ("calls", "others", "alike")} | {"film": [(v, "film") for v in out]}
def table(E):
    for k in ("calls", "others", "alike", "film"):
        if not E[k]: continue
        n = len(E[k]); print(f"{k:7} {'an hour of film: ' if k == 'film' else 'of ' + str(n) + ': '}" + "  ".join(f"{m}: {sum(v >= m for v, _ in E[k]) / (hours if k == 'film' else 1):.0f}" for m in MARKS))
        if k != "film":
            for of in sorted({o for _, o in E[k]}, key=str): q = [v for v, o in E[k] if o == of]; print(f"    {of!s:{40 if a.sentences else 9}} of {len(q):3}: " + "  ".join(f"{m}: {sum(v >= m for v in q):3}" for m in MARKS))
def same():   # the sound itself, the old ear's files and the way it is asked
    h = hashlib.sha256(BARS.encode())
    for f in sorted(J) + [a.dirs[0]] + sorted(f"{a.dirs[1]}/{x}" for x in os.listdir(a.dirs[1])): h.update(os.path.basename(f).encode()); h.update(open(f, "rb").read())
    return h.hexdigest()
one = None
if a.keep:
    mark = same()
    if os.path.exists(a.keep) and (o := json.load(open(a.keep)))["same"] == mark: one = {k: [tuple(x) for x in v] for k, v in o["scores"].items()}
if one is None:
    one = ear(a.dirs[0], a.dirs[1])
    if a.keep: json.dump({"same": mark, "scores": one}, open(a.keep, "w"))
print("== today's ear"); table(one)
if len(a.dirs) > 2:
    new = ear(a.dirs[-1] if len(a.dirs) > 3 else a.dirs[0], a.dirs[2]); print("== the new ear"); table(new); print("== at the same price: the lowest mark at which the new one hears no more of the others and no more of the film")
    for m in MARKS:
        cap = {k: sum(v >= m for v, _ in one[k]) for k in ("others", "film")}; S = sorted({v for k in ("calls", "others", "film") for v, _ in new[k]} | {1.01}); at = next(s for s in S if all(sum(v >= s for v, _ in new[k]) <= cap[k] for k in cap))
        print(f"today {m}: {sum(v >= m for v, _ in one['calls'])} calls, {cap['others']} others, {cap['film']} film | new at {at:.4f}: {sum(v >= at for v, _ in new['calls'])} calls, {sum(v >= at for v, _ in new['others'])} others, {sum(v >= at for v, _ in new['film'])} film |", " ".join(f"{o} {sum(v >= m for v, q in one['calls'] if q == o)}->{sum(v >= at for v, q in new['calls'] if q == o)}" for o in sorted({q for _, q in one['calls']}, key=str)))
