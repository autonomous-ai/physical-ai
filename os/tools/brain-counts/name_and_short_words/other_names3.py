"""Somebody else is called by a name like the lamp's ("Hey, Len, come here."): does our own reader write "Lamp" in the whole line, or in the piece up to the name read by itself? 352 made sentences, eight computer voices; the lamp's own name model says where the name sounded."""
import numpy as np, sys, os, json, re, wave, collections, subprocess as sp, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import stop_read as q; q.H = H + "/others"; O = H + "/../../scratch-1228/liam/"
os.path.islink(q.H + "/stops") or os.symlink("half", q.H + "/stops"); J = json.load(open(O + "m.json")); PAD = 1.8
DB = float(os.environ.get("DB", "99"))
def dirty(y, k):
    x = np.frombuffer(y, "<i2").astype(float); l = np.sqrt((x[x != 0] ** 2).mean()); r = np.random.default_rng(k); w = np.fft.rfft(r.normal(0, 1, len(x))); w /= np.sqrt(np.maximum(np.arange(len(w)), 40)); n = np.fft.irfft(w, len(x)); n *= l * 10 ** (-DB / 20) / n.std(); e = np.zeros(4000); e[0] = 1; e[1:] = r.normal(0, 1, 3999) * np.exp(-np.arange(1, 4000) / 900) * .06; z = np.convolve(x, e)[:len(x)]; return np.clip((z + n) * .5, -32768, 32767).astype("<i2").tobytes()
for j in J: j["pcm"] = q.H + "/" + j["f"][:-4] + ".pcm"; open(j["pcm"], "wb").write(b"\0" * int(PAD * 32000) // 2 * 2 if False else b"\0" * (int(PAD * 16000) * 2) + wave.open(O + j["f"]).readframes(10 ** 9) + b"\0" * 32000)
def rep(c): r = sp.run(["nice", "-n", "10", os.environ["NAME_REPLAY"], O + "m", "--step-ms", "10", "--bars", "0.5,0.8,0.9"] + [j["pcm"] for j in c], capture_output=True, text=True); assert not r.returncode, r.stderr[-300:]; return [l.split("\t") for l in r.stdout.splitlines()]
with cf.ThreadPoolExecutor(6) as p: rows = [x for r in p.map(rep, [J[k::6] for k in range(6)]) for x in r]
T = collections.defaultdict(dict)
if DB < 90:
    for k, j in enumerate(J): y = open(j["pcm"], "rb").read(); open(j["pcm"], "wb").write(dirty(y, k))
    with cf.ThreadPoolExecutor(6) as p: rows = [x for r in p.map(rep, [J[k::6] for k in range(6)]) for x in r]
for r in rows:
    if r[1] == "hearing": T[os.path.basename(r[0])].setdefault(float(r[2]), float(r[3]))
M = []
for j in J:
    t = T[os.path.basename(j["pcm"])]
    if max(t, default=0) < .8: continue
    y = open(j["pcm"], "rb").read(); a = int((t[.5] - 1.5) * 16000) * 2; b = int((max(t.values()) + float(os.environ.get("TO", ".15"))) * 16000) * 2; n = j["f"][:-4]
    for how, z in (("piece", y[max(0, a):b] + b"\0" * 9600), ("line", y[max(0, a):])): open(f"{q.H}/half/{how}{n}.pcm", "wb").write(z); M.append(dict(file=f"{how}{n}.pcm", how=how, n=j["n"], v=j["v"], t=j["t"], bar=max(t)))
print(len(J), "sentences; the name's sound", collections.Counter(max(t) for t in T.values() if t))
with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, [(m, "parakeet") for m in M]))
json.dump(Z, open(H + "/other_names_sure"+os.environ.get("TO","")+os.environ.get("DB","")+".json", "w"), indent=1); L = lambda s: bool(re.search(r"\b(lamp|lamb)\b", s or "", re.I)); D = collections.defaultdict(dict)
for z in Z: D[z["file"][-7:]][z["how"]] = z
print("errors", sum("error" in z for z in Z))
for bar in (.9, .8, .5):
    X = [d for d in D.values() if d["line"]["bar"] == bar]; print(bar, "n", len(X), "| line", sum(L(d["line"].get("got")) for d in X), "| piece", sum(L(d["piece"].get("got")) for d in X), "| either", sum(L(d["line"].get("got")) or L(d["piece"].get("got")) for d in X), collections.Counter(d["line"]["n"] for d in X), "piece by name", collections.Counter(d["line"]["n"] for d in X if L(d["piece"].get("got"))))
