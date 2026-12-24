"""Brain Loop's 0.162: with no feeling held, the talker is always told "You feel calm." Does it flatten the talk? Before: the step's own word, or nothing."""
import collections, concurrent.futures as cf, json, os, re
import whole_test as W, see2_test as T
head = open("calls_fix3.py").read(); exec(head[:head.index("with cf.ThreadPoolExecutor")])
B = sys_of("square, A and B")
ARMS = {"nothing told": "", "calm": "You feel calm.\n", "curious": "You feel curious.\n"}
LINES = ["I got the job!", "We're having a baby!", "Look, my first painting is finished.", "Tell me a joke.", "My cat died this morning.", "How are you?", "Hey, I'm home.", "Can you do a little dance?", "What's the capital of Peru?", "I burned the rice again.", "Guess what, it's snowing!", "How do you feel right now?"]
def ask(j):
    v, l, r = j; ms = [{"role": "system", "content": B + T.AW + ARMS[v] + "3 s ago: He is at his desk, looking at me.\n" + T.V["both"][1].format(x=T.MISS)}, {"role": "user", "content": l}]
    if os.environ.get("DRY"): print(ms[0]["content"][-420:]); raise SystemExit
    return dict(v=v, l=l, a=W.call(ms, .3))
if os.environ.get("DRY"): ask(("calm", LINES[0], 0))
with cf.ThreadPoolExecutor(8) as p: R = list(p.map(ask, [(v, l, r) for r in range(8) for l in LINES for v in ARMS]))
json.dump(R, open("calm.json", "w")); mk = lambda a: re.findall(r"\[([a-z_]+)\]", a)
for v in ARMS:
    q = [r["a"] for r in R if r["v"] == v]; print(f"{v:13} answers {len(q)} | with a mark {sum(bool(mk(a)) for a in q)}, marks {sum(len(mk(a)) for a in q)} | words {sum(len(re.sub(r'[[][a-z_]+[]]', '', a).split()) for a in q) / len(q):.1f} | with '!' {sum('!' in a for a in q)} | says calm {sum('calm' in a.lower() for a in q)}", collections.Counter(m for a in q for m in mk(a)).most_common(8))
for l in LINES:
    for v in ARMS: print(f"{l[:26]:27}{v[:8]:9}", [r["a"][:95] for r in R if (r["v"], r["l"]) == (v, l)][:2])
