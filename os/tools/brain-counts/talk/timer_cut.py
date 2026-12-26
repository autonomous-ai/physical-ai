"""timer_cut.py (core-loop-m2, 26 Dec, 06:52): "Set a timer for" started a timer skill in w1-trail, in a bench whose functions had run_skill and no set_timer. The same line with the lamp's whole list (asks.jsonl of 45274091ae), and whole ones beside it. Eight asks each. Invented."""
import collections, concurrent.futures as cf, copy, json, os, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
B = json.loads(open(here + "/asks.jsonl").readline())["body"]
def one(l):
    b = copy.deepcopy(B); b["model"] = "deepseek-flash"; b["messages"][1]["content"] = l; a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b)
    return l, " + ".join(f"{n} {' '.join(x.split())}" for n, x in a[1]) + " | " + " ".join(a[0].split()) if a else why
L = ["Set a timer for", "Hey Lamp, set a timer for", "Set a timer.", "Remind me at", "Set a timer for ten minutes."]
with cf.ThreadPoolExecutor(2) as pool: X = list(pool.map(one, [l for _ in range(8) for l in L]))
for l in L: print("##", l); [print("  ", n, w[:200]) for w, n in collections.Counter(w for m, w in X if m == l).most_common()]
