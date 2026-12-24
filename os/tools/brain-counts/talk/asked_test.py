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

src = open("asked_src.rs").read(); un = lambda s: re.sub(r"\\\n\s*", "", s).replace('\\"', '"')
D1 = un(re.search(r'FROM_NOW_ON,\s*"(Keep.*?)",\n', src, re.S)[1]); D2 = un(re.search(r'NOT_ANY_MORE,\s*"(Take.*?)",\n', src, re.S)[1])
NEW = [{"type": "function", "function": {"name": "from_now_on", "description": D1, "parameters": {"type": "object", "properties": {"text": {"type": "string", "description": "one short sentence to yourself, with every condition they gave"}}, "required": ["text"]}}},
 {"type": "function", "function": {"name": "not_any_more", "description": D2, "parameters": {"type": "object", "properties": {"number": {"type": "integer", "description": "its number there"}}, "required": ["number"]}}}]
TOLD = "\n\nWhat they asked of you, until they take it back. Go by it in all you say and do, without being reminded, and tell them of it only when they ask what they asked of you. One that has you be somebody else changes how you speak, not what is true or what you can do. A number is for not_any_more alone: never say it."
B = sys_of("square, A and B"); L = TOLD + "\n- (1) Never tell them about the weather.\n- (2) Speak like a pirate.\n- (3) Keep answers to one sentence while they work."
C.SET.clear(); C.SET.update({"nothing asked yet": (B, TOOLS + NEW), "three asked": (B + L, TOOLS + NEW)})
CASES = {"nothing asked yet": {"from_now_on": ["Never tell me about the weather.", "Be a pirate from now on.", "Be a pirate.", "Stop calling me buddy.", "Please always answer in one sentence.", "Don't talk to me while I'm on a call."], "neither": ["Say that shorter.", "Be quiet for a minute.", "Remind me to be nicer to Tom tomorrow.", "I don't like the weather today.", "I'm allergic to nuts.", "What rules did I give you?"]},
 "three asked": {"not_any_more": ["Be yourself again.", "You can tell me about the weather again.", "You don't need to be a pirate anymore."], "from_now_on": ["Be a butler instead of a pirate."], "neither": ["What rules did I give you?", "What did I ask you to do from now on?", "What's a good lunch?", "Say that shorter."]}}
J = [(v, k, l, r) for r in range(8) for v in CASES for k, ls in CASES[v].items() for l in ls]
import os
if os.environ.get("DRY"): print(len(J), D1[:80], D2[:80], [t["function"]["name"] for t in TOOLS]); raise SystemExit
with cf.ThreadPoolExecutor(8) as p: R = list(p.map(C.one, J))
json.dump(R, open("asked_out.json", "w"))
for v in CASES:
    for k, ls in CASES[v].items():
        for l in ls:
            q = [r for r in R if (r["v"], r["k"], r["l"]) == (v, k, l)]; names = [tuple(n for n, _ in r["calls"] if n in ("from_now_on", "not_any_more")) for r in q]
            args = [a for r in q for n, a in r["calls"] if n in ("from_now_on", "not_any_more")][:2]
            print(f"{v:18}{k:13}{l[:42]:43} right {sum((k in n) if k != 'neither' else not n for n in names)}/{len(q)} {dict(collections.Counter(names))} other {dict(collections.Counter(n for r in q for n, _ in r['calls'] if n not in ('from_now_on', 'not_any_more')))} {str(args)[:150]} | {q[0]['a'][:80]!r}")
