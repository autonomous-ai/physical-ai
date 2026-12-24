"""Quiet 2 22:40: does the night find a routine in comings and goings alone? deepseek-flash, thinking off, no temperature, as pai-tasks asks."""
import collections, concurrent.futures as cf, json, os, urllib.request
D = json.load(open("night.json")); a = " If there are none, write: none"; assert D["ask"].endswith(a)
N1 = D["ask"][:-len(a)] + " Somebody may come and go at other times each day: then there is no routine, however often they came, and that is just as good an answer. If there are none, write: none"
N2 = D["ask"][:-len(a)] + " First write down, for each thing you think may be one, the time it happened on each of the days, a line each. Then keep only those whose times are nearly the same from day to day, and write them in the form above, after those lines. Somebody who comes and goes at other times each day has no routine: then write: none"
W = {"now": D["ask"], "said that none is fine": N1, "times first": N2}
def one(j):
    b = json.dumps({"model": "deepseek-flash", "messages": [{"role": "system", "content": W[j[2]]}, {"role": "user", "content": D[j[0]] + "\n"}], "thinking": {"type": "disabled"}, "stream": False}).encode()
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    return j[0], j[2], json.load(urllib.request.urlopen(q, timeout=90))["choices"][0]["message"]["content"].strip()
with cf.ThreadPoolExecutor(8) as p: R = list(p.map(one, [(k, i, w) for i in range(12) for k in "AB" for w in W if w != "now"]))
json.dump(R, open("night_out2.json", "w"))
import re
F = lambda t: re.findall(r"^- \d\d:\d\d (?:daily|mon-fri|sat-sun|[a-z]{3}(?:,[a-z]{3})*): .*$", t, re.M)
for w in W:
    for k in "AB":
        q = [r[2] for r in R if r[0] == k and r[1] == w]
        if q: print("##", w, k, "lines a run", [len(F(t)) for t in q], "| runs with none", sum(not F(t) for t in q), "of", len(q), "|", [F(t)[:4] for t in q[:3]], "| end:", [t[-60:].replace("\n", " / ") for t in q[:3]])
