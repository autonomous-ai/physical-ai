"""say_count.py (core-loop-m2, 26 Dec, 14:08, before any run). Look-up's `say` as a part of the search's call (24bc32c8b7: SAYS and the property, word for word). 20 questions that need a look-up and 20 that don't (os/tools/look-count: questions.json's first 20, known.json).
before  the function as it is      say  with SAYS and `say`, required
Counted: looked up; words that it looks with no call (a promise not kept); `say` there; words of its own beside the call; seconds until the whole first round is there. By eye: whether `say` guesses an answer. SIDES, RUNS, OUT."""
import copy, json, os, re, statistics as st, sys, time
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"
SAYS = " While it looks they hear your `say`, so the call is all you write: words that you are looking, with no call, look nothing up."
PART = "What they hear now: a few words of yours that you are looking, that fit what they asked. Nothing is found yet, so no answer and no guess."
def tools(side):
    t = copy.deepcopy(b["tools"])
    if side == "say":
        f = next(x["function"] for x in t if x["function"]["name"] == "web_search"); f["description"] += SAYS; f["parameters"]["properties"]["say"] = {"type": "string", "description": PART}; f["parameters"]["required"].append("say")
    return t
Q = [("needs", x["ask"]) for x in json.load(open(D + "/look_questions.json"))[:20]] + [("known", x["ask"]) for x in json.load(open(D + "/look_known.json"))]
R = []; SIDES = os.environ.get("SIDES", "before,say").split(",")
for i in range(int(os.environ.get("RUNS", "1"))):
    for kind, q in Q:
        for side in SIDES:
            t = time.time(); a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "tools": tools(side), "messages": [b["messages"][0], {"role": "user", "content": q}]})
            c = [(n, x if isinstance(x, dict) else json.loads(x or "{}")) for n, x in a[1]] if a else []; look = [x for n, x in c if n == "web_search"]
            R.append(dict(side=side, kind=kind, q=q, words=" ".join(a[0].split()) if a else None, why=why, calls=[n for n, _ in c], say=look[0].get("say") if look else None, query=look[0].get("query") if look else None, looks=len(look), s=time.time() - t))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(r["words"] is None for r in R)); R = [r for r in R if r["words"] is not None]; PROM = re.compile(r"\b(let me (look|check|see|find)|look(ing)? (it|that|this)? ?up|i'?ll (look|check|find)|checking|one moment|give me a)\b", re.I)
for k in ("needs", "known"):
    for s in SIDES: q = [r for r in R if (r["kind"], r["side"]) == (k, s)]; l = [r for r in q if r["looks"]]; print(f"ROW | {k} | {s} | of {len(q)} looked up {len(l)} | promised with no call {sum(not r['looks'] and bool(PROM.search(r['words'])) for r in q)} | `say` there {sum(bool(r['say']) for r in l)} | words of its own beside the call {sum(bool(re.sub(r'\[[^\]]*\]', '', r['words']).strip()) for r in l)} | seconds, middle {st.median(r['s'] for r in q):.2f}, looked up {st.median([r['s'] for r in l] or [0]):.2f}")
for r in R:
    if r["side"] != "before" or (r["kind"] == "needs") != bool(r["looks"]): print("  ", r["side"], r["kind"], "|", r["q"], "|", r["calls"], "|", r["say"], "|", r["query"], "|", r["words"][:150])
