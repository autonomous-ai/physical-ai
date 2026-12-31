#!/usr/bin/env python3
"""Hearing's count (8255565795): is "Lamp" in writing if the piece of sound up to the name is read by itself, also where somebody spoke right before it?

    short_pieces.py LIST.json OUT.jsonl RUN…     RELAY_ENV, TOOLS as for read_calls.py in ../mixed; begun again it goes on      short_pieces.py LIST.json OUT.jsonl --tell RUN…

No sound was kept of tonight's plays. So the sound is the list's own files through the room's echo (`room.npy`, as in over_talk.py), and only the *times* are the lamp's: for each call the sure hearing (0.9) of `name/heard` in that play, cut as `pai-hear` cuts: from 1.5 s before its first sign to 0.15 s behind where it was surest.
Read by the room's own reader (Parakeet) at once and not at the speed of speech, as `read_at_once` does: `short` as the program cuts it, `tail` (--tail) has 0.3 s of nothing behind it, as the_short_piece.py (Hearing) has it; `long` (--long) goes on to 2 s behind the name, for the comparison. Printed: numbers, and the list's own words misread."""
import sys, os, json, gzip, re, time, base64, collections, concurrent.futures as cf, numpy as np
sys.path.insert(0, os.environ.get("MIXED") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "../mixed"))
import calls_mixed as c, read_calls as rc
BEFORE, SAID, ENDS = 1.5, .5, .15
def rows(p):
    p = p if os.path.exists(p) else p + ".gz"
    with (gzip.open if p.endswith(".gz") else open)(p, "rt") as f: return [json.loads(l) for l in f if l.strip()]
def pieces(run, L):
    C = rows(run + "/cases.jsonl"); H = {}; ahead = json.load(open(run + "/run.json"))["offset_ms"]   # the lamp's clock less the Mac's: `cases` is by the Mac's
    for m in rows(run + "/lamp/name_heard.jsonl"):
        if "payload_b64" not in m: continue
        b = json.loads(base64.b64decode(m["payload_b64"])); at = m["header"]["at_unix_ms"] - ahead - (b.get("ago_ms") or 0); x = H.setdefault(b["hearing"], dict(first=at, best=0, at=at, last=0)); x["last"] = b.get("score") or 0
        if x["last"] >= x["best"]: x["best"], x["at"] = x["last"], at
    for q in C:
        p = next(s for s in q["said"] if "Lamp" in s["words"]); l = next(x for x in next(z for z in L if z["id"] == q["id"])["lines"] if x["role"] == "person")
        near = [h for h in H.values() if p["from"] - 300 <= h["first"] <= p["from"] + 2500 and h["last"] >= .5]
        if near: h = max(near, key=lambda h: h["last"]); z = l["from"] / 1000; yield dict(run=os.path.basename(run), id=q["id"], sure=h["last"] >= .9, first=z + (h["first"] - p["from"]) / 1000, at=z + (h["at"] - p["from"]) / 1000, call=z)
def read(j):
    p, wav, way = j; x = np.convolve(c.pcm(wav), ROOM); x = np.clip(x * 10 ** ((c.LEVEL - c.level(x)) / 20), -32768, 32767); a = max(0, p["first"] - (SAID if way == "call" else BEFORE)); s = x[int(a * c.RATE):int((max(p["at"], p["first"]) + (2. if way == "long" else ENDS)) * c.RATE)].astype("<i2"); s = np.concatenate([s, np.zeros(int(.3 * c.RATE), "<i2")]).tobytes() if way == "tail" else s.tobytes()
    t = time.monotonic()
    try: told, text, ok = rc.ask(lambda: rc.live(), s, 1e-4)
    except Exception as e: return dict(p, way=way, bad=type(e).__name__)
    return dict(p, way=way, text=text, ended=ok, sound_s=round(len(s) / 2 / c.RATE, 2), took_ms=round((time.monotonic() - t) * 1000))
def main():
    L = json.load(open(sys.argv[1])); out = sys.argv[2]; runs = [r.rstrip("/") for r in sys.argv[3:] if r[0] != "-"]; P = [p for r in runs for p in pieces(r, L)]; done = {(r["run"], r["id"], r["way"]) for r in map(json.loads, open(out)) if "bad" not in r} if os.path.exists(out) else set(); W = {q["id"]: q["wav"] for q in L}; row = 0
    if "--tell" not in sys.argv:
        J = [(p, W[p["id"]], w) for p in P for w in ["long" if "--long" in sys.argv else "tail" if "--tail" in sys.argv else "short"] if (p["run"], p["id"], w) not in done]
        with cf.ThreadPoolExecutor(2) as e, open(out, "a") as f:
            os.chmod(out, 0o600)
            for i in range(0, len(J), 2):
                for r in e.map(read, J[i:i + 2]): row = row + 1 if "bad" in r else 0; f.write(json.dumps(r) + "\n"); f.flush()
                if row > 1: print("two failures in a row, ended"); break
    R = [r for r in map(json.loads, open(out)) if "bad" not in r]
    for run in dict.fromkeys(r["run"] for r in R):
        for w in ("short", "tail", "long"):
            for name, sure in (("sure", True), ("half sure", False)):
                X = [r for r in R if r["run"] == run and r["way"] == w and r["sure"] == sure]; y = [r["id"][-2:] for r in X if rc.name(r["text"])]; T = sorted(r["took_ms"] for r in X)
                if X: print(run, w, name, f"{len(y)} of {len(X)} with Lamp:", " ".join(y), "| without:", " ".join(r["id"][-2:] for r in X if not rc.name(r["text"])), f"| ms with connecting: middle {T[len(T) // 2]}, most {T[-1]}, over 1000: {sum(t > 1000 for t in T)}")
    if "-v" in sys.argv: [print(r["run"][5:], r["id"], r["way"], r["sure"], r["sound_s"], repr(r["text"])) for r in R]
ROOM = np.load(os.path.join(os.path.dirname(os.path.abspath(c.__file__)), "room.npy"))
if __name__ == "__main__": main()
