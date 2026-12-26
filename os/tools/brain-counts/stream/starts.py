"""starts.py (core-loop-m2, 27 Dec, 04:41, before any run). Results' 24 moments (efd2762d8e, skill-start/moments.jsonl): does the right skill start by itself, and none where none is right?
Asked as fits.rs asks it (7-u4): fits.md, the skills that are on with their `when`, how long ago each was last done; then the day so far, the time, the facts, what happened just now. The whole `right` is left out.
The pages with a time of their own (desk-plan, close-week) aren't on this list on the lamp either: the scheduler starts them. So here `none` is right for S05 and S13, and they are counted apart.
What it sees is told in words ("you saw"), more than the lamp's eyes give today. RUNS (3). Qwen thinking a little first (effort low), two at once, no temperature change (0.3). LOW=0: no thinking. KNOWS=1 (04:42): without what it "saw": who is there, how long, the air, what was said and what it did, which is all its programs tell this question today."""
import concurrent.futures as cf, json, os, re, sys, time, urllib.request
D = os.path.dirname(os.path.abspath(__file__)); BASE, KEY = os.environ.get("LAMP_SENSOR_RELAY_BASE", ""), os.environ.get("LAMP_SENSOR_RELAY_KEY", "")
WHEN = {s: re.search(r"^when: (.*)$", open(f"{D}/{s}.md").read(), re.M)[1] for s in ("sip-of-water", "stuffy-air", "wind-down", "morning-agenda")}
def long(m): return f"{int(m // 60)} h {int(m % 60)} min" if m >= 60 and m % 60 else f"{int(m // 60)} h" if m >= 60 else f"{int(m)} min" if m >= 1 else f"{int(m * 60)} s"
def feel(p): return "not stuffy" if p < 800 else "fine" if p < 1200 else "stuffy" if p < 2000 else "very stuffy"
def told(r):
    r = {k: v for k, v in r.items() if k != "right"}; on = [s for s in r["installed"]["on"] if s in WHEN]; did = {}
    for h in r["happened"]:
        for s in on:
            if h["what"].startswith(s + " completed"): did[s] = h["ago_min"]
    list_ = "\n".join(f"- {s}: {WHEN[s]}" + (f" You last did it {long(did[s])} ago." if s in did else "") for s in on)
    system = open(f"{D}/fits.md").read().strip().replace("SKILLS", list_)
    t = "Now:\n" + f"It is {r['clock'][:5]} on {r['day']}.\n"
    for i, h in enumerate(r["here"]):
        who = h["who"].replace("owner ", ""); person = f"{who}, the person you live with" if h["who"].startswith("owner") or i == 0 and h["who"] not in ("guest", "coworker") else "somebody you don't know"
        t += f"In view (t{i + 1}): {person}, for {long(h['since_min'])}.\n"
    if len(r["here"]) == 1: t += "Nobody else is in view.\n"
    if "calendar_linked" in r: t += "Linked accounts, which your skills can read: Google Calendar.\n" if r["calendar_linked"] else "No account is linked, so no skill of yours can read a calendar or mail.\n"
    t += f"Your light is on: {r['light']}.\n" + f"Someone has been sitting at the desk for {long(r['here'][0]['since_min'])}.\n"
    if r.get("air"):
        c, a = r["air"]["co2_ppm"], r["air"]["minutes_ago"]; since = max([m for p, m in zip(c, a) if feel(p) == feel(c[-1])]); t += f"Stuffiness from CO₂: {feel(c[-1])}" + (f" for {long(since)}" if since else "") + f".\nCO₂: {c[-1]} ppm.\n"
    for w in r["standing_wishes"]: t += f"They asked of you: {w}\n"
    ev = [(h["ago_min"] * 60, "you did " + h["what"].split(" ")[0] if " completed" in h["what"] and h["what"].split(" ")[0] in r["installed"]["on"] else "you saw or were told: " + h["what"]) for h in r["happened"]]
    ev += [(x["ago_s"], f"heard in the room, {x['who'].replace('owner ', '')}: " + json.dumps(x["words"], ensure_ascii=False)) for x in r["heard_last"]] + [(s["ago_min"] * 60, "you said: " + json.dumps(s["words"], ensure_ascii=False) + (", and they answered" if s.get("answered") else "")) for s in r["lamp_said_lately"]]
    if len(r["happened"]) and "air" in r and len(r["air"]["co2_ppm"]) > 1: ev += [(m * 60, f"CO₂ was {p} ppm") for p, m in list(zip(r["air"]["co2_ppm"], r["air"]["minutes_ago"]))[:-1]]
    ev += [(5, "you saw: " + " ".join(h["who"].replace("owner ", "") + ": " + h["doing"] for h in r["here"])), (0, "you saw: " + r["new"])]
    if os.environ.get("KNOWS"): ev = [(s, w) for s, w in ev if not w.startswith("you saw") and not w.startswith("CO₂ was")]
    t += "Just now, oldest first:\n" + "".join(f"  - {long(s / 60)} ago, {w}\n" for s, w in sorted(ev, key=lambda x: -x[0]))
    if did: s = min(did, key=did.get); t += f"The last of these you did was {s}, {long(did[s])} ago.\n"
    return system, t, on
def ask(j):
    r, n = j; system, t, on = told(r)
    b = {"model": "qwen/qwen4-35b-a3b", "temperature": .3, "messages": [{"role": "system", "content": system}, {"role": "user", "content": t}], **({"chat_template_kwargs": {"enable_thinking": False}} if os.environ.get("LOW") == "0" else {"reasoning_effort": "low"})}
    q = urllib.request.Request(BASE, json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + KEY, "User-Agent": "count"}); t0 = time.time()
    try: a = json.load(urllib.request.urlopen(q, timeout=120))["choices"][0]["message"]["content"] or ""
    except Exception as e: a = "FAILED " + type(e).__name__
    w = re.match(r"\W*([\w-]*)", a)[1]; return r["id"], n, w if w in on else "none" if w.lower() == "none" else "?" , a.strip()[:140], time.time() - t0
if __name__ == "__main__":
    L = [json.loads(l) for l in open(f"{D}/moments.jsonl")]
    if os.environ.get("DRY"): s, t, _ = told(next(r for r in L if r["id"] == os.environ["DRY"])); print(s[:900], "\n=====\n", t); sys.exit()
    N = int(os.environ.get("RUNS", 3))
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(ask, [(r, n) for n in range(N) for r in L]))
    json.dump(R, open(os.environ["OUT"], "w")); tot = {}
    for r in L:
        x = [a for a in R if a[0] == r["id"]]; sched = r["right"]["skill"] in ("desk-plan", "close-week"); right = "none" if sched else r["right"]["skill"]
        k = "scheduled" if sched else "one fits" if right != "none" else "none fits"; ok = sum(a[2] == right for a in x); g = tot.setdefault(k, [0, 0, 0]); g[0] += ok; g[1] += len(x); g[2] += ok == len(x)
        print(f"{r['id']} {k:9} right {right:14} {ok}/{len(x)} " + " || ".join(a[3][:110] for a in x if a[2] != right))
    S = sorted(a[4] for a in R); print("ROW", {k: f"{a} of {b}, all right in {c}" for k, (a, b, c) in tot.items()}, "failed", sum(a[3].startswith("FAILED") for a in R), "median s", round(S[len(S) // 2], 1), "longest", round(S[-1], 1))
