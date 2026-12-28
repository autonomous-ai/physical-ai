"""Awake: a called line's whole reading (`again: better` or `none`) of short sound: has it the name? By the length read and by whether "Hey Lamp" stood alone. Kept lists of 27 and 28 Dec, played lines alone."""
import concurrent.futures as cf, glob, gzip, json, os, re, collections
def one(f):
    out = []
    f = f if os.path.exists(f) else f + '.gz'  # packed meanwhile
    for l in (gzip.open(f, "rt", errors="ignore") if f.endswith(".gz") else open(f, errors="ignore")):
        if '"again"' not in l: continue
        try: c = json.loads(l)
        except ValueError: continue
        E = c.get("events") or []; S = c.get("said") or []
        for s in S:
            if not re.match(r"\s*hey lamp\b", s["words"], re.I): continue
            first = True; by = [(e['b'].get('sound') or {}).get('heard_by') for e in E if e['t'] == 'hearing/line' and s['from'] <= e['at'] <= s['to'] + 6000 and (e['b'].get('sound') or {}).get('heard_by')]
            if by[:1] != ['parakeet']: continue
            for e in E:
                if e["t"] != "hearing/line" or not s["from"] <= e["at"] <= s["to"] + 6000: continue
                g = e["b"].get("again")
                if g in ("better", "none") and first:
                    first = False; ms = (e["b"].get("sound") or {}).get("for_ms") or 0
                    out.append((os.path.basename(os.path.dirname(f)), ms, g, bool(re.search(r"\blamp\b", e["b"].get("words") or "", re.I)), bool(re.match(r"\s*hey lamp[.,!]?\s*(\[\[.*?\]\])?\s*$", s["words"], re.I)), s["voice"]))
    return out
if __name__ == "__main__":
    F = [f for f in glob.glob("/Users/autonomous/lamp-camera/*/cases.jsonl*") if os.path.getmtime(f) > 1798300000 and os.path.getsize(f) < 2.4e8]
    with cf.ProcessPoolExecutor(6) as p: R = [x for o in p.map(one, F, chunksize=4) for x in o]
    print(len(F), "lists", len(R), "first whole readings")
    for a, b in ((0, 1500), (1500, 2000), (2000, 2700), (2700, 4000), (4000, 99999)):
        X = [r for r in R if a < r[1] <= b]; print(f"{a}-{b} ms: {len(X)} read, name in {sum(r[3] for r in X if r[2]=='better')}, nothing written {sum(r[2]=='none' for r in X)}; Hey Lamp alone {sum(r[4] for r in X)}, of them with the name {sum(r[3] for r in X if r[4])}")
