"""again7 with one side more (the PM's 8046583376): its voice told as its own, not as another that is busy. What it has just said, to whom, whether
the end was heard, and that it now waits for their reply. today: step 1's words; own: the same and those facts, their line not told again;
facts: own without "You are waiting for their reply now.", which isn't so after every line (Reviewer 5, 8046973986).
RUNS=9 is the 72 misheard runs for each side. OPDIR=step1 takes step 1's own opening. DRY=1 prints the moments and asks nobody. Stream's route."""
import collections, concurrent.futures as cf, json, os
os.environ.setdefault("OPDIR", "step1")
import again7 as A
THEN, ARMS = A.moment, ("today", "own", "facts")
WAITS = " You are waiting for their reply now."
def own(n, li, late):
    """The facts of its own voice at step `n`: about to answer, speaking, or done."""
    mis = li < 4; bits = [A.L[li][1], A.L[li][2]] if mis else A.Q[li - 4][1]
    if n == 0: return "You are about to answer them yourself, aloud.\n"
    if n <= 2 or not mis: return f'You are speaking to them now, and have said so far: "{" ".join(bits[:n])}"\n'
    return f'You said to them, {(2, 4)[n - 3]} s ago: "{" ".join(bits)}" You were cut short there, so they may not have heard the end.{WAITS}\n'
def moment(n, arm, li, late, asked):
    m, h, line, first = THEN(n, "today", li, late, asked)
    if arm != "today":
        at = "Heard since the last moment:" if "Heard since the last moment:" in m else "Your camera's newest picture"
        assert m.count(at) == 1; m = m.replace(at, (own(n, li, late) if arm == "own" else own(n, li, late).replace(WAITS, "")) + at)
    return m, h, line, first
A.moment = moment
if __name__ == "__main__":
    if os.environ.get("DRY"): [print(f"-- {arm}, late {late}, step {n}\n" + moment(n, arm, 0, late, [])[0]) for arm in ARMS for late in (False, True) for n in range(5)]; raise SystemExit
    lines = range(8 if os.environ.get("QUESTIONS") else 4)
    J = [(a, l, late, r) for r in range(int(os.environ.get("RUNS", "9"))) for l in lines for late in (False, True) for a in ARMS]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "8"))) as p: R = list(p.map(A.run, J))
    json.dump(R, open(os.environ.get("OUT", "own8.json"), "w"))
    for kind, f in (("misheard", lambda l: l < 4), ("question", lambda l: l >= 4)):
        for late in (False, True, None):
            for a in ARMS:
                q = [x for x in R if x["arm"] == a and f(x["l"]) and late in (None, x["late"])]
                if q: print(f"{kind} {('late', 'early', 'all')[0 if late else 2 if late is None else 1]:5} {a:5} runs {len(q)} | asked to speak in {sum(any(s['talk'] for s in x['steps']) for x in q)} | heard again {sum(any(s.get('heard') for s in x['steps']) for x in q) if kind == 'misheard' else '-'} | by step {[sum(any(s['n'] == n and s['talk'] for s in x['steps']) for x in q) for n in range(5)]}")
    for a in ARMS: print("##", a, collections.Counter(s["talk"][0][:70] for x in R if x["arm"] == a for s in x["steps"] if s.get("heard")).most_common(12))
