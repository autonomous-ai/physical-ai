"""Quiet 2 22:40: does the night find a routine in comings and goings alone? deepseek-flash, thinking off, no temperature, as pai-tasks asks."""
import collections, concurrent.futures as cf, json, os, urllib.request
D = json.load(open("night.json"))
def one(j):
    b = json.dumps({"model": "deepseek-flash", "messages": [{"role": "system", "content": D["ask"]}, {"role": "user", "content": D[j[0]] + "\n"}], "thinking": {"type": "disabled"}, "stream": False}).encode()
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    return j[0], json.load(urllib.request.urlopen(q, timeout=90))["choices"][0]["message"]["content"].strip()
with cf.ThreadPoolExecutor(8) as p: R = list(p.map(one, [(k, i) for i in range(20) for k in "AB"]))
json.dump(R, open("night_out.json", "w"))
for k in "AB":
    print("##", k)
    for t, n in collections.Counter(r[1] for r in R if r[0] == k).most_common(): print(n, "x", t.replace("\n", " / "))
