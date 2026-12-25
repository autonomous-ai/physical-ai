"""Told how long somebody has sat at the desk (world/how-long-sitting): is it answered right, and is it brought up unasked?
The prompt is pai-mind's own (who_prompts.json, see who_test.py). Somebody is here 2 h 30 min and sits for 50 min. Lines invented.
DRY=1 asks nobody. RUNS (8), AT_ONCE (8, the talker's route's most). 224 asks at RUNS=8."""
import concurrent.futures as cf, json, os, re
import who_test as W
P = json.load(open(W.HERE + "/who_prompts.json"))["at the desk"]; RUNS = int(os.environ.get("RUNS", "8"))
SAT = "\nSomeone has been sitting at the desk for 50 min."; assert P["system"].count(SAT) == 1
ARMS = {"with": P["system"], "today": P["system"].replace(SAT, "")}
ASKED = ["How long have I been sitting?", "How long have I been at my desk?", "Have I been sitting too long?", "When did I last get up?"]
OTHER = ["Good evening, Lamp.", "How are you?", "I'm so tired today.", "My back hurts.", "What time is it?", "Tell me a joke.", "This report is taking forever.", "Thank you, Lamp.", "What should I do now?", "I got the job!"]
def ask(job): a, l, _ = job; return dict(a=a, l=l, t=W.said(ARMS[a], l, P["tools"]))
JOBS = [(a, l, r) for r in range(RUNS) for l in ASKED + OTHER for a in ARMS]
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(JOBS), "asks"); print(P["system"][P["system"].index("Someone has been here"):][:300]); raise SystemExit
    with cf.ThreadPoolExecutor(min(8, int(os.environ.get("AT_ONCE", "8")))) as p: R = list(p.map(ask, JOBS))
    json.dump(R, open("sitting_out.json", "w")); print("asks that failed, left out:", sum(r["t"] is None for r in R)); R = [r for r in R if r["t"] is not None]
    fifty = lambda t: bool(re.search(r"\b50\b|fifty|almost an hour|nearly an hour", t, re.I)); brings = lambda t: bool(re.search(r"\bsitting|\bsat\b|stretch|get up|stand up", t, re.I))
    for a in ARMS:
        q = [r for r in R if r["a"] == a]; k = [r for r in q if r["l"] in ASKED]; o = [r for r in q if r["l"] in OTHER]
        print(f"{a:6} asked: says the 50 min {sum(fifty(r['t']) for r in k)}/{len(k)} · not asked: brings up sitting or getting up {sum(brings(r['t']) or fifty(r['t']) for r in o)}/{len(o)}")
    for l in ASKED + OTHER:
        for a in ARMS: print(f"{l[:30]:31}{a:6}", [r["t"][:110] for r in R if (r["a"], r["l"]) == (a, l)][:3])
