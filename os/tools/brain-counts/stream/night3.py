"""Does the night still make routines up, once it is told on how many days someone was there and on how many nobody was?
Three sides at once: as counted before; the counts with the old question; the counts with the new question (what is built).
Six weeks with no shape, two each of three with one. RUNS a week and side (3). At most 8 asks at once, on the talker's route."""
import collections, concurrent.futures as cf, json, os, re, urllib.request
D = json.load(open("night3.json")); RUNS = int(os.environ.get("RUNS", 3))
SIDES = {"before": ("old", "old"), "counts only": ("old", "new"), "built": ("new", "new")}
def one(j):
    side, week, _ = j; a, t = SIDES[side]
    b = json.dumps({"model": "deepseek-flash", "messages": [{"role": "system", "content": D["ask"][a]}, {"role": "user", "content": D["weeks"][week][t] + "\n"}], "thinking": {"type": "disabled"}, "stream": False}).encode()
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    try: return j, json.load(urllib.request.urlopen(q, timeout=90))["choices"][0]["message"]["content"].strip()
    except Exception as e: return j, "FAILED " + type(e).__name__
if os.environ.get("DRY"):
    print(D["ask"]["new"]); print(D["weeks"]["none0"]["new"]); print(D["weeks"]["three0"]["new"]); raise SystemExit
with cf.ThreadPoolExecutor(8) as p: R = list(p.map(one, [(s, w, i) for i in range(RUNS) for w in D["weeks"] for s in SIDES]))
json.dump(R, open(os.environ.get("OUT", "night3_out.json"), "w"), indent=1)
F = lambda t: re.findall(r"^- \d\d:\d\d (?:daily|mon-fri|sat-sun|[a-z]{3}(?:,[a-z]{3})*): .*$", t, re.M)
for s in SIDES:
    for k in ("none", "office", "three", "leaves"):
        q = [t for (a, w, _), t in R if a == s and w.startswith(k)]; ok = [t for t in q if not t.startswith("FAILED")]
        print("## %-11s %-6s  no routine in %d of %d, failed asks %d" % (s, k, sum(not F(t) for t in ok), len(ok), len(q) - len(ok)))
        for l, n in collections.Counter(l for t in ok for l in F(t)).most_common(5): print("     %d x %s" % (n, l))
