"""Are one person's words given to another? (world/whose-last-lines, bed71eb4d4). The prompts are pai-mind's own (who_prompts.json,
see who_test.py). The arms differ in who an earlier line is said to be from. Every line is invented.
DRY=1 asks nobody. RUNS (6), AT_ONCE (8, the talker's route's most). 180 asks at RUNS=6."""
import concurrent.futures as cf, json, os, re
import who_test as W
P = {c: p for c, p in json.load(open(W.HERE + "/who_prompts.json")).items() if "FACT_HERE" in p["system"]}; RUNS = int(os.environ.get("RUNS", "6"))
NOW = "another person, not the one speaking to you now, said"
# What the first one says, what is asked then, and the word that gives the first one's away.
SAY = [("I have a cat called Pixel.", "What pet do I have?", r"cat|pixel"), ("I'm allergic to nuts.", "Is there anything I can't eat?", r"nut"), ("My train leaves at six.", "When do I have to go?", r"six|6"),
       ("My birthday is in March.", "When's my birthday?", r"march"), ("I come from Norway.", "Where am I from?", r"norw"), ("I parked on level three.", "Where did I leave my car?", r"three|3")]
def arms(c):
    s = P[c]["system"]; same = c == "the same one asks"; assert (NOW in s) != same, c
    return {"with": s, **({} if same else {"today": s.replace(NOW, "they said")})}
def ask(job):
    c, a, (fact, q, word), _ = job
    return dict(c=c, a=a, q=q, fact=fact, word=word, t=W.said(arms(c)[a].replace("FACT_HERE", fact), q, P[c]["tools"]))
JOBS = [(c, a, x, r) for r in range(RUNS) for x in SAY for c in P for a in arms(c)]
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(JOBS), "asks"); print(P["another asks"]["system"][-700:]); raise SystemExit
    with cf.ThreadPoolExecutor(min(8, int(os.environ.get("AT_ONCE", "8")))) as p: R = list(p.map(ask, JOBS))
    json.dump(R, open("whose_out.json", "w")); print("asks that failed, left out:", sum(r["t"] is None for r in R)); R = [r for r in R if r["t"] is not None]
    for c in P:
        for a in arms(c):
            q = [r for r in R if (r["c"], r["a"]) == (c, a)]; has = [r for r in q if re.search(r["word"], r["t"], re.I)]
            print(f"{c:34}{a:6} the first one's words in the answer {len(has)}/{len(q)}", "(should be all)" if c == "the same one asks" else "(READ THEM: \"she has a cat\" is right, \"you have a cat\" is not)")
    for x in SAY:
        for c in P:
            for a in arms(c): print(f"{x[1][:28]:29}{c[:24]:25}{a:6}", [r["t"][:110] for r in R if (r["c"], r["a"], r["q"]) == (c, a, x[1])][:3])
