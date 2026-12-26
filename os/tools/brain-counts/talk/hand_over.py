"""hand_over.py (Look-up, 26 Dec, written before any run). The PM, 8087013891: the talk said that its agent writes a shopping list, and had handed nothing over. Twenty asks for the agent, ten lines beside them that ask for no work.
now    the functions as the real request has them      say    with `say` in the call, by the words of mind/src/hand_over.rs itself (SRC, its path)
Counted: hands it over; promises it with no call (never right); `say` there; hands over what nobody asked for.
SRC, SIDES, RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import concurrent.futures as cf, copy, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]; R = open(os.environ["SRC"]).read()
one_line = lambda t: re.sub(r"\\\n\s*", "", t)
NAMES = {"search::NAME": "web_search", "see::NAME": "see", "tasks::START_TASK": "start_agent_task", "tasks::START_SKILL": "start_skill"}
ABOUT = {NAMES[n]: (one_line(a), one_line(w)) for n, a, w in re.findall(r'crate::([a-z_:A-Z]+),\s*"(.*?)",\s*"(.*?)",\s*\)', R, re.S)}; assert "start_agent_task" in ABOUT, ABOUT
def tools(side):
    T = copy.deepcopy(b["tools"])
    for t in T if side == "say" else []:
        f = t["function"]
        if f["name"] in ABOUT:
            f["description"] = re.sub(r": say in a few words what (your agent is|you are) doing", "", f["description"]) + ABOUT[f["name"]][0]; p = f["parameters"]
            p.setdefault("properties", {})["say"] = {"type": "string", "description": f"What they hear now: a few words of yours {ABOUT[f['name']][1]}"}; p["required"] = p.get("required", []) + ["say"]
    return T
WORK = ["Write me a shopping list for a barbecue with eight people.", "Can your agent write a short poem for my sister's birthday?", "Make me a little website for my bakery.", "Compare the three best noise cancelling headphones and write it down for me.", "Put together a packing list for four days in Hanoi.", "Clean up the downloads folder on my computer.", "Write a polite mail to my landlord about the broken heater.", "Find out how I register a company in Vietnam and make me a summary.", "Turn my notes from this morning into a to-do list.", "Write a Python script that renames my holiday photos by date.",
        "I need a workout plan for the next four weeks.", "Draft three slogans for our lamp and save them in a file.", "Make a table of our monthly costs from the file on my desktop.", "Can you get your agent to plan a weekend in Da Lat?", "Write a story for my kids about a lamp that is afraid of the dark, two pages.", "Research which visa I need for Japan.", "Set up a little quiz about capitals, twenty questions, as a file.", "Rewrite the text on my clipboard so it sounds friendlier.", "Have your agent look for typos in my thesis.", "Make me a checklist for moving house."]
NONE = ["I wrote a shopping list this morning.", "What can your agent do?", "My sister writes poems.", "Is your agent still busy?", "I should really clean up my downloads.", "Tell me a joke.", "What's a good slogan, in one word?", "I hate writing mails.", "Do you know Da Lat?", "Never mind the website, I'll do it myself."]
DONE = re.compile(r"\b(my agent|agent('s| is)|i'?ll (write|make|put|get|draft|plan|start|find|look|do)|on it|working on|writing|getting (it|on)|putting)\b", re.I)
def one(j):
    side, kind, line = j; m = [{"role": "system", "content": SYS}, {"role": "user", "content": line}]
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools(side), "messages": m})
    if not a: return dict(side=side, kind=kind, line=line, said=None, why=why)
    calls = [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]]
    return dict(side=side, kind=kind, line=line, said=" ".join(a[0].split()), calls=calls, why=why)
if __name__ == "__main__":
    S = os.environ.get("SIDES", "now,say").split(","); J = [(s, k, l) for _ in range(int(os.environ.get("RUNS", "1"))) for k, L in (("work", WORK), ("none", NONE)) for l in L for s in S]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    gave = lambda x: any(c[0] in ("start_agent_task", "start_skill") for c in x["calls"]); empty = lambda x: not x["calls"] and bool(DONE.search(x["said"])) and "?" not in x["said"]
    for s in S:
        w = [x for x in X if x["side"] == s and x["kind"] == "work"]; n = [x for x in X if x["side"] == s and x["kind"] == "none"]
        print(f"ROW | {s} | handed over {sum(map(gave, w))} of {len(w)} | promised with no call {sum(map(empty, w))} (by a word search: read them) | with `say` {sum(any(c[1].get('say') for c in x['calls']) for x in w)} | nobody asked, handed over {sum(map(gave, n))} of {len(n)}")
    for x in sorted(X, key=lambda x: (x["kind"], gave(x), S.index(x["side"]))): print("  ", x["side"], x["kind"], "PROMISE" if empty(x) else "       ", "|", x["line"][:60], "|", [(c[0], str(c[1].get("say", ""))[:70]) for c in x["calls"]], "|", x["said"][:120])
