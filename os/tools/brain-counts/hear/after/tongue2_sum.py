"""tongue2.py's readings: for each thing the readers give, how many lines in another language it finds when it takes at most 1 English line of 50 for one."""
import collections, json, sys
R = [json.loads(l) for l in open(sys.argv[1])]; by = collections.defaultdict(dict)
for r in R:
    if "error" not in r: by[r["k"]][r["who"]] = r
print("read", len(R), "errors", sum("error" in r for r in R))
mean = lambda w: sum(w) / len(w) if w else 0.0
def facts(d):
    n, p = d.get("nova"), d.get("parakeet"); f = {}
    if n: f["nova: no words"] = 0.0 if not n["got"] else 1.0; f["nova: how sure, the words' middle"] = mean(n["words"]); f["nova: the least sure word"] = min(n["words"], default=0)
    if p: f["parakeet: how sure"] = mean(p["words"]); f["parakeet: the least sure word"] = min(p["words"], default=0)
    if n and p:
        a, b = [set("".join(c if c.isalnum() else " " for c in x["got"].lower()).split()) for x in (n, p)]; f["both write the same"] = len(a & b) / max(1, len(a | b))
    if n and d.get("nova-vi"): f["surer as Vietnamese than as English"] = mean(n["words"]) - mean(d["nova-vi"]["words"])
    return f
F = {k: facts(d) for k, d in by.items()}; kind = {k: next(iter(d.values()))["kind"] for k, d in by.items()}
far, near = [k for k in F if kind[k].startswith("another")], [k for k in F if kind[k].startswith(("English", "a call")) and kind[k] != "a call, then another language"]
print("lines in another language", len(far), "| English", len(near))
for name in sorted({n for f in F.values() for n in f}):
    E = sorted(F[k][name] for k in near if name in F[k]); O = [F[k][name] for k in far if name in F[k]]; bar = E[max(1, len(E) // 50)]
    print(f"{name:42} found {sum(x < bar for x in O)} of {len(O)} | English taken {sum(x < bar for x in E)} of {len(E)}")
    for g in sorted(set(kind.values())): X = sorted(F[k][name] for k in F if kind[k] == g and name in F[k]); print(f"      {g:34} least {X[0]:.2f} middle {X[len(X)//2]:.2f} most {X[-1]:.2f} n {len(X)}")
print()
for k in sorted(by):
    if kind[k] != "English": print(kind[k][:16].ljust(17), by[k].get("nova", {}).get("said", "")[:44].ljust(45), *(f"{w}: {r['got'][:60]!r} {mean(r['words']):.2f}" for w, r in sorted(by[k].items())), sep=" | ")
