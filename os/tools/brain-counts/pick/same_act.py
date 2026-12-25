"""Does the talk do the same act twice (Pipeline 8062273677, 3)? Asked for an act it calls it, and then marks it again on its closing words.
The first round is asked once with the whole list. When it calls an act and says nothing, each side is given that very round and its own answer to the call, as the mind does (no functions, the call with no words before it):
`today` {"ok": true, "state": "started"}; `doing` (brain-loop/act-under-way) the same with "doing": the act's name.
A first round with words before its call ends there on a lamp, so it is counted and asked no more. HEAD, FILES, MORE as build_b.py, RUNS (4), AT_ONCE (8), OUT, DRY=1. Written on 25 Dec before any run."""
import collections, concurrent.futures as cf, json, os, random, re
LINES = ["Say goodbye to them!", "Lean over a bit.", "Tilt your head for me.", "Look confused.", "Look scared!", "Do a bob.", "Dance to some hip-hop.", "Do a happy wiggle.", "Can you nod?", "Hide!", "Have a stretch.", "Show me how you look when you're curious."]
SIDES = {"today": lambda name: {"ok": True, "state": "started"}, "doing": lambda name: {"ok": True, "state": "started", "doing": name}}
marks = lambda text: re.findall(r"\[([a-z_0-9]+)\]", text or "")
def body(messages, **more): return {"model": "deepseek-flash", "messages": messages, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, **more}
def one(line, system, tools, stream, load):
    ms = [{"role": "system", "content": system}, {"role": "user", "content": line}]; first = stream(body(ms, tools=tools))
    if first is None: return None
    calls = [(c["name"], load(c["args"]), c["args"] or "{}") for c in first[1]]; acts = [a.get("name") for n, a, _ in calls if n == "act"]
    got = dict(line=line, first=first[0], calls=[c[:2] for c in calls], how="closing" if acts and not first[0].strip() else "words first" if acts else "no act called", after={})
    if got["how"] != "closing": return got
    asked = [{"id": f"c{i}", "type": "function", "function": {"name": n, "arguments": raw}} for i, (n, _, raw) in enumerate(calls)]
    order = list(SIDES); random.shuffle(order)
    for side in order:
        back = [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(SIDES[side](a.get("name")) if n == "act" else {"ok": True, "state": "done"})} for i, (n, a, _) in enumerate(calls)]
        r = stream(body(ms + [{"role": "assistant", "content": None, "tool_calls": asked}] + back))
        if r is None: return None
        m = marks(r[0]); got["after"][side] = dict(text=r[0], marks=m, same=bool(set(m) & set(acts)), other=bool(set(m) - set(acts)))
    return got
def told(R):
    print(dict(collections.Counter(r["how"] for r in R))); Q = [r for r in R if r["how"] == "closing"]
    print("words first, with the act marked in them too:", sum(bool(set(marks(r["first"])) & {a.get("name") for n, a in r["calls"] if n == "act"}) for r in R if r["how"] == "words first"))
    for s in SIDES:
        a = [(r["line"], r["after"][s]) for r in Q]; print(f"{s:6} the same act again {sum(x['same'] for _, x in a)} of {len(a)} · another act {sum(x['other'] for _, x in a)} · nothing said {sum(not re.sub(r'\[[^\]]*\]', '', x['text']).strip() for _, x in a)}")
        for l, x in a:
            if x["marks"]: print("      ", l, "->", x["text"][:100].replace("\n", " "))
if __name__ == "__main__":
    import build_b as X, pick16 as K, sixteen as S, built_work as B
    J = LINES * int(os.environ.get("RUNS", "4")); random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), "first rounds, at most", len(J) * 3, "asks"); raise SystemExit
    ask = lambda line: one(line, X.SY.replace(S.FACTS[3], "\n" + X.NONE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"), X.TS, K.stream, K.load)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(ask, J) if r]
    json.dump(R, open(os.environ.get("OUT", "same_act.json"), "w")); print(len(R), "of", len(J)); told(R)
