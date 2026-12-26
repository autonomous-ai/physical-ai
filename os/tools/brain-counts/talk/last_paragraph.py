"""last_paragraph.py (core-loop-m2, 26 Dec, 06:50): "What did Mom write?" takes a picture. Is it the moment's last paragraph ("What is in front of you now you know only from see ... Look before you guess.")? as it is, without it, and with it before the time. Twelve asks a side at most. Invented."""
import collections, concurrent.futures as cf, copy, json, os, sys
import asks_account as Q
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
B = json.loads(open(here + "/asks.jsonl").readline())["body"]; L = ["What did Mom write?", "Did Mom write back?", "What does it say on this letter?", "Is it dark over there?"]
def one(j):
    side, line = j; b = copy.deepcopy(B); b["model"] = "deepseek-flash"; b["messages"][1]["content"] = "Hey Lamp, " + line[0].lower() + line[1:]; f = next(t["function"] for t in b["tools"] if t["function"]["name"] == "service_read"); f["description"] = Q.WORDS + f["description"][len(Q.OLD):]
    p = b["messages"][0]["content"].split("\n\n"); assert p[-1].startswith("What is in front of you"); last = p.pop()
    if side == "before the time": p.insert(next(i for i, x in enumerate(p) if x.startswith("The time")), last)
    if side == "as it is": p.append(last)
    b["messages"][0]["content"] = "\n\n".join(p); a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b); return side, line, "+".join(c[0] for c in a[1]) or "says: " + " ".join(a[0].split())[:90] if a else why
S = ["as it is", "without it", "before the time"]
with cf.ThreadPoolExecutor(2) as pool: X = list(pool.map(one, [(s, l) for _ in range(4) for l in L for s in S]))
for l in L:
    for s in S: print(l, "|", s, "|", dict(collections.Counter(w for a, b, w in X if (a, b) == (s, l))))
