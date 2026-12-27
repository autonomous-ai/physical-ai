"""own_line_pair.py (core-loop-m2, 27 Dec, 07:36, before any run). The cause of the extra remarks: saved steps of the sixty (rounds DIR/s6_*_*.json) that stand right after a line the lamp said itself, nothing else new. The same step, its earlier steps as saved, asked with "Nothing heard or happened since your last step" and without it, in turn. Counted: does it speak again. MOST, OPDIR."""
import glob, json, os, re, threading, concurrent.futures as cf
import sixty, stream_see
D = os.environ["DIR"]; ROW = {r["id"]: r for r in sixty.L}; LINE = "\nNothing heard or happened since your last step (3 s ago); only the picture is new."; C = []
for f in sorted(glob.glob(D + "/s6_*_*.json")):
    if f.split("/s6_")[1].split("_")[0] not in ("as", "p", "pn", "c"): continue
    for r in json.load(open(f)):
        if "failed" in r or ROW[r["name"]]["right"]["does"] == "speaks": continue
        for n, s in enumerate(r["steps"]):
            t = s["moment"]
            if n and "\nWhat has happened since, oldest first:" in t and "ago, you said" in t.split("\nWhat has happened since, oldest first:")[1] and "Heard since" not in t: C.append((r, n))
print("such steps saved", len(C)); C = C[:: max(1, len(C) // int(os.environ.get("MOST", "80")))]
TL = threading.local(); real = stream_see.call
def call(m, *a, **k):
    i, TL.i = TL.i, TL.i + 1; r, n, side = TL.now
    if i < n: return r["steps"][i]["raw"]
    if i > n: return "seeing: -\nactions: none"
    t = r["steps"][n]["moment"]; has = "\nNothing heard or happened" in t
    if side == "without": t = re.sub(r"\nNothing heard or happened since[^\n]*", "", t)
    elif not has: t = re.sub(r"(\nWhat you saw before[^\n]*)", lambda x: x[1] + LINE, t, count=1); assert "\nNothing heard" in t
    m[-1]["content"][0]["text"] = t.replace("\nWhat your senses tell you of the room: {", "\nThe picture: {"); TL.raw = real(m, *a, **k); return TL.raw
stream_see.call = call
def one(j):
    (r, n), side = j; TL.now, TL.i, TL.raw = (r, n, side), 0, None; sixty.TL.outs, sixty.TL.id = [], r["name"]; x = sixty.rows.run((sixty.made(ROW[r["name"]]), 0))
    return side, r["name"], None if TL.raw is None or len(x["steps"]) <= n else [v for k, v in x["steps"][n]["acts"] if k == "talk"]
J = [(c, side) for c in C for side in ("with", "without")]
with cf.ThreadPoolExecutor(2) as e: R = list(e.map(one, J))
for side in ("with", "without"):
    x = [w for s, _, w in R if s == side and w is not None]; print("ROW", side, "asked", len(x), "speaks again", sum(bool(w) for w in x))
for s, i, w in R:
    if w: print("  ", s, i, w[0][:80])
