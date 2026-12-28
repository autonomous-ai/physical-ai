"""What had our own reader written up to where the name was heard? The first 1.5 s before the name's first sign and TO ms after it, alone. Calls (half/), television (tv/half/file-*)."""
import sys, os, json, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import stop_read as q; q.H = H + "/tv"; M = []
C = [json.loads(l) for l in open(H + "/half/read.jsonl")]; T = [json.loads(l) for l in open(H + "/tv60c-read.jsonl")]
for kind, R, d in (("call", [c for c in C if c["score"] >= .8], "half"), ("tv", [t for t in T if t["how"] == "file" and t["score"] >= .8], "tv/half")):
    for r in R:
        y = open(f"{H}/{d}/{r['file']}", "rb").read()
        for to in (150, 400): fn = f"w{to}-{kind}-{r['hearing']}.pcm"; open(f"{H}/tv/half/{fn}", "wb").write(y[:32 * (1500 + to)] + b"\0" * 9600); M.append(dict(kind=kind, to=to, score=r["score"], got_all=r["got"], words=r.get("words"), file=fn, hearing=r["hearing"]))
with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, [(m, "parakeet") for m in M]))
json.dump(Z, open(H + "/where_words.json", "w"), indent=1, ensure_ascii=False); print(len(Z), "errors", sum("error" in z for z in Z))
D = {}
for z in Z: D.setdefault((z["kind"], z["hearing"]), {})[z["to"]] = z
for (k, h), v in sorted(D.items(), key=lambda x: (x[0][0], -x[1][150]["score"])): print(k, round(v[150]["score"], 2), "|", v[150].get("got"), "|", v[400].get("got"), "|", v[150]["got_all"][:60])
