"""Real calls in English that the lamp had read wrong at first, my played lines alone, each read by both: told English and told Vietnamese. Which is surer?
   tongue3.py PIECES_DIR OUT.jsonl [HOW_MANY]     RELAY_ENV as in tongue2.py. Prints counts."""
import array, concurrent.futures as cf, json, os, random, sys, wave
from tongue2 import read
mean = lambda w: sum(w) / len(w) if w else 0.0
if __name__ == "__main__":
    D = sys.argv[1]; P = json.load(open(D + "/plan.json")); random.Random(28).shuffle(P); P = P[:int(sys.argv[3]) if len(sys.argv) > 3 else 100]; J = []
    for k, p in enumerate(P):
        w = wave.open(D + "/" + p["file"]); assert (w.getframerate(), w.getnchannels()) == (16000, 1); pcm = w.readframes(w.getnframes()) + bytes(9600)
        J += [((k, "real", p["voice"], p["truth"]), who, pcm) for who in ("nova", "nova-vi")]
    with cf.ThreadPoolExecutor(2) as pool, open(sys.argv[2], "w") as o:
        for r in pool.map(read, J): o.write(json.dumps(r, ensure_ascii=False) + "\n"); o.flush()
    A = {}
    for l in open(sys.argv[2]):
        r = json.loads(l)
        if "error" not in r: A.setdefault(r["k"], {})[r["who"]] = r
    A = {k: d for k, d in A.items() if len(d) == 2}; N = [(mean(d["nova"]["words"]), mean(d["nova-vi"]["words"]), d) for d in A.values()]
    print("both read", len(N), "| surer as Vietnamese", sum(v > e for e, v, _ in N), "| as English under 0.85", sum(e < .85 for e, _, _ in N), "| no words as English", sum(not d["nova"]["got"] for *_, d in N))
    for e, v, d in N:
        if v >= e - .1: print(f"en {e:.2f} vi {v:.2f} | {d['nova']['said'][:60]} | {d['nova']['got'][:60]} | {d['nova-vi']['got'][:60]}")
