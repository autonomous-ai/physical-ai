"""I call it, and it's there: of every played line that begins with "Hey Lamp", how many the lamp took and kept, by what, and what of the rest. called.py RUN ... [-v]   (folders with cases.jsonl[.gz])
Taken: the last settled `call/verdict` of a line heard while it was said, or up to 6 s behind it, is open. A second look can let it go without a word in the verdict, so what counts is `mind/decision`: said or did something for the line. Rest: nothing of the lamp's and no played line in the 35 s before (a talk stays open some 30 s)."""
import sys, os, json, gzip, re, collections
def cases(run):
    f = run + "/cases.jsonl"; f = f if os.path.exists(f) else f + ".gz"
    for l in (gzip.open(f, "rt") if f.endswith("gz") else open(f)):
        try: yield json.loads(l)
        except ValueError: pass
def calls(run):
    last = 0
    for c in cases(run):
        E = c["events"]; voice = [e["at"] for e in E if e["t"] == "voice/phrase" or e["t"] == "voice/saying"]
        for s in c["said"]:
            f, t = s["from"], s["to"]; w = re.sub(r"\[\[.*?\]\]", " ", s["words"]); before = max([last] + [v for v in voice if v < f]); last = max(last, t)
            if not re.match(r"\W*hey,? lamp\b", w, re.I): continue
            L = {e["b"]["line"] for e in E if e["t"] == "hearing/line" and f - 300 < e["at"] < t + 6000}; old = {e["b"]["line"] for e in E if e["t"] == "hearing/line" and e["at"] <= f - 300 and e["b"].get("words")}; L -= old  # a line that a noise had begun, and that got its first words with the call, is the call's
            V = collections.defaultdict(list)
            for e in E:
                if e["t"] == "call/verdict" and e["b"].get("settled") and e["b"].get("line") in L: V[e["b"]["line"]].append((e["at"], bool(e["b"]["called"].get("open")), e["b"]["called"].get("why")))
            D = [e["b"] for e in E if e["t"] == "mind/decision" and e["b"].get("cause_id") in L]; ans = any(d.get("said") or d.get("acts") for d in D); quiet = [d.get("quiet") for d in D if d.get("quiet")]
            n = max([e["b"].get("score") or 0 for e in E if e["t"] == "name/heard" and f - 300 <= e["at"] <= f + 3500] or [0]); op = [v[-1] for v in V.values() if v[-1][1]]; was = any(x[1] for v in V.values() for x in v)
            got = " / ".join(e["b"]["words"] for e in E if e["t"] == "hearing/line" and e["b"]["line"] in L and e["b"].get("final") and e["b"].get("words"))
            yield dict(run=os.path.basename(run.rstrip("/")), id=c["id"], voice=s["voice"], words=w, rest=f - before > 35000, sound=n >= .9, some=n >= .5, taken=bool(op), ans=ans, quiet=quiet, why=op[0][2] if op else None, back=was and not op, line=bool(L), got=got, room=c.get("room"))
if __name__ == "__main__":
    R = [r for a in sys.argv[1:] if a != "-v" for r in calls(a)]
    for nm, k in (("run", "run"), ("voice", "voice")):
        for v in sorted({r[k] for r in R}): Z = [r for r in R if r[k] == v]; print(nm, v, len(Z), "taken", sum(r["taken"] for r in Z), "answered", sum(r["ans"] for r in Z))
    for rest in (True, False):
        Z = [r for r in R if r["rest"] == rest]; print("at rest" if rest else "in a talk", len(Z), "| sound sure", sum(r["sound"] for r in Z), "| taken and kept", sum(r["taken"] for r in Z), dict(collections.Counter(r["why"] for r in Z)), "| said or did something for it", sum(r["ans"] for r in Z), "| taken, and nothing came", sum(r["taken"] and not r["ans"] for r in Z), "| no line at all", sum(not r["line"] for r in Z), "| sound not sure:", sum(not r["sound"] for r in Z), "of them taken", sum(r["taken"] and not r["sound"] for r in Z))
    if "-v" in sys.argv: [print("--", r["run"], r["id"], r["voice"], ("| taken, nothing came " + str(r["why"]) + str(r["quiet"])) if r["taken"] else "| never", r["words"][:60], "->", r["got"][:90]) for r in R if not r["ans"]]
