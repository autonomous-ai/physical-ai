"""pair_files.py FOLDER OUT.json --calls DIR --others DIR [--film WAV] [--limit N]: the laptop team's pair (`banana/pair-night` 499fdbe4ed, `pair.rs` with `waits`, `pair_check.rs`) step by step in Python over the sound judge_ear.py lays before today's ear.
A file is heard from fresh, one second of silence before it and two behind; the film whole, in one. OUT: for each file its yeses and its best score for "lamp". Numbers only; begun again it goes on. The orders go along as in the program and are not told."""
import sys, os, json, math, time, wave, argparse, collections, concurrent.futures as cf, numpy as np
p = argparse.ArgumentParser(); [p.add_argument(x) for x in ("folder", "out")]; [p.add_argument(x) for x in ("--calls", "--others", "--film", "--wav")]; p.add_argument("--limit", type=int, default=10 ** 9); p.add_argument("--jobs", type=int, default=4)
STEP, SEEN, STAY, START, AGAIN, REST, LEAD, LEVEL = 1280, 32000, 12, 2, 8, 25, 25, -15.8
def level(x): f = x[:len(x) // 1600 * 1600].reshape(-1, 1600); e = np.sqrt((f ** 2).mean(1)); return 20 * np.log10(np.sqrt((e[e > e.max() * .05] ** 2).mean())) - 90.3
def heard(x): return np.concatenate([np.zeros(28800), x * 10 ** ((LEVEL - level(x)) / 20), np.zeros(8000)])
def logit(v): v = min(max(v, 1e-4), 1 - 1e-4); return math.log(v / (1 - v))
def both(first, second, scale):
    at = logit(second) + logit(first); P = [(-9., 0.), (scale[0], .5), (scale[1], .7), (scale[2], .9), (9., 1.)]
    above = next((i for i, (x, _) in enumerate(P) if at < x), None)
    if above is None: return 1.0
    if above == 0: return 0.0
    (a, lo), (b, hi) = P[above - 1], P[above]; return lo + (hi - lo) * (at - a) / (b - a)
class Pair:
    def __init__(self, folder):
        import onnxruntime as o
        o.set_default_logger_severity(3)
        def s(f): q = o.SessionOptions(); q.intra_op_num_threads = q.inter_op_num_threads = 1; q.add_session_config_entry("session.x64quantprecision", "1"); q.add_session_config_entry("session.intra_op.allow_spinning", "0"); return o.InferenceSession(f"{folder}/{f}.onnx", q, providers=["CPUExecutionProvider"])
        self.a, self.b = s("first"), s("second"); m = self.a.get_modelmeta().custom_metadata_map; self.words = list(zip(m["words"].split(","), (k == "order" for k in m["kinds"].split(",")))); M = json.load(open(folder + "/marks.json")); self.rule = [M["words"][w] for w, _ in self.words]; self.place = [M["second_words"].index(w) for w, _ in self.words]
        self.keeps = self.a.get_inputs()[1:]; st = [np.zeros(i.shape, np.int64 if "int64" in i.type else np.float32) for i in self.keeps]
        for _ in range(LEAD): _, st = self.small(st, np.zeros(STEP, np.float32))
        self.fresh = st
    def small(self, st, x): r = self.a.run(None, {"chunk": x[None], **{i.name: v for i, v in zip(self.keeps, st)}}); return r[0], r[1:]
    def file(self, x):
        """[(seconds from one before the file, score, yes)] for "lamp" """
        x = np.concatenate([np.zeros(16000), np.clip(x, -32768, 32767).astype("<i2"), np.zeros(32000)]).astype(np.float32) / 32768; n = len(self.words); st = self.fresh; recent = collections.deque([np.zeros(n)] * STAY, STAY); due = [None] * n; free = [0] * n; out = []; x0 = np.concatenate([np.zeros(SEEN, np.float32), x])
        for at in range(1, len(x) // STEP + 1):
            sc, st = self.small(st, x[(at - 1) * STEP:at * STEP]); recent.append(np.asarray(sc)); best = np.max(recent, 0)
            for k in range(n):
                if best[k] < np.float32(self.rule[k]["first"]): due[k] = None
                elif due[k] is None: due[k] = at + START
            for k in range(n):
                if due[k] is not None and at >= due[k] and at < free[k]: due[k] = at + AGAIN
            ask = [k for k in range(n) if due[k] is not None and at >= due[k]]
            if not ask: continue
            big = self.b.run(None, {"sound": x0[at * STEP:at * STEP + SEEN][None]})[0][0]
            for k in ask:
                due[k] = at + AGAIN; v = both(float(best[k]), float(big[self.place[k]]), self.rule[k]["scale"]); yes = v >= self.rule[k]["limit"]
                if yes: free[k] = at + REST
                if self.words[k][0] == "lamp": out.append((round(at * .08, 2), round(v, 3), yes))
        return out
E = None
def begin(folder): global E; os.nice(15); E = Pair(folder)
def one(j): return j[:3], E.file(sound(j))
def sound(j):
    kind, name, of, f = j
    if kind == "calls": y = np.frombuffer(open(f, "rb").read(), "<i2").astype(float); return np.concatenate([np.tile(y[:4800], 7)[-28800:], y, np.zeros(8000)])
    w = wave.open(f); r = w.getframerate(); y = np.frombuffer(w.readframes(10 ** 9), "<i2").astype(float)
    if kind == "wav": return y
    if kind == "others": return heard(y)
    y = y.reshape(-1, w.getnchannels()).mean(1)
    if r != 16000: n = int(len(y) * 16000 / r); k = max(1, r // 16000); y = np.interp(np.arange(n) * r / 16000, np.arange(len(y)), np.convolve(y, np.ones(k) / k, "same"))
    N = 150 * 16000; return np.concatenate([y[i:i + N] * 10 ** ((LEVEL - level(y[i:i + N + 32000])) / 20) for i in range(0, len(y), N)])   # as loud as today's ear is given it, piece by piece
def main():
    a = p.parse_args(); J = []
    if a.film: J.append(("film", "film", "film", a.film))
    if a.calls: J += [("calls", c["hearing"], c.get("voice"), f"{a.calls}/{c['file']}") for c in map(json.loads, open(a.calls + "/read.jsonl"))][:a.limit]
    if a.others: J += [("others", str(i), j["n"], f"{a.others}/{j['f']}") for i, j in enumerate(json.load(open(a.others + "/m.json")))][:a.limit]
    if a.wav: J.append(("wav", a.wav, None, a.wav))
    D = json.load(open(a.out)) if os.path.exists(a.out) else {}; J = [j for j in J if f"{j[0]}/{j[1]}" not in D]; t = time.time()
    with cf.ProcessPoolExecutor(a.jobs, initializer=begin, initargs=(a.folder,)) as e:
        for f in cf.as_completed([e.submit(one, j) for j in J]):
            (kind, name, of), r = f.result(); D[f"{kind}/{name}"] = {"of": of, "yes": [x[0] for x in r if x[2]], "best": max((x[1] for x in r), default=0.0), "asked": len(r)}; json.dump(D, open(a.out + ".new", "w")); os.replace(a.out + ".new", a.out)
    print(len(J), "files in", round(time.time() - t), "s;", len(D), "kept")
if __name__ == "__main__": main()
