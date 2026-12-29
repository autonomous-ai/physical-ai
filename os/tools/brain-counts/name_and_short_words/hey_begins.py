"""Where does the "Hey" begin, against the first sign the name's model gives? The played voice is made again and found in the piece (onset.py's filter); the first sign stands 1.5 s into it. hey_begins.py"""
import sys, os, json, collections, numpy as np, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H + "/../onset", H]; import onset as o; from is_call import name
def one(r):
    y = np.frombuffer(open(H + "/half/" + r["file"], "rb").read(), "<i2").astype(float); x = o.say(r["voice"], r["words"]); lead = int(np.flatnonzero(np.abs(x) > np.abs(x).max() * .03)[0]); k, sure = o.find(np.concatenate([np.zeros(8000), y]), x); return dict(hearing=r["hearing"], voice=r["voice"], score=r["score"], sure=round(float(sure), 2), back=round(1.5 - (k - 8000 + lead) / 16000, 3), line=bool(name(r["got"])))
if __name__ == "__main__":
    R = [json.loads(l) for l in open(H + "/half/read.jsonl")]
    with cf.ThreadPoolExecutor(5) as e: Z = list(e.map(one, R))
    json.dump(Z, open(H + "/hey_begins.json", "w")); G = [z for z in Z if z["sure"] > 1.5]; print(len(Z), "found surely", len(G)); q = lambda L: [round(float(np.quantile(L, p)), 2) for p in (.05, .1, .25, .5, .75, .9, .95)]
    print("the voice begins so long before the first sign, 5/10/25/50/75/90/95 %", q([z["back"] for z in G]))
    for v in sorted({z["voice"] for z in G}): print(v, sum(z["voice"] == v for z in G), q([z["back"] for z in G if z["voice"] == v]))
    for a, b in ((.5, .7), (.7, .9), (.9, 2)): L = [z["back"] for z in G if a <= z["score"] < b]; print(a, b, len(L), q(L))
    print("the line without the name", q([z["back"] for z in G if not z["line"]]))
