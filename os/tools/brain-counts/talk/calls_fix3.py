import collections, json, re, concurrent.futures as cf, calls_test as C
S0, TOOLS = C.setup("08:00 with dances")
W1 = ['- They ask for a happy wiggle. You call move with happy_wiggle, and: "Like this!"', '- They ask for a happy wiggle. You: "<happy_wiggle> Like this!"']
W2 = ['You call move with curious, and: "Hm, what\'s that?"', 'You: "<curious> Hm, what\'s that?"']
END = "The names are never heard."
N1 = [END, END + " Only a move or a light goes in brackets. A dance, a timer, how tall you stand, and all else your functions do, happens when you call the function."]
for a, _ in (W1, W2, N1): assert S0.count(a) == 1, (S0.count(a), a)
W3 = ["When someone asks you to do something one of your functions does", "When someone asks you for a move, you make it with its name in brackets, and for anything else one of your functions does"]
FIX = {"08:00 as it is": [], "A and B": [W1, W2, N1], "square": [], "square, A": [W1, W2], "square, A and B": [W1, W2, N1]}
NOMOVE = [t for t in TOOLS if t["function"]["name"] != "move"]; assert len(NOMOVE) == len(TOOLS) - 1
def sys_of(v):
    s = S0
    for a, b in FIX[v]: s = s.replace(a, b)
    if "square" in v: s = re.sub(r"<([a-z_]+)>", r"[\1]", s).replace("in angle brackets", "in square brackets")
    return s
C.SET.clear(); C.SET.update({v: (sys_of(v), NOMOVE if "no move" in v else TOOLS) for v in FIX})
ASK = {"dance": C.ASK["dance"], "move": ["Do a happy wiggle.", "Look up at the ceiling.", "Do a curious move.", "Nod for me.", "Can you laugh?", "Look at me."], "other": [l for l in C.ASK["other"] if l not in ("Do a happy wiggle.", "Look up at the ceiling.")]}
PLAIN = [l for l in C.D.PLAIN[:14]]
def ok(r):
    r = dict(r, a=re.sub(r"\[([a-z_]+)\]", r"<\1>", r["a"]))
    if r["k"] == "plain": return not r["calls"]
    marks = [m for m in re.findall(r"<([a-z_]+)>", r["a"]) if m in C.D.OLD or m.startswith("aim_")]
    if r["k"] == "move": return any(n in ("move", "point_light") for n, _ in r["calls"]) or bool(marks)
    return bool(r["calls"])
with cf.ThreadPoolExecutor(32) as p: R = list(p.map(C.one, [(v, k, l, r) for v in FIX for k, ls in {**ASK, "plain": PLAIN}.items() for l in ls for r in range(10 if k != "plain" else 3)]))
open("calls_fix3.jsonl", "w").write("\n".join(map(json.dumps, R)) + "\n")
for v in FIX:
    out = []
    for k in (*ASK, "plain"):
        q = [r for r in R if r["v"] == v and r["k"] == k]; out.append(f"{k} {sum(map(ok, q))}/{len(q)}" + (f" (as words {sum(bool(r['odd']) or '{' in r['a'] for r in q)})"))
    print(f"{v:20} did it: ", " · ".join(out))
for v in FIX:
    bad = collections.Counter((r["line"], re.sub(r"\s+", " ", r["a"])[:90] + str([c[0] for c in r["calls"]])) for r in R if r["v"] == v and r["k"] != "plain" and not ok(r)); print("##", v); [print("   ", n, *x, sep=" | ") for x, n in bad.most_common(6)]

for v in FIX:
    q = [r for r in R if r["v"] == v and r["k"] == "plain"]; print(v, "plain answers with a mark", sum(bool(re.search(r"[<\[][a-z_]+[>\]]", r["a"])) for r in q), "of", len(q), "| unknown marks", collections.Counter(m for r in q for m in re.findall(r"[<\[]([a-z_ ]+)[>\]]", r["a"]) if m not in C.D.OLD + ["warm", "dim", "lift", "settle", "playful", "goodbye", "idle"]).most_common(4))
