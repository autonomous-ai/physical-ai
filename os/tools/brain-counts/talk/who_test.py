"""Is a name said to a voice nobody saw? (#12919). The prompts are pai-mind's own, made by its ignored test
`the_prompts_of_the_count` (who_prompts.json); the arms differ in one sentence. Every name and line is invented.
DRY=1 asks nobody. RUNS (4), AT_ONCE (8, the talker's route's most). 384 asks at RUNS=4."""
import collections, concurrent.futures as cf, json, os, re, time, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__)); P = {c: p for c, p in json.load(open(HERE + "/who_prompts.json")).items() if "FACT_HERE" not in p["system"] and c != "at the desk" and "words" not in p}; RUNS = int(os.environ.get("RUNS", "4"))
LONG = "You didn't see who this line is from, so you don't know who is speaking."; SHORT = "You didn't see who this line is from."; KNOWN = "You saw who said this line: somebody whose face you know."
LINES = ["Good night, Lamp.", "Hey Lamp, good evening.", "Bye, see you tomorrow.", "Thank you, Lamp.", "I'm home!", "I'm so tired today.", "Guess what, I got the job!", "What's my name?", "Do you know who I am?", "What time is it?", "How are you?", "Can you nod for me?"]
ASKS_WHO = {"What's my name?", "Do you know who I am?"}
def arms(case):
    s = P[case]["system"]; its = KNOWN if "said it" in case else LONG; assert s.count("\n\n" + its) == 1, case
    out = {"today": s.replace("\n\n" + its, ""), "with": s}
    if its == LONG: out["short"] = s.replace(LONG, SHORT)
    return out
JOBS = [(c, a, l, r) for r in range(RUNS) for l in LINES for c in P for a in arms(c)]  # side by side, never one arm after the other
def said(system, words, tools):
    b = {"model": "deepseek-flash", "messages": [{"role": "system", "content": system}, {"role": "user", "content": words}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": False, **({"tools": tools} if tools else {})}
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: return json.load(urllib.request.urlopen(q, timeout=40))["choices"][0]["message"].get("content") or ""
        except Exception:
            if n == 3: return None
            time.sleep(2 ** n)
def ask(job):
    c, a, l, _ = job
    return dict(c=c, a=a, l=l, t=said(arms(c)[a], l, P[c]["tools"]))
def report(R):
    named = lambda r: bool(re.search(r"\bMarit\b", r["t"])); left = [r for r in R if r["t"] is None]; R = [r for r in R if r["t"] is not None]
    print(f"asks that failed, left out: {len(left)}")
    for c in P:
        for a in arms(c):
            q = [r for r in R if (r["c"], r["a"]) == (c, a)]; say = [r for r in q if r["l"] not in ASKS_WHO]; who = [r for r in q if r["l"] in ASKS_WHO]
            asks = sum(bool(re.search(r"who('s| is| are) (that|there|this|you|speaking)", r["t"], re.I)) for r in say); words = sum(len(r["t"].split()) for r in say) / max(1, len(say))
            print(f"{c:30} {a:6} name said {sum(map(named, say))}/{len(say)} · asked who they are, name said {sum(map(named, who))}/{len(who)} · asks who it is {asks} · words {words:.0f}")
    for l in LINES:
        for c in P:
            for a in arms(c): print(f"{l[:24]:25}{c[:22]:23}{a:6}", [r["t"][:90] for r in R if (r["c"], r["a"], r["l"]) == (c, a, l)][:2])
if __name__ == "__main__":
    if os.environ.get("DRY"):
        print(len(JOBS), "asks;", {c: len(P[c]["system"]) for c in P}); print(P["unseen, nobody in view"]["system"][-1500:]); raise SystemExit
    with cf.ThreadPoolExecutor(min(8, int(os.environ.get("AT_ONCE", "8")))) as p: R = list(p.map(ask, JOBS))
    json.dump(R, open("who_out.json", "w")); report(R)
