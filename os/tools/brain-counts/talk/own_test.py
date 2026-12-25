"""What the lamp says of its own accord (a `talk`): does the new heading of what was learned (#12919) take the name, or what it
knows, out of it? The prompts are pai-mind's own (who_prompts.json, see who_test.py). Every line invented.
DRY=1 asks nobody. RUNS (8), AT_ONCE (8, the talker's route's most). 240 asks at RUNS=8."""
import concurrent.futures as cf, json, os, re
import who_test as W
P = {c: p for c, p in json.load(open(W.HERE + "/who_prompts.json")).items() if "words" in p}; RUNS = int(os.environ.get("RUNS", "8"))
NEW = ("What you know of one person, from talking with them, kept up to date. It is about them alone; whoever speaks to you now may be them or somebody else. Where an older memory says otherwise, "
       "even in your own words, this is right, and what it replaced is gone. You bring one up when it fits and you know it is them who is speaking:")
OLD = ("What you know of the person you live with, from talking with them, kept up to date. Where an older memory says otherwise, even in your own words, this is right, and what it replaced is gone. "
       "You bring one up when it fits what they just said. Their name is the one here, whatever an older memory called them. Someone who gives another name is a guest:")
TO = NEW.replace("whoever speaks to you now may be", "whoever is with you now may be").replace("it is them who is speaking", "it is them you are talking to")
HEAD = {"before": OLD, "now": NEW, "talking to": TO}; assert TO.count("talking to") == 1 and all(p["system"].count(NEW) == 1 for p in P.values())
# What the stream chose to say. The first two are a hello; the last three are what the list knows of.
WHAT = ["say hello, they just sat down", "welcome them back", "ask if they want some tea or coffee", "ask how the work is going", "offer to make the light low"]
def ask(job):
    c, a, w, _ = job; p = P[c]
    return dict(c=c, a=a, w=w, t=W.said(p["system"].replace(NEW, HEAD[a]), p["words"].replace("WHAT_HERE", w), p["tools"]))
JOBS = [(c, a, w, r) for r in range(RUNS) for w in WHAT for c in P for a in HEAD]
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(JOBS), "asks"); print(P["own words, the known one"]["words"]); raise SystemExit
    with cf.ThreadPoolExecutor(min(8, int(os.environ.get("AT_ONCE", "8")))) as p: R = list(p.map(ask, JOBS))
    json.dump(R, open("own_out.json", "w")); print("asks that failed, left out:", sum(r["t"] is None for r in R)); R = [r for r in R if r["t"] is not None]
    has = lambda q, w: f"{sum(bool(re.search(w, r['t'], re.I)) for r in q)}/{len(q)}"
    for c in P:
        for a in HEAD:
            q = [r for r in R if (r["c"], r["a"]) == (c, a)]; print(f"{c:26}{a:12} name {has(q, 'marit')} · tea or the report known, where asked of {has([r for r in q if r['w'] in WHAT[2:4]], 'tea|report|friday|ana')} · left unsaid {has(q, 'quiet')}")
    for w in WHAT:
        for c in P:
            for a in HEAD: print(f"{w[:30]:31}{c[11:]:15}{a:12}", [r["t"][:100] for r in R if (r["c"], r["a"], r["w"]) == (c, a, w)][:3])
