#!/usr/bin/env python3
"""Which reader has more of the real words where others talk on: Parakeet or Nova? Hearing's question (8243824337).

    which_reader.py make SET WORDS PLAN.json        thirty stretches of 2.5 to 8 s in which ONE person of a meeting speaks and nobody else (AMI's words with their seconds)
    which_reader.py read SET PLAN.json OUT.jsonl    each through both readers, two at a time, with the film 5 and 0 dB below, and alone; RELAY_ENV, TOOLS as in read_calls.py
    which_reader.py tell PLAN.json OUT.jsonl        numbers alone
    which_reader.py --test

Right are the words of the sentence that stand in the text in their order (longest common run of words), of all its words. Too much: words in the text beyond those.
BARS (Hearing's): one reader nearer in twice as many as the other, of twenty and more: that one; else not settled. The sign: 2 s a word and more in three in four of the readings with fewer than half the words, and in at most one in ten others."""
import sys, os, re, json, random, glob, collections, concurrent.futures as cf, xml.etree.ElementTree as X
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
plain = lambda t: [w for w in re.split(r"[^a-z0-9']+", t.lower().replace("’", "'")) if w and w not in ("um", "uh", "mm", "hmm", "mm-hmm", "uh-huh")]
def common(a, b):
    row = [0] * (len(b) + 1)
    for x in a:
        old = 0
        for j, y in enumerate(b): keep = row[j + 1]; row[j + 1] = old + 1 if x == y else max(row[j + 1], row[j]); old = keep
    return row[-1]
def make(out, words, plan):
    r = random.Random(3112); P = []
    for m in ("ES2004a", "IS1009a", "TS3003a"):
        W = [(float(w.get("starttime")), float(w.get("endtime")), (w.text or ""), f) for f in glob.glob(f"{words}/{m}.*.words.xml") for w in X.parse(f).getroot() if w.tag == "w" and w.get("starttime") and w.get("endtime") and w.get("punc") != "true"]; W.sort(); C = []
        for f in {w[3] for w in W}:
            own = [w for w in W if w[3] == f]; run = [own[0]]
            for w in own[1:] + [(1e9, 1e9, "", f)]:
                if w[0] - run[-1][1] > .7:
                    a, z = run[0][0], run[-1][1]
                    if 2.5 <= z - a <= 8 and len(run) >= 6 and not any(o[3] != f and o[0] < z + .1 and o[1] > a - .1 for o in W): C.append((a, z, " ".join(x[2] for x in run)))
                    run = []
                run.append(w)
        print(m, len(C), "to choose from"); P += [{"on": m, "from": a, "to": z, "words": t} for a, z, t in r.sample(C, min(12, len(C)))]
    [p.update(n=i, film=60 + 97 * i) for i, p in enumerate(P)]; json.dump(P, open(plan, "w")); os.chmod(plan, 0o600); print(len(P), "sentences,", sum(len(plain(p["words"])) for p in P), "words")
def one(j):
    import calls_mixed as c, read_calls as r
    out, p, at, who = j; R = c.RATE; a = int((p["from"] - .3) * R); y = c.pcm(f"{out}/{p['on']}.wav")[a:int((p["to"] + .3) * R)]; y = y * 10 ** ((c.LEVEL - c.level(y)) / 20)
    if at != "alone": f = c.pcm(f"{out}/film.wav")[p["film"] * R:][:len(y)]; y = y + f * 10 ** ((c.LEVEL - int(at) - c.level(f)) / 20)
    try: _, text, ok = r.ask(lambda: r.live(r.PATH if who == "parakeet" else r.NOVA), y.clip(-32768, 32767).astype("<i2").tobytes())
    except Exception as e: return {"bad": type(e).__name__}
    return {"n": p["n"], "at": at, "who": who, "text": text, "ended": ok}
def read(out, plan, o):
    P = json.load(open(plan)); had = {(x["n"], x["at"], x["who"]) for x in map(json.loads, open(o))} if os.path.exists(o) else set(); J = [(out, p, at, w) for at in ("5", "0", "alone") for p in P for w in ("parakeet", "nova") if (p["n"], at, w) not in had]; row = 0
    with cf.ThreadPoolExecutor(2) as e, open(o, "a") as f:
        os.chmod(o, 0o600)
        for i in range(0, len(J), 2):
            for x in e.map(one, J[i:i + 2]):
                row = row + 1 if "bad" in x else 0
                if "bad" not in x: f.write(json.dumps(x) + "\n"); f.flush()
            if row >= 2: sys.exit("two failures in a row: ended")
    print(len(J), "asked")
def tell(plan, o):
    P = {p["n"]: p for p in json.load(open(plan))}; G = collections.defaultdict(dict)
    for x in map(json.loads, open(o)): t, w = plain(x["text"]), plain(P[x["n"]]["words"]); G[x["at"], x["n"]][x["who"]] = (common(w, t), len(w), len(t), P[x["n"]]["to"] - P[x["n"]]["from"])
    print("| the film below | sentences | Parakeet: right words | too much | Nova: right words | too much | Parakeet nearer | Nova nearer | alike | nothing: Parakeet, Nova |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"); few = []
    for at in ("alone", "5", "0"):
        Z = [g for (a, _), g in G.items() if a == at and len(g) == 2]
        if not Z: continue
        s = lambda who, i: sum(g[who][i] for g in Z); right = lambda who: f"{s(who, 0)} of {s(who, 1)}, {100 * s(who, 0) / s(who, 1):.0f} %"; b = [(g["parakeet"][0], g["nova"][0]) for g in Z]
        print(f"| {at} | {len(Z)} | {right('parakeet')} | {s('parakeet', 2) - s('parakeet', 0)} | {right('nova')} | {s('nova', 2) - s('nova', 0)} | {sum(x > y for x, y in b)} | {sum(y > x for x, y in b)} | {sum(x == y for x, y in b)} | {sum(g['parakeet'][2] == 0 for g in Z)}, {sum(g['nova'][2] == 0 for g in Z)} |")
        few += [(g[w][0] < g[w][1] / 2, g[w][3] / max(g[w][2], .5) >= 2, w) for g in Z for w in g]
    for who in ("parakeet", "nova"): F = [x for x in few if x[2] == who]; lost, rest = [x[1] for x in F if x[0]], [x[1] for x in F if not x[0]]; print(who, "2 s a word and more: of the readings with under half the words", sum(lost), "of", len(lost), "| of the others", sum(rest), "of", len(rest))
def test():
    assert common("a b c d".split(), "x a c d y".split()) == 3 and plain("Um, It's 5.") == ["it's", "5"] and common([], ["a"]) == 0; print("ok")
if __name__ == "__main__": test() if sys.argv[1:] == ["--test"] else globals()[sys.argv[1]](*sys.argv[2:])
