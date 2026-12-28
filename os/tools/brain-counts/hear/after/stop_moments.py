"""Where did pai-stop hear a word, with the sound of `mic2/over_voice` kept beside it, and inside one of our own played lines (1 s before to 1 s after)? stop_moments.py -> stop_moments.json. Numbers alone are printed."""
import glob, gzip, json, os, base64, collections, concurrent.futures as cf
L = os.path.expanduser("~/lamp-sessions/")
def op(p): return gzip.open(p + ".gz", "rt", errors="ignore") if os.path.exists(p + ".gz") else open(p, errors="ignore")
def there(p): return os.path.exists(p) or os.path.exists(p + ".gz")
def one(d):
    S = []
    for l in op(d + "/stop_heard.jsonl"):
        try: r = json.loads(l); b = json.loads(base64.b64decode(r["payload_b64"])); h = r["header"]
        except Exception: continue
        S.append((h["at_us"], h.get("at_unix_ms"), {k: v for k, v in b.items() if not isinstance(v, (list, dict))}))
    return d, S
if __name__ == "__main__":
    D = sorted({os.path.dirname(p) for p in glob.glob(L + "*/*/stop_heard.jsonl*") + glob.glob(L + "*/stop_heard.jsonl*") if there(os.path.dirname(p) + "/mic2_over_voice.jsonl")})
    with cf.ProcessPoolExecutor(6) as p: R = dict(p.map(one, D))
    P = []
    for f in glob.glob(os.path.expanduser("~/lamp-camera/*/cases.jsonl*")):
        if os.path.getsize(f) > 2.4e8: continue
        try:
            for l in (gzip.open(f, "rt", errors="ignore") if f.endswith("gz") else open(f, errors="ignore")):
                i = l.find('"a":'); c = l[:i].rstrip().rstrip(",") + "}" if i > 0 else l
                try: P += [(s["from"], s["to"], s["words"], os.path.basename(os.path.dirname(f))) for s in json.loads(c).get("said", [])]
                except ValueError: pass
        except (OSError, EOFError): pass
    P.sort(); json.dump([dict(d=d, at_us=u, at=m, **b, line=next((q for q in P if m and q[0] - 1000 <= m <= q[1] + 1000), None)) for d, s in R.items() for u, m, b in s], open(os.path.dirname(os.path.abspath(__file__)) + "/stop_moments.json", "w"))
    A = json.load(open(os.path.dirname(os.path.abspath(__file__)) + "/stop_moments.json")); print(len(D), "recordings with both,", len(A), "moments,", len(P), "played lines,", sum(bool(a["line"]) for a in A), "inside one"); print(collections.Counter(os.path.basename(os.path.dirname(a["d"])) for a in A if a["line"]).most_common(12)); print(collections.Counter(a["line"][2][:26] for a in A if a["line"]).most_common(20)); print({k: v for k, v in A[0].items() if k not in ("d", "line")} if A else None)
