"""An hour of television with nobody there: how often does the lamp think it was called? tv_hour.py SESSION [read OUT.jsonl]
Awake, by the lamp itself: lines taken (`call/verdict` settled and open), by what, and answered. Asleep, by the PM's (b): a hearing is a waking if its sound was sure (0.9), or if from 0.5 on our own reader wrote "Lamp" in it.
With `read` each hearing from 0.5 on is cut (1.5 s before it began to 3 s behind it) and given to our own Parakeet alone. Bars (PM, 28 Dec): at most one waking in the hour; at most 1 in 100 of the sure sounds with the name written."""
import sys, os, json, re, base64, collections, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after"]; import half_heard as hh
def rows(f):
    if not hh.there(f): return
    for l in hh.op(f):
        try: r = json.loads(l); yield r["header"], json.loads(base64.b64decode(r["payload_b64"]))
        except Exception: pass
if __name__ == "__main__":
    s = sys.argv[1]; N = hh.names(s)[1]; T = [k / 1000 + o for k, (_, o) in N.items()]; at = [h["at_unix_ms"] for h, _ in rows(s + "/hearing_line.jsonl")]; V = {}
    for h, b in rows(s + "/call_verdict.jsonl"):
        if b.get("settled"): V[b["line"]] = b["called"]
    A = collections.Counter(b.get("cause") for _, b in rows(s + "/mind_decision.jsonl") if b.get("said") or b.get("acts")); hrs = (max(at) - min(at)) / 3.6e6 if at else 0
    print(f"{hrs:.2f} h | lines {len(V)} | taken {sum(bool(c.get('open')) for c in V.values())} {dict(collections.Counter(c.get('why') for c in V.values() if c.get('open')))} | did or said something, by cause {dict(A)}"); print("hearings from 0.5 on", sum(v[0] >= .5 for v in N.values()), "| sure", sum(v[0] >= .9 for v in N.values()))
    if len(sys.argv) > 2:
        hh.H = H + "/tv"; os.makedirs(H + "/tv/half", exist_ok=True); W = [dict(session=s, hearing=k, score=v[0], a=k - 1_500_000, b=k + 3_000_000) for k, v in N.items() if v[0] >= .5]; M = hh.cut((s, W)); import stop_read as q
        q.H = H + "/tv"; os.path.islink(H + "/tv/stops") or os.symlink("half", H + "/tv/stops")
        with cf.ThreadPoolExecutor(2) as e: R = list(e.map(q.read, [(m, "parakeet") for m in M]))
        open(sys.argv[3], "w").write("\n".join(json.dumps(r) for r in R)); ok = lambda r: bool(re.search(r"\blamp\b", r.get("got") or "", re.I)); print("cut", len(M), "errors", sum("error" in r for r in R)); S = [r for r in R if r["score"] >= .9]
        print("sure", len(S), "of them with the name written", sum(map(ok, S)), "| half heard", len(R) - len(S), "with the name written", sum(ok(r) for r in R if r["score"] < .9), "| wakings by (b)", sum(ok(r) or r["score"] >= .9 for r in R))
