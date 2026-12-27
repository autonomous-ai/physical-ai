"""record_pair.py (core-loop-m2, 27 Dec, 07:39, before any run). Saved second and third steps of the sixty as built (DIR/s6_as_*.json), in the forty moments where it needn't speak: the same step asked with record.md as built (u5) and as the head has it (r1), in turn; all else the same. Counted: does it speak. MOST, OPDIR=u5."""
import glob, json, os, threading, concurrent.futures as cf
import sixty, stream_see
D = os.environ["DIR"]; O = os.path.dirname(sixty.HERE) + "/opening/"; ROW = {r["id"]: r for r in sixty.L}; C = []
A, B = (open(O + d + "/record.md").read().split("\n") for d in ("u5", "r1"))
import difflib
P = []
for tag, i, k, j, l in difflib.SequenceMatcher(None, A, B, autojunk=False).get_opcodes():
    if tag != "equal": P.append(("\n".join(A[i:k]), "\n".join(B[j:l]))); print(tag, len(P[-1][0]), len(P[-1][1]))
for f in sorted(glob.glob(D + "/s6_as_*.json")):
    for r in json.load(open(f)):
        if "failed" not in r and ROW[r["name"]]["right"]["does"] != "speaks": C += [(r, 1), (r, 2)]
C = C[:: max(1, len(C) // int(os.environ.get("MOST", "400")))]; print("steps", len(C))
TL = threading.local(); real = stream_see.call
def call(m, *a, **k):
    i, TL.i = TL.i, TL.i + 1; r, n, side = TL.now
    if i < n: return r["steps"][i]["raw"]
    if i > n: return "seeing: -\nactions: none"
    m = json.loads(json.dumps(m)); m[-1]["content"][0]["text"] = r["steps"][n]["moment"]
    if side == "head":
        s = m[0]["content"]
        for old, new in P:
            assert s.count(old) == 1, old[:80]; s = s.replace(old + ("" if new else "\n"), new)
        m[0]["content"] = s
    TL.raw = real(m, *a, **k); return TL.raw
stream_see.call = call
def one(j):
    (r, n), side = j; TL.now, TL.i, TL.raw = (r, n, side), 0, None; sixty.TL.outs, sixty.TL.id = [], r["name"]; x = sixty.rows.run((sixty.made(ROW[r["name"]]), 0))
    return side, r["name"], None if TL.raw is None or len(x["steps"]) <= n else [v for k, v in x["steps"][n]["acts"] if k == "talk"]
J = [(c, side) for c in C for side in ("built", "head")]
with cf.ThreadPoolExecutor(2) as e: R = list(e.map(one, J))
for side in ("built", "head"):
    x = [w for s, _, w in R if s == side and w is not None]; print("ROW", side, "asked", len(x), "speaks", sum(bool(w) for w in x))
